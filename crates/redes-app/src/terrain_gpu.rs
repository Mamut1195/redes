//! The terrain of the 3D pass as GPU tiles (F21-06 part B).
//!
//! Each frame the camera selects a cut of the terrain's pyramid; every tile of that cut is built
//! once on a worker thread (vertices, shading normals, buffers within the device limit),
//! uploaded a few per frame and kept in an LRU under a GPU budget sized from the device
//! (`redes_core::terrain_tiles`). A tile still on its way is drawn by its nearest resident
//! ancestor; the pinned root is always there. Nothing here builds the whole terrain mesh.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use redes_core::api::terreno::suavizado::SmoothedSize;
use redes_core::api::terreno::teselas::{TileChunk, TileResidency, UPLOAD_CAP};
use redes_core::api::terreno::{LodView, SelectedTile, Terrain, TerrainPyramid};
use redes_core::api::{self, Project};

/// Builds the selection the 3D pass draws for `view`: the camera's cut of the pyramid within the
/// triangle budget of the current detail (F21-11), nearest the pivot first so its missing tiles
/// stream in first (F21-12).
pub fn select(pyramid: &TerrainPyramid, view: &LodView, budget: usize) -> Vec<SelectedTile> {
    let mut selected = pyramid.select_tiles(view, budget);
    api::terreno::teselas::order_by_focus(pyramid, view, &mut selected);
    selected
}

/// How tiles reach the GPU: a few per frame from the worker (the window), or every missing one
/// built in place before the frame (a `--snap` capture and the bench's first frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Streaming {
    Spread,
    Immediate,
}

/// Requests in flight to the worker: enough to keep it busy, few enough that a camera move does
/// not leave a long queue of tiles nobody wants any more.
const MAX_IN_FLIGHT: usize = 12;

struct GpuChunk {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

type Built = (u32, Vec<TileChunk>);

/// Which of the project's surfaces a set of tiles draws (F21-07).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceRef {
    /// The reference surface, shaded with the terrain's look.
    Reference,
    /// Another surface, by name, drawn translucent in its colour.
    Named(String),
}

impl SurfaceRef {
    pub fn of<'a>(&self, p: &'a Project) -> Option<&'a Terrain> {
        match self {
            SurfaceRef::Reference => p.terrain.as_ref(),
            SurfaceRef::Named(name) => p.other_surfaces.iter().find(|t| &t.name == name),
        }
    }
}

/// What the worker needs: the project (the terrain, with its shading normals, is inside) and
/// which of its surfaces.
#[derive(Clone)]
struct Source {
    project: Arc<Project>,
    surface: SurfaceRef,
    max_buffer: u64,
}

impl Source {
    fn terrain(&self) -> Option<&Terrain> {
        self.surface.of(&self.project)
    }

    /// The buffers of a cache key: a tile as surveyed, or a leaf smoothed (F21-05; no chunks when
    /// it has nothing to smooth).
    fn build(&self, key: u32) -> Option<Vec<TileChunk>> {
        let t = self.terrain()?;
        let pyramid = t.pyramid()?;
        if api::terreno::suavizado::is_smoothed_key(key) {
            let smoothed = api::terreno::suavizado::smoothed_tile_chunks(
                t,
                pyramid,
                t.shading(),
                api::terreno::suavizado::node_of_key(key),
                self.project.origin,
                self.max_buffer,
            );
            return Some(smoothed.map(|s| s.chunks).unwrap_or_default());
        }
        let node = key;
        Some(api::terreno::teselas::tile_chunks(
            t,
            pyramid,
            t.shading(),
            node,
            self.project.origin,
            self.max_buffer,
        ))
    }

