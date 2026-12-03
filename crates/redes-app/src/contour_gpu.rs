//! The contour lines of the 3D pass (F21-02), per terrain tile.
//!
//! The pass draws the contours of each terrain tile it draws: a tile's lines are traced on a
//! worker thread (`redes_core::terrain_contours`, kept in memory in the set), turned into one
//! buffer of segments with the index lines first, and kept on the GPU in an LRU under its own
//! budget, as the terrain tiles are. A far tile draws only its index lines.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use redes_core::model::Project;
use redes_core::terrain_contours::{self, ContourSet, ContourSettings, SEGMENT_BYTES};
use redes_core::terrain_lod::LodView;
use redes_core::terrain_smoothing;
use redes_core::terrain_tiles::TileResidency;

use crate::terrain_gpu::Streaming;

/// GPU bytes the contours may keep: a far view of 5 M points takes a few megabytes.
const CONTOUR_BUDGET: u64 = 48 * 1024 * 1024;
/// Tiles uploaded per frame while streaming.
const UPLOADS_PER_FRAME: usize = 8;

struct GpuContours {
    segments: wgpu::Buffer,
    index: u32,
    intermediate: u32,
}

/// What a frame draws of one tile: its buffer and whether the intermediate lines show.
struct Drawn {
    node: u32,
    intermediate: bool,
}

/// The contours of one set (one surface, one interval) with one choice of index lines.
pub struct ContourTiles {
    set: Arc<ContourSet>,
    settings: ContourSettings,
    /// «Vista suavizada» (F21-05): the lines, traced on the surveyed TIN, rise as far as the
    /// smoothed ground may, so it never hides them.
    smoothing: bool,
    project: Arc<Project>,
    residency: TileResidency,
    buffers: HashMap<u32, GpuContours>,
    request: Sender<u32>,
    traced: Receiver<u32>,
    in_flight: HashSet<u32>,
    frame: u64,
    drawn: Vec<Drawn>,
    /// Tiles reached the GPU this frame: the labels may have new lines to sit on.
    pub uploaded: bool,
}

fn spawn_tracer(set: Arc<ContourSet>, project: Arc<Project>) -> (Sender<u32>, Receiver<u32>) {
    let (request, requests) = std::sync::mpsc::channel::<u32>();
    let (done, traced) = std::sync::mpsc::channel::<u32>();
    std::thread::spawn(move || {
        for node in requests {
            let Some(t) = project.terrain.as_ref() else {
                break;
            };
            if set.tile(t, node).is_some() && done.send(node).is_err() {
                break;
            }
        }
    });
    (request, traced)
}

impl ContourTiles {
    pub fn new(
        set: Arc<ContourSet>,
        settings: ContourSettings,
        smoothing: bool,
        project: Arc<Project>,
    ) -> Self {
        let (request, traced) = spawn_tracer(Arc::clone(&set), Arc::clone(&project));
        ContourTiles {
            set,
            settings,
            smoothing,
            project,
            residency: TileResidency::new(CONTOUR_BUDGET),
            buffers: HashMap::new(),
            request,
            traced,
            in_flight: HashSet::new(),
            frame: 0,
            drawn: Vec::new(),
            uploaded: false,
        }
    }

    /// Made for this set, these index lines and this smoothing.
    pub fn matches(
        &self,
        set: &Arc<ContourSet>,
        settings: &ContourSettings,
        smoothing: bool,
    ) -> bool {
        Arc::ptr_eq(&self.set, set)
            && self.settings.index_every == settings.index_every
            && self.smoothing == smoothing
    }

    /// Brings the contours of the terrain tiles drawn this frame to the GPU: traced on the
    /// worker (or here, for a capture) and uploaded a few per frame.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        terrain_tiles: &[u32],
        view: &LodView,
        streaming: Streaming,
    ) {
        self.frame += 1;
        self.uploaded = false;
        self.in_flight.retain(|n| self.set.ready(*n).is_none());
        let _ = self.traced.try_iter().count();
        let project = Arc::clone(&self.project);
        let Some(t) = project.terrain.as_ref() else {
            return;
        };
        let Some(pyramid) = t.pyramid() else {
            return;
        };
        let mut uploads = 0;
        for &node in terrain_tiles {
            self.residency.touch(node, self.frame);
            if self.buffers.contains_key(&node) {
                continue;
            }
            let tile = match streaming {
                Streaming::Immediate => self.set.tile(t, node),
                Streaming::Spread => self.set.ready(node),
            };
            match tile {
                Some(tile) if uploads < UPLOADS_PER_FRAME || streaming == Streaming::Immediate => {
                    let lift = pyramid.nodes()[node as usize].geometric_error
                        + if self.smoothing {
                            terrain_smoothing::smoothing_lift(t, pyramid, node)
                        } else {
                            0.0
                        };
                    let (bytes, index, intermediate) = terrain_contours::gpu_segments(
                        &tile,
                        &self.settings,
                        self.project.origin,
                        lift,
                    );
                    self.upload(device, queue, node, bytes, index, intermediate);
                    uploads += 1;
                }
                Some(_) => {}
                None => {
                    if self.in_flight.insert(node) && self.request.send(node).is_err() {
                        self.in_flight.remove(&node);
                    }
                }
            }
        }
        self.uploaded = uploads > 0;
        self.drawn = terrain_tiles
            .iter()
            .filter(|n| self.buffers.contains_key(n))
            .map(|&node| Drawn {
                node,
                intermediate: terrain_contours::shows_intermediate(
                    pyramid.nodes()[node as usize].bounds.distance_to(view.eye),
                    view.pixels_per_radian,
                    self.settings.interval_m,
                ),
            })
            .collect();
    }

    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        node: u32,
        bytes: Vec<u8>,
        index: u32,
        intermediate: u32,
    ) {
        let Some(evicted) = self
            .residency
            .admit(node, bytes.len().max(4) as u64, self.frame)
        else {
            return;
        };
        for n in evicted {
            self.buffers.remove(&n);
        }
        let segments = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("redes-curvas"),
            size: (bytes.len() as u64).max(SEGMENT_BYTES as u64),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&segments, 0, &bytes);
        self.buffers.insert(
            node,
            GpuContours {
                segments,
                index,
                intermediate,
            },
        );
    }

    /// Draws the lines `prepare` chose, with the contour pipeline already set: six vertices of a
    /// quad per segment.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        for d in &self.drawn {
            let b = &self.buffers[&d.node];
            let count = b.index + if d.intermediate { b.intermediate } else { 0 };
            if count == 0 {
                continue;
            }
            pass.set_vertex_buffer(0, b.segments.slice(..));
            pass.draw(0..6, 0..count);
        }
    }

    /// Lines still being traced for tiles on screen.
    pub fn busy(&self) -> bool {
        !self.in_flight.is_empty()
    }

    /// Segments the last frame drew.
    pub fn drawn_segments(&self) -> u64 {
        self.drawn
            .iter()
            .map(|d| {
                let b = &self.buffers[&d.node];
                u64::from(b.index + if d.intermediate { b.intermediate } else { 0 })
            })
            .sum()
    }

    pub fn resident_bytes(&self) -> u64 {
        self.residency.used()
    }
}
