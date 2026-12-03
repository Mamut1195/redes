//! Terrain tiles ready for the GPU (F21-06 part B), presentation only (D21).
//!
//! The 3D pass draws the cut of the [`TerrainPyramid`] its camera selects: each tile at its level
//! is uploaded once, in buffers no larger than the device allows, kept under a memory budget by
//! an LRU and uploaded a few per frame so a camera move never stalls. This module holds the
//! headless part: vertex data, shading normals, the camera's [`LodView`], the residency and the
//! per-frame cap. The app owns the wgpu buffers.

use std::collections::{HashMap, HashSet};

use crate::geom::P2;
use crate::terrain::Terrain;
use crate::terrain_lod::{LodView, SelectedTile, TerrainPyramid};
use crate::view::Camera;

/// Bytes per terrain vertex: position (3 x f32, origin subtracted in f64) and normal, octahedral
/// in 2 x snorm16 ([`encode_normal`]).
pub const TILE_VERTEX_BYTES: usize = 16;
pub(crate) const INDEX_BYTES: usize = 4;
/// Triangles of terrain a frame may draw. About 21 bytes per triangle on the GPU, so the whole
/// selection is ~21 MB, well inside the smallest tile cache.
pub const TERRAIN_TRIANGLE_BUDGET: usize = 1_000_000;
/// Screen error, in pixels, a tile may show before it is refined.
pub const TERRAIN_TOLERANCE_PX: f64 = 1.5;
const MB: u64 = 1024 * 1024;

/// Smallest and largest GPU memory the cached tiles may take.
const CACHE_FLOOR: u64 = 64 * MB;
const CACHE_CEILING: u64 = 256 * MB;

/// GPU bytes the terrain tiles may keep resident on a device whose largest buffer is
/// `max_buffer_size`: half of it, between 64 and 256 MB. wgpu does not report video memory; the
/// buffer limit is the device's own measure of what it handles (256 MB with Rune's defaults, so
/// 128 MB, six times the largest selection).
pub fn tile_cache_budget(max_buffer_size: u64) -> u64 {
    (max_buffer_size / 2).clamp(CACHE_FLOOR, CACHE_CEILING)
}

/// One visible surface's part of a budget (triangles or GPU bytes): several surfaces share the
/// budget one surface has, so a second one does not double the memory (F21-07).
pub fn split_budget(total: u64, visible_surfaces: usize) -> u64 {
    total / visible_surfaces.max(1) as u64
}

// ---------------------------------------------------------------------------------------------
// Shading normals

const SMOOTH: u16 = u16::MAX;

/// Per-vertex normals of the full TIN, split at the breaklines: a vertex on a breakline has one
/// normal per wedge between its breakline edges, so a gully or a cut keeps its sharp edge. Taken
/// from the full TIN (not from each tile), a vertex shades the same in every tile and level that
/// shows it: no seams at the tile borders.
#[derive(Clone, Debug, Default)]
pub struct TerrainShading {
    smooth: Vec<PackedNormal>,
    creases: HashMap<u32, Crease>,
}

/// A breakline vertex: the plan angles of its breakline edges, sorted, and the normal of each
/// wedge of triangles from one of those edges to the next.
#[derive(Clone, Debug)]
struct Crease {
    from: Vec<f64>,
    normals: Vec<PackedNormal>,
}

impl TerrainShading {
    pub fn build(t: &Terrain) -> TerrainShading {
        let n = t.points.len();
        let mut directions: HashMap<u32, Vec<f64>> = HashMap::new();
        for &[a, b] in &t.constraints {
            if a == b || a as usize >= n || b as usize >= n {
                continue;
            }
            directions.entry(a).or_default().push(edge_angle(t, a, b));
            directions.entry(b).or_default().push(edge_angle(t, b, a));
        }
        for d in directions.values_mut() {
            d.sort_by(f64::total_cmp);
            d.dedup();
        }
        let mut smooth = vec![[0f32; 3]; n];
        let mut wedge_sums: HashMap<u32, Vec<[f64; 3]>> = directions
            .iter()
            .map(|(v, d)| (*v, vec![[0.0; 3]; d.len()]))
            .collect();
        for tri in &t.tris {
            let face = face_normal(t, *tri);
            for k in 0..3 {
                let v = tri[k];
                match directions.get(&v) {
                    None => {
                        let s = &mut smooth[v as usize];
                        for i in 0..3 {
                            s[i] += face[i] as f32;
                        }
                    }
                    Some(dirs) => {
                        let at = corner_angle(t, v, tri[(k + 1) % 3], tri[(k + 2) % 3]);
                        let sum =
                            &mut wedge_sums.get_mut(&v).expect("same keys")[wedge_of(dirs, at)];
                        for i in 0..3 {
                            sum[i] += face[i];
                        }
                    }
                }
            }
        }
        let creases = directions
            .into_iter()
            .map(|(v, dirs)| {
                let normals = wedge_sums[&v].iter().map(|s| encode_normal(*s)).collect();
                (
                    v,
                    Crease {
                        from: dirs,
                        normals,
                    },
                )
            })
            .collect();
        TerrainShading {
            smooth: smooth
                .into_iter()
                .map(|s| encode_normal(s.map(f64::from)))
                .collect(),
            creases,
        }
    }

