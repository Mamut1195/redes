//! GPU scene for the depth pass: indexed prototypes, instances, three levels of detail and
//! frustum culling (F14-05).
//!
//! The old pass uploaded one flat triangle list, so each manhole copied its whole mesh (~570
//! triangles) and 20 000 manholes asked for 1.2 GB, over the 512 MB budget, and got clipped. Now:
//!
//! - **Shared prototypes.** A piece mesh is split at its part breaks (base, shaft, rung…). Each
//!   part is moved to a canonical form (lowest corner at the origin and, if it has height, unit
//!   height) and looked up among the prototypes already registered. A 2 m shaft and a 3 m shaft
//!   are one prototype with a different Z scale. Parts that do not match exactly (after a 0.1 mm
//!   quantisation) become new prototypes: nothing is approximated beyond that.
//! - **Three levels of detail per object:** full (2), simple (1) and box (0, the bounding box in
//!   the average colour); a baked model's simple level is [`scene_lod::reduced_model`] of its mesh
//!   (F21-12). [`plan_with`] picks one by on-screen size under the budget of the current detail
//!   ([`scene_lod`]); only the instance list changes.
//! - **Culling.** Every object, and every cell of a 16 × 16 grid over the static geometry (pipes,
//!   streets, blocks), has a bounding box; what falls outside the view is not drawn. Each cell
//!   draws its pipes at three levels too: as six-sided prisms, as triangular prisms for when they
//!   are thin on screen (F21-12), and close up as the painter draws them (twelve sides and their
//!   joints, VR-04). What is not a pipe is kept once and drawn at every level.
//! - **Near pipes on demand.** The near level weighs five times the six-sided one, so the scene
//!   does not hold it: it keeps the straight stretches of each cell and counts their triangles,
//!   and [`plan_with`] builds the mesh of a cell when it draws it near, a bounded share per plan
//!   ([`NEAR_BUILD_TRIANGLES_PER_PLAN`]) and a bounded total ([`NEAR_RESIDENT_TRIANGLES`]), and
//!   lets it go when a plan stops drawing it. The caller uploads the meshes the plan brings.
//! - **Budget with a warning.** If the scene does not fit the GPU budget, what fits is drawn and
//!   [`Scene::warning`] says so; the app shows it in the status bar.
//!
//! Coordinates are local: the origin is subtracted in `f64` before going down to `f32`
//! (docs/15). Elevations are real; vertical exaggeration lives in the camera matrix.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::gltf::{NEAR_PIPE_LOD, PipeRun, Triangulo, Vertice};
use crate::mallas::CachePiezas;
use crate::model::Project;
use crate::parts::{Mesh, Tri};
use crate::pipe_layout::PipePieces;
use crate::scene_lod::{Candidate, Focus};
pub use crate::scene_lod::{
    FULL_DETAIL_PX, LOD_BOX, LOD_FULL, LOD_SIMPLE, Lod, SIMPLE_DETAIL_PX, SceneDetail,
};
use crate::view::{Camera, Layers};

/// Position, normal and colour (3 × 3 `f32`).
pub const VERTEX_BYTES: usize = 36;
/// One `u32`.
pub const INDEX_BYTES: usize = 4;
/// Offset (3), scale (3), turn about Z (2) and tilt (2) as cosine and sine, as `f32`.
pub const INSTANCE_BYTES: usize = 40;
/// GPU memory budget for the whole scene (vertices + indices + instances).
pub const GPU_BUDGET: u64 = 512 * 1024 * 1024;

const GRID_SIDE: usize = 16;
/// Part signature quantisation: 0.1 mm in plan, 1e-4 of the part height in Z. Coarser than the
/// `f32` noise left by subtracting the part corner, so equal parts always match.
const QUANTUM_XY: f32 = 1e4;
const QUANTUM_Z: f32 = 1e4;
const QUANTUM_COLOUR: f32 = 4096.0;
/// Normals closer than 1/65 536 per component are one: far below what the lighting shows.
const NORMAL_QUANTUM: f32 = 65_536.0;

/// A library model already placed in the project.
pub struct PlacedModel {
    /// Local position (origin subtracted) and elevation.
    pub position: [f32; 3],
    /// Z-up mesh, in metres.
    pub mesh: Arc<Vec<Vertice>>,
    /// Its simple level ([`scene_lod::reduced_model`]), if the caller keeps it between scenes;
    /// otherwise the scene reduces the mesh itself.
    pub reduced: Option<Arc<Vec<Vertice>>>,
    /// Rotation about Z, in degrees.
    pub rotation_deg: f32,
    /// The object whose parametric piece this model replaces (D14): that piece is not drawn.
    pub replaces: Option<crate::model::ElementId>,
}

/// A contiguous slice of the index buffer and the vertices it addresses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshRange {
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    pub vertex_count: u32,
}

impl MeshRange {
    fn end_bytes(&self) -> (u64, u64) {
        let vertices = (self.base_vertex as u64 + self.vertex_count as u64) * VERTEX_BYTES as u64;
        let indices = (self.first_index as u64 + self.index_count as u64) * INDEX_BYTES as u64;
        (vertices, indices)
    }
}

/// Axis-aligned bounding box in local coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    pub const EMPTY: Aabb = Aabb {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };

    pub fn include(&mut self, p: [f32; 3]) {
        self.min = [0, 1, 2].map(|k| self.min[k].min(p[k]));
        self.max = [0, 1, 2].map(|k| self.max[k].max(p[k]));
    }

    pub fn is_empty(&self) -> bool {
        self.min[0] > self.max[0]
    }

    fn size(&self) -> [f32; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }

    fn centre(&self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }

    fn corner(&self, i: usize) -> [f32; 3] {
        [
            if i & 1 == 0 { self.min[0] } else { self.max[0] },
            if i & 2 == 0 { self.min[1] } else { self.max[1] },
            if i & 4 == 0 { self.min[2] } else { self.max[2] },
        ]
    }
}

/// One placement of a prototype. The vertex shader applies the same transform as [`Self::apply`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub prototype: u32,
    pub offset: [f32; 3],
    pub scale: [f32; 3],
    /// Cosine and sine of the rotation about Z.
    pub rotation: [f32; 2],
    /// Cosine and sine of the tilt about Y, applied before the turn: a sloped pipe segment
    /// (F17-04). Level pieces keep `[1, 0]`.
    pub pitch: [f32; 2],
}

impl Instance {
    const IDENTITY: Instance = Instance {
        prototype: 0,
        offset: [0.0; 3],
        scale: [1.0; 3],
        rotation: [1.0, 0.0],
        pitch: [1.0, 0.0],
    };

    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = [
            p[0] * self.scale[0],
            p[1] * self.scale[1],
            p[2] * self.scale[2],
        ];
        let [cp, sp] = self.pitch;
        let (x, z) = (x * cp - z * sp, x * sp + z * cp);
        let [c, s] = self.rotation;
        [
            x * c - y * s + self.offset[0],
            x * s + y * c + self.offset[1],
            z + self.offset[2],
        ]
    }

    /// A prototype's normal placed: through the inverse scale, so a stretched part is lit like the
    /// unstretched one, then tilted and turned like the corners; unit length.
    pub fn apply_to_normal(&self, n: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = [0, 1, 2].map(|k| n[k] / self.scale[k]);
        let [cp, sp] = self.pitch;
        let (x, z) = (x * cp - z * sp, x * sp + z * cp);
        let [c, s] = self.rotation;
        let turned = [x * c - y * s, x * s + y * c, z];
        let len = turned.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12);
        turned.map(|v| v / len)
    }

    fn write_bytes(&self, out: &mut Vec<u8>) {
        let floats = self
            .offset
            .iter()
            .chain(&self.scale)
            .chain(&self.rotation)
            .chain(&self.pitch);
        for v in floats {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

/// An object (a piece or a placed model) with its instances per level of detail.
#[derive(Clone, Debug)]
pub struct Object {
    pub bounds: Aabb,
    /// Ranges in [`Scene::instances`], indexed by [`Lod`].
    pub lods: [Range<u32>; 3],
    /// Radius that picks the level of detail instead of the box's: a stretch of pipe is long,
    /// but its bells only show once its diameter does.
    pub detail_radius: Option<f32>,
    /// Triangles drawn at each level (set when the scene closes).
    pub triangles: [u64; 3],
    /// Levels whose prototypes all fit the GPU budget: one that does not fit is never chosen,
    /// so a trimmed scene still draws the object at another.
    pub drawable: [bool; 3],
}

impl Object {
    fn new(bounds: Aabb, lods: [Range<u32>; 3], detail_radius: Option<f32>) -> Object {
        Object {
            bounds,
            lods,
            detail_radius,
            triangles: [0; 3],
            drawable: [true; 3],
        }
    }

    /// The level nearest below `lod` that was uploaded, or else the nearest above.
    fn drawable_level(&self, lod: Lod) -> Option<Lod> {
        (LOD_BOX..=lod)
            .rev()
            .chain(lod + 1..=LOD_FULL)
            .find(|l| self.drawable[*l])
    }
}

/// A cell of static geometry (no instances), culled by its box. The scene keeps its pipes at two
/// levels: `mesh`, six-sided, and `coarse`, as triangular prisms. The third, the near one, is the
/// pipe as the painter draws it at full detail (twelve sides and its joints, VR-04): the scene
/// only counts its triangles and keeps the stretches it comes from, and [`Scene::near_mesh`]
/// builds it when a plan draws the cell near. `rest` is what is not a pipe (streets, blocks,
/// terrain): it is the same at every level, so it is kept once and drawn beside the pipes.
#[derive(Clone, Debug)]
pub struct Batch {
    pub bounds: Aabb,
    pub rest: MeshRange,
    pub mesh: MeshRange,
    pub coarse: MeshRange,
    /// Triangles of its near pipes, counted when the scene is built without keeping them.
    pub near_triangles: u32,
    /// The stretches of [`Scene::near_runs`] with near triangles in this cell.
    pub near_runs: Vec<u32>,
    /// Its cell of [`Scene::batch_grid`].
    pub grid_cell: u16,
}

impl Batch {
    /// The pipes the scene holds for `level`: the coarse ones, or the six-sided ones, which also
    /// stand in for the near pipes while their mesh is on its way.
    pub fn pipes_at(&self, level: Lod) -> MeshRange {
        match level {
            LOD_BOX => self.coarse,
            _ => self.mesh,
        }
    }

    /// Triangles the cell draws at `level`: its pipes at that level and the rest.
    pub fn triangles_at(&self, level: Lod) -> u64 {
        let pipes = if level >= LOD_FULL {
            self.near_triangles
        } else {
            self.pipes_at(level).index_count / 3
        };
        u64::from(self.rest.index_count / 3 + pipes)
    }
}

/// The 16 × 16 grid the static geometry is spread over, by triangle centroid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BatchGrid {
    min: [f32; 2],
    size: [f32; 2],
}

impl BatchGrid {
    fn centroid(tri: &[[f32; 3]; 3]) -> [f32; 2] {
        [0, 1].map(|k| (tri[0][k] + tri[1][k] + tri[2][k]) / 3.0)
    }

    /// The grid over the centroids in `extent`.
    fn over(extent: &Aabb) -> BatchGrid {
        let size = extent.size().map(|s| s.max(1e-3));
        BatchGrid {
            min: [extent.min[0], extent.min[1]],
            size: [size[0], size[1]],
        }
    }

    /// The cell of a triangle; one outside the grid goes to the cell at its edge.
    fn cell_of(&self, tri: &[[f32; 3]; 3]) -> usize {
        let [x, y] = BatchGrid::centroid(tri);
        let axis = |v: f32, k: usize| {
            (((v - self.min[k]) / self.size[k] * GRID_SIDE as f32) as usize).min(GRID_SIDE - 1)
        };
        axis(y, 1) * GRID_SIDE + axis(x, 0)
    }

    /// The cell every triangle inside the box from `lo` to `hi` falls in, if it is one: the box,
    /// a millimetre wider for the rounding of a centroid, lies in a single cell.
    fn cell_holding(&self, lo: [f32; 3], hi: [f32; 3]) -> Option<usize> {
        const MARGIN_M: f32 = 1e-3;
        let point = |x: f32, y: f32| [[x, y, 0.0]; 3];
        let low = self.cell_of(&point(lo[0] - MARGIN_M, lo[1] - MARGIN_M));
        let high = self.cell_of(&point(hi[0] + MARGIN_M, hi[1] + MARGIN_M));
        (low == high).then_some(low)
    }
}

/// The near pipes of one cell, in buffers of their own (the indices count from its first
/// vertex): the scene's buffers are uploaded once and these come and go with the camera.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NearMesh {
    /// Packed vertices, [`VERTEX_BYTES`] each.
    pub vertices: Vec<u8>,
    /// Little-endian `u32` indices.
    pub indices: Vec<u8>,
}

impl NearMesh {
    pub fn index_count(&self) -> u32 {
        (self.indices.len() / INDEX_BYTES) as u32
    }

