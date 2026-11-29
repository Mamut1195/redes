//! The compositor: Rune draws the UI into a linear HDR target (text apart), the elements marked
//! in `look::mark` become rune-light primitives, and a warm point light hangs over the selected
//! object. rune-light shades the frame, casts the panels' soft shadows across the 3D view and
//! catches the keys' bevels, then writes the result into the window or the snapshot.

use rune::compose::{Compositor, Frame, is_glyph};
use rune::render::{Instance, KIND_GRADIENT, KIND_LAYER, KIND_LAYER_END, KIND_RECT};
use rune_light::{Gi, Light, LightRenderer, Prim, Scene, Settings};

use crate::Screen;
use crate::look::mark;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

struct Target {
    view: wgpu::TextureView,
}

fn target(device: &wgpu::Device, label: &str, size: (u32, u32)) -> Target {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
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
    });
    Target {
        view: tex.create_view(&Default::default()),
    }
}

struct Resources {
    size: (u32, u32),
    format: wgpu::TextureFormat,
    base: Target,
    text: Target,
    light: LightRenderer,
}

#[derive(Default)]
pub struct Lighting {
    res: Option<Resources>,
}

/// The lighting material of a marked rect, in device pixels.
fn prim(ins: &Instance, m: u32, s: f32) -> Option<Prim> {
    let a = ins.fill[3].max(1e-4);
    let albedo = [ins.fill[0] / a, ins.fill[1] / a, ins.fill[2] / a];
    let p = Prim::from_rune(ins.rect, ins.radii).albedo(albedo);
    Some(match m {
        mark::PANEL => p
            .floating(10.0 * s, 26.0 * s)
            .bevel(5.0 * s, 1.5 * s)
            .gloss(0.45, 0.5),
        mark::CARD => p.raised(5.0 * s).bevel(5.0 * s, 1.2 * s).gloss(0.4, 0.5),
        mark::KEY => p
            .on(6.0 * s)
            .raised(5.0 * s)
            .bevel(9.0 * s, 3.0 * s)
            .gloss(0.75, 0.3),
        mark::KEY_LIT => p
            .on(6.0 * s)
            .raised(5.0 * s)
            .bevel(9.0 * s, 3.0 * s)
            .gloss(0.85, 0.26)
            .emissive([albedo[0] * 1.4, albedo[1] * 1.4, albedo[2] * 1.4]),
        _ => return None,
    })
}

impl Compositor<Screen> for Lighting {
    fn render(&mut self, f: &mut Frame<'_, Screen>) {
        let stale = self
            .res
            .as_ref()
            .is_none_or(|r| r.size != f.size || r.format != f.format);
        if stale {
            f.ui.add_format(f.device, HDR);
            self.res = Some(Resources {
                size: f.size,
                format: f.format,
                base: target(f.device, "rediseño base", f.size),
                text: target(f.device, "rediseño texto", f.size),
                light: LightRenderer::new(f.device, f.queue, f.size.0, f.size.1, f.format),
            });
        }
        let Some(res) = self.res.as_mut() else {
            return;
        };
        let rt = &mut *f.rt;
        let scale = rt.env.scale;

        // Glyphs inside an isolated layer stay with it: a scope is drawn whole.
        let mut base: Vec<Instance> = Vec::with_capacity(rt.instances.len());
        let mut text: Vec<Instance> = Vec::new();
        let mut prims: Vec<Prim> = Vec::new();
        let mut depth = 0usize;
        for (i, ins) in rt.instances.iter().enumerate() {
            let m = rt.marks.get(i).copied().unwrap_or(0);
            let kind = ins.params[1];
            if kind == KIND_LAYER {
                depth += 1;
            } else if kind == KIND_LAYER_END {
                depth = depth.saturating_sub(1);
            }
            if is_glyph(ins) && depth == 0 && m != mark::SCENE {
                text.push(*ins);
                continue;
            }
            base.push(*ins);
            if (kind == KIND_RECT || kind == KIND_GRADIENT)
                && let Some(p) = prim(ins, m, scale)
            {
                prims.push(p);
            }
        }

        let lamp = rt
            .presented("lamp")
            .map(|(r, _)| [(r[0] + r[2] * 0.5) * scale, (r[1] + r[3] * 0.5) * scale]);
        let dark = rt.env.system_dark;
        let mut lights = Vec::new();
        if let Some([x, y]) = lamp {
            lights.push(
                Light::point(x, y, 90.0 * scale)
                    .color([1.0, 0.66, 0.36])
                    .intensity(if dark { 1.5 } else { 0.9 })
                    .radius(14.0 * scale)
                    .range(1100.0 * scale)
                    .bulb(0.0)
                    .softness(1.6),
            );
        }
        // A cool key light high over the top-left keeps the panels' edges reading everywhere.
        lights.push(
            Light::point(-200.0 * scale, -260.0 * scale, 520.0 * scale)
                .color([0.72, 0.82, 1.0])
                .intensity(if dark { 0.55 } else { 0.35 })
                .radius(60.0 * scale)
                .range(4000.0 * scale),
        );
        let settings = Settings {
            ambient: if dark {
                [0.86, 0.86, 0.9]
            } else {
                [0.94, 0.94, 0.96]
            },
            gi: Some(Gi {
                strength: 0.8,
                air: 0.06,
                ..Gi::default()
            }),
            rim: 0.7,
            contact_ao: 0.3,
            ..Settings::default()
        };

        let clear = rt.clear_color();
        let ranges = f.ui.prepare_lists(
            f.device,
            f.queue,
            &mut rt.text.atlas,
            &[&base, &text],
            f.size,
        );
        f.ui.encode_layers(f.encoder);
        let to_color = |c: [f32; 4]| wgpu::Color {
            r: c[0] as f64,
            g: c[1] as f64,
            b: c[2] as f64,
            a: c[3] as f64,
        };
        f.ui.draw_target_range_with(
            f.encoder,
            &res.base.view,
            HDR,
            wgpu::LoadOp::Clear(to_color(clear)),
            ranges[0].clone(),
            &mut |_, _| {},
        );
        f.ui.draw_target_range_with(
            f.encoder,
            &res.text.view,
            HDR,
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            ranges[1].clone(),
            &mut |_, _| {},
        );
        res.light.render(
            f.device,
            f.queue,
            f.encoder,
            &Scene {
                prims: &prims,
                lights: &lights,
                settings,
                emission: None,
            },
            &res.base.view,
            &res.text.view,
            f.target,
        );
    }
}
