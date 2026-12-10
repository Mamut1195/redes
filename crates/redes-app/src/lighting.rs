//! The redesign's light over the real frame (F18-19, F18-20, D88 h). The 3D pass (or the painter)
//! and the interface are drawn into a linear HDR frame, the text into its own target, and
//! rune-light lights the whole: a cool light over the window, a warm one over the selection (amber
//! or red when the selected object has a finding), and the floating panels marked with
//! [`mark`] cast their soft shadow over the view. Nothing of the model moves: the light only
//! shades the pixels the pass already drew.
//!
//! The window blends in sRGB (`App::srgb_blend`, Rune's default and the look the interface was
//! tuned with), so the frame holds encoded colours: they are decoded into linear copies before
//! rune-light reads them, and rune-light encodes its output again.
//!
//! On with «Alto», and with «Automático» on a dedicated card: on the integrated reference card it
//! costs 5 ms a frame at 1280 × 800 and 17 at 2560 × 1600, far over the ticket's 1–3 (docs/21
//! §4.36). Off otherwise: the frame is drawn as before, and the selection's glow over the view
//! says the same without the light.

use rune::compose::is_glyph;
use rune::render::{Instance, KIND_GRADIENT, KIND_LAYER, KIND_LAYER_END, KIND_RECT};
use rune_light::{Light, LightRenderer, Prim, Scene, Settings};

use crate::detail::{DetailSetting, DeviceClass};

/// The lit frame's format: linear and filterable, as rune-light reads it.
pub const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The marks (`El::mark`) of the floating panels over the view: each casts its shadow. A panel's
/// own background is the first rect of its marked run; what it holds inherits the mark and
/// casts nothing. Each panel has its own value, so two panels drawn one after the other are two
/// runs.
pub mod mark {
    pub const GLASS_BAR: u32 = 2;
    pub const INSPECTOR: u32 = 3;
    pub const LEGEND: u32 = 4;

    pub fn is_panel(m: u32) -> bool {
        matches!(m, GLASS_BAR | INSPECTOR | LEGEND)
    }
}

/// What the warm light over the selection says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Selected, without a finding: the accent's warm light.
    Selection,
    /// The selected object has a warning («Aviso»): amber.
    Warning,
    /// The selected object has a severe finding («Grave»): red.
    Severe,
}

impl Tone {
    /// The light's linear colour.
    pub fn light_colour(self) -> [f32; 3] {
        match self {
            Tone::Selection => [1.0, 0.66, 0.36],
            Tone::Warning => [1.0, 0.80, 0.30],
            Tone::Severe => [1.0, 0.34, 0.28],
        }
    }

    /// The glow's colour in the interface, from the look of the theme.
    pub fn ui_colour(self, lk: &crate::look::Look) -> rune::Color {
        match self {
            Tone::Selection => lk.accent,
            Tone::Warning => lk.pending,
            Tone::Severe => lk.observed,
        }
    }
}

/// The warm light: where it hangs (device pixels) and what it says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: [f32; 2],
    pub tone: Tone,
}

/// Whether a frame on a `class` card is lit at the `setting` detail.
pub fn wanted(setting: DetailSetting, class: DeviceClass) -> bool {
    match setting {
        DetailSetting::High => true,
        DetailSetting::Auto => class == DeviceClass::Discrete,
        DetailSetting::Medium | DetailSetting::Low => false,
    }
}

/// What rune-light lights a frame with: the floating `prims`, the `lights` and the theme's
/// ambient.
pub fn scene<'a>(prims: &'a [Prim], lights: &'a [Light], dark: bool) -> Scene<'a> {
    Scene {
        prims,
        lights,
        settings: settings(dark),
        emission: None,
    }
}