    /// GPU bytes of its two buffers.
    pub fn gpu_bytes(&self) -> u64 {
        (self.vertices.len() + self.indices.len()) as u64
    }

    /// Its triangles. For tests and measurements.
    pub fn triangles(&self) -> Vec<[[f32; 3]; 3]> {
        let whole = MeshRange {
            first_index: 0,
            index_count: self.index_count(),
            base_vertex: 0,
            vertex_count: (self.vertices.len() / VERTEX_BYTES) as u32,
        };
        triangles_in(&self.vertices, &self.indices, whole)
    }

    /// Its triangles with the normal of each corner. For tests and measurements.
    pub fn lit_triangles(&self) -> Vec<[LitCorner; 3]> {
        let whole = MeshRange {
            first_index: 0,
            index_count: self.index_count(),
            base_vertex: 0,
            vertex_count: (self.vertices.len() / VERTEX_BYTES) as u32,
        };
        lit_triangles_in(&self.vertices, &self.indices, whole)
    }
}

/// What lives on the GPU while the project and the layers stay the same.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    /// Packed vertices, already trimmed to the budget.
    pub vertices: Arc<[u8]>,
    /// Little-endian `u32` indices, already trimmed to the budget.
    pub indices: Arc<[u8]>,
    pub prototypes: Vec<MeshRange>,
    pub instances: Vec<Instance>,
    pub objects: Vec<Object>,
    pub batches: Vec<Batch>,
    /// The grid the batches are cells of.
    pub batch_grid: BatchGrid,
    /// The straight pipe stretches the cells draw close up, as [`Batch::near_runs`] names them:
    /// 88 bytes each on the CPU in place of their mesh on the GPU.
    pub near_runs: Vec<PipeRun>,
    /// The outer radius of the thickest pipe in the batches: a cell is drawn fine once a pipe
    /// that thick would show (one radius for the whole scene, on the safe side).
    pub batch_pipe_radius: f32,
    /// Prototypes and batches that fit the budget (the first `n` of each).
    pub drawable_prototypes: usize,
    pub drawable_batches: usize,
    /// Instances a plan can ask for in the worst case (all visible at their largest LOD), plus
    /// the identity instance the batches use.
    pub max_instances: usize,
    /// GPU bytes the whole scene asks for, whether it fits or not.
    pub requested_bytes: u64,
    /// Status-bar text when the scene does not fit the budget.
    pub warning: Option<String>,
    /// Which build this scene came out of: what a [`LodMemory`] tells one scene from the next
    /// by. A clone is the same scene; the empty one is build 0.
    pub generation: u64,
    /// The amber marks its pipes carry (VR-06): of the pipes that come into a valve from the side.
    pub side_pipe_marks: crate::routing::SidePipeMarks,
}

/// Builds counted so far: an address would not do, a scene is often built where the one just
/// let go was.
static SCENES_BUILT: AtomicU64 = AtomicU64::new(0);

impl Scene {
    /// GPU bytes actually uploaded: vertices, indices and the instance buffer.
    pub fn gpu_bytes(&self) -> u64 {
        (self.vertices.len() + self.indices.len() + self.instance_buffer_bytes()) as u64
    }

    pub fn instance_buffer_bytes(&self) -> usize {
        self.max_instances.max(1) * INSTANCE_BYTES
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Builds the scene of the project with the visible layers and the placed models.
    pub fn build(
        p: &Project,
        layers: Layers,
        models: &[PlacedModel],
        pieces: &mut CachePiezas,
        budget: u64,
    ) -> Scene {
        Scene::build_with_pipes(p, layers, models, &PipePieces::default(), pieces, budget)
    }

    /// [`Scene::build`] with baked pipes laid along the links that have one (F17-04); the other
    /// links stay in the static batches, all of them trimmed at the node walls.
    pub fn build_with_pipes(
        p: &Project,
        layers: Layers,
        models: &[PlacedModel],
        pipes: &PipePieces,
        pieces: &mut CachePiezas,
        budget: u64,
    ) -> Scene {
        let mut b = Builder::default();
        let replaced: std::collections::HashSet<_> =
            models.iter().filter_map(|m| m.replaces).collect();
        b.add_pieces(p, layers, pieces, &replaced);
        b.add_models(&filtered_in_models(p, layers, models));
        let mut left_out = b.add_pipes(p, layers, pipes);
        left_out.extend(filtered_out_links(p, layers));
        // Once per scene, never per frame (VR-06): the same marks for the three levels.
        let marks = crate::view::side_pipe_marks(p, layers, pipes);
        let anchors = &pipes.node_anchors;
        let fixed =
            crate::gltf::static_triangles_around(p, layers.terreno, &left_out, anchors, &marks);
        let coarse_pipes = crate::gltf::coarse_static_pipes(p, &left_out, anchors, &marks);
        let near_runs = crate::gltf::near_pipe_runs(p, &left_out, anchors, &marks, |family| {
            family_visible(family, layers)
        });
        let pipe_families: std::collections::HashSet<&str> =
            coarse_pipes.familias.iter().map(String::as_str).collect();
        let visible_in = |m: &crate::gltf::Malla| -> Vec<bool> {
            m.familias
                .iter()
                .map(|f| family_visible(f, layers))
                .collect()
        };
        let fixed_visible = visible_in(&fixed);
        let (six_sided, rest): (Vec<&Triangulo>, Vec<&Triangulo>) = fixed
            .tris
            .iter()
            .filter(|t| fixed_visible[t.familia as usize])
            .partition(|t| pipe_families.contains(fixed.familias[t.familia as usize].as_str()));
        let coarse_visible = visible_in(&coarse_pipes);
        let coarse: Vec<&Triangulo> = coarse_pipes
            .tris
            .iter()
            .filter(|t| coarse_visible[t.familia as usize])
            .collect();
        b.add_batches([&rest, &six_sided, &coarse], near_runs);
        b.batch_pipe_radius = static_pipe_radius(p, layers, &left_out);
        Scene {
            side_pipe_marks: marks,
            ..b.finish(budget)
        }
    }

    /// Placed triangles with every object at `lod` and every cell with its six-sided pipes, as
    /// the export draws them. For tests and measurements: it shows that instancing reproduces the
    /// meshes.
    pub fn world_triangles(&self, lod: Lod) -> Vec<[[f32; 3]; 3]> {
        let mut out = Vec::new();
        for o in &self.objects {
            for inst in &self.instances[as_usize(&o.lods[lod.min(LOD_FULL)])] {
                let proto = self.prototypes[inst.prototype as usize];
                out.extend(
                    self.triangles_of(proto)
                        .into_iter()
                        .map(|t| t.map(|v| inst.apply(v))),
                );
            }
        }
        for batch in &self.batches {
            out.extend(self.triangles_of(batch.rest));
            out.extend(self.triangles_of(batch.mesh));
        }
        out
    }

    /// The triangles a cell of static geometry draws at `level`: the rest and its pipes at that
    /// level (the near ones are built for the call). For tests and measurements.
    pub fn batch_triangles(&self, batch: usize, level: Lod) -> Vec<[[f32; 3]; 3]> {
        self.batches.get(batch).map_or_else(Vec::new, |b| {
            let mut tris = self.triangles_of(b.rest);
            if level >= LOD_FULL {
                tris.extend(self.near_mesh(batch).triangles());
            } else {
                tris.extend(self.triangles_of(b.pipes_at(level)));
            }
            tris
        })
    }

    /// The near pipes of a cell: of the stretches that reach it, drawn as the painter draws them
    /// at full detail, the triangles whose centroid falls in it. The scene does not keep the
    /// mesh: [`plan_with`] builds it when it draws the cell near.
    pub fn near_mesh(&self, cell: usize) -> NearMesh {
        let Some(batch) = self.batches.get(cell) else {
            return NearMesh::default();
        };
        let runs = batch.near_runs.iter().map(|r| &self.near_runs[*r as usize]);
        let in_cell = runs
            .flat_map(|run| run.mesh(NEAR_PIPE_LOD).tris)
            .filter(|t| self.batch_grid.cell_of(&t.p) == usize::from(batch.grid_cell));
        let mut mesh = Builder::default();
        mesh.add_indexed_corners(in_cell.flat_map(|t| lit_corners(&t, t.p, |n| n)));
        NearMesh {
            vertices: mesh.vertices,
            indices: mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect(),
        }
    }

    /// The placed triangles of an object at `lod`, each corner with its normal turned as the vertex
    /// shader turns it. For tests and measurements.
    pub fn object_lit_triangles(&self, object: usize, lod: Lod) -> Vec<[LitCorner; 3]> {
        let Some(o) = self.objects.get(object) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for inst in &self.instances[as_usize(&o.lods[lod.min(LOD_FULL)])] {
            let proto = self.prototypes[inst.prototype as usize];
            out.extend(
                lit_triangles_in(&self.vertices, &self.indices, proto)
                    .into_iter()
                    .map(|t| {
                        t.map(|c| LitCorner {
                            pos: inst.apply(c.pos),
                            normal: inst.apply_to_normal(c.normal),
                        })
                    }),
            );
        }
        out
    }

    fn triangles_of(&self, m: MeshRange) -> Vec<[[f32; 3]; 3]> {
        triangles_in(&self.vertices, &self.indices, m)
    }
}

/// The triangles of `m` in packed vertices and little-endian indices.
fn triangles_in(vertices: &[u8], indices: &[u8], m: MeshRange) -> Vec<[[f32; 3]; 3]> {
    lit_triangles_in(vertices, indices, m)
        .into_iter()
        .map(|t| t.map(|c| c.pos))
        .collect()
}

/// A drawn corner: where it is and the normal the pass lights it with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LitCorner {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
}

/// The triangles of `m` with the normal of each corner.
fn lit_triangles_in(vertices: &[u8], indices: &[u8], m: MeshRange) -> Vec<[LitCorner; 3]> {
    let index = |k: usize| read_u32(indices, k * INDEX_BYTES);
    let corner = |v: u32| -> LitCorner {
        let at = (v as i64 + m.base_vertex as i64) as usize * VERTEX_BYTES;
        let floats = |from: usize| [0, 1, 2].map(|k| read_f32(vertices, at + (from + k) * 4));
        LitCorner {
            pos: floats(0),
            normal: floats(3),
        }
    };
    (0..m.index_count as usize / 3)
        .map(|t| {
            let k = m.first_index as usize + t * 3;
            [0, 1, 2].map(|j| corner(index(k + j)))
        })
        .collect()
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn read_f32(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(read_u32(bytes, at))
}

fn as_usize(r: &Range<u32>) -> Range<usize> {
    r.start as usize..r.end as usize
}

/// Same layer rules as the painter: each registered family by its network layer, the terrain by
/// its own and the urban context under «edificios».
pub fn family_visible(name: &str, layers: Layers) -> bool {
    if crate::families::family(name).is_some() {
        return layers.shows_network_of(name);
    }
    name == "terreno" || layers.edificios
}

/// The placed models whose node the review filter leaves in the view (F18-01).
fn filtered_in_models<'a>(
    p: &Project,
    layers: Layers,
    models: &'a [PlacedModel],
) -> Vec<&'a PlacedModel> {
    models
        .iter()
        .filter(|m| {
            m.replaces
                .and_then(|id| p.node(id))
                .is_none_or(|n| layers.filter.admits_node(n))
        })
        .collect()
}

/// The links the review filter takes out of the view (F18-01).
fn filtered_out_links(
    p: &Project,
    layers: Layers,
) -> impl Iterator<Item = crate::model::ElementId> + '_ {
    p.links
        .iter()
        .filter(move |l| !layers.filter.admits_link(l))
        .map(|l| l.id)
}

/// The outer radius of the thickest pipe the static batches draw.
fn static_pipe_radius(
    p: &Project,
    layers: Layers,
    drawn_elsewhere: &std::collections::HashSet<crate::model::ElementId>,
) -> f32 {
    p.links
        .iter()
        .filter(|l| !l.deleted && !drawn_elsewhere.contains(&l.id))
        .filter(|l| family_visible(&l.family, layers))
        .map(|l| (l.diametro_exterior_m() * 0.5) as f32)
        .filter(|r| r.is_finite())
        .fold(0.0, f32::max)
}

/// Pipe segments grouped in one culled object: few enough that the culling box hugs the pipe.
const PIPE_SEGMENTS_PER_OBJECT: usize = 4;
/// A pipe shows its bells once three bell radii reach the full-detail size on screen, so a
/// DN 200 bell is about 5 points across when it appears.
const PIPE_DETAIL_PER_RADIUS: f64 = 3.0;

fn pipe_instance(piece: &crate::pipe_layout::LaidPiece, prototype: u32) -> Instance {
    Instance {
        prototype,
        // Already local: the origin was subtracted in f64 (docs/15).
        offset: piece.start.map(|v| v as f32),
        scale: [piece.scale_x as f32, 1.0, 1.0],
        rotation: piece.yaw().map(|v| v as f32),
        pitch: piece.pitch().map(|v| v as f32),
    }
}

