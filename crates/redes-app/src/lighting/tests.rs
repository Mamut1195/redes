use super::*;
use rune::render::{KIND_GLYPH, KIND_SHADOW};

fn instance(kind: f32, rect: [f32; 4]) -> Instance {
    Instance {
        rect,
        radii: [8.0; 4],
        fill: [0.1, 0.1, 0.12, 0.8],
        border: [0.0; 4],
        params: [0.0, kind, 0.0, 0.0],
        uv: [0.0; 4],
        clip: [0.0, 0.0, 4096.0, 4096.0],
        fade: [0; 4],
    }
}

#[test]
fn the_light_is_on_by_itself_only_on_a_dedicated_card() {
    use DeviceClass::{Discrete, Integrated, Software};
    assert!(wanted(DetailSetting::Auto, Discrete));
    assert!(!wanted(DetailSetting::Auto, Integrated));
    assert!(!wanted(DetailSetting::Auto, Software));
    for class in [Discrete, Integrated, Software] {
        assert!(wanted(DetailSetting::High, class));
        assert!(!wanted(DetailSetting::Medium, class));
        assert!(!wanted(DetailSetting::Low, class));
    }
}

#[test]
fn a_cool_light_always_and_a_warm_one_over_the_selection_in_its_tone() {
    let cool = lights(None, true, 2.0);
    assert_eq!(cool.len(), 1);
    assert!(
        cool[0].color[2] > cool[0].color[0],
        "the window's light is cool"
    );
    let lamp = |tone| Lamp {
        at: [400.0, 300.0],
        tone,
    };
    let warm = lights(Some(lamp(Tone::Selection)), true, 2.0);
    assert_eq!(warm.len(), 2);
    assert_eq!(&warm[0].pos[..3], &[400.0, 300.0, 180.0]);
    assert!(
        warm[0].color[0] > warm[0].color[2],
        "the selection's is warm"
    );
    let green_share = |t| {
        let l = lights(Some(lamp(t)), true, 1.0)[0];
        l.color[1] / l.color[0]
    };
    assert!(green_share(Tone::Severe) < green_share(Tone::Selection));
    assert!(green_share(Tone::Selection) < green_share(Tone::Warning));
    let at_1 = lights(Some(lamp(Tone::Selection)), true, 1.0)[0].color[0];
    let at_2 = lights(Some(lamp(Tone::Selection)), true, 2.0)[0].color[0];
    assert!(
        (at_2 - 4.0 * at_1).abs() < 1e-5,
        "the same light in points at scale 1 and 2: {at_1}, {at_2}"
    );
    assert!(
        lights(Some(lamp(Tone::Selection)), false, 1.0)[0].color[0]
            < lights(Some(lamp(Tone::Selection)), true, 1.0)[0].color[0],
        "softer in the light theme"
    );
}

#[test]
fn each_marked_panel_casts_from_its_background_and_text_is_lit_apart() {
    let rect = [10.0, 10.0, 200.0, 100.0];
    let card = [300.0, 10.0, 200.0, 300.0];
    let instances = [
        instance(KIND_RECT, [0.0, 0.0, 800.0, 600.0]),
        instance(KIND_RECT, rect),
        instance(KIND_RECT, [20.0, 20.0, 40.0, 20.0]),
        instance(KIND_GLYPH, [22.0, 22.0, 8.0, 10.0]),
        instance(KIND_SHADOW, card),
        instance(KIND_RECT, card),
        instance(KIND_RECT, [310.0, 20.0, 50.0, 20.0]),
        instance(KIND_LAYER, card),
        instance(KIND_GLYPH, [312.0, 22.0, 8.0, 10.0]),
        instance(KIND_LAYER_END, card),
    ];
    let marks = [
        0,
        mark::GLASS_BAR,
        mark::GLASS_BAR,
        mark::GLASS_BAR,
        mark::INSPECTOR,
        mark::INSPECTOR,
        mark::INSPECTOR,
        mark::INSPECTOR,
        mark::INSPECTOR,
        mark::INSPECTOR,
    ];
    let parts = split(&instances, &marks, 2.0);
    assert_eq!(parts.prims.len(), 2, "one per panel, not per row inside it");
    assert_eq!(parts.prims[0].rect, rect);
    assert_eq!(parts.prims[1].rect, card);
    assert_eq!(parts.text.len(), 1, "a glyph inside a layer stays with it");
    assert_eq!(parts.base.len(), instances.len() - 1);
}

/// The software adapter (WARP), or `None` without one.
fn software_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::all();
    descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(descriptor);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: true,
        ..Default::default()
    }))
    .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("prueba-luz"),
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .ok()
}

const SIDE: u32 = 256;

/// A dark grey frame lit with `lamp` on the software adapter, as sRGB bytes per pixel; with
/// `encoded` the frame holds it sRGB-encoded, as the window blends.
fn lit_grey(lamp: Option<Lamp>, encoded: bool) -> Option<Vec<[u8; 4]>> {
    lit_frame([0.04; 3], lamp, encoded)
}