/// The lights of a frame at `scale` device pixels per point: the cool one over the window's top
/// left always, the warm one over the selection when there is one. The warm one is softer than
/// the prototype's (1.5): over a real piece seen up close it washed the piece out to white, and
/// at 0.9 it still pushed the amber halo over light ground past the shoulder, where the red
/// flattens first and the amber turned pale yellow (F18-20b).
pub fn lights(lamp: Option<Lamp>, dark: bool, scale: f32) -> Vec<Light> {
    let mut lights = Vec::with_capacity(2);
    if let Some(Lamp { at: [x, y], tone }) = lamp {
        lights.push(
            Light::point(x, y, 90.0 * scale)
                .color(tone.light_colour())
                .intensity(if dark { 0.6 } else { 0.3 } * points_at(scale))
                .radius(14.0 * scale)
                .range(1100.0 * scale)
                .bulb(0.0)
                .softness(1.6),
        );
    }
    lights.push(
        Light::point(-200.0 * scale, -260.0 * scale, 520.0 * scale)
            .color([0.72, 0.82, 1.0])
            .intensity(if dark { 0.55 } else { 0.35 } * points_at(scale))
            .radius(60.0 * scale)
            .range(4000.0 * scale),
    );
    lights
}

/// rune-light's intensity is irradiance 1 at 200 device pixels: the same light reads 4 times
/// stronger at scale 1 than at 2, where it was tuned. This keeps it the same in points.
fn points_at(scale: f32) -> f32 {
    (scale * 0.5).powi(2)
}

/// The light's settings: a slightly cool ambient that leaves the designed colours almost as
/// they are, no global illumination (its 2–3 ms are not worth a frame of review).
pub fn settings(dark: bool) -> Settings {
    Settings {
        ambient: if dark {
            [0.86, 0.86, 0.9]
        } else {
            [0.94, 0.94, 0.96]
        },
        gi: None,
        rim: 0.7,
        contact_ao: 0.3,
        ..Settings::default()
    }
}

/// A floating panel as rune-light sees it, in device pixels. It floats lower than in the
/// prototype (10–26 px): there the card's shadow spilled past the view onto the profile.
fn panel_prim(ins: &Instance, scale: f32) -> Prim {
    let a = ins.fill[3].max(1e-4);
    let albedo = [ins.fill[0] / a, ins.fill[1] / a, ins.fill[2] / a];
    Prim::from_rune(ins.rect, ins.radii)
        .albedo(albedo)
        .floating(4.0 * scale, 12.0 * scale)
        .bevel(5.0 * scale, 1.5 * scale)
        .gloss(0.45, 0.5)
}

/// The frame's instances parted: what is drawn as the surface, the text that is lit apart, and
/// the panels that cast shadows.
#[derive(Default)]
pub struct Split {
    pub base: Vec<Instance>,
    pub text: Vec<Instance>,
    pub prims: Vec<Prim>,
}

/// Parts `instances` (with their `marks`, parallel). Glyphs inside an isolated layer stay with
/// it: a layer is drawn whole.
pub fn split(instances: &[Instance], marks: &[u32], scale: f32) -> Split {
    let mut out = Split {
        base: Vec::with_capacity(instances.len()),
        ..Split::default()
    };
    let mut depth = 0usize;
    let mut previous = 0u32;
    let mut waiting_for_background = false;
    for (i, ins) in instances.iter().enumerate() {
        let m = marks.get(i).copied().unwrap_or(0);
        if m != previous {
            waiting_for_background = mark::is_panel(m);
            previous = m;
        }
        let kind = ins.params[1];
        if kind == KIND_LAYER {
            depth += 1;
        } else if kind == KIND_LAYER_END {
            depth = depth.saturating_sub(1);
        }
        if is_glyph(ins) && depth == 0 {
            out.text.push(*ins);
            continue;
        }
        out.base.push(*ins);
        if waiting_for_background && (kind == KIND_RECT || kind == KIND_GRADIENT) {
            out.prims.push(panel_prim(ins, scale));
            waiting_for_background = false;
        }
    }
    out
}