    /// The normal of vertex `v` in a triangle whose other corners are `a` and `b`, and which of
    /// its wedges that is ([`SMOOTH`] off the breaklines).
    pub(crate) fn normal_at(&self, t: &Terrain, v: u32, a: u32, b: u32) -> (PackedNormal, u16) {
        match self.creases.get(&v) {
            None => (self.smooth[v as usize], SMOOTH),
            Some(crease) => {
                let w = wedge_of(&crease.from, corner_angle(t, v, a, b));
                (crease.normals[w], w as u16)
            }
        }
    }

    /// Bytes this shading keeps in memory.
    pub fn memory_bytes(&self) -> usize {
        self.smooth.len() * 4
            + self
                .creases
                .values()
                .map(|c| 64 + c.from.len() * 12)
                .sum::<usize>()
    }
}

fn edge_angle(t: &Terrain, from: u32, to: u32) -> f64 {
    let (a, b) = (t.points[from as usize], t.points[to as usize]);
    (b.n - a.n).atan2(b.e - a.e)
}

/// Direction of the bisector of the corner at `v` between `a` and `b`, in plan.
fn corner_angle(t: &Terrain, v: u32, a: u32, b: u32) -> f64 {
    let p = t.points[v as usize];
    let unit = |q: u32| {
        let q = t.points[q as usize];
        let (dx, dy) = (q.e - p.e, q.n - p.n);
        let len = dx.hypot(dy).max(1e-12);
        (dx / len, dy / len)
    };
    let (ua, ub) = (unit(a), unit(b));
    (ua.1 + ub.1).atan2(ua.0 + ub.0)
}

/// The wedge (index of its starting breakline direction, sorted ascending) holding `angle`.
fn wedge_of(directions: &[f64], angle: f64) -> usize {
    match directions.iter().rposition(|&d| d <= angle) {
        Some(i) => i,
        None => directions.len() - 1,
    }
}

/// Upward face normal weighted by the triangle's area, from coordinates relative to its first
/// vertex (absolute UTM products would lose the small differences).
fn face_normal(t: &Terrain, tri: [u32; 3]) -> [f64; 3] {
    let [a, b, c] = tri.map(|i| t.points[i as usize]);
    let u = [b.e - a.e, b.n - a.n, b.z - a.z];
    let w = [c.e - a.e, c.n - a.n, c.z - a.z];
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    if n[2] < 0.0 { n.map(|v| -v) } else { n }
}

/// A unit normal in 4 bytes: octahedral, two snorm16 (F21-01). The three snorm8 used before
/// moved the normal in steps of ~0.45°, and the vertical exaggeration multiplied them: a smooth
/// slope lit at a grazing angle showed bands one or two grey levels apart. This keeps the vertex at
/// 16 bytes with steps of ~0.005°.
pub type PackedNormal = [i16; 2];

/// Packs a normal (any length; a degenerate one becomes vertical) octahedrally in two snorm16.
pub fn encode_normal(n: [f64; 3]) -> PackedNormal {
    let len = n[0].abs() + n[1].abs() + n[2].abs();
    if len < 1e-12 || !len.is_finite() {
        return [0, 0];
    }
    let (x, y, z) = (n[0] / len, n[1] / len, n[2] / len);
    let (x, y) = if z >= 0.0 {
        (x, y)
    } else {
        ((1.0 - y.abs()) * x.signum(), (1.0 - x.abs()) * y.signum())
    };
    [x, y].map(|v| (v * 32767.0).round().clamp(-32767.0, 32767.0) as i16)
}

