//! Level-of-detail pyramid of a terrain (F21-06): presentation data only (D21).
//!
//! - The plan is cut into a grid of leaf tiles of about [`LEAF_TRIANGLES`] triangles; a triangle
//!   belongs to the tile of its centroid. A leaf draws its triangles exactly as the TIN has them.
//! - A quadtree parent covers 2 × 2 tiles of the level below with a simplified mesh: the highest
//!   and the lowest vertex of each cell of a grid that doubles per level, re-triangulated with
//!   constraints and clipped to the region of its leaves.
//! - Never simplified: breakline vertices and edges (constraints of the TIN, boundary and holes
//!   included) and the tile border, kept at full resolution so that any cut of the tree joins its
//!   neighbours without cracks, whatever level each side shows. Peaks and pits survive as the
//!   extremes of their cell.
//! - Each tile carries its 3D bounds and a geometric error in metres (an upper bound of the
//!   vertical distance to the full surface) for [`TerrainPyramid::select_tiles`].
//!
//! `z_at`, the profile and `validar` never read this: they read the full TIN.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

use spade::{ConstrainedDelaunayTriangulation, HasPosition, Point2, Triangulation};

use crate::geom::P2;
use crate::terrain::{SurfacePoint, Terrain};

/// Triangles a leaf tile aims at. A parent keeps about as many, so every tile is a buffer of a
/// few megabytes on the GPU, far below the 256 MB a buffer may take.
pub const LEAF_TRIANGLES: usize = 32_768;
/// The cell of a parent at level `k` is `spacing × 2^k × CELL_FACTOR`: two vertices per cell
/// (its highest and lowest) make about a quarter of the vertices of the level below.
const CELL_FACTOR: f64 = std::f64::consts::SQRT_2;

/// Axis-aligned box in projected coordinates and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds3 {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Bounds3 {
    const EMPTY: Bounds3 = Bounds3 {
        min: [f64::INFINITY; 3],
        max: [f64::NEG_INFINITY; 3],
    };

    fn add(&mut self, p: &SurfacePoint) {
        for (k, v) in [p.e, p.n, p.z].into_iter().enumerate() {
            self.min[k] = self.min[k].min(v);
            self.max[k] = self.max[k].max(v);
        }
    }

    fn union(&self, other: &Bounds3) -> Bounds3 {
        Bounds3 {
            min: std::array::from_fn(|k| self.min[k].min(other.min[k])),
            max: std::array::from_fn(|k| self.max[k].max(other.max[k])),
        }
    }

    /// Distance from `p` to the box (0 inside).
    pub fn distance_to(&self, p: [f64; 3]) -> f64 {
        let d: [f64; 3] =
            std::array::from_fn(|k| (self.min[k] - p[k]).max(p[k] - self.max[k]).max(0.0));
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }

    fn corners(&self) -> [[f64; 3]; 8] {
        std::array::from_fn(|i| {
            [
                if i & 1 == 0 { self.min[0] } else { self.max[0] },
                if i & 2 == 0 { self.min[1] } else { self.max[1] },
                if i & 4 == 0 { self.min[2] } else { self.max[2] },
            ]
        })
    }
}

/// An indexed mesh with shared vertices: `vertices` are indices into the terrain's points (so
/// the caller subtracts the project origin in `f64` before going to `f32`), `indices` index
/// `vertices`, three per triangle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileMesh {
    pub vertices: Vec<u32>,
    pub indices: Vec<u32>,
}

impl TileMesh {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// How the plan is cut into leaf tiles. A tile at level `k` and position `(ix, iy)` covers the
/// leaves `ix·2^k .. (ix+1)·2^k` across and `iy·2^k .. (iy+1)·2^k` up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileLayout {
    pub origin: [f64; 2],
    pub tile_width: f64,
    pub tile_height: f64,
    pub nx: u32,
    pub ny: u32,
    /// Level of the root: the leaves are level 0.
    pub depth: u8,
    /// Average vertex spacing of the survey, in metres: sizes the cells of the parents.
    pub spacing: f64,
}

impl TileLayout {
    fn for_terrain(t: &Terrain, leaf_triangles: usize) -> TileLayout {
        let (w, h) = (t.bbox.width().max(1e-6), t.bbox.height().max(1e-6));
        let leaves = t.tris.len().div_ceil(leaf_triangles.max(1)).max(1) as f64;
        let nx = (leaves * w / h).sqrt().round().clamp(1.0, 4096.0) as u32;
        let ny = (leaves / nx as f64).ceil().clamp(1.0, 4096.0) as u32;
        let depth = (nx.max(ny) as f64).log2().ceil() as u8;
        TileLayout {
            origin: [t.bbox.xmin, t.bbox.ymin],
            tile_width: w / nx as f64,
            tile_height: h / ny as f64,
            nx,
            ny,
            depth,
            spacing: (w * h / t.points.len().max(1) as f64).sqrt(),
        }
    }

    fn leaf_of(&self, p: P2) -> u32 {
        let ix = ((p.x - self.origin[0]) / self.tile_width).floor().max(0.0) as u32;
        let iy = ((p.y - self.origin[1]) / self.tile_height).floor().max(0.0) as u32;
        iy.min(self.ny - 1) * self.nx + ix.min(self.nx - 1)
    }