    /// Every tile of `nodes` built on all cores, in the order given: the first frame of a capture
    /// waits for all of them (F21-11, first 3D frame).
    fn build_all(&self, nodes: &[u32]) -> Vec<Built> {
        let workers = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(nodes.len().max(1));
        let per_worker = nodes.len().div_ceil(workers).max(1);
        std::thread::scope(|scope| {
            let jobs: Vec<_> = nodes
                .chunks(per_worker)
                .map(|part| {
                    scope.spawn(move || {
                        part.iter()
                            .filter_map(|&n| self.build(n).map(|c| (n, c)))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            jobs.into_iter()
                .flat_map(|job| job.join().unwrap_or_default())
                .collect()
        })
    }
}

fn spawn_worker(source: Source) -> (Sender<u32>, Receiver<Built>) {
    let (request, requests) = std::sync::mpsc::channel::<u32>();
    let (deliver, delivered) = std::sync::mpsc::channel::<Built>();
    std::thread::spawn(move || {
        for node in requests {
            let Some(chunks) = source.build(node) else {
                continue;
            };
            if deliver.send((node, chunks)).is_err() {
                break;
            }
        }
    });
    (request, delivered)
}

/// The tiles of one terrain on one device.
pub struct TerrainTiles {
    /// Identity of the terrain: its pyramid, shared by every clone of the project.
    key: usize,
    source: Source,
    parents: Vec<Option<u32>>,
    root: Option<u32>,
    residency: TileResidency,
    buffers: HashMap<u32, Vec<GpuChunk>>,
    request: Sender<u32>,
    delivered: Receiver<Built>,
    in_flight: HashSet<u32>,
    ready: VecDeque<Built>,
    frame: u64,
    /// Tiles drawn by the last frame (pyramid nodes), their cache keys (a smoothed leaf has its
    /// own) and their triangles.
    drawn: Vec<u32>,
    drawn_keys: Vec<u32>,
    drawn_triangles: u64,
    /// «Vista suavizada» (F21-05): the triangle budget the smoothed leaves must fit in; `None`: off.
    smoothing_budget: Option<usize>,
    /// What each leaf's smoothed mesh turned out to be, once built.
    smoothed_sizes: HashMap<u32, SmoothedSize>,
    /// The last frame drew a stand-in or left a selected tile out: more frames are needed.
    incomplete: bool,
    pub z_min: f32,
    pub z_span: f32,
}

/// The identity of one of a project's surfaces for the tile cache, once its pyramid is there.
pub fn surface_key(project: &Project, surface: &SurfaceRef) -> Option<usize> {
    let pyramid = surface.of(project)?.pyramid()?;
    Some(pyramid as *const TerrainPyramid as usize)
}

impl TerrainTiles {
    /// Tiles for one surface of `project` (which has its pyramid) on a device whose buffers may
    /// take `max_buffer` bytes, kept within `cache_budget` bytes.
    pub fn new(
        project: Arc<Project>,
        surface: SurfaceRef,
        max_buffer: u64,
        cache_budget: u64,
    ) -> Option<TerrainTiles> {
        let key = surface_key(&project, &surface)?;
        let t = surface.of(&project)?;
        let pyramid = t.pyramid()?;
        let root = pyramid.root();
        let (z_min, z_max) = root
            .map(|r| {
                let b = pyramid.nodes()[r as usize].bounds;
                (b.min[2], b.max[2])
            })
            .unwrap_or((0.0, 1.0));
        let mut residency = TileResidency::new(cache_budget);
        if let Some(r) = root {
            residency.pin(r);
        }
        let parents = api::terreno::teselas::parents(pyramid);
        let source = Source {
            project,
            surface,
            max_buffer,
        };
        let (request, delivered) = spawn_worker(source.clone());
        Some(TerrainTiles {
            key,
            source,
            parents,
            root,
            residency,
            buffers: HashMap::new(),
            request,
            delivered,
            in_flight: HashSet::new(),
            ready: VecDeque::new(),
            frame: 0,
            drawn: Vec::new(),
            drawn_keys: Vec::new(),
            drawn_triangles: 0,
            smoothing_budget: None,
            smoothed_sizes: HashMap::new(),
            incomplete: false,
            z_min: z_min as f32,
            z_span: (z_max - z_min).max(1e-3) as f32,
        })
    }

    pub fn key(&self) -> usize {
        self.key
    }

    /// Another share of the GPU budget (a surface shown or hidden, F21-07): what no longer fits
    /// leaves the device.
    pub fn set_cache_budget(&mut self, budget: u64) {
        if budget == self.residency.budget() {
            return;
        }
        for node in self.residency.set_budget(budget) {
            self.buffers.remove(&node);
        }
    }

    /// A clone of the project (an edit) shares the terrain: the worker moves to it so the old
    /// project is not kept alive; the tiles stay.
    pub fn follow(&mut self, project: &Arc<Project>) {
        if Arc::ptr_eq(&self.source.project, project) {
            return;
        }
        self.source.project = Arc::clone(project);
        let (request, delivered) = spawn_worker(self.source.clone());
        self.request = request;
        self.delivered = delivered;
        self.in_flight.clear();
    }

    /// «Vista suavizada» (F21-05): the near leaves go smoothed while the selection stays within
    /// `budget` triangles; `None` draws every tile as surveyed.
    pub fn set_smoothing(&mut self, budget: Option<usize>) {
        self.smoothing_budget = budget;
    }

    /// The selection with the leaves this frame wants smoothed (as their own cache keys).
    fn with_smoothing(&self, selected: &[SelectedTile]) -> Vec<SelectedTile> {
        let (Some(budget), Some(pyramid)) = (
            self.smoothing_budget,
            self.source.terrain().and_then(|t| t.pyramid()),
        ) else {
            return selected.to_vec();
        };
        let size = |n: u32| {
            self.smoothed_sizes
                .get(&n)
                .copied()
                .unwrap_or(SmoothedSize::Unknown)
        };
        api::terreno::suavizado::choose_smoothed(pyramid, selected, size, budget)
    }

    /// Notes what a smoothed leaf turned out to be; `false` when it has nothing to upload.
    fn learn(&mut self, key: u32, chunks: &[TileChunk]) -> bool {
        if !api::terreno::suavizado::is_smoothed_key(key) {
            return true;
        }
        let size = if chunks.is_empty() {
            SmoothedSize::NothingToSmooth
        } else {
            SmoothedSize::Triangles(chunks.iter().map(|c| c.index_count() as usize / 3).sum())
        };
        self.smoothed_sizes
            .insert(api::terreno::suavizado::node_of_key(key), size);
        !chunks.is_empty()
    }

    /// Brings the selected tiles towards the GPU and decides what this frame draws.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        selected: &[SelectedTile],
        streaming: Streaming,
    ) {
        self.frame += 1;
        let frame = self.frame;
        let delivered: Vec<Built> = self.delivered.try_iter().collect();
        for (key, chunks) in delivered {
            if self.learn(key, &chunks) {
                self.ready.push_back((key, chunks));
            } else {
                self.in_flight.remove(&key);
            }
        }
        let mut wanted = self.with_smoothing(selected);
        for s in &wanted {
            self.residency.touch(s.node, frame);
        }
        let missing: Vec<u32> = self
            .root
            .into_iter()
            .chain(wanted.iter().map(|s| s.node))
            .filter(|n| !self.residency.contains(*n))
            .collect();
        match streaming {
            Streaming::Immediate => {
                for (key, chunks) in self.source.build_all(&missing) {
                    if self.learn(key, &chunks) {
                        self.upload(device, queue, key, chunks, frame);
                    }
                }
                wanted = self.with_smoothing(selected);
            }
            Streaming::Spread => {
                for key in missing {
                    if self.in_flight.len() >= MAX_IN_FLIGHT {
                        break;
                    }
                    let waiting = self.ready.iter().any(|(n, _)| *n == key);
                    if !waiting && self.in_flight.insert(key) && self.request.send(key).is_err() {
                        self.in_flight.remove(&key);
                    }
                }
                let sizes: Vec<u64> = self
                    .ready
                    .iter()
                    .map(|(_, c)| api::terreno::teselas::chunks_bytes(c))
                    .collect();
                for _ in 0..api::terreno::teselas::uploads_this_frame(&sizes, UPLOAD_CAP) {
                    let Some((key, chunks)) = self.ready.pop_front() else {
                        break;
                    };
                    self.in_flight.remove(&key);
                    self.upload(device, queue, key, chunks, frame);
                }
            }
        }
        self.choose_drawn(selected, &wanted);
    }

    /// What this frame draws: each wanted tile if it is on the GPU; a smoothed leaf still on its
    /// way is drawn as surveyed, and a tile still on its way by its nearest resident ancestor.
    fn choose_drawn(&mut self, selected: &[SelectedTile], wanted: &[SelectedTile]) {
        let smoothed_here: HashSet<u32> = wanted
            .iter()
            .map(|s| s.node)
            .filter(|&k| {
                api::terreno::suavizado::is_smoothed_key(k) && self.buffers.contains_key(&k)
            })
            .map(api::terreno::suavizado::node_of_key)
            .collect();
        let resident = |n: u32| smoothed_here.contains(&n) || self.buffers.contains_key(&n);
        self.drawn = api::terreno::teselas::tiles_to_draw(selected, resident, &self.parents);
        self.drawn_keys = self
            .drawn
            .iter()
            .map(|&n| {
                if smoothed_here.contains(&n) {
                    api::terreno::suavizado::smoothed_key(n)
                } else {
                    n
                }
            })
            .collect();
        let selected_set: HashSet<u32> = selected.iter().map(|s| s.node).collect();
        let smoothing_on_its_way = wanted.iter().any(|s| {
            api::terreno::suavizado::is_smoothed_key(s.node) && !self.buffers.contains_key(&s.node)
        });
        self.incomplete = self.drawn.len() != selected.len()
            || self.drawn.iter().any(|n| !selected_set.contains(n))
            || smoothing_on_its_way;
        self.drawn_triangles = self
            .drawn_keys
            .iter()
            .flat_map(|n| &self.buffers[n])
            .map(|c| u64::from(c.index_count / 3))
            .sum();
    }
    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        node: u32,
        chunks: Vec<TileChunk>,
        frame: u64,
    ) {
        let bytes = api::terreno::teselas::chunks_bytes(&chunks);
        let Some(evicted) = self.residency.admit(node, bytes, frame) else {
            return;
        };
        for n in evicted {
            self.buffers.remove(&n);
        }
        let buffer = |label: &str, data: &[u8], usage: wgpu::BufferUsages| {
            let b = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (data.len() as u64).max(4),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&b, 0, data);
            b
        };
        let gpu = chunks
            .iter()
            .map(|c| GpuChunk {
                vertices: buffer(
                    "redes-terreno-vertices",
                    &c.vertices,
                    wgpu::BufferUsages::VERTEX,
                ),
                indices: buffer(
                    "redes-terreno-indices",
                    &c.indices,
                    wgpu::BufferUsages::INDEX,
                ),
                index_count: c.index_count(),
            })
            .collect();
        self.buffers.insert(node, gpu);
    }

    /// Draws the tiles `prepare` chose, with the terrain pipeline already set.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_nodes(pass, |_| true);
    }