/// The unit normal of [`encode_normal`], as the shader decodes it.
pub fn decode_normal(e: PackedNormal) -> [f64; 3] {
    let (x, y) = (f64::from(e[0]) / 32767.0, f64::from(e[1]) / 32767.0);
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    let x = if x >= 0.0 { x - t } else { x + t };
    let y = if y >= 0.0 { y - t } else { y + t };
    let len = (x * x + y * y + z * z).sqrt().max(1e-12);
    [x / len, y / len, z / len]
}

// ---------------------------------------------------------------------------------------------
// Tile buffers

/// One vertex and one index buffer of a tile, each within the device's buffer limit. Vertices
/// are [`TILE_VERTEX_BYTES`] each; indices are little-endian `u32`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileChunk {
    pub vertices: Vec<u8>,
    pub indices: Vec<u8>,
}

impl TileChunk {
    pub fn bytes(&self) -> u64 {
        (self.vertices.len() + self.indices.len()) as u64
    }
    pub fn index_count(&self) -> u32 {
        (self.indices.len() / INDEX_BYTES) as u32
    }
}

/// Total bytes of a tile's chunks.
pub fn chunks_bytes(chunks: &[TileChunk]) -> u64 {
    chunks.iter().map(TileChunk::bytes).sum()
}

#[derive(Default)]
struct ChunkBuilder {
    chunk: TileChunk,
    slots: HashMap<(u32, u16), u32>,
}

impl ChunkBuilder {
    fn has_room_for_a_triangle(&self, limit: usize) -> bool {
        self.chunk.vertices.len() + 3 * TILE_VERTEX_BYTES <= limit
            && self.chunk.indices.len() + 3 * INDEX_BYTES <= limit
    }
}

/// The GPU buffers of one tile of the pyramid at its level: indexed, vertices shared (a
/// breakline vertex once per wedge), positions in `f32` relative to `origin`: the origin is
/// subtracted in `f64` first (docs/15: UTM in `f32` collapses the geometry). Split into chunks so
/// that no buffer passes `max_buffer_bytes`.
pub fn tile_chunks(
    t: &Terrain,
    pyramid: &TerrainPyramid,
    shading: &TerrainShading,
    node: u32,
    origin: P2,
    max_buffer_bytes: u64,
) -> Vec<TileChunk> {
    let mesh = pyramid.tile_mesh(t, node);
    let limit = (max_buffer_bytes / 4 * 4).max((3 * TILE_VERTEX_BYTES) as u64) as usize;
    let mut chunks = Vec::new();
    let mut current = ChunkBuilder::default();
    for tri in mesh.indices.chunks_exact(3) {
        let ids = [0, 1, 2].map(|k| mesh.vertices[tri[k] as usize]);
        if !current.has_room_for_a_triangle(limit) {
            chunks.push(std::mem::take(&mut current).chunk);
        }
        for k in 0..3 {
            let v = ids[k];
            let (normal, wedge) = shading.normal_at(t, v, ids[(k + 1) % 3], ids[(k + 2) % 3]);
            let ChunkBuilder { chunk, slots } = &mut current;
            let next = slots.len() as u32;
            let slot = *slots.entry((v, wedge)).or_insert_with(|| {
                chunk
                    .vertices
                    .extend_from_slice(&vertex_bytes(t, v, origin, normal));
                next
            });
            chunk.indices.extend_from_slice(&slot.to_le_bytes());
        }
    }
    if !current.chunk.indices.is_empty() {
        chunks.push(current.chunk);
    }
    chunks
}

fn vertex_bytes(t: &Terrain, v: u32, origin: P2, normal: PackedNormal) -> [u8; TILE_VERTEX_BYTES] {
    let p = t.points[v as usize];
    let local = [(p.e - origin.x) as f32, (p.n - origin.y) as f32, p.z as f32];
    let mut out = [0u8; TILE_VERTEX_BYTES];
    for (k, c) in local.iter().enumerate() {
        out[k * 4..k * 4 + 4].copy_from_slice(&c.to_le_bytes());
    }
    out[12..14].copy_from_slice(&normal[0].to_le_bytes());
    out[14..16].copy_from_slice(&normal[1].to_le_bytes());
    out
}

// ---------------------------------------------------------------------------------------------
// The camera's view of the pyramid

