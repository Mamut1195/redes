//! The orthophoto on the GPU (F21-03): the tiles the camera needs, in an atlas of slots, and an
//! index that tells each fragment of the terrain which slot and level draw its place.
//!
//! The photo never goes whole to the device nor to RAM: a worker reads the tiles from their file
//! (`redes_core::ortho_file`) as the selection of `redes_core::ortho_lod` asks for them, coarser
//! first and nearest the pivot first, a few per frame. Until a tile arrives its nearest resident
//! ancestor draws its place (the root stays pinned), so nothing goes blank or pops. When the slots
//! are full the least recently drawn tile leaves.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use redes_core::api;
use redes_core::api::ortofoto::{
    OrthoStore, PhotoSettings, PhotoTile, PhotoView, SLOT_PX, TileHeights, halve,
};
use redes_core::api::terreno::Terrain;

use crate::terrain_gpu::Streaming;

/// Tiles uploaded per frame while streaming: 6 × 371 KB, like the terrain's cap in bytes.
const UPLOADS_PER_FRAME: usize = 6;
/// Tiles asked of the workers at once.
const MAX_IN_FLIGHT: usize = 12;
const WORKERS: usize = 2;
const MIP_LEVELS: u32 = 3;

/// The photo's uniform: where it lies (project-local west and north, pixels per metre), the
/// index's size and levels, and how it mixes over the terrain.
pub const PHOTO_UNIFORM_FLOATS: usize = 12;

type Mips = Vec<Vec<u8>>;

/// Which terrain the heights were taken from: a terrain edit bumps its version, another terrain
/// has other sizes or another box.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TerrainKey {
    version: u32,
    points: usize,
    triangles: usize,
    bbox: [f64; 4],
}

impl TerrainKey {
    fn of(t: &Terrain) -> TerrainKey {
        TerrainKey {
            version: t.version,
            points: t.points.len(),
            triangles: t.tris.len(),
            bbox: [t.bbox.xmin, t.bbox.ymin, t.bbox.xmax, t.bbox.ymax],
        }
    }
}

/// A tile read and reduced to its three mips, or why it could not be.
type Arrival = (PhotoTile, Result<Option<Mips>, String>);

pub struct PhotoTiles {
    store: Arc<OrthoStore>,
    key: String,
    atlas: wgpu::Texture,
    index: wgpu::Texture,
    uniform: wgpu::Buffer,
    pub bind: wgpu::BindGroup,
    slots: usize,
    /// Tile → (slot, frame it was last drawn).
    resident: HashMap<PhotoTile, (u16, u64)>,
    free: Vec<u16>,
    frame: u64,
    refined: HashSet<PhotoTile>,
    requests: Option<Sender<PhotoTile>>,
    arrivals: Receiver<Arrival>,
    in_flight: HashSet<PhotoTile>,
    ready: Vec<(PhotoTile, Mips)>,
    /// Tiles whose read failed: their ancestors draw them; not asked again.
    failed: HashSet<PhotoTile>,
    cells: Vec<u32>,
    /// The ground's heights under each tile and the terrain they were taken from.
    heights: Option<(TerrainKey, Arc<TileHeights>)>,
    /// Selected tiles still drawn by a coarser one, last frame.
    pub stand_ins: usize,
    pub selected: usize,
    missing: usize,
    pub uploaded_total: u64,
    pub read_errors: Vec<String>,
}