/// The targets of the lit frame, made again when the size, the format or the device change.
struct Targets {
    /// The device the targets were made on (None: a test's own device).
    device: Option<rune::compose::DeviceKey>,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    base: wgpu::TextureView,
    text: wgpu::TextureView,
    /// With an sRGB-blended frame, the linear copies rune-light reads.
    decode: Option<Decode>,
    renderer: LightRenderer,
}

/// Decodes the sRGB-encoded, premultiplied base and text into linear copies.
struct Decode {
    pipeline: wgpu::RenderPipeline,
    base: (wgpu::BindGroup, wgpu::TextureView),
    text: (wgpu::BindGroup, wgpu::TextureView),
}

const DECODE_SHADER: &str = r#"
@group(0) @binding(0) var source: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

fn linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(source, vec2<i32>(at.xy), 0);
    if (c.a <= 0.0) {
        return vec4<f32>(0.0);
    }
    let straight = clamp(c.rgb / c.a, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(linear(straight) * c.a, c.a);
}
"#;

impl Decode {
    fn new(
        device: &wgpu::Device,
        size: (u32, u32),
        base: &wgpu::TextureView,
        text: &wgpu::TextureView,
    ) -> Decode {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("redes-luz-decodificar"),
            source: wgpu::ShaderSource::Wgsl(DECODE_SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("redes-luz-decodificar"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("redes-luz-decodificar"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("redes-luz-decodificar"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(HDR.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let copy = |source: &wgpu::TextureView, label: &str| {
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                }],
            });
            (bind, hdr_target(device, label, size))
        };
        Decode {
            pipeline,
            base: copy(base, "redes-luz-base-lineal"),
            text: copy(text, "redes-luz-texto-lineal"),
        }
    }

    fn run(&self, encoder: &mut wgpu::CommandEncoder) {
        for (bind, target) in [&self.base, &self.text] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("redes-luz-decodificar"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn hdr_target(device: &wgpu::Device, label: &str, size: (u32, u32)) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// The light of the frame and its targets.
#[derive(Default)]
pub struct FrameLight {
    targets: Option<Targets>,
}

impl FrameLight {
    /// Makes the targets for a `size` frame written into `format` on `device`; `encoded`: the
    /// frame blends in sRGB, so what is drawn into the base and the text is encoded.
    pub fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: Option<rune::compose::DeviceKey>,
        size: (u32, u32),
        format: wgpu::TextureFormat,
        encoded: bool,
    ) {
        let fresh = self.targets.as_ref().is_some_and(|t| {
            t.device == key && t.size == size && t.format == format && t.decode.is_some() == encoded
        });
        if fresh {
            return;
        }
        let base = hdr_target(device, "redes-luz-base", size);
        let text = hdr_target(device, "redes-luz-texto", size);
        let decode = encoded.then(|| Decode::new(device, size, &base, &text));
        self.targets = Some(Targets {
            device: key,
            size,
            format,
            base,
            text,
            decode,
            renderer: LightRenderer::new(device, queue, size.0.max(1), size.1.max(1), format),
        });
    }

    /// Lets the targets go: the next lit frame makes them again.
    pub fn release(&mut self) {
        self.targets = None;
    }

    /// The HDR frame the 3D pass and the interface are drawn into.
    pub fn base(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|t| &t.base)
    }

    /// The text's target.
    pub fn text(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|t| &t.text)
    }

    /// Lights the base and the text into `target` with the `scene`'s panels and lights
    /// ([`scene`]). False when nothing was recorded (no targets): the caller draws the frame
    /// unlit.
    pub fn light(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        scene: &Scene<'_>,
    ) -> bool {
        let Some(t) = self.targets.as_mut() else {
            return false;
        };
        let (base, text) = match &t.decode {
            Some(d) => {
                d.run(encoder);
                (&d.base.1, &d.text.1)
            }
            None => (&t.base, &t.text),
        };
        t.renderer
            .render(device, queue, encoder, scene, base, text, target)
    }
}

#[cfg(test)]
mod tests;