/// The [`LodView`] of the 3D pass's camera, in projected coordinates. The camera lives in local
/// coordinates with the vertical exaggeration applied around its target's height, so the
/// frustum planes are taken back to real heights and then to the absolute plan. The screen error
/// of a tile is vertical, so it grows with the exaggeration.
pub fn lod_view(cam: &Camera, origin: P2, tolerance_px: f64) -> LodView {
    let k = cam.z_scale.max(1e-3);
    let zr = cam.target[2];
    let eye = cam.eye();
    let forward = normalize(sub(cam.target, eye));
    let mut right = cross(forward, [0.0, 0.0, 1.0]);
    if dot(right, right) < 1e-18 {
        right = [1.0, 0.0, 0.0];
    }
    let right = normalize(right);
    let up = cross(right, forward);
    let tan_y = (cam.fov * 0.5).to_radians().tan().max(1e-3);
    let aspect = if cam.viewport[1] > 1.0 {
        (cam.viewport[0] / cam.viewport[1]) as f64
    } else {
        1.6
    };
    let tan_x = tan_y * aspect;
    let normals = [
        forward,
        sub(scale(forward, tan_x), right),
        add(scale(forward, tan_x), right),
        sub(scale(forward, tan_y), up),
        add(scale(forward, tan_y), up),
    ];
    let frustum = normals
        .iter()
        .map(|n| {
            let d = -dot(*n, eye);
            let (a, b, c) = (n[0], n[1], n[2] * k);
            let d = d + n[2] * (1.0 - k) * zr - a * origin.x - b * origin.y;
            [a, b, c, d]
        })
        .collect();
    LodView {
        eye: [eye[0] + origin.x, eye[1] + origin.y, (eye[2] - zr) / k + zr],
        pixels_per_radian: cam.viewport[1].max(1.0) as f64 / (2.0 * tan_y) * k,
        tolerance_px,
        frustum,
        focus: Some([
            cam.target[0] + origin.x,
            cam.target[1] + origin.y,
            cam.target[2],
        ]),
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|v| v * s)
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt().max(1e-12);
    scale(a, 1.0 / l)
}

// ---------------------------------------------------------------------------------------------
// Residency, upload cap and stand-ins

/// Which tiles are on the GPU, how many bytes they take and when each was last drawn. Admitting
/// a tile evicts the least recently drawn ones, never one drawn this frame nor the pinned root,
/// so the bytes never pass the budget.
#[derive(Clone, Debug)]
pub struct TileResidency {
    budget: u64,
    used: u64,
    pinned: Option<u32>,
    entries: HashMap<u32, Resident>,
}

#[derive(Clone, Copy, Debug)]
struct Resident {
    bytes: u64,
    last_frame: u64,
}

impl TileResidency {
    pub fn new(budget: u64) -> TileResidency {
        TileResidency {
            budget,
            used: 0,
            pinned: None,
            entries: HashMap::new(),
        }
    }

    pub fn budget(&self) -> u64 {
        self.budget
    }
    pub fn used(&self) -> u64 {
        self.used
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn contains(&self, node: u32) -> bool {
        self.entries.contains_key(&node)
    }

    /// The tile that is never evicted (the root: the stand-in of last resort).
    pub fn pin(&mut self, node: u32) {
        self.pinned = Some(node);
    }

    /// Marks a resident tile as drawn in `frame`.
    pub fn touch(&mut self, node: u32, frame: u64) {
        if let Some(r) = self.entries.get_mut(&node) {
            r.last_frame = r.last_frame.max(frame);
        }
    }

    /// Records a tile of `bytes`, evicting the least recently drawn tiles to make room. Returns
    /// the evicted tiles, or `None` (and changes nothing) when it does not fit even after
    /// evicting every tile not drawn in `frame` and not pinned.
    pub fn admit(&mut self, node: u32, bytes: u64, frame: u64) -> Option<Vec<u32>> {
        if self.entries.contains_key(&node) {
            self.touch(node, frame);
            return Some(Vec::new());
        }
        let mut evictable: Vec<(u64, u32, u64)> = self
            .entries
            .iter()
            .filter(|(n, r)| r.last_frame < frame && self.pinned != Some(**n))
            .map(|(n, r)| (r.last_frame, *n, r.bytes))
            .collect();
        let freeable: u64 = evictable.iter().map(|e| e.2).sum();
        if self.used - freeable + bytes > self.budget {
            return None;
        }
        evictable.sort_unstable();
        let mut evicted = Vec::new();
        for (_, n, b) in evictable {
            if self.used + bytes <= self.budget {
                break;
            }
            self.entries.remove(&n);
            self.used -= b;
            evicted.push(n);
        }
        self.entries.insert(
            node,
            Resident {
                bytes,
                last_frame: frame,
            },
        );
        self.used += bytes;
        Some(evicted)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.used = 0;
    }

    /// A new budget (another surface shown or hidden, F21-07): the least recently drawn tiles
    /// that no longer fit go, the pinned one never. Returns them.
    pub fn set_budget(&mut self, budget: u64) -> Vec<u32> {
        self.budget = budget;
        let mut by_age: Vec<(u64, u32, u64)> = self
            .entries
            .iter()
            .filter(|(n, _)| self.pinned != Some(**n))
            .map(|(n, r)| (r.last_frame, *n, r.bytes))
            .collect();
        by_age.sort_unstable();
        let mut evicted = Vec::new();
        for (_, n, bytes) in by_age {
            if self.used <= self.budget {
                break;
            }
            self.entries.remove(&n);
            self.used -= bytes;
            evicted.push(n);
        }
        evicted
    }
}

/// How many uploads a frame may make: at most `tiles`, and no more than `bytes` once the first
/// is in (a tile larger than `bytes` still goes alone, so the stream never stops).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UploadCap {
    pub tiles: usize,
    pub bytes: u64,
}