/// The box of a laid segment: its span along the axis, widened by the bell radius.
fn include_piece(
    bounds: &mut Aabb,
    piece: &crate::pipe_layout::LaidPiece,
    seg: &crate::pipe_layout::PipeSegment,
) {
    let r = seg.radius_m;
    for x in [seg.span_m.0, seg.span_m.1] {
        let c = piece.place([x as f32, 0.0, 0.0]);
        bounds.include([0, 1, 2].map(|k| (c[k] - r) as f32));
        bounds.include([0, 1, 2].map(|k| (c[k] + r) as f32));
    }
}

/// Offset of a part: the node base in `f64` plus the part corner, and only then `f32`.
fn place(base: [f64; 3], corner: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| (base[k] + corner[k] as f64) as f32)
}

fn average_colour(m: &Mesh) -> [f32; 3] {
    if m.tris.is_empty() {
        return [0.6, 0.6, 0.6];
    }
    let mut sum = [0.0f32; 3];
    for t in &m.tris {
        for (k, v) in sum.iter_mut().enumerate() {
            *v += t.color[k];
        }
    }
    sum.map(|v| v / m.tris.len() as f32)
}

/// The prototypes of one library mesh at each level, and its box in its own frame.
#[derive(Clone, Copy)]
struct ModelPrototypes {
    full: u32,
    /// `None`: the model is thinner than a cell of the reduction and its box stands in.
    reduced: Option<u32>,
    boxed: u32,
    local: Aabb,
}

impl ModelPrototypes {
    /// The unit box stretched to the model's own box and turned and placed as `full` is.
    fn box_instance(&self, full: Instance) -> Instance {
        Instance {
            prototype: self.boxed,
            offset: full.apply(self.local.min),
            scale: self.local.size().map(|s| s.max(1e-3)),
            ..full
        }
    }
}

/// A registered part: its prototype and how to place it relative to the node base.
struct Part {
    prototype: u32,
    corner: [f32; 3],
    size_xy: [f32; 2],
    scale_z: f32,
}

#[derive(Default)]
struct Builder {
    vertices: Vec<u8>,
    vertex_count: u32,
    indices: Vec<u32>,
    prototypes: Vec<MeshRange>,
    /// Canonical signature per prototype (empty for boxes and models).
    signatures: Vec<Vec<i32>>,
    by_hash: HashMap<u64, Vec<u32>>,
    boxes: HashMap<[i32; 3], u32>,
    instances: Vec<Instance>,
    objects: Vec<Object>,
    batches: Vec<Batch>,
    batch_grid: BatchGrid,
    near_runs: Vec<PipeRun>,
    batch_pipe_radius: f32,
    signature: Vec<i32>,
}

/// What a cell's near pipes are before any is built: how many triangles, their box and the
/// stretches they come from.
#[derive(Clone)]
struct NearCell {
    triangles: u32,
    bounds: Aabb,
    runs: Vec<u32>,
}