    fn cell_size(&self, level: u8) -> f64 {
        (self.spacing * f64::from(1u32 << level) * CELL_FACTOR).max(1e-6)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NodeMesh {
    /// Leaf: its triangles are `leaf_triangles[start..end]` of the pyramid, ids into the TIN.
    Leaf {
        start: u32,
        end: u32,
    },
    Simplified(TileMesh),
}

/// A tile of the pyramid at one level.
#[derive(Clone, Debug, PartialEq)]
pub struct TileNode {
    pub level: u8,
    pub ix: u32,
    pub iy: u32,
    pub bounds: Bounds3,
    /// Upper bound, in metres, of how far this mesh may lie from the full surface vertically.
    pub geometric_error: f64,
    pub triangle_count: usize,
    /// Indices of the child tiles (none for a leaf).
    pub children: Vec<u32>,
    pub(crate) mesh: NodeMesh,
}

impl TileNode {
    pub fn is_leaf(&self) -> bool {
        matches!(self.mesh, NodeMesh::Leaf { .. })
    }
}

/// A tile chosen for drawing and the level it is drawn at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SelectedTile {
    pub node: u32,
    pub level: u8,
}

/// What [`TerrainPyramid::select_tiles`] needs of a camera, in projected coordinates (no origin
/// subtracted). `frustum` planes `[a, b, c, d]` keep the points with `a·x + b·y + c·z + d ≥ 0`.
#[derive(Clone, Debug, PartialEq)]
pub struct LodView {
    pub eye: [f64; 3],
    /// Screen pixels per radian of view angle: `viewport_height / (2·tan(fov_y / 2))`.
    pub pixels_per_radian: f64,
    /// Largest screen error, in pixels, accepted before a tile is refined.
    pub tolerance_px: f64,
    pub frustum: Vec<[f64; 4]>,
    /// The orbit pivot, in projected coordinates and real heights: under a tight budget the tiles
    /// near it refine first (F21-12, [`crate::scene_lod::focus_boost`]).
    pub focus: Option<[f64; 3]>,
}

impl LodView {
    /// How much more a tile near the pivot weighs: 1 far from it, 2 on it.
    pub fn focus_boost(&self, bounds: &Bounds3) -> f64 {
        self.focus.map_or(1.0, |f| {
            let eye = [0, 1, 2].map(|k| self.eye[k] - f[k]);
            let eye_distance = (eye[0] * eye[0] + eye[1] * eye[1] + eye[2] * eye[2]).sqrt();
            crate::scene_lod::focus_boost(bounds.distance_to(f), eye_distance)
        })
    }
}

/// The tiles of a terrain at every level, built once and cached next to the project.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainPyramid {
    pub layout: TileLayout,
    pub(crate) nodes: Vec<TileNode>,
    pub(crate) root: Option<u32>,
    pub(crate) leaf_triangles: Vec<u32>,
    /// Size of the surface it was built for: a cache for another surface is not attached.
    pub(crate) vertex_count: usize,
    pub(crate) triangle_count: usize,
}

/// What a tile hands to its parent while the pyramid is built.
#[derive(Clone, Debug, Default)]
struct Region {
    /// Vertices of the tile's mesh, sorted.
    vertices: Vec<u32>,
    /// Edges on the tile's border (each `[low, high]`, sorted): kept at full resolution.
    border: Vec<[u32; 2]>,
    /// Breakline, boundary and hole edges inside or on the tile (sorted).
    constraints: Vec<[u32; 2]>,
}