/// A frame of one `linear` colour lit with `lamp` on the software adapter, as [`lit_grey`].
fn lit_frame(linear: [f64; 3], lamp: Option<Lamp>, encoded: bool) -> Option<Vec<[u8; 4]>> {
    let (device, queue) = software_device()?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut light = FrameLight::default();
    light.ensure(&device, &queue, None, (SIDE, SIDE), format, encoded);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("prueba-luz"),
        size: wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let clear =
        |view: &wgpu::TextureView, colour: wgpu::Color, encoder: &mut wgpu::CommandEncoder| {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("prueba-luz-fondo"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(colour),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        };
    let level = |c: f64| {
        if encoded {
            f64::from(rune::color::srgb_encode(c as f32))
        } else {
            c
        }
    };
    let colour = wgpu::Color {
        r: level(linear[0]),
        g: level(linear[1]),
        b: level(linear[2]),
        a: 1.0,
    };
    clear(light.base().expect("made"), colour, &mut encoder);
    clear(
        light.text().expect("made"),
        wgpu::Color::TRANSPARENT,
        &mut encoder,
    );
    let drew = light.light(
        &device,
        &queue,
        &mut encoder,
        &view,
        &scene(&[], &lights(lamp, true, 2.0), true),
    );
    assert!(drew, "the cool light is always there");
    let bytes = u64::from(SIDE * SIDE * 4);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("prueba-luz-lectura"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIDE * 4),
                rows_per_image: Some(SIDE),
            },
        },
        wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let data = buffer.slice(..).get_mapped_range().ok()?.to_vec();
    Some(
        data.chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect(),
    )
}

fn at(pixels: &[[u8; 4]], x: u32, y: u32) -> [i32; 3] {
    let p = pixels[(y * SIDE + x) as usize];
    [i32::from(p[0]), i32::from(p[1]), i32::from(p[2])]
}

/// F18-19/F18-20: the warm light pools around the selection, warmer and brighter there than
/// far from it, and red over a severe finding.
#[test]
fn the_selection_s_light_pools_warm_around_it_on_the_software_adapter() {
    let lamp = |tone| Lamp {
        at: [24.0, 128.0],
        tone,
    };
    let Some(warm) = lit_grey(Some(lamp(Tone::Selection)), false) else {
        eprintln!("sin adaptador de software: se omite");
        return;
    };
    let near = at(&warm, 24, 128);
    let far = at(&warm, 250, 128);
    assert!(
        near[0] - near[2] > far[0] - far[2] + 10,
        "warmer under the light: near {near:?}, far {far:?}"
    );
    assert!(near[0] > far[0] + 10, "brighter under the light");
    let unlit = lit_grey(None, false).expect("the same adapter");
    let plain = at(&unlit, 24, 128);
    assert!(
        (plain[0] - plain[2]).abs() < 8,
        "without a selection the frame stays grey: {plain:?}"
    );
    let severe = at(
        &lit_grey(Some(lamp(Tone::Severe)), false).expect("adapter"),
        24,
        128,
    );
    assert!(
        severe[0] - severe[1] > near[0] - near[1],
        "red over a severe finding: {severe:?} against {near:?}"
    );
}

/// The window blends in sRGB: its encoded frame is decoded before the light reads it, so it is
/// lit as the same frame drawn linear, not washed out.
#[test]
fn an_srgb_blended_frame_is_lit_like_a_linear_one() {
    let lamp = Some(Lamp {
        at: [24.0, 128.0],
        tone: Tone::Selection,
    });
    let Some(linear) = lit_grey(lamp, false) else {
        eprintln!("sin adaptador de software: se omite");
        return;
    };
    let encoded = lit_grey(lamp, true).expect("the same adapter");
    for (x, y) in [(24, 128), (128, 128), (250, 250)] {
        let (a, b) = (at(&linear, x, y), at(&encoded, x, y));
        assert!(
            (0..3).all(|c| (a[c] - b[c]).abs() <= 3),
            "({x}, {y}): linear {a:?}, encoded {b:?}"
        );
    }
}

/// The hue of an sRGB colour, in degrees.
fn hue(c: [i32; 3]) -> f64 {
    let [r, g, b] = c.map(f64::from);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    if max - min < 1.0 {
        return 0.0;
    }
    let h = if max == r {
        (g - b) / (max - min)
    } else if max == g {
        2.0 + (b - r) / (max - min)
    } else {
        4.0 + (r - g) / (max - min)
    };
    (h * 60.0).rem_euclid(360.0)
}

/// F18-20b: the amber halo over the light ground of `--scene validar` (CL-307, sRGB 205 181 104
/// at its middle) went nearly white under the warm light: both added up past the light's
/// shoulder, which flattens the red first and turned the amber pale yellow. Under the light the
/// middle keeps the halo's hue.
#[test]
fn the_middle_of_an_amber_halo_stays_amber_under_the_warm_light() {
    let halo_over_ground = [0.610, 0.462, 0.138];
    let lamp = Some(Lamp {
        at: [128.0, 128.0],
        tone: Tone::Warning,
    });
    let Some(lit) = lit_frame(halo_over_ground, lamp, false) else {
        eprintln!("sin adaptador de software: se omite");
        return;
    };
    let plain = lit_frame(halo_over_ground, None, false).expect("the same adapter");
    let (middle, without) = (at(&lit, 128, 128), at(&plain, 128, 128));
    assert!(
        hue(middle) <= hue(without) + 2.0,
        "the middle {middle:?} (hue {:.1}) against {without:?} (hue {:.1})",
        hue(middle),
        hue(without)
    );
    assert!(middle[0] > without[0], "the warm light still lights it");
}