impl Builder {
    fn add_pieces(
        &mut self,
        p: &Project,
        layers: Layers,
        pieces: &mut CachePiezas,
        replaced: &std::collections::HashSet<crate::model::ElementId>,
    ) {
        pieces.iniciar_pasada();
        let mut split_meshes: HashMap<usize, Arc<Vec<Part>>> = HashMap::new();
        for n in p
            .nodes
            .iter()
            .filter(|n| !n.deleted && !replaced.contains(&n.id))
        {
            if !family_visible(&n.family, layers) || !layers.filter.admits_node(n) {
                continue;
            }
            let full = pieces.pieza(p, n, LOD_FULL as u8);
            if full.is_empty() {
                continue;
            }
            let simple = pieces.pieza(p, n, LOD_SIMPLE as u8);
            let base = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_invert];
            let mut bounds = Aabb::EMPTY;
            let mut lods: [Range<u32>; 3] = [0..0, 0..0, 0..0];
            for (lod, mesh) in [(LOD_FULL, &full), (LOD_SIMPLE, &simple)] {
                // The cache hands out the same `Arc` for equal pieces: split each mesh once.
                let parts = split_meshes
                    .entry(Arc::as_ptr(mesh) as usize)
                    .or_insert_with(|| Arc::new(self.split(mesh)))
                    .clone();
                lods[lod] = self.place_parts(&parts, base, &mut bounds);
            }
            lods[LOD_BOX] = self.place_box(average_colour(&simple), bounds);
            self.objects.push(Object::new(bounds, lods, None));
        }
        pieces.podar();
    }

    fn place_parts(&mut self, parts: &[Part], base: [f64; 3], bounds: &mut Aabb) -> Range<u32> {
        let start = self.instances.len() as u32;
        for part in parts {
            let offset = place(base, part.corner);
            self.instances.push(Instance {
                prototype: part.prototype,
                offset,
                scale: [1.0, 1.0, part.scale_z],
                rotation: [1.0, 0.0],
                pitch: [1.0, 0.0],
            });
            bounds.include(offset);
            bounds.include([
                offset[0] + part.size_xy[0],
                offset[1] + part.size_xy[1],
                offset[2] + part.scale_z,
            ]);
        }
        start..self.instances.len() as u32
    }

    fn place_box(&mut self, colour: [f32; 3], bounds: Aabb) -> Range<u32> {
        let prototype = self.box_prototype(colour);
        let start = self.instances.len() as u32;
        self.instances.push(Instance {
            prototype,
            offset: bounds.min,
            scale: bounds.size().map(|s| s.max(1e-3)),
            rotation: [1.0, 0.0],
            pitch: [1.0, 0.0],
        });
        start..start + 1
    }

    /// Three prototypes per library mesh (full, reduced and its box) and three instances per
    /// placement: a model goes down in detail like a parametric piece (F21-12).
    fn add_models(&mut self, models: &[&PlacedModel]) {
        let mut by_mesh: HashMap<usize, Option<ModelPrototypes>> = HashMap::new();
        for m in models {
            let Some(protos) = *by_mesh
                .entry(Arc::as_ptr(&m.mesh) as usize)
                .or_insert_with(|| self.model_prototypes(m))
            else {
                continue;
            };
            let (sin, cos) = m.rotation_deg.to_radians().sin_cos();
            let full = Instance {
                prototype: protos.full,
                offset: m.position,
                scale: [1.0; 3],
                rotation: [cos, sin],
                pitch: [1.0, 0.0],
            };
            let mut bounds = Aabb::EMPTY;
            for v in m.mesh.iter() {
                bounds.include(full.apply(v.pos));
            }
            let reduced = match protos.reduced {
                Some(prototype) => Instance { prototype, ..full },
                None => protos.box_instance(full),
            };
            let i = self.instances.len() as u32;
            self.instances
                .extend([protos.box_instance(full), reduced, full]);
            self.objects.push(Object::new(
                bounds,
                [i..i + 1, i + 1..i + 2, i + 2..i + 3],
                None,
            ));
        }
    }

    fn model_prototypes(&mut self, m: &PlacedModel) -> Option<ModelPrototypes> {
        let mut local = Aabb::EMPTY;
        let mut colour = [0.0f64; 3];
        for v in m.mesh.iter() {
            local.include(v.pos);
            for (k, c) in colour.iter_mut().enumerate() {
                *c += f64::from(v.color[k]);
            }
        }
        if local.is_empty() {
            return None;
        }
        let colour = colour.map(|c| (c / m.mesh.len() as f64) as f32);
        let full = self.model_prototype(&m.mesh);
        let reduced = match &m.reduced {
            Some(r) => Arc::clone(r),
            None => Arc::new(crate::scene_lod::reduced_model(&m.mesh)),
        };
        let reduced = (!reduced.is_empty()).then(|| self.model_prototype(&reduced));
        Some(ModelPrototypes {
            full,
            reduced,
            boxed: self.box_prototype(colour),
            local,
        })
    }

    /// Lays the baked segment of every visible link that has one: an object per few segments,
    /// with the whole segments at full detail and one stretched barrel per straight run below.
    /// Returns the links it drew, which the static batches leave out.
    fn add_pipes(
        &mut self,
        p: &Project,
        layers: Layers,
        pipes: &PipePieces,
    ) -> std::collections::HashSet<crate::model::ElementId> {
        let mut laid = std::collections::HashSet::new();
        let mut by_mesh: HashMap<usize, u32> = HashMap::new();
        for l in p.links.iter().filter(|l| !l.deleted && !l.drawn_as_line()) {
            let Some(seg) = pipes.by_link.get(&l.id) else {
                continue;
            };
            if !family_visible(&l.family, layers) || !layers.filter.admits_link(l) {
                continue;
            }
            let axis = crate::pipe_layout::drawn_axis_local(p, l, &pipes.node_anchors);
            let pieces = pipes.lay(l.id, &axis, seg);
            if pieces.is_empty() {
                continue;
            }
            let mut prototype = |mesh: &Arc<Vec<Vertice>>| {
                *by_mesh
                    .entry(Arc::as_ptr(mesh) as usize)
                    .or_insert_with(|| self.model_prototype(mesh))
            };
            let (full, barrel) = (prototype(&seg.full), prototype(&seg.barrel));
            for chunk in pieces.chunks(PIPE_SEGMENTS_PER_OBJECT) {
                let mut bounds = Aabb::EMPTY;
                let start = self.instances.len() as u32;
                for piece in chunk {
                    let proto = match piece.kind {
                        crate::pipe_layout::PieceKind::Full => full,
                        crate::pipe_layout::PieceKind::Barrel => barrel,
                    };
                    self.instances.push(pipe_instance(piece, proto));
                    include_piece(&mut bounds, piece, seg);
                }
                let plain = self.instances.len() as u32;
                for run in crate::pipe_layout::plain_runs(chunk, seg) {
                    self.instances.push(pipe_instance(&run, barrel));
                }
                let end = self.instances.len() as u32;
                self.objects.push(Object::new(
                    bounds,
                    [plain..end, plain..end, start..plain],
                    Some((seg.radius_m * PIPE_DETAIL_PER_RADIUS) as f32),
                ));
            }
            laid.insert(l.id);
        }
        laid
    }

    fn push_vertex(&mut self, pos: [f32; 3], normal: [f32; 3], colour: [f32; 3]) {
        for v in pos.iter().chain(&normal).chain(&colour) {
            self.vertices.extend_from_slice(&v.to_le_bytes());
        }
        self.vertex_count += 1;
    }

    /// Appends flat-shaded triangles (position, normal, colour), sharing equal vertices.
    ///
    /// Normals match to [`NORMAL_QUANTUM`]: the two halves of a flat quad get their normals
    /// computed apart and, far from the origin, they differ in the last bits. Compared bit by bit
    /// they shared nothing, and the pipes of the 20k bench went from 2.0 to 2.2 vertices per
    /// triangle when the import centred the origin (F17-14, docs/21 §4.4).
    fn add_indexed(
        &mut self,
        tris: impl Iterator<Item = ([[f32; 3]; 3], [f32; 3], [f32; 3])>,
    ) -> MeshRange {
        self.add_indexed_corners(
            tris.flat_map(|(pos, normal, colour)| pos.map(|p| (p, normal, colour))),
        )
    }

    /// Appends triangles given corner by corner (position, normal, colour), three per triangle:
    /// a baked model keeps the normal of each corner, so its round parts shade smooth (F20-07e).
    fn add_indexed_corners(
        &mut self,
        corners: impl Iterator<Item = ([f32; 3], [f32; 3], [f32; 3])>,
    ) -> MeshRange {
        let first_index = self.indices.len() as u32;
        let base = self.vertex_count;
        let mut seen: HashMap<[u32; 9], u32> = HashMap::new();
        for (p, normal, colour) in corners {
            let mut key = [0u32; 9];
            for (k, v) in p.iter().chain(&colour).enumerate() {
                key[k] = v.to_bits();
            }
            key[6..].copy_from_slice(&normal.map(|v| (v * NORMAL_QUANTUM).round() as i32 as u32));
            let next = self.vertex_count - base;
            let index = *seen.entry(key).or_insert(next);
            if index == next {
                self.push_vertex(p, normal, colour);
            }
            self.indices.push(index);
        }
        MeshRange {
            first_index,
            index_count: self.indices.len() as u32 - first_index,
            base_vertex: base as i32,
            vertex_count: self.vertex_count - base,
        }
    }

    fn new_prototype(&mut self, mesh: MeshRange, signature: Vec<i32>) -> u32 {
        self.prototypes.push(mesh);
        self.signatures.push(signature);
        (self.prototypes.len() - 1) as u32
    }

    /// Splits a piece mesh at its part breaks ([`Mesh::part_breaks`]) and registers each part.
    fn split(&mut self, mesh: &Mesh) -> Vec<Part> {
        let total = mesh.tris.len();
        let mut breaks: Vec<usize> = mesh
            .part_breaks
            .iter()
            .map(|b| *b as usize)
            .filter(|b| *b > 0 && *b < total)
            .collect();
        breaks.sort_unstable();
        breaks.dedup();
        let mut parts = Vec::with_capacity(breaks.len() + 1);
        let mut start = 0;
        for end in breaks.into_iter().chain(std::iter::once(total)) {
            parts.push(self.register(&mesh.tris[start..end]));
            start = end;
        }
        parts
    }

    /// Moves a part to its canonical form and reuses the prototype if one already matches it.
    fn register(&mut self, tris: &[Tri]) -> Part {
        let mut bounds = Aabb::EMPTY;
        for t in tris {
            for p in t.p {
                bounds.include(p);
            }
        }
        let height = bounds.max[2] - bounds.min[2];
        let scale_z = if height > 1e-4 { height } else { 1.0 };
        let canonical = |p: [f32; 3]| -> [f32; 3] {
            [
                p[0] - bounds.min[0],
                p[1] - bounds.min[1],
                (p[2] - bounds.min[2]) / scale_z,
            ]
        };
        self.fill_signature(tris, canonical);
        let hash = fx_hash(&self.signature);
        let existing = self.by_hash.get(&hash).and_then(|candidates| {
            candidates
                .iter()
                .copied()
                .find(|c| self.signatures[*c as usize] == self.signature)
        });
        let prototype = match existing {
            Some(proto) => proto,
            None => {
                // The canonical frame squeezes heights by `scale_z` and the shader divides the
                // normal by it again: a wall's normal goes in multiplied by it.
                let squeezed = |n: [f32; 3]| unit([n[0], n[1], n[2] * scale_z]);
                let mesh = self.add_indexed_corners(
                    tris.iter()
                        .flat_map(|t| lit_corners(t, t.p.map(canonical), squeezed)),
                );
                let proto = self.new_prototype(mesh, self.signature.clone());
                self.by_hash.entry(hash).or_default().push(proto);
                proto
            }
        };
        Part {
            prototype,
            corner: bounds.min,
            size_xy: [bounds.max[0] - bounds.min[0], bounds.max[1] - bounds.min[1]],
            scale_z,
        }
    }

    fn fill_signature(&mut self, tris: &[Tri], canonical: impl Fn([f32; 3]) -> [f32; 3]) {
        self.signature.clear();
        for t in tris {
            for p in t.p {
                let q = canonical(p);
                self.signature.push((q[0] * QUANTUM_XY).round() as i32);
                self.signature.push((q[1] * QUANTUM_XY).round() as i32);
                self.signature.push((q[2] * QUANTUM_Z).round() as i32);
            }
            for c in &t.color[..3] {
                self.signature.push((c * QUANTUM_COLOUR).round() as i32);
            }
            // A round wall shares a prototype only with a wall lit the same at every corner.
            if let Some(round) = &t.round {
                self.signature.push(i32::MIN);
                for v in round.normals.iter().flatten() {
                    self.signature.push((v * NORMAL_QUANTUM).round() as i32);
                }
            }
        }
    }

    /// Unit cube `[0,1]³` in one colour: the «box» level of detail.
    fn box_prototype(&mut self, colour: [f32; 3]) -> u32 {
        let key = colour.map(|v| (v * 32.0).round() as i32);
        if let Some(proto) = self.boxes.get(&key) {
            return *proto;
        }
        let colour = key.map(|v| v as f32 / 32.0);
        let corner = |i: usize| {
            Aabb {
                min: [0.0; 3],
                max: [1.0; 3],
            }
            .corner(i)
        };
        const FACES: [[usize; 4]; 6] = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [1, 3, 7, 5],
            [3, 2, 6, 7],
            [2, 0, 4, 6],
        ];
        let tris: Vec<_> = FACES
            .iter()
            .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
            .map(|t| {
                let pos = t.map(corner);
                (pos, normal_of(pos), colour)
            })
            .collect();
        let mesh = self.add_indexed(tris.into_iter());
        let proto = self.new_prototype(mesh, Vec::new());
        self.boxes.insert(key, proto);
        proto
    }

    fn model_prototype(&mut self, mesh: &[Vertice]) -> u32 {
        let range = self.add_indexed_corners(
            mesh.chunks_exact(3)
                .flat_map(|t| t.iter().map(|v| (v.pos, v.normal, t[0].color))),
        );
        self.new_prototype(range, Vec::new())
    }

    /// Spreads the static geometry over a 16 × 16 grid by triangle centroid: what is not a pipe
    /// and the pipes at the two levels the scene keeps (six-sided and coarse) over the same grid,
    /// so each cell has the three meshes; and the near pipes of each cell counted, not kept.
    fn add_batches(&mut self, levels: [&[&Triangulo]; 3], near_runs: Vec<PipeRun>) {
        if levels.iter().all(|l| l.is_empty()) {
            return;
        }
        let mut extent = Aabb::EMPTY;
        for t in levels.iter().flat_map(|l| l.iter()) {
            let [x, y] = BatchGrid::centroid(&t.pos);
            extent.include([x, y, 0.0]);
        }
        let grid = BatchGrid::over(&extent);
        let spread = |tris: &[&Triangulo]| {
            let mut cells: Vec<Vec<Triangulo>> = vec![Vec::new(); GRID_SIDE * GRID_SIDE];
            for t in tris {
                cells[grid.cell_of(&t.pos)].push(**t);
            }
            cells
        };
        let mut spread_levels = levels.map(|level| spread(level).into_iter());
        let near_cells = self.count_near_cells(&grid, near_runs);
        for (grid_cell, near) in near_cells.into_iter().enumerate() {
            let cell = spread_levels
                .each_mut()
                .map(|l| l.next().unwrap_or_default());
            if cell.iter().all(Vec::is_empty) && near.triangles == 0 {
                continue;
            }
            let mut bounds = near.bounds;
            for p in cell.iter().flatten().flat_map(|t| t.pos) {
                bounds.include(p);
            }
            let [rest, mesh, coarse] = cell
                .map(|level| self.add_indexed(level.iter().map(|t| (t.pos, t.normal, t.color))));
            self.batches.push(Batch {
                bounds,
                rest,
                mesh,
                coarse,
                near_triangles: near.triangles,
                near_runs: near.runs,
                grid_cell: grid_cell as u16,
            });
        }
        self.batch_grid = grid;
    }

    /// The near pipes of each cell of `grid`, counted without keeping a triangle: each stretch
    /// is drawn at the painter's full level only to see which cells its triangles fall in. The
    /// stretches that draw anything are kept for [`Scene::near_mesh`]. A ball joint that falls in
    /// one cell whole is counted without drawing it: a network that turns at every vertex built
    /// one sphere per turn here only to count it (ADV-04-01).
    fn count_near_cells(&mut self, grid: &BatchGrid, runs: Vec<PipeRun>) -> Vec<NearCell> {
        let empty = NearCell {
            triangles: 0,
            bounds: Aabb::EMPTY,
            runs: Vec::new(),
        };
        let mut cells = vec![empty; GRID_SIDE * GRID_SIDE];
        let joint_triangles = std::sync::OnceLock::new();
        for run in runs {
            let index = self.near_runs.len() as u32;
            let mut count = |cell: usize, corners: &[[f32; 3]], triangles: u32| {
                let cell = &mut cells[cell];
                cell.triangles += triangles;
                for p in corners {
                    cell.bounds.include(*p);
                }
                if cell.runs.last() != Some(&index) {
                    cell.runs.push(index);
                }
            };
            let pipe = run.pipe_mesh(NEAR_PIPE_LOD);
            for t in &pipe.tris {
                count(grid.cell_of(&t.p), &t.p, 1);
            }
            let mut draws = !pipe.is_empty();
            if let Some((lo, hi)) = run.ball_joint_box() {
                match grid.cell_holding(lo, hi) {
                    Some(cell) => {
                        let n = *joint_triangles
                            .get_or_init(|| run.ball_joint().map_or(0, |j| j.len() as u32));
                        count(cell, &[lo, hi], n);
                        draws |= n > 0;
                    }
                    None => {
                        for t in run.ball_joint().iter().flat_map(|j| &j.tris) {
                            count(grid.cell_of(&t.p), &t.p, 1);
                            draws = true;
                        }
                    }
                }
            }
            if draws {
                self.near_runs.push(run);
            }
        }
        cells
    }

    /// Triangles of each object at each level, and the highest level whose prototypes were all
    /// uploaded.
    fn count_object_triangles(&mut self, drawable_prototypes: usize) {
        for o in &mut self.objects {
            for lod in LOD_BOX..=LOD_FULL {
                let instances = &self.instances[as_usize(&o.lods[lod])];
                o.triangles[lod] = instances
                    .iter()
                    .map(|i| u64::from(self.prototypes[i.prototype as usize].index_count / 3))
                    .sum();
                o.drawable[lod] = instances
                    .iter()
                    .all(|i| (i.prototype as usize) < drawable_prototypes);
            }
        }
    }

    /// Closes the scene and trims it to the budget: prototypes first, then batches, keeping the
    /// prefix that fits.
    fn finish(mut self, budget: u64) -> Scene {
        let max_instances = 1 + self
            .objects
            .iter()
            .map(|o| o.lods.iter().map(|r| r.len()).max().unwrap_or(0))
            .sum::<usize>();
        let instance_bytes = (max_instances * INSTANCE_BYTES) as u64;
        let requested_bytes =
            instance_bytes + self.vertices.len() as u64 + (self.indices.len() * INDEX_BYTES) as u64;

        let batch_end = |b: &Batch| {
            [b.rest, b.mesh, b.coarse]
                .iter()
                .map(MeshRange::end_bytes)
                .fold((0, 0), |(v, i), (bv, bi)| (v.max(bv), i.max(bi)))
        };
        let ends = self
            .prototypes
            .iter()
            .map(MeshRange::end_bytes)
            .chain(self.batches.iter().map(batch_end));
        let (mut vertex_end, mut index_end, mut fitting) = (0u64, 0u64, 0usize);
        for (v, i) in ends {
            if instance_bytes + v + i > budget {
                break;
            }
            (vertex_end, index_end, fitting) = (v, i, fitting + 1);
        }
        let drawable_prototypes = fitting.min(self.prototypes.len());
        self.count_object_triangles(drawable_prototypes);
        let drawable_batches = fitting - drawable_prototypes;
        let total = self.prototypes.len() + self.batches.len();
        let warning = (fitting < total).then(|| {
            format!(
                "La escena 3D pide {} MB de GPU y el tope es {} MB: no se dibujan {} de {total} mallas",
                requested_bytes.div_ceil(MIB),
                budget / MIB,
                total - fitting,
            )
        });
        let index_count = index_end as usize / INDEX_BYTES;
        let indices: Vec<u8> = self.indices[..index_count]
            .iter()
            .flat_map(|i| i.to_le_bytes())
            .collect();
        Scene {
            vertices: Arc::from(&self.vertices[..vertex_end as usize]),
            indices: Arc::from(indices),
            prototypes: self.prototypes,
            instances: self.instances,
            objects: self.objects,
            batches: self.batches,
            batch_grid: self.batch_grid,
            near_runs: self.near_runs,
            batch_pipe_radius: self.batch_pipe_radius,
            drawable_prototypes,
            drawable_batches,
            max_instances,
            requested_bytes,
            warning,
            generation: SCENES_BUILT.fetch_add(1, Ordering::Relaxed) + 1,
            side_pipe_marks: Default::default(),
        }
    }
}

const MIB: u64 = 1024 * 1024;

/// Fast non-cryptographic hash; equality is then confirmed on the whole signature.
fn fx_hash(values: &[i32]) -> u64 {
    values.iter().fold(values.len() as u64, |h, v| {
        (h.rotate_left(5) ^ (*v as u32 as u64)).wrapping_mul(0x517c_c1b7_2722_0a95)
    })
}

/// The corners of a piece triangle placed at `pos`, as the pass lights them (position, normal,
/// colour): on a round wall the normal and light of each corner, taken to the frame of `pos` by
/// `to_frame` (VR-04); on a flat face the normal and light of the face, so its edges stay sharp.
fn lit_corners(
    t: &Tri,
    pos: [[f32; 3]; 3],
    to_frame: impl Fn([f32; 3]) -> [f32; 3],
) -> [([f32; 3], [f32; 3], [f32; 3]); 3] {
    match &t.round {
        Some(round) => [0, 1, 2].map(|k| (pos[k], to_frame(round.normals[k]), round.colors[k])),
        None => {
            let face = normal_of(pos);
            pos.map(|p| (p, face, [t.color[0], t.color[1], t.color[2]]))
        }
    }
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    v.map(|c| c / len)
}

fn normal_of(tri: [[f32; 3]; 3]) -> [f32; 3] {
    let u = [0, 1, 2].map(|k| tri[1][k] - tri[0][k]);
    let v = [0, 1, 2].map(|k| tri[2][k] - tri[0][k]);
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    n.map(|c| c / len)
}