fn edge_key(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

impl TerrainPyramid {
    /// Builds the pyramid of `t`: leaves, then each level from the one below, the tiles of a
    /// level in parallel. Deterministic: the same surface gives the same pyramid.
    pub fn build(t: &Terrain) -> TerrainPyramid {
        Self::build_with_leaf_size(t, LEAF_TRIANGLES)
    }

    pub(crate) fn build_with_leaf_size(t: &Terrain, leaf_triangles: usize) -> TerrainPyramid {
        let layout = TileLayout::for_terrain(t, leaf_triangles);
        let mut pyramid = TerrainPyramid {
            layout,
            nodes: Vec::new(),
            root: None,
            leaf_triangles: Vec::new(),
            vertex_count: t.points.len(),
            triangle_count: t.tris.len(),
        };
        if t.tris.is_empty() {
            return pyramid;
        }
        let leaf_ranges = pyramid.assign_leaves(t);
        let constraints: HashSet<[u32; 2]> =
            t.constraints.iter().map(|&[a, b]| edge_key(a, b)).collect();

        let leaves: Vec<(u32, u32, u32)> = leaf_ranges
            .iter()
            .enumerate()
            .filter(|(_, r)| r.0 < r.1)
            .map(|(leaf, r)| (leaf as u32, r.0, r.1))
            .collect();
        let built = par_map(&leaves, |&(leaf, start, end)| {
            let tris = &pyramid.leaf_triangles[start as usize..end as usize];
            leaf_region(t, tris, &constraints, leaf, start, end, &layout)
        });
        let mut regions: HashMap<(u32, u32), (u32, Region)> = HashMap::new();
        for (node, region) in built {
            regions.insert((node.ix, node.iy), (pyramid.nodes.len() as u32, region));
            pyramid.nodes.push(node);
        }

        for level in 1..=layout.depth {
            let mut groups: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
            for (&(ix, iy), (node, _)) in &regions {
                groups.entry((ix / 2, iy / 2)).or_default().push(*node);
            }
            let mut parents: Vec<((u32, u32), Vec<u32>)> = groups.into_iter().collect();
            parents.sort();
            for (_, children) in parents.iter_mut() {
                children.sort();
            }
            let built = par_map(&parents, |((ix, iy), children)| {
                let child_regions: Vec<&Region> = children
                    .iter()
                    .map(|c| {
                        let n = &pyramid.nodes[*c as usize];
                        &regions[&(n.ix, n.iy)].1
                    })
                    .collect();
                pyramid.parent_tile(t, level, (*ix, *iy), children, &child_regions)
            });
            let mut next = HashMap::new();
            for (node, region) in built {
                next.insert((node.ix, node.iy), (pyramid.nodes.len() as u32, region));
                pyramid.nodes.push(node);
            }
            regions = next;
        }
        pyramid.root = regions.values().map(|(node, _)| *node).next();
        pyramid
    }

    /// Sorts the triangle ids by leaf (ascending within a leaf); returns each leaf's range.
    fn assign_leaves(&mut self, t: &Terrain) -> Vec<(u32, u32)> {
        let n_leaves = (self.layout.nx * self.layout.ny) as usize;
        let leaf_of_tri: Vec<u32> = t
            .tris
            .iter()
            .map(|tri| {
                let c = tri.map(|i| t.points[i as usize]);
                self.layout.leaf_of(P2::new(
                    (c[0].e + c[1].e + c[2].e) / 3.0,
                    (c[0].n + c[1].n + c[2].n) / 3.0,
                ))
            })
            .collect();
        let mut starts = vec![0u32; n_leaves + 1];
        for &l in &leaf_of_tri {
            starts[l as usize + 1] += 1;
        }
        for i in 0..n_leaves {
            starts[i + 1] += starts[i];
        }
        let mut next = starts.clone();
        let mut sorted = vec![0u32; t.tris.len()];
        for (tri, &l) in leaf_of_tri.iter().enumerate() {
            sorted[next[l as usize] as usize] = tri as u32;
            next[l as usize] += 1;
        }
        self.leaf_triangles = sorted;
        (0..n_leaves).map(|l| (starts[l], starts[l + 1])).collect()
    }

    fn parent_tile(
        &self,
        t: &Terrain,
        level: u8,
        (ix, iy): (u32, u32),
        children: &[u32],
        child_regions: &[&Region],
    ) -> (TileNode, Region) {
        let region = merge_regions(child_regions);
        let child_nodes: Vec<&TileNode> =
            children.iter().map(|c| &self.nodes[*c as usize]).collect();
        let bounds = child_nodes
            .iter()
            .fold(Bounds3::EMPTY, |b, n| b.union(&n.bounds));
        let child_error = child_nodes
            .iter()
            .map(|n| n.geometric_error)
            .fold(0.0, f64::max);
        let kept = kept_vertices(t, &region, self.layout.cell_size(level), &self.layout);
        let simplified = (kept.len() < region.vertices.len())
            .then(|| triangulate_region(t, &kept, &region))
            .flatten();
        let (mesh, kept, own_error) = match simplified {
            Some((mesh, error)) => (mesh, kept, error),
            None => (
                self.union_mesh(t, &child_nodes),
                region.vertices.clone(),
                0.0,
            ),
        };
        let node = TileNode {
            level,
            ix,
            iy,
            bounds,
            geometric_error: own_error + child_error,
            triangle_count: mesh.triangle_count(),
            children: children.to_vec(),
            mesh: NodeMesh::Simplified(mesh),
        };
        let region = Region {
            vertices: kept,
            ..region
        };
        (node, region)
    }

    /// The children's meshes side by side: the parent when nothing could be simplified.
    fn union_mesh(&self, t: &Terrain, children: &[&TileNode]) -> TileMesh {
        let mut global: Vec<[u32; 3]> = Vec::new();
        for c in children {
            let mesh = self.node_mesh(t, c);
            global.extend(mesh.indices.chunks_exact(3).map(|tri| {
                [
                    mesh.vertices[tri[0] as usize],
                    mesh.vertices[tri[1] as usize],
                    mesh.vertices[tri[2] as usize],
                ]
            }));
        }
        indexed_mesh(&global)
    }

    pub fn nodes(&self) -> &[TileNode] {
        &self.nodes
    }

    pub fn root(&self) -> Option<u32> {
        self.root
    }

    /// The mesh a tile draws. Leaves are cut from the TIN on demand (they are not stored).
    pub fn tile_mesh(&self, t: &Terrain, node: u32) -> Cow<'_, TileMesh> {
        self.node_mesh(t, &self.nodes[node as usize])
    }

    /// The ids of the TIN triangles a leaf draws, in their order; `None` for a parent.
    pub(crate) fn leaf_triangle_ids(&self, node: u32) -> Option<&[u32]> {
        match self.nodes.get(node as usize)?.mesh {
            NodeMesh::Leaf { start, end } => {
                Some(&self.leaf_triangles[start as usize..end as usize])
            }
            NodeMesh::Simplified(_) => None,
        }
    }

    fn node_mesh<'a>(&'a self, t: &Terrain, node: &'a TileNode) -> Cow<'a, TileMesh> {
        match &node.mesh {
            NodeMesh::Simplified(mesh) => Cow::Borrowed(mesh),
            NodeMesh::Leaf { start, end } => {
                let tris: Vec<[u32; 3]> = self.leaf_triangles[*start as usize..*end as usize]
                    .iter()
                    .map(|&i| t.tris[i as usize])
                    .collect();
                Cow::Owned(indexed_mesh(&tris))
            }
        }
    }

    /// Can this pyramid, read from a cache, be trusted with `t`? Built for that surface, every
    /// index in range and every child before its parent (so a refinement always ends).
    pub(crate) fn is_consistent(&self, t: &Terrain) -> bool {
        let leaf_ok = self.leaf_triangles.len() == t.tris.len()
            && self
                .leaf_triangles
                .iter()
                .all(|&i| (i as usize) < t.tris.len());
        let layout_ok = self.layout.nx >= 1
            && self.layout.ny >= 1
            && self.layout.tile_width > 0.0
            && self.layout.tile_height > 0.0;
        let nodes_ok = self.nodes.iter().enumerate().all(|(id, n)| {
            let children_ok = n.children.iter().all(|&c| (c as usize) < id);
            let mesh_ok = match &n.mesh {
                NodeMesh::Leaf { start, end } => {
                    start <= end && (*end as usize) <= self.leaf_triangles.len()
                }
                NodeMesh::Simplified(m) => {
                    m.indices.len() % 3 == 0
                        && m.vertices.iter().all(|&v| (v as usize) < t.points.len())
                        && m.indices.iter().all(|&i| (i as usize) < m.vertices.len())
                }
            };
            children_ok && mesh_ok && n.geometric_error.is_finite()
        });
        let root_ok = self.root.is_none_or(|r| (r as usize) < self.nodes.len());
        self.fits(t) && leaf_ok && layout_ok && nodes_ok && root_ok
    }

    /// Was this pyramid built for that surface? Same vertex and triangle counts.
    pub fn fits(&self, t: &Terrain) -> bool {
        self.vertex_count == t.points.len() && self.triangle_count == t.tris.len()
    }

    /// Tiles to draw for a camera: the coarsest cut of the tree whose screen error stays within
    /// `view.tolerance_px`, refining first where the error on screen times the pivot's weight is
    /// largest (F21-12), without passing `budget` triangles (a tile that would pass it is drawn
    /// coarser). Tiles outside the frustum are left out.
    pub fn select_tiles(&self, view: &LodView, budget: usize) -> Vec<SelectedTile> {
        let visible = |n: &TileNode| {
            let corners = n.bounds.corners();
            view.frustum.iter().all(|[a, b, c, d]| {
                corners
                    .iter()
                    .any(|p| a * p[0] + b * p[1] + c * p[2] + d >= 0.0)
            })
        };
        let screen_error = |n: &TileNode| {
            let d = n.bounds.distance_to(view.eye).max(1e-3);
            n.geometric_error * view.pixels_per_radian / d
        };
        let priority = |n: &TileNode| screen_error(n) * view.focus_boost(&n.bounds);
        self.refine(budget, view.tolerance_px, visible, screen_error, priority)
    }

    /// The whole terrain within `budget` triangles, refining the largest geometric error first:
    /// the camera-free cut the CPU painter draws.
    pub fn select_within_budget(&self, budget: usize) -> Vec<SelectedTile> {
        let error = |n: &TileNode| n.geometric_error;
        self.refine(budget, 0.0, |_| true, error, error)
    }

    fn refine(
        &self,
        budget: usize,
        tolerance: f64,
        visible: impl Fn(&TileNode) -> bool,
        error: impl Fn(&TileNode) -> f64,
        priority: impl Fn(&TileNode) -> f64,
    ) -> Vec<SelectedTile> {
        let Some(root) = self.root else {
            return Vec::new();
        };
        let root_node = &self.nodes[root as usize];
        if !visible(root_node) {
            return Vec::new();
        }
        let mut open = BinaryHeap::new();
        open.push(Pending(priority(root_node), root));
        let mut total = root_node.triangle_count;
        let mut chosen = Vec::new();
        while let Some(Pending(_, id)) = open.pop() {
            let node = &self.nodes[id as usize];
            if node.children.is_empty() || error(node) <= tolerance {
                chosen.push(id);
                continue;
            }
            let shown: Vec<u32> = node
                .children
                .iter()
                .copied()
                .filter(|c| visible(&self.nodes[*c as usize]))
                .collect();
            let refined: usize = shown
                .iter()
                .map(|c| self.nodes[*c as usize].triangle_count)
                .sum();
            if total - node.triangle_count + refined > budget {
                chosen.push(id);
                continue;
            }
            total = total - node.triangle_count + refined;
            for c in shown {
                open.push(Pending(priority(&self.nodes[c as usize]), c));
            }
        }
        chosen.sort_unstable();
        chosen
            .into_iter()
            .map(|node| SelectedTile {
                node,
                level: self.nodes[node as usize].level,
            })
            .collect()
    }

    /// A terrain made of the chosen tiles, for the CPU painter (presentation only: D21).
    pub fn display_terrain(&self, t: &Terrain, budget: usize) -> Terrain {
        let mut remap: HashMap<u32, u32> = HashMap::new();
        let mut points = Vec::new();
        let mut tris = Vec::new();
        for tile in self.select_within_budget(budget) {
            let mesh = self.tile_mesh(t, tile.node);
            let local: Vec<u32> = mesh
                .vertices
                .iter()
                .map(|&v| {
                    *remap.entry(v).or_insert_with(|| {
                        points.push(t.points[v as usize]);
                        (points.len() - 1) as u32
                    })
                })
                .collect();
            tris.extend(mesh.indices.chunks_exact(3).map(|c| {
                [
                    local[c[0] as usize],
                    local[c[1] as usize],
                    local[c[2] as usize],
                ]
            }));
        }
        Terrain::from_mesh(t, points, tris)
    }
}