    /// Draws the chosen tiles whose plan meets the box `lo`..`hi` (project-local metres): the
    /// works window's second pass touches only the ground around the works.
    pub fn draw_overlapping(&self, pass: &mut wgpu::RenderPass<'_>, lo: [f64; 2], hi: [f64; 2]) {
        let Some(pyramid) = self.source.terrain().and_then(|t| t.pyramid()) else {
            return;
        };
        let o = self.source.project.origin;
        let (lo, hi) = ([lo[0] + o.x, lo[1] + o.y], [hi[0] + o.x, hi[1] + o.y]);
        self.draw_nodes(pass, |key| {
            let b = pyramid.nodes()[api::terreno::suavizado::node_of_key(key) as usize].bounds;
            b.min[0] <= hi[0] && b.max[0] >= lo[0] && b.min[1] <= hi[1] && b.max[1] >= lo[1]
        });
    }

    fn draw_nodes(&self, pass: &mut wgpu::RenderPass<'_>, wanted: impl Fn(u32) -> bool) {
        for n in self.drawn_keys.iter().filter(|n| wanted(**n)) {
            for c in &self.buffers[n] {
                pass.set_vertex_buffer(0, c.vertices.slice(..));
                pass.set_index_buffer(c.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..c.index_count, 0, 0..1);
            }
        }
    }