// ---------------------------------------------------------------------------------------------
// Per-camera plan

/// One indexed, instanced draw call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawCall {
    pub mesh: MeshRange,
    pub first_instance: u32,
    pub instance_count: u32,
}

/// A cell drawn with its near pipes: the mesh is not in the scene's buffers.
#[derive(Clone, Debug)]
pub struct NearDraw {
    /// The cell, as an index of [`Scene::batches`].
    pub cell: usize,
    pub mesh: Arc<NearMesh>,
}

/// What one camera draws: visible instances at their level of detail, grouped by prototype.
#[derive(Clone, Debug, Default)]
pub struct DrawPlan {
    /// Instance buffer (`INSTANCE_BYTES` each); instance 0 is the identity, for the batches.
    pub instances: Arc<[u8]>,
    pub draws: Vec<DrawCall>,
    /// The near pipes of the cells drawn close up, each once with the identity instance. Whoever
    /// draws the plan uploads a mesh it has not seen (the same `Arc` while its cell stays near)
    /// and lets go of the ones that are no longer here.
    pub near_draws: Vec<NearDraw>,
    /// Cells that want their near pipes and wait for a later plan to build them
    /// ([`NEAR_BUILD_TRIANGLES_PER_PLAN`]), drawn six-sided meanwhile: plan again.
    pub near_pending: usize,
    /// Triangles the GPU draws with this plan.
    pub triangles: u64,
    /// Visible objects per level of detail.
    pub objects_per_lod: [usize; 3],
    /// Visible cells of static geometry drawn with their coarse pipes.
    pub coarse_batches: usize,
    /// Visible cells of static geometry drawn with their near pipes (twelve sides and joints).
    pub near_batches: usize,
    /// Visible objects and cells drawn below the level their size asks for, because the triangle
    /// budget of the detail went to what is nearer the pivot, or because the near pipes kept at
    /// once reached [`NEAR_RESIDENT_TRIANGLES`].
    pub lowered_by_budget: usize,
    /// Objects and batches left out by culling.
    pub culled: usize,
}

impl DrawPlan {
    /// One draw of a mesh of the scene's static geometry, if it has any triangle.
    fn draw_static(&mut self, mesh: MeshRange) {
        if mesh.index_count > 0 {
            self.draws.push(DrawCall {
                mesh,
                first_instance: 0,
                instance_count: 1,
            });
            self.triangles += u64::from(mesh.index_count / 3);
        }
    }
}

/// Triangles of near pipes one plan builds at most once it has built a cell: a camera that
/// comes close to many cells at once gets them over a few frames (about 10 ms of building each)
/// instead of one frozen frame. The first cell a plan needs is always built, whatever its size.
pub const NEAR_BUILD_TRIANGLES_PER_PLAN: u64 = 20_000;
/// Triangles of near pipes kept at once (about 50 MB at 85 bytes a triangle, on the CPU and again
/// on the GPU): past it the cells that matter least stay six-sided. The cell that matters most is
/// drawn near even if it alone is more. Going along the network never piles up more, because a
/// cell lets go of its mesh when a plan stops drawing it near.
pub const NEAR_RESIDENT_TRIANGLES: u64 = 600_000;

/// How many near pipes a plan may build and keep.
#[derive(Clone, Copy, Debug)]
struct NearLimits {
    build_per_plan: u64,
    resident: u64,
}

impl NearLimits {
    const OF_THE_VIEW: NearLimits = NearLimits {
        build_per_plan: NEAR_BUILD_TRIANGLES_PER_PLAN,
        resident: NEAR_RESIDENT_TRIANGLES,
    };
}

/// What picks the levels besides the camera: the detail the controller holds and the pivot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlanOptions {
    pub detail: SceneDetail,
    /// The orbit pivot, in local coordinates (origin subtracted).
    pub focus: Option<Focus>,
}

/// What a view keeps from one plan to the next: the level each object and cell had, for the
/// hysteresis between levels, and the near pipes of the cells it drew close up, built once and
/// let go when a plan stops drawing their cell. A new scene starts it over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LodMemory {
    objects: Vec<Option<Lod>>,
    batches: Vec<Option<Lod>>,
    near: Vec<Option<Arc<NearMesh>>>,
    /// The scene the near pipes are of ([`Scene::generation`]).
    near_scene: u64,
}

impl LodMemory {
    fn follow(&mut self, scene: &Scene) {
        if self.objects.len() != scene.objects.len() || self.batches.len() != scene.batches.len() {
            self.objects = vec![None; scene.objects.len()];
            self.batches = vec![None; scene.batches.len()];
        }
        let scene_id = scene.generation;
        if self.near.len() != scene.batches.len() || self.near_scene != scene_id {
            self.near = vec![None; scene.batches.len()];
            self.near_scene = scene_id;
        }
    }

    pub fn forget(&mut self) {
        self.objects.clear();
        self.batches.clear();
        self.near.clear();
    }

    /// Cells whose near pipes are built and kept now.
    pub fn near_cells(&self) -> usize {
        self.near.iter().flatten().count()
    }
}

/// Does the box fall entirely outside the view frustum? Tests the 8 corners in clip space
/// (wgpu depth 0..1). `view_proj` is column-major.
pub fn outside_frustum(view_proj: &[f32; 16], b: &Aabb) -> bool {
    let mut outside = [true; 6];
    for i in 0..8 {
        let [x, y, z, w] = to_clip(view_proj, b.corner(i));
        outside[0] &= x < -w;
        outside[1] &= x > w;
        outside[2] &= y < -w;
        outside[3] &= y > w;
        outside[4] &= z < 0.0;
        outside[5] &= z > w;
    }
    outside.iter().any(|o| *o)
}

