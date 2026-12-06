//! The surfaces other than the reference in the 3D pass (F21-07): each one's own tiles from its
//! pyramid, drawn translucent in its colour over the ground and the network. Only the visible ones
//! are on the GPU, and all the visible surfaces share the triangle budget and the GPU budget one
//! surface has (`terrain_tiles::split_budget`): a second surface does not double the memory.

use std::sync::Arc;

use redes_core::api::Project;
use redes_core::api::terreno::LodView;

use crate::gpu3d::{bytemap, terrain_vertex_layout};
use crate::terrain_gpu::{self, Streaming, SurfaceRef, TerrainTiles};

/// A visible surface other than the reference, as the app asks the pass to draw it.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceDraw {
    pub name: String,
    /// Linear RGB: `redes_core::api::terreno::surface_colour` of its place.
    pub colour: [f32; 3],
}

/// One such surface on the device.
pub(crate) struct SurfaceTiles {
    name: String,
    colour: [f32; 3],
    tiles: TerrainTiles,
    bind: wgpu::BindGroup,
}

impl SurfaceTiles {
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(1, &self.bind, &[]);
        self.tiles.draw(pass);
    }

    pub fn tiles(&self) -> &TerrainTiles {
        &self.tiles
    }
}

/// The surface's group: its colour and opacity.
pub(crate) fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("redes-3d-superficie-bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// Translucent over what is drawn, without writing depth: the ground and the pipes under the
/// surface show through it.
pub(crate) fn pipeline(
    device: &wgpu::Device,
    main_layout: &wgpu::BindGroupLayout,
    surface_layout: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("redes-3d-superficie-layout"),
        bind_group_layouts: &[Some(main_layout), Some(surface_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("redes-3d-superficie"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_terrain"),
            compilation_options: Default::default(),
            buffers: &[Some(terrain_vertex_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_surface"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            // Where a surface lies on the ground (outside what the project changes) its tiles and
            // the ground's are of other levels: pulled a little towards the eye it is not lost
            // in patches under the ground.
            bias: wgpu::DepthBiasState {
                constant: -64,
                slope_scale: -2.0,
                clamp: 0.0,
            },
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn colour_bind(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    colour: [f32; 3],
) -> wgpu::BindGroup {
    let numbers = [
        colour[0],
        colour[1],
        colour[2],
        redes_core::api::terreno::SURFACE_OPACITY,
    ];
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("redes-3d-superficie"),
        size: std::mem::size_of_val(&numbers) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&uniform, 0, bytemap(&numbers));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("redes-3d-superficie"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    })
}

/// What one frame asks of the other surfaces.
pub(crate) struct SurfaceFrame<'a> {
    pub project: &'a Arc<Project>,
    pub draws: &'a [SurfaceDraw],
    pub view: &'a LodView,
    /// Triangles and GPU bytes of one surface's share.
    pub triangle_budget: usize,
    pub cache_budget: u64,
    pub streaming: Streaming,
}

/// Brings each visible surface's tiles towards the GPU: a hidden one leaves the device, a new one
/// gets its tiles once its pyramid is there.
pub(crate) fn prepare(
    surfaces: &mut Vec<SurfaceTiles>,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    frame: &SurfaceFrame<'_>,
) {
    let max_buffer = device.limits().max_buffer_size;
    let wanted = |s: &SurfaceTiles| {
        let surface = SurfaceRef::Named(s.name.clone());
        frame
            .draws
            .iter()
            .any(|d| d.name == s.name && d.colour == s.colour)
            && terrain_gpu::surface_key(frame.project, &surface) == Some(s.tiles.key())
    };
    surfaces.retain(wanted);
    for d in frame.draws {
        let surface = SurfaceRef::Named(d.name.clone());
        let Some(pyramid) = surface.of(frame.project).and_then(|t| t.pyramid()) else {
            continue;
        };
        let at = match surfaces.iter().position(|s| s.name == d.name) {
            Some(i) => i,
            None => {
                let Some(tiles) = TerrainTiles::new(
                    Arc::clone(frame.project),
                    surface,
                    max_buffer,
                    frame.cache_budget,
                ) else {
                    continue;
                };
                surfaces.push(SurfaceTiles {
                    name: d.name.clone(),
                    colour: d.colour,
                    tiles,
                    bind: colour_bind(device, queue, layout, d.colour),
                });
                surfaces.len() - 1
            }
        };
        let tiles = &mut surfaces[at].tiles;
        tiles.follow(frame.project);
        tiles.set_cache_budget(frame.cache_budget);
        let selected = terrain_gpu::select(pyramid, frame.view, frame.triangle_budget);
        tiles.prepare(device, queue, &selected, frame.streaming);
    }
}