/// What the 3D pass uploads per frame while the camera moves: ~2 ms of copying on an
/// integrated GPU.
pub const UPLOAD_CAP: UploadCap = UploadCap {
    tiles: 6,
    bytes: 12 * MB,
};

/// How many of the ready tiles, in order, this frame uploads.
pub fn uploads_this_frame(ready_bytes: &[u64], cap: UploadCap) -> usize {
    let mut total = 0u64;
    let mut count = 0usize;
    for &b in ready_bytes {
        if count >= cap.tiles || (count > 0 && total + b > cap.bytes) {
            break;
        }
        total += b;
        count += 1;
    }
    count
}

/// A selection in the order its missing tiles are asked for: nearest the pivot first, then by node
/// id, so what the user looks at streams in before the rest (F21-12).
pub fn order_by_focus(pyramid: &TerrainPyramid, view: &LodView, tiles: &mut [SelectedTile]) {
    let weight = |t: &SelectedTile| view.focus_boost(&pyramid.nodes()[t.node as usize].bounds);
    tiles.sort_by(|a, b| weight(b).total_cmp(&weight(a)).then(a.node.cmp(&b.node)));
}

/// The parent of each tile of the pyramid (`None` for the root).
pub fn parents(pyramid: &TerrainPyramid) -> Vec<Option<u32>> {
    let mut parent = vec![None; pyramid.nodes().len()];
    for (id, n) in pyramid.nodes().iter().enumerate() {
        for &c in &n.children {
            parent[c as usize] = Some(id as u32);
        }
    }
    parent
}

/// The tiles to draw: each selected tile that is resident, else its nearest resident ancestor
/// (coarser, while the tile itself is on its way). A drawn ancestor hides the tiles under it, so
/// no two drawn tiles overlap. Sorted by node id.
pub fn tiles_to_draw(
    selected: &[SelectedTile],
    is_resident: impl Fn(u32) -> bool,
    parents: &[Option<u32>],
) -> Vec<u32> {
    let mut drawn: HashSet<u32> = HashSet::new();
    for s in selected {
        let mut node = Some(s.node);
        while let Some(n) = node {
            if is_resident(n) {
                drawn.insert(n);
                break;
            }
            node = parents.get(n as usize).copied().flatten();
        }
    }
    let covered = |n: u32| {
        let mut up = parents.get(n as usize).copied().flatten();
        while let Some(p) = up {
            if drawn.contains(&p) {
                return true;
            }
            up = parents.get(p as usize).copied().flatten();
        }
        false
    };
    let mut out: Vec<u32> = drawn.iter().copied().filter(|&n| !covered(n)).collect();
    out.sort_unstable();
    out
}

/// Triangles of a selection.
pub fn selected_triangles(pyramid: &TerrainPyramid, selected: &[SelectedTile]) -> usize {
    selected
        .iter()
        .map(|s| pyramid.nodes()[s.node as usize].triangle_count)
        .sum()
}

#[cfg(test)]
mod tests;