/// An entry of the refinement queue: the largest priority first, then the lowest node id.
struct Pending(f64, u32);

impl PartialEq for Pending {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Pending {}
impl PartialOrd for Pending {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Pending {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .total_cmp(&other.0)
            .then_with(|| other.1.cmp(&self.1))
    }
}

/// Shares the vertices of a triangle list: vertices sorted by id, indices into them.
fn indexed_mesh(tris: &[[u32; 3]]) -> TileMesh {
    let mut vertices: Vec<u32> = tris.iter().flatten().copied().collect();
    vertices.sort_unstable();
    vertices.dedup();
    let local = |v: u32| vertices.binary_search(&v).expect("a vertex of the list") as u32;
    let indices = tris.iter().flatten().map(|&v| local(v)).collect();
    TileMesh { vertices, indices }
}

fn leaf_region(
    t: &Terrain,
    tris: &[u32],
    constraints: &HashSet<[u32; 2]>,
    leaf: u32,
    start: u32,
    end: u32,
    layout: &TileLayout,
) -> (TileNode, Region) {
    let mut edge_uses: HashMap<[u32; 2], u32> = HashMap::with_capacity(tris.len() * 2);
    let mut vertices = Vec::with_capacity(tris.len() * 3);
    for &i in tris {
        let tri = t.tris[i as usize];
        for k in 0..3 {
            *edge_uses
                .entry(edge_key(tri[k], tri[(k + 1) % 3]))
                .or_insert(0) += 1;
        }
        vertices.extend(tri);
    }
    vertices.sort_unstable();
    vertices.dedup();
    let mut border: Vec<[u32; 2]> = edge_uses
        .iter()
        .filter(|(_, n)| **n == 1)
        .map(|(e, _)| *e)
        .collect();
    border.sort_unstable();
    let mut inside_constraints: Vec<[u32; 2]> = edge_uses
        .keys()
        .filter(|e| constraints.contains(*e))
        .copied()
        .collect();
    inside_constraints.sort_unstable();
    let mut bounds = Bounds3::EMPTY;
    for &v in &vertices {
        bounds.add(&t.points[v as usize]);
    }
    let node = TileNode {
        level: 0,
        ix: leaf % layout.nx,
        iy: leaf / layout.nx,
        bounds,
        geometric_error: 0.0,
        triangle_count: tris.len(),
        children: Vec::new(),
        mesh: NodeMesh::Leaf { start, end },
    };
    let region = Region {
        vertices,
        border,
        constraints: inside_constraints,
    };
    (node, region)
}

/// The region of the children together: their vertices, the border edges only one of them has
/// (an edge two children share is inside the parent) and their constraints.
fn merge_regions(children: &[&Region]) -> Region {
    let mut vertices: Vec<u32> = children
        .iter()
        .flat_map(|r| r.vertices.iter().copied())
        .collect();
    vertices.sort_unstable();
    vertices.dedup();
    let mut all_borders: Vec<[u32; 2]> = children
        .iter()
        .flat_map(|r| r.border.iter().copied())
        .collect();
    all_borders.sort_unstable();
    let mut border = Vec::new();
    let mut i = 0;
    while i < all_borders.len() {
        let mut j = i + 1;
        while j < all_borders.len() && all_borders[j] == all_borders[i] {
            j += 1;
        }
        if j - i == 1 {
            border.push(all_borders[i]);
        }
        i = j;
    }
    let mut constraints: Vec<[u32; 2]> = children
        .iter()
        .flat_map(|r| r.constraints.iter().copied())
        .collect();
    constraints.sort_unstable();
    constraints.dedup();
    Region {
        vertices,
        border,
        constraints,
    }
}

/// The vertices a parent keeps: every border and constraint vertex, and the highest and lowest
/// of the others in each cell (ties to the lower id).
fn kept_vertices(t: &Terrain, region: &Region, cell: f64, layout: &TileLayout) -> Vec<u32> {
    let mut pinned: Vec<u32> = region
        .border
        .iter()
        .chain(&region.constraints)
        .flatten()
        .copied()
        .collect();
    pinned.sort_unstable();
    pinned.dedup();
    let mut extremes: HashMap<(i64, i64), (u32, u32)> = HashMap::new();
    for &v in &region.vertices {
        if pinned.binary_search(&v).is_ok() {
            continue;
        }
        let p = t.points[v as usize];
        let key = (
            ((p.e - layout.origin[0]) / cell).floor() as i64,
            ((p.n - layout.origin[1]) / cell).floor() as i64,
        );
        let z = |i: u32| t.points[i as usize].z;
        extremes
            .entry(key)
            .and_modify(|(low, high)| {
                if p.z < z(*low) {
                    *low = v;
                }
                if p.z > z(*high) {
                    *high = v;
                }
            })
            .or_insert((v, v));
    }
    let mut kept = pinned;
    kept.extend(extremes.values().flat_map(|&(low, high)| [low, high]));
    kept.sort_unstable();
    kept.dedup();
    kept
}

#[derive(Clone, Copy, Debug)]
struct LodVertex {
    position: Point2<f64>,
    id: u32,
}

impl HasPosition for LodVertex {
    type Scalar = f64;
    fn position(&self) -> Point2<f64> {
        self.position
    }
}

/// Re-triangulates the kept vertices with the border and constraint edges fixed and keeps the
/// triangles inside the region: crossing a border edge flips inside and outside, starting from
/// outside at the convex hull. Returns the mesh and the largest vertical distance from a vertex
/// that was dropped to the new mesh. `None` if the constraints cannot all be honoured.
fn triangulate_region(t: &Terrain, kept: &[u32], region: &Region) -> Option<(TileMesh, f64)> {
    let local = |v: u32| kept.binary_search(&v).ok();
    let vertices: Vec<LodVertex> = kept
        .iter()
        .map(|&id| {
            let p = t.points[id as usize];
            LodVertex {
                position: Point2::new(p.e, p.n),
                id,
            }
        })
        .collect();
    let edges: Vec<[usize; 2]> = region
        .border
        .iter()
        .chain(&region.constraints)
        .map(|&[a, b]| Some([local(a)?, local(b)?]))
        .collect::<Option<_>>()?;
    let mut conflict = false;
    let cdt =
        ConstrainedDelaunayTriangulation::<LodVertex>::try_bulk_load_cdt(vertices, edges, |_| {
            conflict = true
        })
        .ok()?;
    if conflict || cdt.num_vertices() != kept.len() {
        return None;
    }
    let border: HashSet<[u32; 2]> = region.border.iter().copied().collect();
    let crosses_border = |[a, b]: [u32; 2]| border.contains(&edge_key(a, b));
    let mut inside: Vec<Option<bool>> = vec![None; cdt.num_all_faces()];
    let mut queue = Vec::new();
    for face in cdt.inner_faces() {
        for e in face.adjacent_edges() {
            if e.rev().face().is_outer() && inside[face.fix().index()].is_none() {
                inside[face.fix().index()] =
                    Some(crosses_border(e.vertices().map(|v| v.data().id)));
                queue.push(face.fix());
            }
        }
    }
    while let Some(f) = queue.pop() {
        let here = inside[f.index()].expect("queued faces are classified");
        for e in cdt.face(f).adjacent_edges() {
            let Some(next) = e.rev().face().as_inner() else {
                continue;
            };
            if inside[next.fix().index()].is_none() {
                inside[next.fix().index()] =
                    Some(here != crosses_border(e.vertices().map(|v| v.data().id)));
                queue.push(next.fix());
            }
        }
    }
    let mut indices = Vec::new();
    for face in cdt.inner_faces() {
        if inside[face.fix().index()] == Some(true) {
            indices.extend(face.vertices().map(|v| v.fix().index() as u32));
        }
    }
    let error = region
        .vertices
        .iter()
        .filter(|v| local(**v).is_none())
        .filter_map(|&v| {
            let p = t.points[v as usize];
            let z = height_on(&cdt, t, P2::new(p.e, p.n))?;
            Some((z - p.z).abs())
        })
        .fold(0.0, f64::max);
    Some((
        TileMesh {
            vertices: kept.to_vec(),
            indices,
        },
        error,
    ))
}

fn height_on(cdt: &ConstrainedDelaunayTriangulation<LodVertex>, t: &Terrain, p: P2) -> Option<f64> {
    use spade::PositionInTriangulation as At;
    let z = |v: &LodVertex| t.points[v.id as usize].z;
    match cdt.locate(Point2::new(p.x, p.y)) {
        At::OnVertex(v) => Some(z(cdt.vertex(v).data())),
        At::OnEdge(e) => {
            let [a, b] = cdt.directed_edge(e).vertices().map(|v| *v.data());
            let (pa, pb) = (a.position, b.position);
            let len2 = (pb.x - pa.x).powi(2) + (pb.y - pa.y).powi(2);
            let s = (((p.x - pa.x) * (pb.x - pa.x) + (p.y - pa.y) * (pb.y - pa.y)) / len2)
                .clamp(0.0, 1.0);
            Some(z(&a) + (z(&b) - z(&a)) * s)
        }
        At::OnFace(f) => {
            let [a, b, c] = cdt.face(f).vertices().map(|v| *v.data());
            let at = |v: &LodVertex| P2::new(v.position.x, v.position.y);
            let (w0, w1, w2) = crate::terrain::barycentric(p, at(&a), at(&b), at(&c))?;
            Some(w0 * z(&a) + w1 * z(&b) + w2 * z(&c))
        }
        At::OutsideOfConvexHull(_) | At::NoTriangulation => None,
    }
}

/// Maps `f` over `items` on the available cores, keeping the order.
pub(crate) fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(items.len().max(1));
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(i) else { break };
                        mine.push((i, f(item)));
                    }
                    mine
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("a pyramid worker panicked"))
            .collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo_terrain::{self, BENCH_SEED, PointKind};
    use crate::terrain::VerticalDatum;

    /// The bench site with small tiles, so a few thousand points already make four levels.
    fn bench() -> (Terrain, TerrainPyramid, Vec<u32>) {
        let survey = demo_terrain::bench_survey(30_000, BENCH_SEED);
        let peaks = survey
            .kinds
            .iter()
            .enumerate()
            .filter(|(_, k)| **k == PointKind::Peak)
            .map(|(i, _)| i as u32)
            .collect();
        let t = Terrain::triangulate("banco", VerticalDatum::Egm2008, survey.tin_input()).unwrap();
        let pyramid = TerrainPyramid::build_with_leaf_size(&t, 2_048);
        (t, pyramid, peaks)
    }

    fn level_cut(p: &TerrainPyramid, level: u8) -> Vec<u32> {
        (0..p.nodes.len() as u32)
            .filter(|&i| p.nodes[i as usize].level == level)
            .collect()
    }

    /// The triangles of a cut of the tree, as TIN vertex ids.
    fn triangles_of(t: &Terrain, p: &TerrainPyramid, cut: &[u32]) -> Vec<[u32; 3]> {
        let mut out = Vec::new();
        for &n in cut {
            let mesh = p.tile_mesh(t, n);
            out.extend(
                mesh.indices
                    .chunks_exact(3)
                    .map(|c| [0, 1, 2].map(|k| mesh.vertices[c[k] as usize])),
            );
        }
        out
    }

    fn edge_uses(tris: &[[u32; 3]]) -> HashMap<[u32; 2], u32> {
        let mut uses = HashMap::new();
        for tri in tris {
            for k in 0..3 {
                *uses.entry(edge_key(tri[k], tri[(k + 1) % 3])).or_insert(0) += 1;
            }
        }
        uses
    }

    fn plan_area(t: &Terrain, tris: &[[u32; 3]]) -> f64 {
        tris.iter()
            .map(|tri| {
                let [a, b, c] = tri.map(|i| t.points[i as usize]);
                ((b.e - a.e) * (c.n - a.n) - (c.e - a.e) * (b.n - a.n)).abs() / 2.0
            })
            .sum()
    }

    #[test]
    fn the_bench_pyramid_has_several_levels_that_thin_out() {
        let (t, p, _) = bench();
        assert!(p.layout.depth >= 3, "depth {}", p.layout.depth);
        let counts: Vec<usize> = (0..=p.layout.depth)
            .map(|l| triangles_of(&t, &p, &level_cut(&p, l)).len())
            .collect();
        assert_eq!(counts[0], t.tris.len(), "the leaves are the TIN");
        for w in counts.windows(2) {
            assert!(w[1] < w[0], "each level is lighter: {counts:?}");
        }
        assert_eq!(level_cut(&p, p.layout.depth), vec![p.root.unwrap()]);
    }

    /// D21 / F21-06: no level drops a breakline, boundary edge or its vertices.
    #[test]
    fn every_level_keeps_every_breakline_edge() {
        let (t, p, _) = bench();
        assert!(t.constraints.len() > 1_000, "the bench has breaklines");
        for level in 0..=p.layout.depth {
            let uses = edge_uses(&triangles_of(&t, &p, &level_cut(&p, level)));
            let missing = t
                .constraints
                .iter()
                .filter(|&&[a, b]| !uses.contains_key(&edge_key(a, b)))
                .count();
            assert_eq!(missing, 0, "level {level} lost {missing} breakline edges");
        }
    }

    #[test]
    fn every_level_keeps_the_peaks() {
        let (t, p, peaks) = bench();
        assert_eq!(peaks.len(), 5);
        for level in 0..=p.layout.depth {
            let tris = triangles_of(&t, &p, &level_cut(&p, level));
            let vertices: HashSet<u32> = tris.iter().flatten().copied().collect();
            for peak in &peaks {
                assert!(vertices.contains(peak), "level {level} lost peak {peak}");
            }
        }
    }

    /// A summit and a sink that come last in the survey (they win no tie by order) are the
    /// extremes of their cell, so every level keeps them.
    #[test]
    fn a_late_summit_and_sink_survive_every_level() {
        let mut points = Vec::new();
        for j in 0..120 {
            for i in 0..120 {
                let (x, y) = (i as f64 * 5.0 + (j % 3) as f64 * 0.7, j as f64 * 5.0);
                points.push(SurfacePoint::new(x, y, 100.0 + x * 0.05 + (y * 0.13).sin()));
            }
        }
        points.push(SurfacePoint::new(301.3, 302.1, 160.0));
        points.push(SurfacePoint::new(151.7, 452.4, 60.0));
        let (summit, sink) = (points.len() as u32 - 2, points.len() as u32 - 1);
        let t = Terrain::build("cima", points);
        let p = TerrainPyramid::build_with_leaf_size(&t, 1_024);
        assert!(p.layout.depth >= 3);
        for level in 0..=p.layout.depth {
            let tris = triangles_of(&t, &p, &level_cut(&p, level));
            let vertices: HashSet<u32> = tris.iter().flatten().copied().collect();
            assert!(vertices.contains(&summit), "level {level} lost the summit");
            assert!(vertices.contains(&sink), "level {level} lost the sink");
        }
    }

    /// Any cut of the tree, mixing levels, covers the same ground as the TIN and joins its tiles:
    /// the only edges with one triangle are the TIN's own outer edges.
    fn assert_seamless(t: &Terrain, p: &TerrainPyramid, cut: &[u32]) {
        let tris = triangles_of(t, p, cut);
        let full_area = plan_area(t, &t.tris);
        let area = plan_area(t, &tris);
        assert!(
            (area / full_area - 1.0).abs() < 1e-9,
            "area {area} vs {full_area}"
        );
        let outer: HashSet<[u32; 2]> = edge_uses(&t.tris)
            .into_iter()
            .filter(|(_, n)| *n == 1)
            .map(|(e, _)| e)
            .collect();
        let uses = edge_uses(&tris);
        assert!(
            uses.values().all(|n| *n <= 2),
            "an edge with three triangles"
        );
        let open: HashSet<[u32; 2]> = uses
            .into_iter()
            .filter(|(_, n)| *n == 1)
            .map(|(e, _)| e)
            .collect();
        assert_eq!(open, outer, "cracks between tiles");
    }

    #[test]
    fn every_level_and_a_mixed_cut_join_without_cracks() {
        let (t, p, _) = bench();
        for level in 0..=p.layout.depth {
            assert_seamless(&t, &p, &level_cut(&p, level));
        }
        let corner = p.nodes[p.root.unwrap() as usize].bounds;
        let view = LodView {
            eye: [corner.min[0], corner.min[1], corner.max[2] + 50.0],
            pixels_per_radian: 1_000.0,
            tolerance_px: 2.0,
            frustum: Vec::new(),
            focus: None,
        };
        let cut: Vec<u32> = p
            .select_tiles(&view, usize::MAX)
            .iter()
            .map(|s| s.node)
            .collect();
        let levels: HashSet<u8> = cut.iter().map(|&n| p.nodes[n as usize].level).collect();
        assert!(levels.len() >= 2, "the cut mixes levels: {levels:?}");
        assert_seamless(&t, &p, &cut);
    }

    #[test]
    fn the_error_is_zero_at_the_leaves_and_grows_upwards() {
        let (_, p, _) = bench();
        for n in &p.nodes {
            if n.is_leaf() {
                assert_eq!(n.geometric_error, 0.0);
            }
            for &c in &n.children {
                let child = &p.nodes[c as usize];
                assert!(n.geometric_error >= child.geometric_error);
                assert!(n.bounds.min[2] <= child.bounds.min[2]);
                assert!(n.bounds.max[2] >= child.bounds.max[2]);
            }
        }
        let root = &p.nodes[p.root.unwrap() as usize];
        assert!(root.geometric_error > 0.0, "the root does simplify");
    }

    #[test]
    fn the_selection_respects_the_budget_and_the_frustum() {
        let (t, p, _) = bench();
        let root = p.nodes[p.root.unwrap() as usize].clone();
        let count = |sel: &[SelectedTile]| -> usize {
            sel.iter()
                .map(|s| p.nodes[s.node as usize].triangle_count)
                .sum()
        };
        let far = LodView {
            eye: [
                root.bounds.min[0],
                root.bounds.min[1],
                root.bounds.max[2] + 100_000.0,
            ],
            pixels_per_radian: 1_000.0,
            tolerance_px: 1.0,
            frustum: Vec::new(),
            focus: None,
        };
        assert_eq!(
            p.select_tiles(&far, usize::MAX).len(),
            1,
            "far away: the root"
        );
        let near = LodView {
            eye: [
                root.bounds.min[0],
                root.bounds.min[1],
                root.bounds.max[2] + 10.0,
            ],
            ..far.clone()
        };
        let all = p.select_tiles(&near, usize::MAX);
        let budget = root.triangle_count * 2;
        assert!(
            count(&all) > budget,
            "the near view wants more than the budget"
        );
        assert!(count(&p.select_tiles(&near, budget)) <= budget);
        let middle = (root.bounds.min[0] + root.bounds.max[0]) / 2.0;
        let west_half = LodView {
            frustum: vec![[-1.0, 0.0, 0.0, middle]],
            ..near.clone()
        };
        let west = p.select_tiles(&west_half, usize::MAX);
        assert!(count(&west) < count(&all), "the east half is left out");
        assert!(
            west.iter()
                .all(|s| p.nodes[s.node as usize].bounds.min[0] <= middle)
        );
        let display = p.display_terrain(&t, root.triangle_count * 3);
        assert!(display.tris.len() <= root.triangle_count * 3);
        assert!(
            display.tris.len() > root.triangle_count,
            "it refines within the budget"
        );
    }

    #[test]
    fn a_terrain_without_triangles_has_an_empty_pyramid() {
        let t = Terrain::build("nada", vec![SurfacePoint::new(0.0, 0.0, 1.0)]);
        let p = TerrainPyramid::build(&t);
        assert!(p.root.is_none());
        assert!(p.select_within_budget(1_000).is_empty());
    }
}