    /// More frames are needed: tiles on their way or a stand-in drawn.
    pub fn busy(&self) -> bool {
        self.incomplete || !self.in_flight.is_empty() || !self.ready.is_empty()
    }

    pub fn drawn_triangles(&self) -> u64 {
        self.drawn_triangles
    }

    pub fn drawn_tiles(&self) -> usize {
        self.drawn.len()
    }

    /// Smoothed leaves the last frame drew (F21-05).
    pub fn drawn_smoothed(&self) -> usize {
        self.drawn_keys
            .iter()
            .filter(|&&k| api::terreno::suavizado::is_smoothed_key(k))
            .count()
    }

    /// The tiles the last frame drew (stand-ins included): the contours follow them.
    pub fn drawn(&self) -> &[u32] {
        &self.drawn
    }

    /// GPU bytes of the resident tiles (never above the budget).
    pub fn resident_bytes(&self) -> u64 {
        self.residency.used()
    }

    pub fn budget_bytes(&self) -> u64 {
        self.residency.budget()
    }

    /// Bytes of the largest buffer created.
    pub fn largest_buffer(&self) -> u64 {
        self.buffers
            .values()
            .flatten()
            .map(|c| c.vertices.size().max(c.indices.size()))
            .max()
            .unwrap_or(0)
    }
}