/// The group-1 layout of the terrain pipelines: atlas, index, sampler and the photo's uniform.
pub fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let fragment = wgpu::ShaderStages::FRAGMENT;
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("redes-3d-ortofoto-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: fragment,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: fragment,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: fragment,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: fragment,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

fn atlas_texture(device: &wgpu::Device, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("redes-3d-ortofoto-atlas"),
        size: wgpu::Extent3d {
            width: SLOT_PX,
            height: SLOT_PX,
            depth_or_array_layers: layers.max(1),
        },
        mip_level_count: MIP_LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn index_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("redes-3d-ortofoto-indice"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn photo_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("redes-3d-ortofoto"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    })
}

fn uniform_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("redes-3d-ortofoto-uniforme"),
        size: (4 * PHOTO_UNIFORM_FLOATS) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    atlas: &wgpu::Texture,
    index: &wgpu::Texture,
    uniform: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let atlas_view = atlas.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let index_view = index.create_view(&Default::default());
    let sampler = photo_sampler(device);
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("redes-3d-ortofoto"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&atlas_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&index_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: uniform.as_entire_binding(),
            },
        ],
    })
}

/// The bind group of a terrain without photo: a slot and a cell of nothing, and `on = 0`.
pub fn no_photo(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::BindGroup {
    let atlas = atlas_texture(device, 1);
    let index = index_texture(device, 1, 1);
    let uniform = uniform_buffer(device);
    queue.write_buffer(&uniform, 0, &[0u8; 4 * PHOTO_UNIFORM_FLOATS]);
    bind_group(device, layout, &atlas, &index, &uniform)
}

/// The three mips of a tile as the atlas takes them.
fn mips_of(tile: redes_core::api::ortofoto::RgbaImage) -> Mips {
    let half = halve(&tile);
    let quarter = halve(&half);
    vec![tile.into_raw(), half.into_raw(), quarter.into_raw()]
}

fn spawn_readers(store: Arc<OrthoStore>) -> (Sender<PhotoTile>, Receiver<Arrival>) {
    let (request, requests) = channel::<PhotoTile>();
    let (send, arrivals) = channel::<Arrival>();
    let requests = Arc::new(Mutex::new(requests));
    for _ in 0..WORKERS {
        let (store, requests, send) = (Arc::clone(&store), Arc::clone(&requests), send.clone());
        let spawned = std::thread::Builder::new()
            .name("redes-ortofoto".into())
            .spawn(move || {
                loop {
                    let next = requests.lock().ok().and_then(|r| r.recv().ok());
                    let Some(t) = next else {
                        return;
                    };
                    let read = store
                        .read_tile(t)
                        .map(|o| o.map(mips_of))
                        .map_err(|e| e.to_string());
                    if send.send((t, read)).is_err() {
                        return;
                    }
                }
            });
        if spawned.is_err() {
            break;
        }
    }
    (request, arrivals)
}

impl PhotoTiles {
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        store: Arc<OrthoStore>,
        key: &str,
    ) -> PhotoTiles {
        let limits = device.limits();
        let slots =
            api::ortofoto::photo_slots(limits.max_buffer_size, limits.max_texture_array_layers)
                .min(u16::MAX as usize);
        let (cx, cy) = api::ortofoto::index_size(&store.index);
        let atlas = atlas_texture(device, slots as u32);
        let index = index_texture(device, cx, cy);
        let uniform = uniform_buffer(device);
        let bind = bind_group(device, layout, &atlas, &index, &uniform);
        let (requests, arrivals) = spawn_readers(Arc::clone(&store));
        PhotoTiles {
            store,
            key: key.to_string(),
            atlas,
            index,
            uniform,
            bind,
            slots,
            resident: HashMap::new(),
            free: (0..slots as u16).rev().collect(),
            frame: 0,
            refined: HashSet::new(),
            requests: Some(requests),
            arrivals,
            in_flight: HashSet::new(),
            ready: Vec::new(),
            failed: HashSet::new(),
            cells: Vec::new(),
            heights: None,
            stand_ins: 0,
            selected: 0,
            missing: 0,
            uploaded_total: 0,
            read_errors: Vec::new(),
        }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    /// The ground's heights under each tile of the photo for `terrain`: taken once per terrain,
    /// one pass over its triangles.
    pub fn heights_for(&mut self, terrain: &Terrain) -> Arc<TileHeights> {
        let key = TerrainKey::of(terrain);
        if let Some((k, h)) = &self.heights
            && *k == key
        {
            return Arc::clone(h);
        }
        let heights = Arc::new(TileHeights::of_terrain(&self.store.index, terrain));
        self.heights = Some((key, Arc::clone(&heights)));
        heights
    }

    pub fn slots(&self) -> usize {
        self.slots
    }

    pub fn resident(&self) -> usize {
        self.resident.len()
    }

    /// Tiles on the GPU per level, the delivered resolution first.
    pub fn resident_by_level(&self) -> Vec<usize> {
        let mut counts = vec![0; self.store.index.levels.len()];
        for t in self.resident.keys() {
            if let Some(count) = counts.get_mut(t.level as usize) {
                *count += 1;
            }
        }
        counts
    }

    /// Bytes the atlas and the index take on the device.
    pub fn gpu_bytes(&self) -> u64 {
        let (cx, cy) = api::ortofoto::index_size(&self.store.index);
        self.slots as u64 * api::ortofoto::SLOT_BYTES + 4 * u64::from(cx) * u64::from(cy)
    }

    /// Chooses the tiles for `view`, brings the missing ones towards the GPU and writes the index
    /// and the uniform. `origin` is the project's, subtracted in `f64` before going to `f32`.
    pub fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        view: &PhotoView,
        settings: &PhotoSettings,
        origin: [f64; 2],
        streaming: Streaming,
    ) {
        self.frame += 1;
        let store = Arc::clone(&self.store);
        let index = &store.index;
        let root = index.root();
        let selection = api::ortofoto::select_photo_tiles(
            index,
            view,
            self.slots.saturating_sub(1).max(1),
            &self.refined,
        );
        self.refined = selection.refined;
        self.selected = selection.tiles.len();
        let frame = self.frame;
        // The selection keeps its slots this frame; the ancestors standing in for it keep theirs
        // over older tiles but give them up to a selected tile that arrives.
        for t in selection.tiles.iter().copied().chain([root]) {
            let mut at = index.parent(t);
            while let Some(a) = at {
                if let Some(r) = self.resident.get_mut(&a) {
                    r.1 = r.1.max(frame - 1);
                }
                at = index.parent(a);
            }
        }
        for t in selection.tiles.iter().copied().chain([root]) {
            if let Some(r) = self.resident.get_mut(&t) {
                r.1 = frame;
            }
        }
        while let Ok(arrival) = self.arrivals.try_recv() {
            self.arrive(arrival);
        }
        let mut wanted: Vec<PhotoTile> = selection
            .tiles
            .iter()
            .copied()
            .chain([root])
            .filter(|t| {
                !index.is_empty(*t) && !self.resident.contains_key(t) && !self.failed.contains(t)
            })
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        api::ortofoto::order_for_loading(index, view, &mut wanted);
        match streaming {
            Streaming::Immediate => {
                for &t in &wanted {
                    let read = self
                        .store
                        .read_tile(t)
                        .map(|o| o.map(mips_of))
                        .map_err(|e| e.to_string());
                    self.arrive((t, read));
                }
            }
            Streaming::Spread => {
                for &t in &wanted {
                    if self.in_flight.len() >= MAX_IN_FLIGHT {
                        break;
                    }
                    if self.in_flight.contains(&t) || self.ready.iter().any(|(r, _)| *r == t) {
                        continue;
                    }
                    if let Some(requests) = &self.requests
                        && requests.send(t).is_ok()
                    {
                        self.in_flight.insert(t);
                    }
                }
            }
        }
        let wanted_now: HashSet<PhotoTile> = wanted.iter().copied().collect();
        self.ready.retain(|(t, _)| wanted_now.contains(t));
        self.ready
            .sort_by_key(|(t, _)| wanted.iter().position(|w| w == t).unwrap_or(usize::MAX));
        let cap = match streaming {
            Streaming::Immediate => usize::MAX,
            Streaming::Spread => UPLOADS_PER_FRAME,
        };
        let mut uploads = 0;
        while uploads < cap && !self.ready.is_empty() {
            let Some(slot) = self.take_slot(root) else {
                break;
            };
            let (t, mips) = self.ready.remove(0);
            self.write_slot(queue, slot, &mips);
            self.resident.insert(t, (slot, frame));
            uploads += 1;
            self.uploaded_total += 1;
        }
        let resident = &self.resident;
        let (cells, stand_ins) =
            api::ortofoto::index_cells(index, &selection.tiles, |t| resident.get(&t).map(|r| r.0));
        self.stand_ins = stand_ins;
        self.missing = wanted
            .iter()
            .filter(|t| !self.resident.contains_key(t) && !self.failed.contains(t))
            .count();
        if cells != self.cells {
            let (cx, cy) = api::ortofoto::index_size(index);
            let bytes: Vec<u8> = cells.iter().flat_map(|c| c.to_le_bytes()).collect();
            queue.write_texture(
                self.index.as_image_copy(),
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * cx),
                    rows_per_image: Some(cy),
                },
                wgpu::Extent3d {
                    width: cx,
                    height: cy,
                    depth_or_array_layers: 1,
                },
            );
            self.cells = cells;
        }
        let uniform = photo_uniform(&self.store, settings, origin);
        queue.write_buffer(&self.uniform, 0, crate::gpu3d::bytemap(&uniform));
    }

    fn arrive(&mut self, (t, read): Arrival) {
        self.in_flight.remove(&t);
        match read {
            Ok(Some(mips)) => self.ready.push((t, mips)),
            Ok(None) => {
                self.failed.insert(t);
            }
            Err(e) => {
                if self.read_errors.len() < 8 {
                    self.read_errors.push(e);
                }
                self.failed.insert(t);
            }
        }
    }

    /// A free slot, or the one of the tile drawn longest ago (never the root nor one drawn this
    /// frame).
    fn take_slot(&mut self, root: PhotoTile) -> Option<u16> {
        if let Some(s) = self.free.pop() {
            return Some(s);
        }
        let frame = self.frame;
        let (&oldest, &(slot, _)) = self
            .resident
            .iter()
            .filter(|(t, (_, used))| **t != root && *used < frame)
            .min_by_key(|(t, (_, used))| (*used, **t))?;
        self.resident.remove(&oldest);
        Some(slot)
    }

    fn write_slot(&self, queue: &wgpu::Queue, slot: u16, mips: &Mips) {
        for (level, data) in mips.iter().enumerate() {
            let side = SLOT_PX >> level;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.atlas,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: u32::from(slot),
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * side),
                    rows_per_image: Some(side),
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// Tiles the selection wants that are not on the GPU yet: frames keep coming. The selection
    /// fits in the slots with the root, so every wanted tile finds one.
    pub fn busy(&self) -> bool {
        !self.in_flight.is_empty() || !self.ready.is_empty() || self.missing > 0
    }
}

impl Drop for PhotoTiles {
    fn drop(&mut self) {
        self.requests = None;
    }
}

/// The numbers the shader's `Photo` uniform reads.
pub fn photo_uniform(
    store: &OrthoStore,
    settings: &PhotoSettings,
    origin: [f64; 2],
) -> [f32; PHOTO_UNIFORM_FLOATS] {
    let p = store.index.placement;
    let (cx, cy) = api::ortofoto::index_size(&store.index);
    [
        (p.west - origin[0]) as f32,
        (p.north - origin[1]) as f32,
        (1.0 / p.px_x) as f32,
        (1.0 / p.px_y) as f32,
        cx as f32,
        cy as f32,
        store.index.levels.len() as f32,
        if settings.shown { 1.0 } else { 0.0 },
        settings.opacity as f32,
        if settings.shading { 1.0 } else { 0.0 },
        0.0,
        0.0,
    ]
}