fn to_clip(m: &[f32; 16], p: [f32; 3]) -> [f32; 4] {
    [0, 1, 2, 3].map(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
}

/// On-screen radius in points of one metre seen from one metre away.
pub fn px_per_metre(cam: &Camera) -> f32 {
    let tan = (cam.fov * 0.5).to_radians().tan().max(1e-3);
    (cam.viewport[1] as f64 * 0.5 / tan) as f32
}

/// On-screen radius (points) of `radius` metres at the depth of `depth_at`; infinite when the
/// camera is within that radius.
fn radius_px(view_proj: &[f32; 16], px_per_metre: f32, depth_at: [f32; 3], radius: f32) -> f32 {
    let w = to_clip(view_proj, depth_at)[3];
    if w <= radius.max(1e-3) {
        return f32::INFINITY;
    }
    radius * px_per_metre / w
}

fn object_radius_px(view_proj: &[f32; 16], px_per_metre: f32, o: &Object) -> f32 {
    let radius = o.detail_radius.unwrap_or_else(|| {
        let [sx, sy, sz] = o.bounds.size();
        0.5 * (sx * sx + sy * sy + sz * sz).sqrt()
    });
    radius_px(view_proj, px_per_metre, o.bounds.centre(), radius)
}

/// The thickest pipe of the scene at the nearest corner of a cell: a cell is long, and the pipe
/// that matters is the one closest to the eye.
fn batch_radius_px(view_proj: &[f32; 16], px_per_metre: f32, scene: &Scene, b: &Aabb) -> f32 {
    let nearest = (0..8)
        .map(|i| b.corner(i))
        .min_by(|p, q| to_clip(view_proj, *p)[3].total_cmp(&to_clip(view_proj, *q)[3]))
        .unwrap_or(b.min);
    radius_px(view_proj, px_per_metre, nearest, scene.batch_pipe_radius)
}

/// Draw plan at the reference detail with no pivot and no memory: the F14-05 rule (tests and
/// measurements).
pub fn plan(scene: &Scene, view_proj: &[f32; 16], px_per_metre: f32) -> DrawPlan {
    plan_with(
        scene,
        view_proj,
        px_per_metre,
        &PlanOptions::default(),
        &mut LodMemory::default(),
    )
}

/// Over the budget, what is near the pivot goes first: each priority is multiplied by the pivot's
/// weight. Within the budget the order does not matter, and 20 000 objects skip the work.
fn weigh_by_focus(scene: &Scene, visible: &[Visible], candidates: &mut [Candidate], focus: Focus) {
    for (item, candidate) in visible.iter().zip(candidates.iter_mut()) {
        let bounds = match *item {
            Visible::Batch(i) => &scene.batches[i].bounds,
            Visible::Object(i) => &scene.objects[i].bounds,
        };
        candidate.priority *= focus.boost_at(bounds.centre().map(f64::from));
    }
}

/// Adds `item` at `level` to the plan: a cell's pipes at that level and the rest of the cell, or
/// an object's instances (the nearest level its prototypes kept under the GPU budget). Remembers
/// the level. A cell at the near level goes to `near_cells`: its pipes are drawn once every level
/// is settled ([`draw_near_cells`]).
fn draw_at(
    scene: &Scene,
    item: &Visible,
    level: Lod,
    plan: &mut DrawPlan,
    memory: &mut LodMemory,
    chosen: &mut Vec<u32>,
    near_cells: &mut Vec<usize>,
) {
    match *item {
        Visible::Batch(i) => {
            memory.batches[i] = Some(level);
            let batch = &scene.batches[i];
            plan.draw_static(batch.rest);
            if level == LOD_FULL && batch.near_triangles > 0 {
                near_cells.push(i);
            } else {
                plan.coarse_batches += usize::from(level == LOD_BOX);
                plan.draw_static(batch.pipes_at(level));
            }
        }
        Visible::Object(i) => {
            memory.objects[i] = Some(level);
            let o = &scene.objects[i];
            if let Some(lod) = o.drawable_level(level) {
                plan.objects_per_lod[lod] += 1;
                chosen.extend(o.lods[lod].clone());
            }
        }
    }
}

/// Draws the cells that got the near level, the one that matters most first (`priority`): with
/// the near pipes memory already has, or building them, until the plan has built its share
/// (`limits.build_per_plan`; the cells left wait six-sided and the plan says how many). A cell
/// whose pipes would take the ones kept at once past `limits.resident` stays six-sided, but for
/// the first, which is drawn near whatever its size. The near pipes of a cell this plan does not
/// draw are let go.
fn draw_near_cells(
    scene: &Scene,
    mut cells: Vec<(f64, usize)>,
    limits: &NearLimits,
    plan: &mut DrawPlan,
    memory: &mut LodMemory,
) {
    cells.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let (mut resident, mut built) = (0u64, 0u64);
    let mut drawn_near = vec![false; memory.near.len()];
    for (_, cell) in cells {
        let batch = &scene.batches[cell];
        let triangles = u64::from(batch.near_triangles);
        let mesh = if resident > 0 && resident + triangles > limits.resident {
            plan.lowered_by_budget += 1;
            None
        } else if let Some(kept) = &memory.near[cell] {
            Some(Arc::clone(kept))
        } else if built == 0 || built + triangles <= limits.build_per_plan {
            built += triangles;
            Some(Arc::new(scene.near_mesh(cell)))
        } else {
            plan.near_pending += 1;
            None
        };
        let Some(mesh) = mesh else {
            plan.draw_static(batch.pipes_at(LOD_SIMPLE));
            continue;
        };
        resident += triangles;
        drawn_near[cell] = true;
        plan.near_batches += 1;
        plan.triangles += triangles;
        memory.near[cell] = Some(Arc::clone(&mesh));
        plan.near_draws.push(NearDraw { cell, mesh });
    }
    for (kept, drawn) in memory.near.iter_mut().zip(drawn_near) {
        if !drawn {
            *kept = None;
        }
    }
}

/// Something visible that competes for the triangle budget.
enum Visible {
    Batch(usize),
    Object(usize),
}

/// Draw plan for one camera (F21-12): box culling, the level of each object and cell by its size
/// on screen with hysteresis, the detail's triangle budget given first to what is near the
/// pivot ([`scene_lod`]), and instances grouped by prototype. Vertices and indices are not
/// touched; the near pipes of the cells drawn close up come in the plan, built here a few per
/// plan and kept in `memory` ([`draw_near_cells`]).
pub fn plan_with(
    scene: &Scene,
    view_proj: &[f32; 16],
    px_per_metre: f32,
    options: &PlanOptions,
    memory: &mut LodMemory,
) -> DrawPlan {
    let limits = NearLimits::OF_THE_VIEW;
    plan_within(scene, view_proj, px_per_metre, options, memory, &limits)
}

/// [`plan_with`] with the limits of the near pipes given.
fn plan_within(
    scene: &Scene,
    view_proj: &[f32; 16],
    px_per_metre: f32,
    options: &PlanOptions,
    memory: &mut LodMemory,
    near_limits: &NearLimits,
) -> DrawPlan {
    memory.follow(scene);
    let mut plan = DrawPlan::default();
    let detail = &options.detail;
    let capacity = scene.drawable_batches + scene.objects.len();
    let mut visible = Vec::with_capacity(capacity);
    let mut candidates = Vec::with_capacity(capacity);
    let mut chosen = Vec::new();
    let mut near_cells = Vec::new();
    let mut wanted_triangles = 0u64;
    // Drawn at the wanted level as they come: within the budget (the usual case) that is the plan.
    for (i, batch) in scene.batches[..scene.drawable_batches].iter().enumerate() {
        if outside_frustum(view_proj, &batch.bounds) {
            plan.culled += 1;
            memory.batches[i] = None;
            continue;
        }
        let r = batch_radius_px(view_proj, px_per_metre, scene, &batch.bounds);
        let candidate = Candidate {
            wanted: crate::scene_lod::wanted_level(r, detail, memory.batches[i]),
            priority: f64::from(r.min(f32::MAX)),
            triangles: [LOD_BOX, LOD_SIMPLE, LOD_FULL].map(|level| batch.triangles_at(level)),
        };
        wanted_triangles += candidate.triangles[candidate.wanted];
        let item = Visible::Batch(i);
        draw_at(
            scene,
            &item,
            candidate.wanted,
            &mut plan,
            memory,
            &mut chosen,
            &mut near_cells,
        );
        visible.push(item);
        candidates.push(candidate);
    }
    for (i, o) in scene.objects.iter().enumerate() {
        if outside_frustum(view_proj, &o.bounds) {
            plan.culled += 1;
            memory.objects[i] = None;
            continue;
        }
        let r = object_radius_px(view_proj, px_per_metre, o);
        let candidate = Candidate {
            wanted: crate::scene_lod::wanted_level(r, detail, memory.objects[i]),
            priority: f64::from(r.min(f32::MAX)),
            triangles: o.triangles,
        };
        wanted_triangles += candidate.triangles[candidate.wanted];
        let item = Visible::Object(i);
        draw_at(
            scene,
            &item,
            candidate.wanted,
            &mut plan,
            memory,
            &mut chosen,
            &mut near_cells,
        );
        visible.push(item);
        candidates.push(candidate);
    }
    if wanted_triangles > detail.triangle_budget {
        if let Some(focus) = options.focus {
            weigh_by_focus(scene, &visible, &mut candidates, focus);
        }
        let levels = crate::scene_lod::fit_to_budget(&candidates, detail.triangle_budget);
        plan = DrawPlan {
            culled: plan.culled,
            ..DrawPlan::default()
        };
        chosen.clear();
        near_cells.clear();
        for ((item, candidate), level) in visible.iter().zip(&candidates).zip(levels) {
            plan.lowered_by_budget += usize::from(level < candidate.wanted);
            draw_at(
                scene,
                item,
                level,
                &mut plan,
                memory,
                &mut chosen,
                &mut near_cells,
            );
        }
    }
    // Size on screen times the pivot's weight, as the budget ranks what it gives detail to.
    let near_priority = |cell: usize| {
        let bounds = &scene.batches[cell].bounds;
        let size = batch_radius_px(view_proj, px_per_metre, scene, bounds).min(f32::MAX);
        let at_pivot = |focus: Focus| focus.boost_at(bounds.centre().map(f64::from));
        f64::from(size) * options.focus.map_or(1.0, at_pivot)
    };
    let near_cells = near_cells
        .into_iter()
        .map(|cell| (near_priority(cell), cell))
        .collect();
    draw_near_cells(scene, near_cells, near_limits, &mut plan, memory);
    let grouped = group_by_prototype(scene, &chosen);
    let mut bytes = Vec::with_capacity((1 + grouped.order.len()) * INSTANCE_BYTES);
    Instance::IDENTITY.write_bytes(&mut bytes);
    for i in &grouped.order {
        scene.instances[*i as usize].write_bytes(&mut bytes);
    }
    for (proto, (first, count)) in grouped.spans.iter().enumerate() {
        if *count == 0 {
            continue;
        }
        let mesh = scene.prototypes[proto];
        plan.draws.push(DrawCall {
            mesh,
            first_instance: *first,
            instance_count: *count,
        });
        plan.triangles += (mesh.index_count / 3) as u64 * *count as u64;
    }
    plan.instances = Arc::from(bytes);
    plan
}

struct Grouped {
    /// Instance indices, sorted by prototype.
    order: Vec<u32>,
    /// `(first instance in the plan buffer, count)` per prototype.
    spans: Vec<(u32, u32)>,
}

/// Counting sort by prototype; prototypes over the budget are dropped.
fn group_by_prototype(scene: &Scene, chosen: &[u32]) -> Grouped {
    let drawable = |i: &u32| {
        let proto = scene.instances[*i as usize].prototype as usize;
        (proto < scene.drawable_prototypes).then_some(proto)
    };
    let mut spans = vec![(0u32, 0u32); scene.prototypes.len()];
    for proto in chosen.iter().filter_map(drawable) {
        spans[proto].1 += 1;
    }
    // Slot 0 of the plan buffer is the identity instance.
    let mut next = 1u32;
    for span in &mut spans {
        span.0 = next;
        next += span.1;
    }
    let mut cursor: Vec<u32> = spans.iter().map(|s| s.0).collect();
    let mut order = vec![0u32; (next - 1) as usize];
    for i in chosen {
        if let Some(proto) = drawable(i) {
            order[(cursor[proto] - 1) as usize] = *i;
            cursor[proto] += 1;
        }
    }
    Grouped { order, spans }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADV-04-01: a ball joint whole in one cell is counted there without drawing it, and one
    /// across two cells is counted triangle by triangle, as `near_mesh` builds it: each cell
    /// counts the near triangles it will build.
    #[test]
    fn a_ball_joint_across_two_cells_is_counted_where_it_is_built() {
        let mut extent = Aabb::EMPTY;
        extent.include([0.0, 0.0, 0.0]);
        extent.include([256.0, 256.0, 0.0]);
        let grid = BatchGrid::over(&extent);
        for to_x in [8.0, 16.0] {
            let run = PipeRun {
                from: crate::geom::P3::new(to_x - 4.0, 8.0, 0.0),
                to: crate::geom::P3::new(to_x, 8.0, 0.0),
                outer_diameter_m: 0.5,
                colour: crate::parts::Material::new(0.5, 0.5, 0.5),
                material: Arc::from(""),
                ball_joint_at_end: true,
            };
            let mut built = vec![0u32; GRID_SIDE * GRID_SIDE];
            for t in &run.mesh(NEAR_PIPE_LOD).tris {
                built[grid.cell_of(&t.p)] += 1;
            }
            let counted: Vec<u32> = Builder::default()
                .count_near_cells(&grid, vec![run])
                .iter()
                .map(|c| c.triangles)
                .collect();
            assert_eq!(counted, built, "joint at x = {to_x}");
            assert_eq!(
                built.iter().filter(|&&n| n > 0).count(),
                (to_x == 16.0) as usize + 1
            );
        }
    }

    fn manhole() -> crate::model::Node {
        let p = crate::demo::project().unwrap();
        p.nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo")
            .expect("demo manhole")
            .clone()
    }

    fn camera_on(target: [f64; 3], distance: f64) -> (Camera, [f32; 16]) {
        let cam = Camera {
            viewport: [900.0, 600.0],
            target,
            distance,
            ..Default::default()
        };
        let vp = cam.matriz(1.5, 1.0);
        (cam, vp)
    }

    fn build(p: &Project, budget: u64) -> Scene {
        Scene::build(
            p,
            Layers::default(),
            &[],
            &mut CachePiezas::default(),
            budget,
        )
    }

    /// A manhole splits into parts (shaft, cone, rungs…) and a deeper one reuses almost all of
    /// them: the taller shaft is the same prototype with another Z scale.
    #[test]
    fn manholes_of_different_depth_share_prototypes() {
        let n = manhole();
        let mut b = Builder::default();
        let parts = b.split(&crate::view::piece_mesh(&n, Default::default(), 2));
        assert!(parts.len() > 5, "{} parts", parts.len());
        let first = b.prototypes.len();
        assert!(first < parts.len(), "the rungs share one prototype");
        let mut deeper = n.clone();
        deeper.z_invert -= 1.7;
        b.split(&crate::view::piece_mesh(&deeper, Default::default(), 2));
        let new = b.prototypes.len() - first;
        assert!(
            new <= 3,
            "{new} new prototypes for the same manhole 1.7 m deeper"
        );
    }

    #[test]
    fn a_model_replaces_the_piece_of_its_object() {
        let p = crate::demo::project().unwrap();
        let manhole = p
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo")
            .unwrap();
        let corner = |x: f32, y: f32| Vertice {
            pos: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            color: [0.5, 0.5, 0.5],
        };
        let mesh = Arc::new(vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)]);
        let objects = |replaces| {
            let model = PlacedModel {
                position: [0.0; 3],
                mesh: Arc::clone(&mesh),
                reduced: None,
                rotation_deg: 0.0,
                replaces,
            };
            Scene::build(
                &p,
                Layers::default(),
                &[model],
                &mut CachePiezas::default(),
                GPU_BUDGET,
            )
            .objects
            .len()
        };
        let plain = build(&p, GPU_BUDGET).objects.len();
        assert_eq!(
            objects(None),
            plain + 1,
            "a model on its own adds an object"
        );
        assert_eq!(objects(Some(manhole.id)), plain, "no double drawing");
    }

    /// A baked pipe on a sloped link: each instance lands where the painter places the segment,
    /// tilted onto the axis, and the link leaves the static batches (F17-04).
    #[test]
    fn baked_pipe_segments_are_instanced_on_their_sloped_axis() {
        use crate::pipe_layout::{PipePieces, PipeSegment, lay_segments};
        let p = crate::demo_cadena::cadena().unwrap();
        let link = p.link_by_code("CL-303").unwrap();
        let vertex = |pos: [f32; 3]| Vertice {
            pos,
            normal: [0.0, 0.0, 1.0],
            color: [0.5, 0.5, 0.5],
        };
        let tri = |x: f32| {
            vec![
                vertex([0.0, 0.0, 0.1]),
                vertex([x, 0.0, 0.1]),
                vertex([x, 0.1, 0.0]),
            ]
        };
        let seg = Arc::new(PipeSegment {
            full: Arc::new(tri(2.5)),
            barrel: Arc::new(tri(2.3)),
            laying_length_m: 2.5,
            barrel_end_m: 2.3,
            radius_m: 0.15,
            span_m: (0.0, 2.6),
        });
        let pipes = PipePieces {
            by_link: [(link.id, seg.clone())].into(),
            node_anchors: Default::default(),
            along_path: Default::default(),
        };
        let build = |pipes: &PipePieces| {
            Scene::build_with_pipes(
                &p,
                Layers::default(),
                &[],
                pipes,
                &mut CachePiezas::default(),
                GPU_BUDGET,
            )
        };
        let (plain, baked) = (build(&PipePieces::default()), build(&pipes));
        let axis = crate::pipe_layout::drawn_axis_local(&p, link, &Default::default());
        let pieces = lay_segments(&axis, &seg);
        assert!(pieces.len() > 4, "{}", pieces.len());
        let drawn = baked.world_triangles(LOD_FULL);
        for piece in &pieces {
            let mesh = match piece.kind {
                crate::pipe_layout::PieceKind::Full => &seg.full,
                crate::pipe_layout::PieceKind::Barrel => &seg.barrel,
            };
            let want = mesh.iter().map(|v| piece.place(v.pos)).collect::<Vec<_>>();
            let found = drawn.iter().any(|t| {
                (0..3).all(|k| (0..3).all(|i| (t[k][i] as f64 - want[k][i]).abs() < 1e-3))
            });
            assert!(found, "no instance at {:?}", want);
        }
        let static_tris = |s: &Scene| s.batches.iter().map(|b| b.mesh.index_count).sum::<u32>();
        assert!(
            static_tris(&baked) < static_tris(&plain),
            "the baked link is not drawn twice"
        );
    }

    /// With every object at full detail, the instanced scene draws the same triangles as the
    /// exported mesh (to 1 mm), so sharing prototypes changes nothing on screen.
    #[test]
    fn instancing_reproduces_the_exported_mesh() {
        let p = crate::demo_city::ciudad().unwrap();
        let scene = build(&p, GPU_BUDGET);
        let key = |t: &[[f32; 3]; 3]| -> [i64; 3] {
            [0, 1, 2].map(|k| ((t[0][k] + t[1][k] + t[2][k]) / 3.0 * 1000.0).round() as i64)
        };
        let drawn: Vec<[i64; 3]> = scene.world_triangles(LOD_FULL).iter().map(key).collect();
        let mesh = crate::gltf::triangulos_exportables(&p, true);
        assert_eq!(drawn.len(), mesh.tris.len());
        let exported: std::collections::HashSet<[i64; 3]> =
            mesh.tris.iter().map(|t| key(&t.pos)).collect();
        let within_1_mm = |c: &[i64; 3]| {
            (0..27).any(|i| {
                let d = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
                exported.contains(&[c[0] + d[0], c[1] + d[1], c[2] + d[2]])
            })
        };
        let off = drawn.iter().filter(|c| !within_1_mm(c)).count();
        assert_eq!(off, 0, "{off} triangles moved by more than 1 mm");
        assert!(scene.prototypes.len() * 4 < scene.instances.len());
    }

    #[test]
    fn distant_objects_draw_as_boxes_and_near_ones_in_full() {
        let p = crate::demo::project().unwrap();
        let n = manhole();
        let local = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_rim];
        let scene = build(&p, GPU_BUDGET);

        let (cam, vp) = camera_on(local, 12.0);
        let near = plan(&scene, &vp, px_per_metre(&cam));
        assert!(
            near.objects_per_lod[LOD_FULL] >= 1,
            "{:?}",
            near.objects_per_lod
        );

        let (cam, vp) = camera_on(local, 20_000.0);
        let far = plan(&scene, &vp, px_per_metre(&cam));
        let visible: usize = far.objects_per_lod.iter().sum();
        assert!(visible > 1);
        assert_eq!(
            far.objects_per_lod[LOD_BOX], visible,
            "{:?}",
            far.objects_per_lod
        );
    }

    #[test]
    fn objects_outside_the_view_are_culled() {
        let p = crate::demo_city::ciudad().unwrap();
        let scene = build(&p, GPU_BUDGET);
        let mut cam = Camera {
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        cam.fit(&p);
        let whole = plan(&scene, &cam.matriz(1.5, 1.0), px_per_metre(&cam));
        assert_eq!(whole.culled, 0, "the fitted view sees everything");

        cam.distance = 10.0;
        let close = plan(&scene, &cam.matriz(1.5, 1.0), px_per_metre(&cam));
        assert!(
            close.culled > scene.objects.len() / 2,
            "culled {}",
            close.culled
        );
        assert!(close.draws.len() < whole.draws.len());

        let behind = Aabb {
            min: [-1e6, -1e6, -1e6],
            max: [-1e6 + 1.0, -1e6 + 1.0, -1e6 + 1.0],
        };
        assert!(outside_frustum(&cam.matriz(1.5, 1.0), &behind));
    }

    /// The halves of a flat quad whose normals differ in the last bit share the diagonal.
    #[test]
    fn the_halves_of_a_flat_quad_share_vertices() {
        let up = [0.0, 0.0, 1.0];
        let almost_up = [0.0, f32::from_bits(1), 1.0];
        let colour = [0.5; 3];
        let (a, b, c, d) = (
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        );
        let mut builder = Builder::default();
        let quad = builder
            .add_indexed([([a, b, c], up, colour), ([a, c, d], almost_up, colour)].into_iter());
        assert_eq!(quad.vertex_count, 4);
        assert_eq!(quad.index_count, 6);
    }

    /// F20-07e: a model's prototype took the first corner's normal for the whole triangle, so a
    /// wall baked smooth was drawn in facets.
    #[test]
    fn a_model_prototype_keeps_the_normal_of_each_corner() {
        let normals = [[0.6, 0.0, 0.8], [0.0, 0.6, 0.8], [-0.6, 0.0, 0.8]];
        let pos = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let mesh: Vec<Vertice> = pos
            .into_iter()
            .zip(normals)
            .map(|(pos, normal)| Vertice {
                pos,
                normal,
                color: [0.5; 3],
            })
            .collect();
        let mut builder = Builder::default();
        builder.model_prototype(&mesh);
        let floats: Vec<f32> = builder
            .vertices
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        let uploaded: Vec<[f32; 3]> = floats.chunks_exact(9).map(|v| [v[3], v[4], v[5]]).collect();
        assert_eq!(uploaded, normals);
    }

    #[test]
    fn a_scene_over_budget_is_trimmed_and_warns() {
        let p = crate::demo_city::ciudad().unwrap();
        let full = build(&p, GPU_BUDGET);
        assert!(full.warning.is_none(), "{:?}", full.warning);
        assert_eq!(full.gpu_bytes(), full.requested_bytes);

        let budget = full.requested_bytes / 2;
        let half = build(&p, budget);
        assert!(
            half.gpu_bytes() <= budget,
            "{} > {budget}",
            half.gpu_bytes()
        );
        let warning = half.warning.clone().expect("over budget: warning");
        assert!(warning.contains("no se dibujan"), "{warning}");
        let (cam, vp) = camera_on([0.0, 0.0, 2500.0], 5_000.0);
        let trimmed = plan(&half, &vp, px_per_metre(&cam));
        let last_index = trimmed
            .draws
            .iter()
            .map(|d| d.mesh.first_index + d.mesh.index_count)
            .max()
            .unwrap_or(0);
        assert!(last_index as usize * INDEX_BYTES <= half.indices.len());
    }

    // -----------------------------------------------------------------------------------------
    // F21-12: one rule for everything

    /// A ring of quads: a heavy model.
    fn ring_model() -> Arc<Vec<Vertice>> {
        let vertex = |a: f32, z: f32| Vertice {
            // Away from its own origin, so its box does not start where the model is placed.
            pos: [a.cos() * 3.0 + 8.0, a.sin() * 1.0 + 4.0, z + 1.0],
            normal: [0.0, 0.0, 1.0],
            color: [0.2, 0.4, 0.8],
        };
        let mut mesh = Vec::new();
        for k in 0..300 {
            let (a0, a1) = (k as f32 * 0.021, (k + 1) as f32 * 0.021);
            for (lo, hi) in [(0.0, 1.0), (1.0, 2.0)] {
                mesh.extend([
                    vertex(a0, lo),
                    vertex(a1, lo),
                    vertex(a1, hi),
                    vertex(a0, lo),
                    vertex(a1, hi),
                    vertex(a0, hi),
                ]);
            }
        }
        Arc::new(mesh)
    }

    fn scene_with_model(p: &Project, at: [f32; 3], rotation_deg: f32) -> Scene {
        let model = PlacedModel {
            position: at,
            mesh: ring_model(),
            reduced: None,
            rotation_deg,
            replaces: None,
        };
        Scene::build(
            p,
            Layers::default(),
            &[model],
            &mut CachePiezas::default(),
            GPU_BUDGET,
        )
    }

    /// A baked model goes down in detail like a parametric piece: its reduced mesh, then its own
    /// box turned with it (it used to draw its full mesh at every distance).
    #[test]
    fn a_model_goes_down_in_detail_like_a_piece() {
        let p = crate::demo::project().unwrap();
        let at = [10.0, 20.0, 2500.0];
        let scene = scene_with_model(&p, at, 30.0);
        let model = scene.objects.last().unwrap();
        let [box_tris, simple_tris, full_tris] = model.triangles;
        assert_eq!(box_tris, 12);
        assert!(simple_tris * 3 <= full_tris, "{simple_tris} of {full_tris}");
        assert!(simple_tris > box_tris);
        // The box is the model's own box (6 × 2 × 2 m), turned with it: every vertex of the
        // placed model falls inside it.
        let boxed = scene.instances[model.lods[LOD_BOX].start as usize];
        for k in 0..3 {
            let want = [6.0, 2.0, 2.0][k];
            assert!((boxed.scale[k] - want).abs() < 0.01, "{:?}", boxed.scale);
        }
        let [c, s] = boxed.rotation;
        let full = scene.instances[model.lods[LOD_FULL].start as usize];
        for t in scene.triangles_of(scene.prototypes[full.prototype as usize]) {
            for v in t {
                let w = full.apply(v);
                let d = [0, 1, 2].map(|k| w[k] - boxed.offset[k]);
                let local = [c * d[0] + s * d[1], -s * d[0] + c * d[1], d[2]];
                for (along, side) in local.iter().zip(boxed.scale) {
                    assert!(
                        *along > -0.01 && *along < side + 0.01,
                        "{w:?} outside the box"
                    );
                }
            }
        }
        let centre = model.bounds.centre().map(f64::from);
        let only_the_model = Scene {
            objects: vec![model.clone()],
            batches: Vec::new(),
            drawable_batches: 0,
            ..scene.clone()
        };
        let lod_at = |distance: f64| {
            let (cam, vp) = camera_on(centre, distance);
            let one = plan(&only_the_model, &vp, px_per_metre(&cam));
            one.objects_per_lod.iter().position(|n| *n == 1).unwrap()
        };
        assert_eq!(lod_at(15.0), LOD_FULL);
        assert_eq!(lod_at(400.0), LOD_SIMPLE);
        assert_eq!(lod_at(20_000.0), LOD_BOX);
    }

    /// Far away the static pipes are triangular prisms; near, the six-sided ones.
    #[test]
    fn far_pipe_cells_draw_coarse_and_near_ones_fine() {
        let p = crate::demo_city::ciudad().unwrap();
        let scene = build(&p, GPU_BUDGET);
        assert!(scene.batch_pipe_radius > 0.0);
        let fine: u32 = scene.batches.iter().map(|b| b.mesh.index_count).sum();
        let coarse: u32 = scene.batches.iter().map(|b| b.coarse.index_count).sum();
        let closest: u32 = scene.batches.iter().map(|b| b.near_triangles * 3).sum();
        assert!(coarse < fine, "coarse {coarse} vs fine {fine}");
        assert!(fine < closest, "fine {fine} vs near {closest}");
        let mut cam = Camera {
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        cam.fit(&p);
        let visible = |vp: &[f32; 16]| {
            scene
                .batches
                .iter()
                .filter(|b| !outside_frustum(vp, &b.bounds))
                .count()
        };
        cam.distance *= 20.0;
        let vp = cam.matriz(1.5, 1.0);
        let far = plan(&scene, &vp, px_per_metre(&cam));
        assert!(visible(&vp) > 0);
        assert_eq!(far.coarse_batches, visible(&vp));
        assert_eq!(far.near_batches, 0);
        cam.distance = 3.0;
        let vp = cam.matriz(1.5, 1.0);
        let near = plan(&scene, &vp, px_per_metre(&cam));
        assert!(
            near.coarse_batches < visible(&vp),
            "near: {}",
            near.coarse_batches
        );
        assert!(near.near_batches >= 1, "near: {}", near.near_batches);
    }

    // -----------------------------------------------------------------------------------------
    // VR-04: the near pipes of a cell, built on demand

    /// The unbaked chain seen from straight above, with a detail fine enough that every cell in
    /// view wants its near pipes.
    struct ChainFromAbove {
        scene: Scene,
        view_proj: [f32; 16],
        px_per_metre: f32,
        options: PlanOptions,
    }

    impl ChainFromAbove {
        fn new() -> ChainFromAbove {
            ChainFromAbove::of(&crate::demo_cadena::cadena().unwrap())
        }

        /// The same view of a project with the nodes of the chain.
        fn of(p: &Project) -> ChainFromAbove {
            let layers = Layers {
                terreno: false,
                ..Layers::default()
            };
            let scene = Scene::build(p, layers, &[], &mut CachePiezas::default(), GPU_BUDGET);
            let valve = p.node_by_code("VL-110").unwrap();
            let cam = Camera {
                viewport: [900.0, 600.0],
                target: [
                    valve.pos.x - p.origin.x,
                    valve.pos.y - p.origin.y,
                    valve.z_invert,
                ],
                distance: 400.0,
                elevation: 89.0,
                ..Default::default()
            };
            let options = PlanOptions {
                detail: SceneDetail {
                    triangle_budget: u64::MAX,
                    threshold_scale: 0.01,
                },
                focus: None,
            };
            ChainFromAbove {
                scene,
                view_proj: cam.matriz(1.5, 1.0),
                px_per_metre: px_per_metre(&cam),
                options,
            }
        }

        fn plan(&self, limits: NearLimits, memory: &mut LodMemory) -> DrawPlan {
            let (vp, px) = (&self.view_proj, self.px_per_metre);
            plan_within(&self.scene, vp, px, &self.options, memory, &limits)
        }

        /// Cells the plan draws pipes for, at any level.
        fn cells_with_pipes(&self, plan: &DrawPlan) -> usize {
            let from_the_scene = |b: &Batch| {
                let drawn = |mesh: MeshRange| plan.draws.iter().any(|d| d.mesh == mesh);
                drawn(b.mesh) || drawn(b.coarse)
            };
            let six_sided_or_coarse = self.scene.batches.iter().filter(|b| from_the_scene(b));
            six_sided_or_coarse.count() + plan.near_draws.len()
        }
    }

    const NO_LIMITS: NearLimits = NearLimits {
        build_per_plan: u64::MAX,
        resident: u64::MAX,
    };

    fn near_triangles(draws: &[NearDraw]) -> u64 {
        let triangles = |d: &NearDraw| u64::from(d.mesh.index_count() / 3);
        draws.iter().map(triangles).sum()
    }

    /// CA-04: a camera that comes close to many cells at once does not build all their near pipes
    /// in one plan. Each plan builds a bounded share (or one cell, if it alone is more); the cells
    /// that wait are drawn six-sided, none disappears, and the plans that follow bring them.
    #[test]
    fn ca04_a_plan_builds_a_bounded_share_of_the_near_pipes() {
        let chain = ChainFromAbove::new();
        let settled = chain.plan(NO_LIMITS, &mut LodMemory::default());
        let wanted = settled.near_draws.len();
        assert!(wanted >= 4, "{wanted} near cells");
        assert_eq!(settled.near_pending, 0);
        let share = near_triangles(&settled.near_draws) / 4;
        let a_share = NearLimits {
            build_per_plan: share,
            resident: u64::MAX,
        };
        let mut memory = LodMemory::default();
        let mut plans = vec![chain.plan(a_share, &mut memory)];
        assert!(plans[0].near_pending > 0, "one plan built them all");
        while plans[plans.len() - 1].near_pending > 0 {
            assert!(plans.len() <= wanted, "they never arrive");
            plans.push(chain.plan(a_share, &mut memory));
        }
        assert!(plans.len() >= 4, "{} plans", plans.len());
        let mut arrived: Vec<usize> = Vec::new();
        for plan in &plans {
            assert_eq!(plan.near_draws.len() + plan.near_pending, wanted);
            assert_eq!(plan.near_batches, plan.near_draws.len());
            assert_eq!(
                chain.cells_with_pipes(plan),
                chain.cells_with_pipes(&settled),
                "a cell that waits is drawn six-sided"
            );
            let new: Vec<NearDraw> = plan
                .near_draws
                .iter()
                .filter(|d| !arrived.contains(&d.cell))
                .cloned()
                .collect();
            assert!(!new.is_empty(), "every plan brings some");
            let built = near_triangles(&new);
            assert!(
                built <= share || new.len() == 1,
                "{built} triangles built in one plan, over {share}"
            );
            arrived.extend(new.iter().map(|d| d.cell));
        }
        assert_eq!(arrived.len(), wanted);
        assert_eq!(memory.near_cells(), wanted);
        let last = &plans[plans.len() - 1];
        assert_eq!(last.triangles, settled.triangles);
    }

    /// CA-04: the near pipes kept at once are bounded. Past the bound the cells that matter least
    /// stay six-sided (the plan counts them as lowered), the cell at the pivot keeps its near
    /// pipes, and memory holds no mesh the plan does not draw.
    #[test]
    fn ca04_the_near_pipes_kept_at_once_are_bounded() {
        let mut chain = ChainFromAbove::new();
        let free = chain.plan(NO_LIMITS, &mut LodMemory::default());
        let wanted = free.near_draws.len();
        let half = NearLimits {
            build_per_plan: u64::MAX,
            resident: near_triangles(&free.near_draws) / 2,
        };
        for pivot in [free.near_draws[0].cell, free.near_draws[wanted - 1].cell] {
            chain.options.focus = Some(Focus {
                point: chain.scene.batches[pivot].bounds.centre().map(f64::from),
                eye_distance: 400.0,
            });
            let mut memory = LodMemory::default();
            // From every near mesh built to the bound: the ones over it are let go.
            chain.plan(NO_LIMITS, &mut memory);
            assert_eq!(memory.near_cells(), wanted);
            let bounded = chain.plan(half, &mut memory);
            let kept = bounded.near_draws.len();
            assert!(kept >= 1 && kept < wanted, "{kept} of {wanted}");
            assert!(near_triangles(&bounded.near_draws) <= half.resident);
            assert_eq!(bounded.lowered_by_budget, wanted - kept);
            assert_eq!(
                bounded.near_pending, 0,
                "a cell over the bound does not wait"
            );
            assert_eq!(
                memory.near_cells(),
                kept,
                "nothing is kept that is not drawn"
            );
            assert!(
                bounded.near_draws.iter().any(|d| d.cell == pivot),
                "the cell at the pivot {pivot} keeps its near pipes"
            );
            assert_eq!(
                chain.cells_with_pipes(&bounded),
                chain.cells_with_pipes(&free),
                "no cell disappears"
            );
        }
    }

    /// A memory that planned one scene does not draw its near pipes in another of the same shape.
    #[test]
    fn the_near_pipes_of_another_scene_are_not_drawn() {
        let chain = ChainFromAbove::new();
        let other = ChainFromAbove::new();
        let mut memory = LodMemory::default();
        let first = chain.plan(NO_LIMITS, &mut memory);
        let second = other.plan(NO_LIMITS, &mut memory);
        assert_eq!(first.near_draws.len(), second.near_draws.len());
        for (a, b) in first.near_draws.iter().zip(&second.near_draws) {
            assert!(
                !Arc::ptr_eq(&a.mesh, &b.mesh),
                "cell {} kept its mesh",
                a.cell
            );
        }
    }

    /// A memory that planned a scene since let go does not draw its near pipes in the scene built
    /// next: one of the same shape, which often lands where the other was.
    #[test]
    fn the_near_pipes_of_a_scene_let_go_are_not_drawn_in_the_next() {
        let chain = crate::demo_cadena::cadena().unwrap();
        let mut raised = chain.clone();
        for vertex in raised.links.iter_mut().flat_map(|l| &mut l.path) {
            vertex.z += 1.0;
        }
        let mut memory = LodMemory::default();
        for round in 0..6 {
            let view = ChainFromAbove::of(if round % 2 == 0 { &chain } else { &raised });
            let plan = view.plan(NO_LIMITS, &mut memory);
            assert!(!plan.near_draws.is_empty());
            for draw in &plan.near_draws {
                assert!(
                    *draw.mesh == view.scene.near_mesh(draw.cell),
                    "round {round}: cell {} draws the near pipes of the scene before",
                    draw.cell
                );
            }
        }
    }

    /// CA-04: the cell that matters most gets its near pipes even when they alone are more than
    /// the ones kept at once; the others stay six-sided.
    #[test]
    fn ca04_the_near_cell_that_matters_most_is_drawn_even_over_the_bound() {
        let mut chain = ChainFromAbove::new();
        let free = chain.plan(NO_LIMITS, &mut LodMemory::default());
        let wanted = free.near_draws.len();
        let pivot = free.near_draws[wanted - 1].cell;
        chain.options.focus = Some(Focus {
            point: chain.scene.batches[pivot].bounds.centre().map(f64::from),
            eye_distance: 400.0,
        });
        let first = chain.plan(NO_LIMITS, &mut LodMemory::default()).near_draws[0].cell;
        let less_than_a_cell = NearLimits {
            build_per_plan: u64::MAX,
            resident: 1,
        };
        let mut memory = LodMemory::default();
        let bounded = chain.plan(less_than_a_cell, &mut memory);
        let near: Vec<usize> = bounded.near_draws.iter().map(|d| d.cell).collect();
        assert_eq!(near, vec![first]);
        assert_eq!(bounded.lowered_by_budget, wanted - 1);
        assert_eq!(memory.near_cells(), 1);
        assert_eq!(
            chain.cells_with_pipes(&bounded),
            chain.cells_with_pipes(&free),
            "no cell disappears"
        );
    }

    fn plan_at(
        scene: &Scene,
        target: [f64; 3],
        distance: f64,
        detail: SceneDetail,
        focus: Option<[f64; 3]>,
        memory: &mut LodMemory,
    ) -> DrawPlan {
        // From straight above: models in a row are all at the same depth and size on screen.
        let cam = Camera {
            viewport: [900.0, 600.0],
            target,
            distance,
            elevation: 89.0,
            ..Default::default()
        };
        let vp = cam.matriz(1.5, 1.0);
        let options = PlanOptions {
            detail,
            focus: focus.map(|point| Focus {
                point,
                eye_distance: distance,
            }),
        };
        plan_with(scene, &vp, px_per_metre(&cam), &options, memory)
    }

    /// Five heavy models in a row, 20 m apart along X, and nothing else.
    fn row_of_models() -> Scene {
        let models: Vec<PlacedModel> = (0..5)
            .map(|i| PlacedModel {
                position: [20.0 * i as f32, 0.0, 0.0],
                mesh: ring_model(),
                reduced: None,
                rotation_deg: 0.0,
                replaces: None,
            })
            .collect();
        Scene::build(
            &Project::new("fila", "EPSG:32717"),
            Layers::default(),
            &models,
            &mut CachePiezas::default(),
            GPU_BUDGET,
        )
    }

    /// Under a tight budget the model at the pivot keeps its full level and the others wait at a
    /// lower one; none disappears, and the drawn triangles stay within the budget. Moving the
    /// pivot moves the detail.
    #[test]
    fn the_budget_gives_the_detail_to_the_pivot_first() {
        let scene = row_of_models();
        let centre = |i: usize| scene.objects[i].bounds.centre().map(f64::from);
        let target = centre(2);
        let free = plan_at(
            &scene,
            target,
            100.0,
            SceneDetail::REFERENCE,
            None,
            &mut LodMemory::default(),
        );
        assert_eq!(
            free.objects_per_lod,
            [0, 0, 5],
            "close enough for all in full"
        );
        let [boxes, _, full] = scene.objects[0].triangles;
        let budget = 5 * boxes + (full - boxes) + 10;
        let tight = SceneDetail {
            triangle_budget: budget,
            threshold_scale: 1.0,
        };
        for pivot in [0, 4] {
            let mut memory = LodMemory::default();
            let limited = plan_at(
                &scene,
                target,
                100.0,
                tight,
                Some(centre(pivot)),
                &mut memory,
            );
            assert_eq!(limited.objects_per_lod.iter().sum::<usize>(), 5);
            assert!(
                limited.triangles <= budget,
                "{} > {budget}",
                limited.triangles
            );
            assert_eq!(limited.lowered_by_budget, 4);
            assert_eq!(memory.objects[pivot], Some(LOD_FULL), "pivot {pivot}");
            assert_eq!(limited.objects_per_lod[LOD_FULL], 1);
        }
        let nothing = SceneDetail {
            triangle_budget: 0,
            threshold_scale: 1.0,
        };
        let starved = plan_at(
            &scene,
            target,
            100.0,
            nothing,
            None,
            &mut LodMemory::default(),
        );
        assert_eq!(
            starved.objects_per_lod,
            [5, 0, 0],
            "with no budget every object is still drawn, as its box"
        );
    }

    /// A coarser detail (the controller lowered it) draws fewer triangles at the same camera and
    /// never fewer objects.
    #[test]
    fn a_coarser_detail_draws_less_but_everything() {
        let scene = row_of_models();
        let target = [43.0, 1.0, 1.0];
        let at = |detail| {
            plan_at(
                &scene,
                target,
                120.0,
                detail,
                None,
                &mut LodMemory::default(),
            )
        };
        let coarse = at(SceneDetail::of_level(100_000, 4.0));
        let reference = at(SceneDetail::of_level(1_000_000, 1.5));
        let fine = at(SceneDetail::of_level(2_000_000, 1.0));
        assert!(coarse.triangles < reference.triangles);
        assert!(reference.triangles <= fine.triangles);
        for p in [&coarse, &reference, &fine] {
            assert_eq!(p.objects_per_lod.iter().sum::<usize>(), 5);
        }
        assert!(coarse.objects_per_lod[LOD_FULL] < fine.objects_per_lod[LOD_FULL]);
    }

    /// With memory, a camera that moves back and forth across a threshold keeps the levels; a
    /// fresh plan at each position would switch them.
    #[test]
    fn hysteresis_holds_the_level_across_a_threshold() {
        let p = crate::demo::project().unwrap();
        let scene = build(&p, GPU_BUDGET);
        let n = manhole();
        let pivot = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_rim];
        let at_pivot = |plan_memory: &LodMemory| {
            let i = scene
                .objects
                .iter()
                .position(|o| {
                    (0..2).all(|k| {
                        o.bounds.min[k] <= pivot[k] as f32 && pivot[k] as f32 <= o.bounds.max[k]
                    })
                })
                .unwrap();
            plan_memory.objects[i]
        };
        let fresh = |distance| {
            let mut m = LodMemory::default();
            plan_at(
                &scene,
                pivot,
                distance,
                SceneDetail::REFERENCE,
                None,
                &mut m,
            );
            at_pivot(&m)
        };
        // Find a distance where the manhole changes level, and step 5 % either side of it.
        let switch = (100..2000)
            .map(|d| d as f64 * 0.1)
            .find(|d| fresh(*d) != fresh(d + 0.1))
            .expect("a threshold");
        let (near, far) = (switch * 0.95, switch * 1.05);
        assert_ne!(fresh(near), fresh(far), "the threshold is between them");
        let mut memory = LodMemory::default();
        plan_at(
            &scene,
            pivot,
            near,
            SceneDetail::REFERENCE,
            None,
            &mut memory,
        );
        let held = at_pivot(&memory);
        for _ in 0..10 {
            for d in [far, near] {
                plan_at(&scene, pivot, d, SceneDetail::REFERENCE, None, &mut memory);
                assert_eq!(at_pivot(&memory), held, "at {d:.1} m");
            }
        }
    }
}
