//! Pase 3D con búfer de profundidad (fase 5) e instanciado (F14-05).
//!
//! Rune es un framework 2D: dibuja instancias con el algoritmo del pintor. Este módulo añade un
//! pase propio de wgpu **dentro de la misma ventana**, sobre el mismo dispositivo y el mismo
//! target que Rune, con una textura de profundidad. Se dibuja:
//!
//! 1. el modelo con prueba de profundidad: prototipos indexados con instancias (piezas y
//!    modelos) y lotes fijos (tuberías, ciudad, terreno), con LOD y recorte por cámara
//!    ([`redes_core::scene3d`]); los tubos cercanos de una celda llegan con el plan y se suben
//!    cuando el plan los dibuja (VR-04);
//! 2. la interfaz de Rune encima, reabriendo el pase con `LoadOp::Load`.
//!
//! El canvas se pinta transparente para que el pase 3D se vea a través de él. Es la vista por
//! omisión (F21-11); con `--cpu`, sin adaptador o en los modos que solo dibuja el pintor (corte,
//! explosión, rayos X) la app usa el renderer 2D de siempre.

use std::collections::HashMap;
use std::sync::Arc;

use redes_core::api::escena::pase3d::{
    DrawPlan, Focus, INSTANCE_BYTES, LodMemory, NearMesh, PlanOptions, Scene, SceneDetail,
    VERTEX_BYTES,
};
use redes_core::api::escena::{TRANSLUCENT_ALPHA, WorksMask, WorksStyle};
use redes_core::api::terreno::calidad::{SPARSE_COLOUR, SPARSE_OPACITY, SparseMask};
use redes_core::api::terreno::curvas::ContourSet;
use redes_core::api::terreno::teselas::TILE_VERTEX_BYTES;
use redes_core::api::terreno::{GPU_UNIFORM_FLOATS, LodView, SelectedTile, TerrainLook};
use redes_core::api::{self, Project};
use rune::compose::{Compositor, Frame};
use rune::render::EffectSite;

use crate::contour_gpu::ContourTiles;
use crate::detail::{DeviceClass, TerrainDetail};
use crate::ortho_gpu::{self, PhotoTiles};
use crate::surface_gpu::{SurfaceDraw, SurfaceFrame, SurfaceTiles};
use crate::terrain_gpu::{self, Streaming, SurfaceRef, TerrainTiles};

/// The instance transform is the one in `api::escena::pase3d::Instance::apply`. Normals go through the
/// inverse scale, so a stretched shaft is lit like the unstretched one.
const SHADER: &str = r#"
// The terrain's look is `TerrainLook::gpu_uniform` (redes-core): the light towards the sun and
// whether it shades; the ramp's lowest height, 1 / its span, opacity; the ambient and sun weights
// and the unshaded brightness; the single colour; the ramp's stops (colour, position).
struct U {
    vp: mat4x4<f32>,
    light: vec4<f32>,
    // Terrain: xy = corner of the works window's first cell, z = vertical exaggeration,
    // w = 1 / its cell side.
    terrain: vec4<f32>,
    t_light: vec4<f32>,
    t_ramp: vec4<f32>,
    t_weights: vec4<f32>,
    t_single: vec4<f32>,
    t_stops: array<vec4<f32>, 6>,
    // x = opacity of the ground over the works (F21-09b).
    window: vec4<f32>,
    // Contours (F21-02): x = lift per metre of depth, yz = viewport in pixels.
    contour: vec4<f32>,
    // Widths in pixels of the index and intermediate lines, then their opacities.
    contour_style: vec4<f32>,
    contour_colour: vec4<f32>,
    // xyz = the camera's eye in the pass's metres, before the vertical exaggeration.
    eye: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
// `works_window::WorksMask`: the signed distance to the works' outline in plan, one byte per cell
// (F21-09c), read with bilinear filtering.
@group(0) @binding(1) var works: texture_2d<f32>;
@group(0) @binding(2) var works_sampler: sampler;

struct In {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) col: vec3<f32>,
    @location(3) offset: vec3<f32>,
    @location(4) scale: vec3<f32>,
    @location(5) rotation: vec2<f32>,
    @location(6) pitch: vec2<f32>,
};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) col: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) world: vec3<f32>,
};

fn rotate_z(v: vec3<f32>, r: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(v.x * r.x - v.y * r.y, v.x * r.y + v.y * r.x, v.z);
}

fn tilt_y(v: vec3<f32>, p: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(v.x * p.x - v.z * p.y, v.y, v.x * p.y + v.z * p.x);
}

@vertex
fn vs(i: In) -> Out {
    var o: Out;
    let world = rotate_z(tilt_y(i.pos * i.scale, i.pitch), i.rotation) + i.offset;
    o.clip = u.vp * vec4<f32>(world, 1.0);
    o.col = i.col;
    o.normal = rotate_z(tilt_y(i.nrm / i.scale, i.pitch), i.rotation);
    o.world = world;
    return o;
}

// The pieces' light (F24-02, R1), per pixel on the interpolated normal: lit per vertex with
// `0.78 + 0.30·|n·l|`, the top and the underside of a piece, or a flange and its body, came out
// within 28 % of each other. A sky above and the ground's bounce below, the sun (the terrain's
// own) and a Blinn-Phong highlight. Linear colours, before the tone.
const SKY: vec3<f32> = vec3<f32>(0.50, 0.54, 0.60);
const BOUNCE: vec3<f32> = vec3<f32>(0.30, 0.27, 0.23);
const SUN: vec3<f32> = vec3<f32>(0.66, 0.64, 0.60);
const SHININESS: f32 = 48.0;
const HIGHLIGHT: f32 = 0.25;

fn piece_light(albedo: vec3<f32>, normal: vec3<f32>, to_eye: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let v = normalize(to_eye);
    let m = length(normal);
    // Two-sided: the inside of an open pipe end faces the eye too.
    var n = select(v, normal / max(m, 1e-12), m > 1e-12);
    n = select(n, -n, dot(n, v) < 0.0);
    let l = normalize(sun);
    let ambient = mix(BOUNCE, SKY, 0.5 + 0.5 * n.z);
    let n_l = max(dot(n, l), 0.0);
    let h = normalize(l + v);
    let highlight = select(0.0, HIGHLIGHT * pow(max(dot(n, h), 0.0), SHININESS), n_l > 0.0);
    return albedo * (ambient + SUN * n_l) + SUN * highlight;
}

// The tone (R8): the identity up to the knee, so a colour as designed stays the colour the painter
// and the legend give; above it a Reinhard shoulder on the brightest channel, the hue kept, so a
// highlight rolls off towards white instead of clipping one channel first.
const KNEE: f32 = 0.6;

fn tone(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    let peak = max(max(x.r, x.g), x.b);
    if (peak <= KNEE) {
        return x;
    }
    let over = (peak - KNEE) / (1.0 - KNEE);
    let mapped = KNEE + (1.0 - KNEE) * over / (1.0 + over);
    return x * (mapped / peak);
}

struct TerrainIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec2<f32>,
};

// Invariant: the «Densidad» layer draws the same tiles again and must land on the same depth.
struct TerrainOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) base: vec3<f32>,
    @location(2) plan: vec2<f32>,
};

// The octahedral normal of `api::terreno::teselas::encode_normal`.
fn oct_decode(e: vec2<f32>) -> vec3<f32> {
    var n = vec3<f32>(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x = n.x + select(t, -t, n.x >= 0.0);
    n.y = n.y + select(t, -t, n.y >= 0.0);
    return normalize(n);
}

// The exaggeration stretches heights in the matrix, so the normal tilts by its inverse. The light
// goes per pixel: lit per vertex, a smooth slope showed the steps between vertices. The ramp is
// linear between stops, so per vertex is enough.
@vertex
fn vs_terrain(i: TerrainIn) -> TerrainOut {
    var o: TerrainOut;
    o.clip = u.vp * vec4<f32>(i.pos, 1.0);
    let k = max(u.terrain.z, 0.001);
    let n = oct_decode(i.nrm);
    o.normal = vec3<f32>(n.x, n.y, n.z / k);
    let t = clamp((i.pos.z - u.t_ramp.x) * u.t_ramp.y, 0.0, 1.0);
    o.base = mix(u.t_single.xyz, ramp_colour(t), u.t_ramp.z);
    o.plan = i.pos.xy;
    return o;
}

fn ramp_colour(t: f32) -> vec3<f32> {
    var c = u.t_stops[0].xyz;
    for (var i = 1; i < 6; i = i + 1) {
        let a = u.t_stops[i - 1];
        let b = u.t_stops[i];
        if (t > a.w) {
            c = mix(a.xyz, b.xyz, clamp((t - a.w) / max(b.w - a.w, 1e-6), 0.0, 1.0));
        }
    }
    return c;
}

// Half a grey level of noise fixed to the pixel: an 8-bit target shows a slow gradient as steps.
fn dither(p: vec2<f32>) -> f32 {
    return (fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715)))) - 0.5) / 255.0;
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

// Every colour is linear, as Rune's `Color` is. Rune draws its painter into a non-sRGB view and
// encodes there (sRGB blending, its default); written raw, the pass came out darker and more
// saturated than the painter and the legend (F21-01b). `light.w` says the target needs it.
fn to_target(c: vec3<f32>) -> vec3<f32> {
    return select(c, srgb_encode(c), u.light.w > 0.5);
}

// The orthophoto (F21-03): `ortho_gpu::photo_uniform`. area = west and north (project-local) and
// pixels per metre; size = cells of the index (one per tile of the finest level), levels, shown;
// look = opacity, hillshade over the photo.
struct Photo {
    area: vec4<f32>,
    size: vec4<f32>,
    look: vec4<f32>,
};
// The tiles on the GPU, a slot each with its 4-pixel border and two mips (sRGB, read linear), and
// the index: per cell `slot | level << 16` of the tile that draws it, all ones for nothing.
@group(1) @binding(2) var photo_atlas: texture_2d_array<f32>;
@group(1) @binding(3) var photo_index: texture_2d<u32>;
@group(1) @binding(4) var photo_sampler: sampler;
@group(1) @binding(5) var<uniform> photo: Photo;
// Off in the pipelines of a terrain without photo: the sampling and its derivatives fold away,
// which WARP pays for even behind the uniform's flag (docs/21 §4.23).
override PHOTO: bool = true;

// Pixels of the photo's finest level at `plan`, from its north-west corner.
fn photo_px(plan: vec2<f32>) -> vec2<f32> {
    return vec2<f32>((plan.x - photo.area.x) * photo.area.z, (photo.area.y - plan.y) * photo.area.w);
}

// Where to sample the slot (`texel` in its pixels) so a delivered pixel drawn over several screen
// pixels keeps its own colour and blends with its neighbour only over the last screen pixel: the
// file's detail, not a bilinear smear over the whole pixel (F21-03k). Minified it is the plain
// bilinear point. `dx` and `dy`: the slot's pixels per screen pixel.
fn crisp_texel(texel: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let texels_per_px = vec2<f32>(length(vec2<f32>(dx.x, dy.x)), length(vec2<f32>(dx.y, dy.y)));
    let px_per_texel = max(vec2<f32>(1.0) / max(texels_per_px, vec2<f32>(1e-6)), vec2<f32>(1.0));
    let corner = floor(texel - 0.5);
    let f = texel - 0.5 - corner;
    let s = clamp((f - 0.5) * px_per_texel + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    return corner + 0.5 + s;
}

// The photo at `plan` (linear RGB and coverage), from the tile the index names. `dx` and `dy` are
// the screen derivatives of `photo_px`, taken where the control flow is uniform.
fn photo_sample(plan: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    if (!PHOTO || photo.size.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let p = photo_px(plan);
    let cell = floor(p / 256.0);
    if (any(cell < vec2<f32>(0.0)) || any(cell >= photo.size.xy)) {
        return vec4<f32>(0.0);
    }
    let v = textureLoad(photo_index, vec2<i32>(cell), 0).r;
    if (v == 0xffffffffu) {
        return vec4<f32>(0.0);
    }
    let scale = exp2(-f32(v >> 16u));
    let q = p * scale;
    let inner = q - floor(q / 256.0) * 256.0;
    let g = scale / 264.0;
    let at = crisp_texel(inner + 4.0, dx * scale, dy * scale) / 264.0;
    return textureSampleGrad(photo_atlas, photo_sampler, at, i32(v & 0xffffu), dx * g, dy * g);
}

// `TerrainLook::colour_over_photo`: the photo over the terrain's colour by its coverage times the
// opacity; with the hillshade over it the light darkens both, else only the terrain.
fn terrain_colour(i: TerrainOut, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let n = normalize(i.normal);
    let base = i.base;
    let hs = max(dot(n, u.t_light.xyz), 0.0);
    let lit = u.t_weights.x * (0.7 + 0.3 * clamp(n.z, 0.0, 1.0)) + u.t_weights.y * hs;
    let b = select(u.t_weights.z, lit, u.t_light.w > 0.5);
    let shot = photo_sample(i.plan, dx, dy);
    let a = clamp(shot.a * photo.look.x, 0.0, 1.0);
    let alone = base * b * (1.0 - a) + shot.rgb * a;
    let shaded = mix(base, shot.rgb, a) * b;
    let c = select(alone, shaded, photo.look.y > 0.5);
    return vec4<f32>(to_target(tone(c)) + vec3<f32>(dither(i.clip.xy)), 1.0);
}

@fragment
fn fs_terrain(i: TerrainOut) -> @location(0) vec4<f32> {
    let p = photo_px(i.plan);
    return terrain_colour(i, dpdx(p), dpdy(p));
}

// Metres from `plan` to the works' outline, positive inside; far outside without a window.
// `WorksMask::distance_m` reads the field the same way.
fn works_distance(plan: vec2<f32>) -> f32 {
    if (u.terrain.w <= 0.0) {
        return -1e9;
    }
    let size = vec2<f32>(textureDimensions(works));
    let uv = (plan - u.terrain.xy) * u.terrain.w / size;
    let level = textureSampleLevel(works, works_sampler, uv, 0.0).r * 255.0;
    let inside_mask = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
    return select(-1e9, (level - 128.0) / (32.0 * u.terrain.w), inside_mask);
}

// A pipeline of its own: a shader that may discard costs the early depth test on some GPUs, so
// the terrain without a window keeps the plain one. Draws the ground outside the window.
@fragment
fn fs_terrain_cut(i: TerrainOut) -> @location(0) vec4<f32> {
    let p = photo_px(i.plan);
    let dx = dpdx(p);
    let dy = dpdy(p);
    if (works_distance(i.plan) >= 0.0) {
        discard;
    }
    return terrain_colour(i, dx, dy);
}

// The ground inside the window, translucent, after the works: it fades in over a pixel and a
// half from the outline so the edge has no seam with the opaque ground around it.
@fragment
fn fs_terrain_window(i: TerrainOut) -> @location(0) vec4<f32> {
    let pixel = length(fwidth(i.plan));
    let p = photo_px(i.plan);
    let dx = dpdx(p);
    let dy = dpdy(p);
    let d = works_distance(i.plan);
    if (d < 0.0) {
        discard;
    }
    // Within the field's reach (a few cells), however large the pixel.
    let fade = clamp(d / max(min(1.5 * pixel, 2.0 / u.terrain.w), 1e-4), 0.0, 1.0);
    let c = terrain_colour(i, dx, dy);
    return vec4<f32>(c.rgb, mix(1.0, u.window.x, fade));
}

// A surface other than the reference (F21-07): its own colour lit like the ground, translucent.
// rgb = linear colour, a = opacity.
struct Surface {
    colour: vec4<f32>,
};
@group(1) @binding(0) var<uniform> surface: Surface;

@fragment
fn fs_surface(i: TerrainOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    let hs = max(dot(n, u.t_light.xyz), 0.0);
    let lit = u.t_weights.x * (0.7 + 0.3 * clamp(n.z, 0.0, 1.0)) + u.t_weights.y * hs;
    let b = select(u.t_weights.z, lit, u.t_light.w > 0.5);
    return vec4<f32>(to_target(tone(surface.colour.rgb * b)), surface.colour.a);
}

// The «Densidad» layer (F21-04): `terrain_quality::SparseMask`, a byte per plan cell, marked
// where a triangle of the full TIN is longer than the user's threshold.
struct Density {
    // xy = corner of the first cell (project-local), z = 1 / its cell side, w = opacity.
    area: vec4<f32>,
    colour: vec4<f32>,
};
@group(1) @binding(0) var<uniform> density: Density;
@group(1) @binding(1) var sparse: texture_2d<f32>;

// Over the ground already drawn, on its depth: a hatch where the survey is sparse. Nothing is
// filled or smoothed: the ground under it is the same TIN.
@fragment
fn fs_terrain_density(i: TerrainOut) -> @location(0) vec4<f32> {
    if (works_distance(i.plan) >= 0.0) {
        discard;
    }
    let size = vec2<f32>(textureDimensions(sparse));
    let uv = (i.plan - density.area.xy) * density.area.z / size;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        discard;
    }
    if (textureSampleLevel(sparse, works_sampler, uv, 0.0).r < 0.5) {
        discard;
    }
    let stripe = fract((i.clip.x - i.clip.y) / 9.0) < 0.4;
    let alpha = select(0.55 * density.area.w, min(1.0, 1.45 * density.area.w), stripe);
    return vec4<f32>(to_target(density.colour.rgb), alpha);
}

struct ContourIn {
    @location(0) a: vec3<f32>,
    @location(1) b: vec3<f32>,
    @location(2) index: f32,
};

struct ContourOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) plan: vec2<f32>,
    @location(1) index: f32,
};

// Raised by a few pixels' worth of height at its depth, so the line is not lost in the ground it
// lies on (the tile's own error is already in its height).
fn contour_clip(p: vec3<f32>) -> vec4<f32> {
    let c = u.vp * vec4<f32>(p, 1.0);
    return u.vp * vec4<f32>(p + vec3<f32>(0.0, 0.0, u.contour.x * max(c.w, 0.0)), 1.0);
}

// One segment per instance, widened on screen into a quad of six vertices.
@vertex
fn vs_contour(@builtin(vertex_index) v: u32, i: ContourIn) -> ContourOut {
    var o: ContourOut;
    let ca = contour_clip(i.a);
    let cb = contour_clip(i.b);
    let far_end = v == 1u || v == 2u || v == 4u;
    let left = v == 2u || v == 4u || v == 5u;
    o.plan = select(i.a.xy, i.b.xy, far_end);
    o.index = i.index;
    if (ca.w <= 1e-4 || cb.w <= 1e-4) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return o;
    }
    let half = u.contour.yz * 0.5;
    let along = cb.xy / cb.w * half - ca.xy / ca.w * half;
    let length_px = length(along);
    let d = select(vec2<f32>(1.0, 0.0), along / length_px, length_px > 1e-6);
    let width = mix(u.contour_style.y, u.contour_style.x, i.index);
    let offset = vec2<f32>(-d.y, d.x) * select(-0.5, 0.5, left) * width / half;
    let c = select(ca, cb, far_end);
    o.clip = vec4<f32>(c.xy + offset * c.w, c.z, c.w);
    return o;
}

@fragment
fn fs_contour(i: ContourOut) -> @location(0) vec4<f32> {
    if (works_distance(i.plan) >= 0.0) {
        discard;
    }
    let alpha = mix(u.contour_style.w, u.contour_style.z, i.index);
    return vec4<f32>(to_target(u.contour_colour.rgb), alpha);
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let lit = piece_light(i.col, i.normal, u.eye.xyz - i.world, u.light.xyz);
    return vec4<f32>(to_target(tone(lit)) + vec3<f32>(dither(i.clip.xy)), 1.0);
}
"#;

/// Lo que la app deja listo para el pase 3D.
///
/// La escena y la cámara van por separado (F14-02): mover la cámara solo cambia la matriz y el
/// plan (qué instancias, con qué LOD); la escena se regenera cuando cambia lo que la define
/// (proyecto, capas, biblioteca) y entonces sube `generation`. Los bytes se comparten con el
/// compositor sin copiarlos (F14-03).
#[derive(Clone, Debug)]
pub struct Geometry {
    pub scene: Arc<Scene>,
    pub plan: Arc<DrawPlan>,
    /// Matriz vista-proyección en columnas, con la exageración vertical incluida.
    pub view_proj: [f32; 16],
    pub px_per_metre: f32,
    /// The camera's eye, before the vertical exaggeration: the highlight looks from there.
    pub eye: [f32; 3],
    /// Sube cada vez que se regenera la escena; el compositor solo la vuelve a subir entonces.
    pub generation: u64,
    /// Tope de bytes de GPU de la escena; el compositor lo baja al límite del dispositivo.
    pub budget: u64,
    /// Project whose terrain the pass draws as tiles (F21-06 part B), with the terrain layer on.
    /// The scene never carries the terrain: at 5 M points its full mesh took 5.6 GB.
    pub terrain: Option<Arc<Project>>,
    /// The camera's view of the terrain pyramid.
    pub lod_view: Option<LodView>,
    pub z_scale: f32,
    /// How much terrain the pass draws: set from the adapter and the frame time (F21-11). The same
    /// budget and tolerance pick the levels of the network and the pieces (F21-12).
    pub detail: TerrainDetail,
    /// The orbit pivot: what is near it gets its detail first (F21-12).
    pub focus: Option<Focus>,
    /// The level each object had in the last plan, for the hysteresis between levels.
    pub lod_memory: LodMemory,
    /// How the terrain looks: light and ramp (F21-01).
    pub terrain_look: TerrainLook,
    /// Where the terrain opens so the works show (F21-09), and how (F21-09b).
    pub works_window: Option<Arc<WorksMask>>,
    pub works_style: WorksStyle,
    /// The contour lines of the terrain, when they are on (F21-02).
    pub contours: Option<Arc<ContourSet>>,
    /// Height the contours rise per metre of depth, a few pixels' worth at this camera.
    pub contour_lift: f32,
    /// The sparse zones of the survey, when the «Densidad» layer is on (F21-04).
    pub density: Option<Arc<SparseMask>>,
    /// The visible surfaces other than the reference (F21-07) and the project they are in.
    pub other_surfaces: Vec<SurfaceDraw>,
    pub surfaces_of: Option<Arc<Project>>,
}

impl Default for Geometry {
    fn default() -> Self {
        Geometry {
            scene: Arc::default(),
            plan: Arc::default(),
            view_proj: [0.0; 16],
            px_per_metre: 1.0,
            eye: [0.0; 3],
            generation: 0,
            budget: api::escena::pase3d::GPU_BUDGET,
            terrain: None,
            lod_view: None,
            z_scale: 1.0,
            detail: crate::detail::LEVELS[crate::detail::F21_06_LEVEL],
            focus: None,
            lod_memory: LodMemory::default(),
            terrain_look: TerrainLook::default(),
            works_window: None,
            works_style: WorksStyle::default(),
            contours: None,
            contour_lift: 0.0,
            density: None,
            other_surfaces: Vec::new(),
            surfaces_of: None,
        }
    }
}

impl Geometry {
    #[cfg(test)]
    pub fn load(&mut self, p: &redes_core::api::Project, layers: redes_core::api::escena::Layers) {
        self.load_with_models(p, layers, &[], &Default::default(), &mut Default::default());
    }

    /// Solo la cámara: matriz con la exageración vertical alrededor de la cota del objetivo y el
    /// plan de dibujo (recorte y LOD) para ella.
    pub fn set_camera(&mut self, cam: &redes_core::api::escena::Camera) {
        let aspect = if cam.viewport[1] > 1.0 {
            cam.viewport[0] / cam.viewport[1]
        } else {
            1.6
        };
        self.view_proj = cam.matriz(aspect, cam.z_scale as f32);
        self.px_per_metre = api::escena::pase3d::px_per_metre(cam);
        self.eye = eye_before_exaggeration(cam);
        self.z_scale = cam.z_scale as f32;
        self.focus = Some(Focus {
            point: cam.target,
            eye_distance: cam.distance,
        });
        self.lod_view = self
            .terrain
            .as_ref()
            .or(self.surfaces_of.as_ref())
            .map(|p| api::terreno::teselas::lod_view(cam, p.origin, self.detail.tolerance_px));
        self.contour_lift = self.lod_view.as_ref().map_or(0.0, |v| {
            (CONTOUR_LIFT_PX / (v.pixels_per_radian.max(1e-6) * cam.z_scale.max(1e-3))) as f32
        });
        self.replan();
    }

    /// Another detail: the terrain's next selection and the network's plan use its budget and
    /// tolerance.
    pub fn set_detail(&mut self, detail: TerrainDetail) {
        self.detail = detail;
        if let Some(view) = &mut self.lod_view {
            view.tolerance_px = detail.tolerance_px;
        }
        self.replan();
    }

    /// The reference surface alone, when its layer is on. Call before `set_camera`.
    #[cfg(test)]
    pub fn set_terrain(&mut self, project: &Arc<Project>, visible: bool) {
        self.set_surfaces(project, visible, Vec::new());
    }

    /// The reference surface and the `others` the user shows (F21-07), when the terrain layer is
    /// on. Call before `set_camera`.
    pub fn set_surfaces(
        &mut self,
        project: &Arc<Project>,
        visible: bool,
        others: Vec<SurfaceDraw>,
    ) {
        self.terrain = (visible && project.terrain.is_some()).then(|| Arc::clone(project));
        self.other_surfaces = if visible { others } else { Vec::new() };
        self.surfaces_of = (!self.other_surfaces.is_empty()).then(|| Arc::clone(project));
    }

    /// Surfaces this frame draws: the reference and the others shown.
    pub fn visible_surfaces(&self) -> usize {
        usize::from(self.terrain.is_some()) + self.other_surfaces.len()
    }

    /// Triangles each visible surface may draw: together they keep one surface's budget.
    pub fn surface_budget(&self) -> usize {
        api::terreno::teselas::split_budget(
            self.detail.triangle_budget as u64,
            self.visible_surfaces(),
        ) as usize
    }

    /// The tiles the camera selects, once the pyramid is there.
    pub fn terrain_selection(&self) -> Vec<SelectedTile> {
        let pyramid = self
            .terrain
            .as_ref()
            .and_then(|p| p.terrain.as_ref())
            .and_then(|t| t.pyramid());
        match (pyramid, &self.lod_view) {
            (Some(pyramid), Some(view)) => {
                terrain_gpu::select(pyramid, view, self.surface_budget())
            }
            _ => Vec::new(),
        }
    }

    /// Triangles of terrain the camera selects on every visible surface (the status bar adds them
    /// to the scene's).
    pub fn terrain_triangles(&self) -> usize {
        let selected = self.terrain_selection();
        let reference = self
            .terrain
            .as_ref()
            .and_then(|p| p.terrain.as_ref())
            .and_then(|t| t.pyramid())
            .map_or(0, |pyramid| {
                api::terreno::teselas::selected_triangles(pyramid, &selected)
            });
        let (Some(project), Some(view)) = (&self.surfaces_of, &self.lod_view) else {
            return reference;
        };
        let others: usize = self
            .other_surfaces
            .iter()
            .filter_map(|d| SurfaceRef::Named(d.name.clone()).of(project)?.pyramid())
            .map(|pyramid| {
                let chosen = terrain_gpu::select(pyramid, view, self.surface_budget());
                api::terreno::teselas::selected_triangles(pyramid, &chosen)
            })
            .sum();
        reference + others
    }

    /// Regenera la escena (solo cuando algo la cambia), con los modelos de la biblioteca.
    pub fn load_with_models(
        &mut self,
        p: &redes_core::api::Project,
        layers: redes_core::api::escena::Layers,
        models: &[crate::modelos::Instancia],
        pipes: &redes_core::api::escena::PipePieces,
        pieces: &mut redes_core::api::escena::CachePiezas,
    ) {
        let placed: Vec<api::escena::pase3d::PlacedModel> = models
            .iter()
            .map(|m| api::escena::pase3d::PlacedModel {
                position: m.pos,
                mesh: Arc::clone(&m.malla),
                reduced: Some(Arc::clone(&m.reducida)),
                rotation_deg: m.giro,
                replaces: Some(m.nodo),
            })
            .collect();
        let without_terrain = redes_core::api::escena::Layers {
            terreno: false,
            ..layers
        };
        self.scene = Arc::new(Scene::build_with_pipes(
            p,
            without_terrain,
            &placed,
            pipes,
            pieces,
            self.budget,
        ));
        // Nunca vuelve a 0: el compositor usa 0 para «búfer vacío, hay que subir».
        self.generation = self.generation.wrapping_add(1).max(1);
        self.lod_memory.forget();
        self.replan();
    }

    /// The draw plan of the camera with the levels of the current detail (F21-12).
    fn replan(&mut self) {
        let options = PlanOptions {
            detail: SceneDetail::of_level(self.detail.triangle_budget, self.detail.tolerance_px),
            focus: self.focus,
        };
        self.plan = Arc::new(api::escena::pase3d::plan_with(
            &self.scene,
            &self.view_proj,
            self.px_per_metre,
            &options,
            &mut self.lod_memory,
        ));
    }

    /// Plans again while cells wait for their near pipes (VR-04): a plan builds a share of them
    /// and draws the others six-sided. The window asks for one more plan per frame; a capture,
    /// which is one frame, asks for `all` of them before it.
    pub fn build_waiting_near_cells(&mut self, all: bool) {
        let mut plans_left = if all { self.scene.batches.len() } else { 1 };
        while self.plan.near_pending > 0 && plans_left > 0 {
            self.replan();
            plans_left -= 1;
        }
    }

    /// Lo que el compositor toma en un frame: el plan siempre (un puntero); la escena solo si es
    /// de otra generación que la ya subida.
    pub fn take(&self, uploaded: u64) -> Snapshot {
        Snapshot {
            upload: (self.generation != uploaded).then(|| Arc::clone(&self.scene)),
            plan: Arc::clone(&self.plan),
            view_proj: self.view_proj,
            eye: self.eye,
            generation: self.generation,
            terrain: self.terrain.clone(),
            lod_view: self.lod_view.clone(),
            z_scale: self.z_scale,
            terrain_budget: self.surface_budget(),
            visible_surfaces: self.visible_surfaces(),
            other_surfaces: self.other_surfaces.clone(),
            surfaces_of: self.surfaces_of.clone(),
            terrain_look: self.terrain_look,
            works_window: self.works_window.clone(),
            works_style: self.works_style,
            contours: self.contours.clone(),
            contour_lift: self.contour_lift,
            density: self.density.clone(),
        }
    }

    /// Where the pass is seen from and lit by.
    pub fn view(&self) -> SceneView {
        SceneView::new(self.view_proj, self.eye, &self.terrain_look)
    }
}

/// Where the pass is seen from and lit by (F24-02): the matrix, the eye the highlight looks from
/// and the sun, the terrain's own so the pieces and the ground are lit alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneView {
    pub view_proj: [f32; 16],
    pub eye: [f32; 3],
    pub sun: [f32; 3],
}

impl SceneView {
    pub fn new(view_proj: [f32; 16], eye: [f32; 3], look: &TerrainLook) -> SceneView {
        SceneView {
            view_proj,
            eye,
            sun: look.light().map(|c| c as f32),
        }
    }
}

/// The eye in the pass's metres: the matrix stretches heights around the target's, so the eye
/// it looks from comes back by the inverse stretch.
fn eye_before_exaggeration(cam: &redes_core::api::escena::Camera) -> [f32; 3] {
    let [x, y, z] = cam.eye();
    let k = cam.z_scale.max(1e-3);
    let base = cam.target[2];
    [x as f32, y as f32, (base + (z - base) / k) as f32]
}

/// Lectura de un frame: con el mutex tomado solo se copian la matriz y dos punteros.
pub struct Snapshot {
    /// Escena que hay que subir a la GPU, o `None` si los búferes ya tienen esta generación.
    pub upload: Option<Arc<Scene>>,
    pub plan: Arc<DrawPlan>,
    pub view_proj: [f32; 16],
    pub eye: [f32; 3],
    pub generation: u64,
    pub terrain: Option<Arc<Project>>,
    pub lod_view: Option<LodView>,
    pub z_scale: f32,
    /// One visible surface's share of the triangle budget.
    pub terrain_budget: usize,
    pub visible_surfaces: usize,
    pub other_surfaces: Vec<SurfaceDraw>,
    pub surfaces_of: Option<Arc<Project>>,
    pub terrain_look: TerrainLook,
    pub works_window: Option<Arc<WorksMask>>,
    pub works_style: WorksStyle,
    pub contours: Option<Arc<ContourSet>>,
    pub contour_lift: f32,
    pub density: Option<Arc<SparseMask>>,
}

impl Snapshot {
    pub fn view(&self) -> SceneView {
        SceneView::new(self.view_proj, self.eye, &self.terrain_look)
    }
}

/// Pixels of height the contour lines rise over the ground at their depth.
const CONTOUR_LIFT_PX: f64 = 2.0;

struct SceneBuffers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    instance_capacity: u64,
    /// Plan whose instances are in `instances`.
    plan: Option<Arc<DrawPlan>>,
    /// The near pipes of the cells that plan draws close up, by cell (VR-04).
    near: HashMap<usize, NearBuffers>,
}

/// The near pipes of one cell on the device, and the mesh they were uploaded from.
struct NearBuffers {
    mesh: Arc<NearMesh>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}

impl NearBuffers {
    fn upload(device: &wgpu::Device, queue: &wgpu::Queue, mesh: &Arc<NearMesh>) -> NearBuffers {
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
        NearBuffers {
            mesh: Arc::clone(mesh),
            vertices: buffer(
                "redes-3d-cerca-vertices",
                &mesh.vertices,
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "redes-3d-cerca-indices",
                &mesh.indices,
                wgpu::BufferUsages::INDEX,
            ),
        }
    }
}

/// The ground's three ways of drawing: plain, cut by the works window, and the translucent
/// window over the works (F21-09b).
struct TerrainPipelines {
    plain: wgpu::RenderPipeline,
    cut: wgpu::RenderPipeline,
    window: wgpu::RenderPipeline,
}

struct Resources {
    pipeline: wgpu::RenderPipeline,
    terrain: TerrainPipelines,
    /// The same with the orthophoto compiled in (F21-03), only while a photo is drawn.
    terrain_photo: TerrainPipelines,
    contour_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    bind_layout: wgpu::BindGroupLayout,
    bind: wgpu::BindGroup,
    /// The works window on the device and the mask it came from; `None`: no window.
    works: Option<(Arc<WorksMask>, wgpu::BindGroup)>,
    density_pipeline: wgpu::RenderPipeline,
    density_layout: wgpu::BindGroupLayout,
    /// The surfaces other than the reference (F21-07).
    surface_pipeline: wgpu::RenderPipeline,
    surface_layout: wgpu::BindGroupLayout,
    /// The orthophoto's group of the terrain pipelines, and the one that draws none (F21-03).
    photo_layout: wgpu::BindGroupLayout,
    no_photo: wgpu::BindGroup,
    /// The «Densidad» layer on the device and the mask it came from; `None`: off.
    density: Option<(Arc<SparseMask>, wgpu::BindGroup)>,
    depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    uniform: wgpu::Buffer,
    scene: Option<SceneBuffers>,
}

/// Compositor que dibuja el modelo en 3D y luego la interfaz encima.
pub struct Compositor3d {
    uploaded_generation: u64,
    resources: Option<Resources>,
    tiles: Option<TerrainTiles>,
    contours: Option<ContourTiles>,
    photo: Option<PhotoTiles>,
    surfaces: Vec<SurfaceTiles>,
    /// A visible surface other than the reference is still building its pyramid.
    waiting_for_surface: bool,
    /// The plan last drawn left cells waiting for their near pipes: the next frame plans again.
    waiting_for_near_cells: bool,
    works_style: WorksStyle,
    contour_lift: f32,
    streaming: Streaming,
    /// Device pixels per layout point: the orthophoto picks its level by the pixels the GPU
    /// fills, the camera counts points (F21-03k).
    device_px_per_point: f64,
    /// The project has a terrain to draw but its pyramid is still being built.
    waiting_for_pyramid: bool,
    /// The terrain's vertical exaggeration and look, as the shader reads them.
    terrain_uniform: [f32; 4 + GPU_UNIFORM_FLOATS],
    adapter_just_found: bool,
    /// The redesign's light over the frame (F18-19, F18-20).
    light: crate::lighting::FrameLight,
    /// The frame's encoding as Rune blends it (`Frame::srgb_blend`); `None` outside a window
    /// frame (the bench, the tests): then the target's format says.
    srgb_blend: Option<bool>,
    /// The card's class, read once: the light is on by itself only on a dedicated one.
    light_class: Option<DeviceClass>,
}

/// Bytes of the shared uniform: matrix, light, exaggeration, the terrain's look, the works window
/// and the contours.
const UNIFORM_BYTES: u64 = 96 + 4 * GPU_UNIFORM_FLOATS as u64 + 80;
/// Where the works window's and the contours' `vec4`s start in the uniform, in floats.
const WINDOW_SLOT: usize = 24 + GPU_UNIFORM_FLOATS;
/// Where the eye's `vec4` starts, after the contours'.
const EYE_SLOT: usize = WINDOW_SLOT + 16;

/// Tope de la escena para un dispositivo cuyo `max_buffer_size` es `limit`.
///
/// La escena entera (vértices + índices + instancias) no pasa de `api::escena::pase3d::GPU_BUDGET`, así que
/// tampoco pasa ninguno de sus búferes. Antes el tope era 512 MB fijo y una GPU con 256 MB
/// entraba en pánico al crear el búfer con ~5k pozos.
pub fn device_budget(limit: u64) -> u64 {
    let budget = limit.min(api::escena::pase3d::GPU_BUDGET);
    (budget / 4 * 4).max(4)
}

fn vertex_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const VERTEX: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
    const INSTANCE: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        3 => Float32x3,
        4 => Float32x3,
        5 => Float32x2,
        6 => Float32x2
    ];
    [
        wgpu::VertexBufferLayout {
            array_stride: VERTEX_BYTES as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX,
        },
        wgpu::VertexBufferLayout {
            array_stride: INSTANCE_BYTES as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INSTANCE,
        },
    ]
}

/// The terrain's part of the uniform: the exaggeration, then the look over the terrain's heights.
fn terrain_uniform(
    z_scale: f32,
    look: &TerrainLook,
    heights: (f64, f64),
) -> [f32; 4 + GPU_UNIFORM_FLOATS] {
    let mut u = [0f32; 4 + GPU_UNIFORM_FLOATS];
    u[2] = z_scale;
    u[4..].copy_from_slice(&look.gpu_uniform(heights));
    u
}

pub(crate) fn terrain_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const TERRAIN: [wgpu::VertexAttribute; 2] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm16x2];
    wgpu::VertexBufferLayout {
        array_stride: TILE_VERTEX_BYTES as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &TERRAIN,
    }
}

impl Compositor3d {
    /// A `--snap` capture is one frame: its terrain tiles are built before it, not streamed.
    pub fn new() -> Compositor3d {
        let snapshot = std::env::args().any(|a| a == "--snap");
        Compositor3d::with_streaming(if snapshot {
            Streaming::Immediate
        } else {
            Streaming::Spread
        })
    }

    pub fn with_streaming(streaming: Streaming) -> Compositor3d {
        Compositor3d {
            uploaded_generation: 0,
            resources: None,
            tiles: None,
            contours: None,
            photo: None,
            surfaces: Vec::new(),
            waiting_for_surface: false,
            waiting_for_near_cells: false,
            works_style: WorksStyle::default(),
            contour_lift: 0.0,
            streaming,
            device_px_per_point: 1.0,
            waiting_for_pyramid: false,
            terrain_uniform: [0.0; 4 + GPU_UNIFORM_FLOATS],
            adapter_just_found: false,
            light: crate::lighting::FrameLight::default(),
            srgb_blend: None,
            light_class: None,
        }
    }

    pub fn set_streaming(&mut self, streaming: Streaming) {
        self.streaming = streaming;
    }

    /// How the target blends (Frame::srgb_blend) for a pass drawn outside a window frame: the
    /// bench draws into the light's linear frame (F18-19).
    pub(crate) fn set_srgb_blend(&mut self, srgb_blend: Option<bool>) {
        self.srgb_blend = srgb_blend;
    }

    /// The window's scale: device pixels per layout point.
    pub(crate) fn set_device_px_per_point(&mut self, scale: f64) {
        self.device_px_per_point = scale;
    }

    /// The terrain tiles on the GPU, if any (the bench reads its figures).
    pub(crate) fn terrain_tiles(&self) -> Option<&TerrainTiles> {
        self.tiles.as_ref()
    }

    /// Brings the camera's terrain tiles towards the GPU and chooses what this frame draws.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_terrain(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        terrain: Option<&Arc<Project>>,
        view: Option<&LodView>,
        z_scale: f32,
        triangle_budget: usize,
        visible_surfaces: usize,
        look: &TerrainLook,
    ) {
        let surface = SurfaceRef::Reference;
        let key = terrain.and_then(|p| terrain_gpu::surface_key(p, &surface));
        self.waiting_for_pyramid = terrain.is_some() && key.is_none();
        let (Some(project), Some(key), Some(view)) = (terrain, key, view) else {
            self.tiles = None;
            return;
        };
        let max_buffer = device.limits().max_buffer_size;
        let cache_budget = surface_cache_budget(max_buffer, visible_surfaces);
        if self.tiles.as_ref().is_none_or(|t| t.key() != key) {
            self.tiles = TerrainTiles::new(Arc::clone(project), surface, max_buffer, cache_budget);
        }
        let Some(tiles) = self.tiles.as_mut() else {
            return;
        };
        tiles.follow(project);
        tiles.set_cache_budget(cache_budget);
        let Some(pyramid) = project.terrain.as_ref().and_then(|t| t.pyramid()) else {
            return;
        };
        let selected = terrain_gpu::select(pyramid, view, triangle_budget);
        tiles.set_smoothing(look.smoothing.then_some(triangle_budget));
        tiles.prepare(device, queue, &selected, self.streaming);
        self.terrain_uniform = terrain_uniform(
            z_scale,
            look,
            (
                f64::from(tiles.z_min),
                f64::from(tiles.z_min + tiles.z_span),
            ),
        );
    }

    /// Brings the tiles of the other visible surfaces towards the GPU (F21-07). Call after
    /// [`Compositor3d::prepare_terrain`]: without a reference surface their light and
    /// exaggeration come from here.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_surfaces(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: Option<&Arc<Project>>,
        draws: &[SurfaceDraw],
        view: Option<&LodView>,
        z_scale: f32,
        triangle_budget: usize,
        visible_surfaces: usize,
        look: &TerrainLook,
    ) {
        let (Some(project), Some(view), Some(r)) = (project, view, &self.resources) else {
            self.surfaces.clear();
            self.waiting_for_surface = false;
            return;
        };
        self.waiting_for_surface = draws.iter().any(|d| {
            SurfaceRef::Named(d.name.clone())
                .of(project)
                .is_some_and(|t| t.pyramid().is_none())
        });
        let frame = SurfaceFrame {
            project,
            draws,
            view,
            triangle_budget,
            cache_budget: surface_cache_budget(device.limits().max_buffer_size, visible_surfaces),
            streaming: self.streaming,
        };
        crate::surface_gpu::prepare(&mut self.surfaces, device, queue, &r.surface_layout, &frame);
        if self.tiles.is_none()
            && let Some(first) = self.surfaces.first()
        {
            let t = first.tiles();
            self.terrain_uniform = terrain_uniform(
                z_scale,
                look,
                (f64::from(t.z_min), f64::from(t.z_min + t.z_span)),
            );
        }
    }

    /// The other surfaces on the GPU (the bench reads their figures).
    pub(crate) fn surface_tiles(&self) -> impl Iterator<Item = &TerrainTiles> {
        self.surfaces.iter().map(SurfaceTiles::tiles)
    }

    pub(crate) fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) {
        let stale = match &self.resources {
            None => true,
            Some(r) => r.size != size || r.format != format,
        };
        if !stale {
            return;
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("redes-3d"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let bind_layout = scene_bind_layout(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("redes-3d-layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let pipeline = piece_pipeline(device, &layout, &shader, format);
        let photo_layout = ortho_gpu::bind_layout(device);
        let terrain_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("redes-3d-terreno-layout"),
            bind_group_layouts: &[Some(&bind_layout), Some(&photo_layout)],
            immediate_size: 0,
        });
        let terrain_shader = TerrainShader {
            device,
            layout: &terrain_layout,
            shader: &shader,
            format,
        };
        let terrain = terrain_shader.pipelines(false);
        let terrain_photo = terrain_shader.pipelines(true);
        let contour_pipeline = contour_pipeline(device, &layout, &shader, format);
        let density_layout = density_bind_layout(device);
        let surface_layout = crate::surface_gpu::bind_layout(device);
        let surface_pipeline =
            crate::surface_gpu::pipeline(device, &bind_layout, &surface_layout, &shader, format);
        let density_pipeline =
            density_pipeline(device, &bind_layout, &density_layout, &shader, format);
        let sampler = works_window_sampler(device);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("redes-3d-uniforme"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let no_window = mask_texture(device, 1, 1);
        let bind = bind_group(device, &bind_layout, &uniform, &no_window, &sampler);
        let (depth, depth_view) = depth_target(device, size);
        self.resources = Some(Resources {
            pipeline,
            terrain,
            terrain_photo,
            contour_pipeline,
            sampler,
            bind_layout,
            bind,
            works: None,
            density_pipeline,
            density_layout,
            surface_pipeline,
            surface_layout,
            no_photo: ortho_gpu::no_photo(device, queue, &photo_layout),
            photo_layout,
            density: None,
            depth,
            depth_view,
            size,
            format,
            uniform,
            scene: None,
        });
        // Recursos nuevos = sin búferes de escena: hay que volver a subirla.
        self.uploaded_generation = 0;
        self.photo = None;
        self.surfaces.clear();
    }

    pub(crate) fn upload_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
    ) {
        let Some(r) = self.resources.as_mut() else {
            return;
        };
        let buffer = |label: &str, size: u64, usage: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size.max(4),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let vertices = buffer(
            "redes-3d-vertices",
            scene.vertices.len() as u64,
            wgpu::BufferUsages::VERTEX,
        );
        let indices = buffer(
            "redes-3d-indices",
            scene.indices.len() as u64,
            wgpu::BufferUsages::INDEX,
        );
        let instance_capacity = scene.instance_buffer_bytes() as u64;
        let instances = buffer(
            "redes-3d-instancias",
            instance_capacity,
            wgpu::BufferUsages::VERTEX,
        );
        queue.write_buffer(&vertices, 0, &scene.vertices);
        queue.write_buffer(&indices, 0, &scene.indices);
        r.scene = Some(SceneBuffers {
            vertices,
            indices,
            instances,
            instance_capacity,
            plan: None,
            near: HashMap::new(),
        });
    }

    /// Puts the works window on the device when it changed: one texture of a byte per cell. A
    /// mask wider than the device allows draws the whole terrain.
    pub(crate) fn prepare_works_window(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mask: Option<&Arc<WorksMask>>,
        style: WorksStyle,
    ) {
        self.works_style = style;
        let Some(r) = self.resources.as_mut() else {
            return;
        };
        let Some(mask) = mask else {
            r.works = None;
            return;
        };
        if r.works.as_ref().is_some_and(|(m, _)| Arc::ptr_eq(m, mask)) {
            return;
        }
        let side = device.limits().max_texture_dimension_2d;
        if mask.width > side || mask.height > side {
            r.works = None;
            return;
        }
        let texture = mask_texture(device, mask.width, mask.height);
        queue.write_texture(
            texture.as_image_copy(),
            &mask.cells,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(mask.width),
                rows_per_image: Some(mask.height),
            },
            wgpu::Extent3d {
                width: mask.width,
                height: mask.height,
                depth_or_array_layers: 1,
            },
        );
        let bind = bind_group(device, &r.bind_layout, &r.uniform, &texture, &r.sampler);
        r.works = Some((Arc::clone(mask), bind));
    }

    /// Puts the «Densidad» layer's mask on the device when it changed (F21-04): one texture of a
    /// byte per cell and its corner, cell and colour. A mask wider than the device allows is not
    /// drawn.
    pub(crate) fn prepare_density(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mask: Option<&Arc<SparseMask>>,
    ) {
        let Some(r) = self.resources.as_mut() else {
            return;
        };
        let Some(mask) = mask else {
            r.density = None;
            return;
        };
        if r.density
            .as_ref()
            .is_some_and(|(m, _)| Arc::ptr_eq(m, mask))
        {
            return;
        }
        let side = device.limits().max_texture_dimension_2d;
        if mask.width > side || mask.height > side {
            r.density = None;
            return;
        }
        let texture = mask_texture(device, mask.width, mask.height);
        queue.write_texture(
            texture.as_image_copy(),
            &mask.cells,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(mask.width),
                rows_per_image: Some(mask.height),
            },
            wgpu::Extent3d {
                width: mask.width,
                height: mask.height,
                depth_or_array_layers: 1,
            },
        );
        let numbers: [f32; 8] = [
            mask.min[0] as f32,
            mask.min[1] as f32,
            (1.0 / mask.cell_m) as f32,
            SPARSE_OPACITY,
            SPARSE_COLOUR[0],
            SPARSE_COLOUR[1],
            SPARSE_COLOUR[2],
            1.0,
        ];
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("redes-3d-densidad"),
            size: std::mem::size_of_val(&numbers) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform, 0, bytemap(&numbers));
        let view = texture.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("redes-3d-densidad"),
            layout: &r.density_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        r.density = Some((Arc::clone(mask), bind));
    }

    /// The contours of the terrain tiles drawn this frame (F21-02), when they are on. Call after
    /// [`Compositor3d::prepare_terrain`], which chooses those tiles.
    pub(crate) fn prepare_contours(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        snap: &Snapshot,
    ) {
        self.contour_lift = snap.contour_lift;
        let settings = snap.terrain_look.contours;
        let (Some(set), Some(project), Some(view), Some(tiles), true) = (
            &snap.contours,
            &snap.terrain,
            &snap.lod_view,
            &self.tiles,
            settings.shown,
        ) else {
            self.contours = None;
            return;
        };
        if !self
            .contours
            .as_ref()
            .is_some_and(|c| c.matches(set, &settings, snap.terrain_look.smoothing))
        {
            self.contours = Some(ContourTiles::new(
                Arc::clone(set),
                settings,
                snap.terrain_look.smoothing,
                Arc::clone(project),
            ));
        }
        let drawn = tiles.drawn().to_vec();
        if let Some(c) = self.contours.as_mut() {
            c.prepare(device, queue, &drawn, view, self.streaming);
        }
    }

    /// The orthophoto's tiles the camera needs (F21-03), on the terrain being drawn. Call after
    /// [`Compositor3d::prepare_terrain`].
    pub(crate) fn prepare_photo(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        snap: &Snapshot,
    ) {
        let settings = snap.terrain_look.photo;
        let found = snap.terrain.as_ref().and_then(|p| {
            let o = p.ortofoto.as_ref()?;
            Some((
                Arc::clone(o.store.as_ref()?),
                o.data.blake3.clone(),
                p.origin,
            ))
        });
        let (true, Some(r), Some((store, key, origin)), Some(view), Some(tiles)) = (
            settings.shown,
            &self.resources,
            found,
            &snap.lod_view,
            &self.tiles,
        ) else {
            self.photo = None;
            return;
        };
        // The drawn tiles already know the heights: `Terrain::z_range` walks every point, 6 ms a
        // frame at 5 M (docs/21 §4.23).
        let z_range = (
            f64::from(tiles.z_min),
            f64::from(tiles.z_min + tiles.z_span),
        );
        if self.photo.as_ref().is_none_or(|t| t.key() != key) {
            self.photo = Some(PhotoTiles::new(device, &r.photo_layout, store, &key));
        }
        let view = redes_core::api::ortofoto::PhotoView::new(
            view,
            f64::from(snap.z_scale),
            view.tolerance_px,
            z_range,
            self.device_px_per_point,
        );
        let ground = snap.terrain.as_ref().and_then(|p| p.terrain.as_ref());
        if let Some(photo) = self.photo.as_mut() {
            let view = match ground {
                Some(t) => view.with_heights(photo.heights_for(t)),
                None => view,
            };
            photo.prepare(
                queue,
                &view,
                &settings,
                [origin.x, origin.y],
                self.streaming,
            );
        }
    }

    /// The orthophoto on the GPU, if any (the bench reads its figures).
    pub(crate) fn photo_tiles(&self) -> Option<&PhotoTiles> {
        self.photo.as_ref()
    }

    /// The contours on the GPU, if any (the bench reads its figures).
    pub(crate) fn contour_tiles(&self) -> Option<&ContourTiles> {
        self.contours.as_ref()
    }

    /// Puts a new plan on the device: its instances, and the near pipes of the cells it draws
    /// close up that are not there yet. The near pipes of a cell it no longer draws are let go.
    pub(crate) fn upload_plan(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plan: &Arc<DrawPlan>,
    ) {
        let Some(b) = self.resources.as_mut().and_then(|r| r.scene.as_mut()) else {
            return;
        };
        if b.plan.as_ref().is_some_and(|p| Arc::ptr_eq(p, plan)) {
            return;
        }
        let n = plan.instances.len().min(b.instance_capacity as usize);
        queue.write_buffer(&b.instances, 0, &plan.instances[..n]);
        let drawn = |cell: usize, mesh: &Arc<NearMesh>| {
            let same = plan.near_draws.iter().find(|d| d.cell == cell);
            same.is_some_and(|d| Arc::ptr_eq(&d.mesh, mesh))
        };
        b.near.retain(|cell, held| drawn(*cell, &held.mesh));
        for d in &plan.near_draws {
            b.near
                .entry(d.cell)
                .or_insert_with(|| NearBuffers::upload(device, queue, &d.mesh));
        }
        b.plan = Some(Arc::clone(plan));
    }

    /// Cells whose near pipes are on the device now.
    #[cfg(test)]
    pub(crate) fn near_cells_uploaded(&self) -> usize {
        let scene = self.resources.as_ref().and_then(|r| r.scene.as_ref());
        scene.map_or(0, |b| b.near.len())
    }

    /// The device limit is only known here: a lower one rebuilds the scene with that budget.
    fn apply_device_budget(f: &mut Frame<'_, crate::State>) {
        let budget = device_budget(f.device.limits().max_buffer_size);
        let lower =
            f.rt.state
                .geom
                .lock()
                .map(|mut g| std::mem::replace(&mut g.budget, budget) != budget)
                .unwrap_or(false);
        if lower {
            f.rt.state.clave_malla = None;
            f.rt.state.rebuild();
        }
    }
}

impl Compositor<crate::State> for Compositor3d {
    fn render(&mut self, f: &mut Frame<'_, crate::State>) {
        let (device, queue, size, format) = (f.device, f.queue, f.size, f.format);
        self.adapter_just_found = f.rt.state.on_gpu_frame(device, f.dt);
        let lit = self.prepare_light(f);
        if !f.rt.state.draws_on_gpu() {
            self.draw_ui(f, lit);
            return;
        }
        Self::apply_device_budget(f);
        // La geometría la mantiene el estado de la app; el compositor solo la consume: el `Arc`
        // de la escena viene solo si hay una generación nueva que subir (F14-03).
        let geom = f.rt.state.geom.clone();
        // A capture is one frame: every near cell is built before it. The window builds a share
        // per frame, and only after it has drawn the plan that left cells waiting.
        let capture = self.streaming == Streaming::Immediate;
        let waiting = self.waiting_for_near_cells;
        let taken = geom.lock().map(|mut g| {
            if capture || waiting {
                g.build_waiting_near_cells(capture);
            }
            g.take(self.uploaded_generation)
        });
        let Ok(snap) = taken else {
            self.draw_ui(f, lit);
            return;
        };
        self.waiting_for_near_cells = snap.plan.near_pending > 0;
        if snap.generation == 0 {
            self.draw_ui(f, lit);
            return;
        }
        self.ensure(
            device,
            queue,
            size,
            if lit { crate::lighting::HDR } else { format },
        );
        if let Some(scene) = &snap.upload {
            self.upload_scene(device, queue, scene);
            self.uploaded_generation = snap.generation;
        }
        self.upload_plan(device, queue, &snap.plan);
        self.prepare_terrain(
            device,
            queue,
            snap.terrain.as_ref(),
            snap.lod_view.as_ref(),
            snap.z_scale,
            snap.terrain_budget,
            snap.visible_surfaces,
            &snap.terrain_look,
        );
        self.prepare_surfaces(
            device,
            queue,
            snap.surfaces_of.as_ref(),
            &snap.other_surfaces,
            snap.lod_view.as_ref(),
            snap.z_scale,
            snap.terrain_budget,
            snap.visible_surfaces,
            &snap.terrain_look,
        );
        self.prepare_works_window(device, queue, snap.works_window.as_ref(), snap.works_style);
        self.prepare_density(device, queue, snap.density.as_ref());
        self.prepare_contours(device, queue, &snap);
        self.set_device_px_per_point(f64::from(f.rt.env.scale.max(0.1)));
        self.prepare_photo(device, queue, &snap);
        if self.contours.as_ref().is_some_and(|c| c.uploaded) {
            f.rt.state.refresh_contour_labels();
        }
        if self.resources.is_none() {
            self.draw_ui(f, lit);
            return;
        }

        // El pase se limita al rectángulo del lienzo (en píxeles de dispositivo), no a la ventana:
        // si no, el modelo se estira y se dibuja debajo de los paneles.
        let escala = f.rt.env.scale.max(0.1);
        let rect = f.rt.state.canvas_rect;
        let (vx, vy, vw, vh) = (
            (rect[0] * escala).round().max(0.0) as u32,
            (rect[1] * escala).round().max(0.0) as u32,
            ((rect[2] * escala).round()).max(1.0) as u32,
            ((rect[3] * escala).round()).max(1.0) as u32,
        );
        let (vx, vy) = (
            vx.min(size.0.saturating_sub(1)),
            vy.min(size.1.saturating_sub(1)),
        );
        let vw = vw.min(size.0.saturating_sub(vx)).max(1);
        let vh = vh.min(size.1.saturating_sub(vy)).max(1);
        let scene_target = match self.light.base() {
            Some(base) if lit => base,
            _ => f.target,
        };
        self.draw_scene(
            queue,
            f.encoder,
            scene_target,
            [vx, vy, vw, vh],
            &snap.view(),
            &snap.plan,
        );
        if lit && self.lit_ui(f, false) {
            return;
        }

        // La interfaz se dibuja encima, reabriendo el pase sin limpiar el color.
        let count = f.rt.instances.len() as u32;
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, size);
        let mut hook = |_p: &mut wgpu::RenderPass<'_>, _s: &EffectSite<'_>| {};
        f.ui.encode_layers_with(f.encoder, &mut hook);
        let mut pase_ui = f.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("redes-ui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: f.target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        f.ui.draw_range_with(&mut pase_ui, format, 0..count, &mut hook);
    }

    fn draws_own(&self) -> bool {
        true
    }

    /// Frames keep coming while terrain tiles stream in or the pyramid is being built, and once
    /// more after the adapter is known so the view shows it (and its warning).
    fn animating(&self) -> bool {
        self.adapter_just_found
            || self.waiting_for_pyramid
            || self.waiting_for_surface
            || self.waiting_for_near_cells
            || self.tiles.as_ref().is_some_and(TerrainTiles::busy)
            || self.surfaces.iter().any(|s| s.tiles().busy())
            || self.contours.as_ref().is_some_and(ContourTiles::busy)
            || self.photo.as_ref().is_some_and(PhotoTiles::busy)
    }
}

impl Compositor3d {
    /// Whether this frame is lit (F18-19), with the light's targets made for it or let go.
    fn prepare_light(&mut self, f: &mut Frame<'_, crate::State>) -> bool {
        let srgb_blend = f.srgb_blend();
        self.srgb_blend = Some(srgb_blend);
        let class = *self
            .light_class
            .get_or_insert_with(|| DeviceClass::of(f.device.adapter_info().device_type));
        let lit = crate::lighting::wanted(f.rt.state.detail.setting(), class);
        if lit {
            f.ui.add_format(f.device, crate::lighting::HDR);
            self.light.ensure(
                f.device,
                f.queue,
                Some(f.device_key()),
                f.size,
                f.format,
                srgb_blend,
            );
        } else {
            self.light.release();
        }
        lit
    }

    /// The interface alone (the painter, or nothing to draw in 3D yet), lit when the frame is.
    fn draw_ui(&mut self, f: &mut Frame<'_, crate::State>, lit: bool) {
        if !(lit && self.lit_ui(f, true)) {
            f.draw_ui();
        }
    }

    /// The interface over the light's base (cleared first with `clear_base`, else over the 3D
    /// pass already in it), the text apart, and the light into the target. False when nothing
    /// was recorded into the target.
    fn lit_ui(&mut self, f: &mut Frame<'_, crate::State>, clear_base: bool) -> bool {
        let scale = f.rt.env.scale.max(0.1);
        let parts = crate::lighting::split(&f.rt.instances, &f.rt.marks, scale);
        let (Some(base), Some(text)) = (self.light.base(), self.light.text()) else {
            return false;
        };
        let ranges = f.ui.prepare_lists(
            f.device,
            f.queue,
            &mut f.rt.text.atlas,
            &[&parts.base, &parts.text],
            f.size,
        );
        f.ui.encode_layers(f.encoder);
        let load = if clear_base {
            let [r, g, b, a] = f.rt.clear_color().map(f64::from);
            wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a })
        } else {
            wgpu::LoadOp::Load
        };
        let mut no_effects = |_: rune::render::EffectPhase<'_, '_>, _: &EffectSite<'_>| {};
        f.ui.draw_target_range_with(
            f.encoder,
            base,
            crate::lighting::HDR,
            load,
            ranges[0].clone(),
            &mut no_effects,
        );
        f.ui.draw_target_range_with(
            f.encoder,
            text,
            crate::lighting::HDR,
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            ranges[1].clone(),
            &mut no_effects,
        );
        let dark = f.rt.state.look(f.rt.env.system_dark).theme == crate::look::Theme::Dark;
        let lamp = crate::selection_glow::lamp(f.rt, scale);
        let lights = crate::lighting::lights(lamp, dark, scale);
        self.light.light(
            f.device,
            f.queue,
            f.encoder,
            f.target,
            &crate::lighting::scene(&parts.prims, &lights, dark),
        )
    }

    /// The depth pass over `viewport` (x, y, width, height in device pixels) of `target`. Shared
    /// by the window and the headless terrain bench (F21-00), so the bench times this very pass.
    pub(crate) fn draw_scene(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        viewport: [u32; 4],
        view: &SceneView,
        plan: &DrawPlan,
    ) {
        let Some(r) = &self.resources else {
            return;
        };
        let [vx, vy, vw, vh] = viewport;
        let mut uniform = [0f32; UNIFORM_BYTES as usize / 4];
        uniform[..16].copy_from_slice(&view.view_proj);
        uniform[16..19].copy_from_slice(&view.sun);
        uniform[EYE_SLOT..EYE_SLOT + 3].copy_from_slice(&view.eye);
        let encode = scene_encodes(self.srgb_blend, r.format);
        uniform[19] = if encode { 1.0 } else { 0.0 };
        uniform[20..WINDOW_SLOT].copy_from_slice(&self.terrain_uniform);
        if let Some((mask, _)) = &r.works {
            uniform[20] = mask.min[0] as f32;
            uniform[21] = mask.min[1] as f32;
            uniform[23] = (1.0 / mask.cell_m) as f32;
        }
        uniform[WINDOW_SLOT] = TRANSLUCENT_ALPHA;
        uniform[WINDOW_SLOT + 4..WINDOW_SLOT + 16].copy_from_slice(&[
            self.contour_lift,
            vw as f32,
            vh as f32,
            0.0,
            api::terreno::curvas::INDEX_WIDTH_PX,
            api::terreno::curvas::INTERMEDIATE_WIDTH_PX,
            api::terreno::curvas::INDEX_OPACITY,
            api::terreno::curvas::INTERMEDIATE_OPACITY,
            api::terreno::curvas::LINE_COLOUR[0],
            api::terreno::curvas::LINE_COLOUR[1],
            api::terreno::curvas::LINE_COLOUR[2],
            1.0,
        ]);
        queue.write_buffer(&r.uniform, 0, bytemap(&uniform));
        let [cr, cg, cb] = clear_colour(encode);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("redes-3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: cr,
                        g: cg,
                        b: cb,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &r.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_viewport(vx as f32, vy as f32, vw as f32, vh as f32, 0.0, 1.0);
        pass.set_scissor_rect(vx, vy, vw, vh);
        let (ground, photo_bind) = match &self.photo {
            Some(photo) => (&r.terrain_photo, &photo.bind),
            None => (&r.terrain, &r.no_photo),
        };
        if let Some(tiles) = &self.tiles {
            pass.set_bind_group(1, photo_bind, &[]);
            match &r.works {
                Some((_, bind)) => {
                    pass.set_pipeline(&ground.cut);
                    pass.set_bind_group(0, bind, &[]);
                }
                None => {
                    pass.set_pipeline(&ground.plain);
                    pass.set_bind_group(0, &r.bind, &[]);
                }
            }
            tiles.draw(&mut pass);
        }
        let window_bind = r.works.as_ref().map_or(&r.bind, |(_, bind)| bind);
        if let (Some(tiles), Some((_, density))) = (&self.tiles, &r.density) {
            pass.set_pipeline(&r.density_pipeline);
            pass.set_bind_group(0, window_bind, &[]);
            pass.set_bind_group(1, density, &[]);
            tiles.draw(&mut pass);
        }
        if let Some(b) = &r.scene {
            pass.set_pipeline(&r.pipeline);
            pass.set_bind_group(0, &r.bind, &[]);
            pass.set_vertex_buffer(0, b.vertices.slice(..));
            pass.set_index_buffer(b.indices.slice(..), wgpu::IndexFormat::Uint32);
            draw_plan(&mut pass, b, plan);
            draw_near_cells(&mut pass, b, plan);
        }
        if let Some(contours) = &self.contours {
            pass.set_pipeline(&r.contour_pipeline);
            pass.set_bind_group(0, window_bind, &[]);
            contours.draw(&mut pass);
        }
        if let (Some(tiles), Some((mask, bind)), WorksStyle::Translucent) =
            (&self.tiles, &r.works, self.works_style)
        {
            pass.set_pipeline(&ground.window);
            pass.set_bind_group(0, bind, &[]);
            pass.set_bind_group(1, photo_bind, &[]);
            let hi = [
                mask.min[0] + f64::from(mask.width) * mask.cell_m,
                mask.min[1] + f64::from(mask.height) * mask.cell_m,
            ];
            tiles.draw_overlapping(&mut pass, mask.min, hi);
        }
        if !self.surfaces.is_empty() {
            pass.set_pipeline(&r.surface_pipeline);
            pass.set_bind_group(0, &r.bind, &[]);
            for s in &self.surfaces {
                s.draw(&mut pass);
            }
        }
    }
}

/// One visible surface's share of the GPU's tile cache (F21-07).
fn surface_cache_budget(max_buffer: u64, visible_surfaces: usize) -> u64 {
    api::terreno::teselas::split_budget(
        api::terreno::teselas::tile_cache_budget(max_buffer),
        visible_surfaces,
    )
}

/// The canvas behind the model, linear like every `rune::Color`: the painter fills the viewport
/// with it and the 3D pass clears to it.
pub const CANVAS_BACKGROUND: [f32; 3] = [0.050, 0.055, 0.066];

/// Whether the 3D pass writes sRGB-encoded values: as the frame blends (srgb_blend) when it is
/// drawn in a window frame, so the lit HDR frame (linear) takes linear values (F18-19); else as
/// the target's format says.
fn scene_encodes(srgb_blend: Option<bool>, format: wgpu::TextureFormat) -> bool {
    srgb_blend.unwrap_or_else(|| target_needs_encoding(format))
}

/// A non-sRGB view takes sRGB-encoded values (Rune's sRGB blending); an `*Srgb` one encodes on
/// write.
fn target_needs_encoding(format: wgpu::TextureFormat) -> bool {
    !format.is_srgb()
}

/// The clear colour for a target that takes `encoded` values: wgpu writes it as given.
fn clear_colour(encoded: bool) -> [f64; 3] {
    CANVAS_BACKGROUND.map(|c| {
        let c = f64::from(c);
        if encoded {
            f64::from(rune::color::srgb_encode(c as f32))
        } else {
            c
        }
    })
}

/// A plan grid of `width` × `height` bytes for the works window, zeroed: nothing cut.
fn mask_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("redes-3d-ventana-obras"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    works: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let view = works.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("redes-3d-bind"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// The «Densidad» layer's own group: its corner, cell and colour, and the mask.
fn density_bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("redes-3d-densidad-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

/// The «Densidad» layer (F21-04): the terrain tiles again, on the depth the ground left
/// (`LessEqual`, no depth write), blended where the mask marks a sparse zone. A pipeline of its
/// own, so the ground without the layer keeps the plain shader.
fn density_pipeline(
    device: &wgpu::Device,
    main_layout: &wgpu::BindGroupLayout,
    density_layout: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("redes-3d-densidad-layout"),
        bind_group_layouts: &[Some(main_layout), Some(density_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("redes-3d-densidad"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_terrain"),
            compilation_options: Default::default(),
            buffers: &[Some(terrain_vertex_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_terrain_density"),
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
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// The scene's bind group layout: the uniform, the works window mask and its sampler.
fn scene_bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("redes-3d-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// The pipeline of the pieces and pipes: opaque, instanced, with depth.
fn piece_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let buffers = vertex_layouts();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("redes-3d-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(buffers[0].clone()), Some(buffers[1].clone())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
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
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// What the terrain pipelines are built from.
struct TerrainShader<'a> {
    device: &'a wgpu::Device,
    layout: &'a wgpu::PipelineLayout,
    shader: &'a wgpu::ShaderModule,
    format: wgpu::TextureFormat,
}

impl TerrainShader<'_> {
    fn pipelines(&self, photo: bool) -> TerrainPipelines {
        let opaque = wgpu::BlendState::REPLACE;
        TerrainPipelines {
            plain: self.pipeline("fs_terrain", opaque, true, photo),
            cut: self.pipeline("fs_terrain_cut", opaque, true, photo),
            // After the works, without writing depth: the ground over them blends, the ground
            // behind them is hidden by them (F21-09b).
            window: self.pipeline(
                "fs_terrain_window",
                wgpu::BlendState::ALPHA_BLENDING,
                false,
                photo,
            ),
        }
    }

    fn pipeline(
        &self,
        fragment: &str,
        blend: wgpu::BlendState,
        depth_write: bool,
        photo: bool,
    ) -> wgpu::RenderPipeline {
        let constants = [("PHOTO", if photo { 1.0 } else { 0.0 })];
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("redes-3d-terreno"),
                layout: Some(self.layout),
                vertex: wgpu::VertexState {
                    module: self.shader,
                    entry_point: Some("vs_terrain"),
                    compilation_options: Default::default(),
                    buffers: &[Some(terrain_vertex_layout())],
                },
                fragment: Some(wgpu::FragmentState {
                    module: self.shader,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.format,
                        blend: Some(blend),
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
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
    }
}

fn works_window_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("redes-3d-ventana-obras"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

fn depth_target(device: &wgpu::Device, size: (u32, u32)) -> (wgpu::Texture, wgpu::TextureView) {
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("redes-3d-depth"),
        size: wgpu::Extent3d {
            width: size.0.max(1),
            height: size.1.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = depth.create_view(&Default::default());
    (depth, view)
}

/// The contour lines (F21-02): one segment per instance, widened into a quad, blended over the
/// ground without writing depth; `LessEqual` so a line on a leaf tile is not lost in it.
fn contour_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    const SEGMENT: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("redes-3d-curvas"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_contour"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: api::terreno::curvas::SEGMENT_BYTES as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &SEGMENT,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_contour"),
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
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// One draw per prototype or batch. The instance buffer is bound at each draw's first instance
/// instead of passing a base instance, which not every backend supports.
fn draw_plan(pass: &mut wgpu::RenderPass<'_>, b: &SceneBuffers, plan: &DrawPlan) {
    let stride = INSTANCE_BYTES as u64;
    for d in &plan.draws {
        let start = d.first_instance as u64 * stride;
        let end = start + d.instance_count as u64 * stride;
        if d.instance_count == 0 || end > b.instance_capacity {
            continue;
        }
        pass.set_vertex_buffer(1, b.instances.slice(start..end));
        let indices = d.mesh.first_index..d.mesh.first_index + d.mesh.index_count;
        pass.draw_indexed(indices, d.mesh.base_vertex, 0..d.instance_count);
    }
}

/// The near pipes of the cells the plan draws close up, each from its own buffers with the
/// identity instance (the plan's first). A cell whose pipes are not on the device is skipped.
fn draw_near_cells(pass: &mut wgpu::RenderPass<'_>, b: &SceneBuffers, plan: &DrawPlan) {
    let identity = INSTANCE_BYTES as u64;
    if plan.near_draws.is_empty() || identity > b.instance_capacity {
        return;
    }
    pass.set_vertex_buffer(1, b.instances.slice(0..identity));
    for d in &plan.near_draws {
        let Some(near) = b.near.get(&d.cell) else {
            continue;
        };
        pass.set_vertex_buffer(0, near.vertices.slice(..));
        pass.set_index_buffer(near.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..near.mesh.index_count(), 0, 0..1);
    }
}

pub(crate) fn bytemap(v: &[f32]) -> &[u8] {
    // Seguro: f32 tiene alineación 4 y el buffer es un uniforme de floats.
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

/// Whether this run draws with the 3D pass: by default, unless `--cpu` or `REDES_GPU3D=0`.
pub fn wanted() -> bool {
    crate::gpu_choice::gpu_view_wanted(
        rune::extra_args(),
        std::env::var("REDES_GPU3D").ok().as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::{Geometry, device_budget};

    const MB: u64 = 1024 * 1024;
    use redes_core::api::escena::Layers;
    use redes_core::api::escena::pase3d::{GPU_BUDGET, Scene};

    /// F18-19: the lit frame is linear HDR; the 3D pass writes it linear like the interface over
    /// it, not sRGB-encoded as a non-sRGB format alone would say. Without a frame (the bench) the
    /// format still decides.
    #[test]
    fn the_3d_pass_writes_the_lit_frame_linear() {
        use super::scene_encodes;
        let hdr = crate::lighting::HDR;
        assert!(!scene_encodes(Some(false), hdr));
        assert!(scene_encodes(Some(true), wgpu::TextureFormat::Bgra8Unorm));
        assert!(!scene_encodes(
            Some(false),
            wgpu::TextureFormat::Bgra8UnormSrgb
        ));
        assert!(scene_encodes(None, wgpu::TextureFormat::Rgba8Unorm));
        assert!(!scene_encodes(None, wgpu::TextureFormat::Rgba8UnormSrgb));
        assert_eq!(
            super::clear_colour(false),
            super::CANVAS_BACKGROUND.map(f64::from)
        );
    }

    /// The budget comes from the device (P0): with `max_buffer_size` = 256 MB no buffer goes
    /// over 256 MB, and a scene over that budget is trimmed with a warning. The budget used to be
    /// a fixed 512 MB and `create_buffer` panicked.
    #[test]
    fn the_budget_respects_the_device_limit() {
        let limit = 256 * MB;
        let budget = device_budget(limit);
        assert!(budget <= limit, "budget {budget} > limit {limit}");
        assert_eq!(budget % 4, 0, "write_buffer needs multiples of 4");
        assert!(device_budget(MB) <= MB);
        assert_eq!(device_budget(u64::MAX), GPU_BUDGET);

        let p = redes_core::api::demos::ciudad().unwrap();
        let mut pieces = Default::default();
        let whole = Scene::build(&p, Layers::default(), &[], &mut pieces, GPU_BUDGET);
        let small = device_budget(whole.requested_bytes / 2);
        let trimmed = Scene::build(&p, Layers::default(), &[], &mut pieces, small);
        assert!(trimmed.gpu_bytes() <= small);
        assert!(trimmed.warning.is_some());
    }

    /// Apagar una capa reduce lo que se dibuja, y lo que el plan dibuja está en los búferes.
    #[test]
    fn layers_reduce_what_is_drawn() {
        let p = redes_core::api::demos::ciudad().unwrap();
        let mut cam = redes_core::api::escena::Camera {
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        cam.fit(&p);
        let mut all = Geometry::default();
        all.load(&p, Layers::default());
        all.set_camera(&cam);
        assert!(all.plan.triangles > 0);
        let no_sewer = Layers {
            alcantarillado: false,
            comunes: false,
            ..Default::default()
        };
        let mut part = Geometry::default();
        part.load(&p, no_sewer);
        part.set_camera(&cam);
        assert!(
            part.plan.triangles < all.plan.triangles,
            "{} vs {}",
            part.plan.triangles,
            all.plan.triangles
        );
        for d in &all.plan.draws {
            let end = (d.mesh.first_index + d.mesh.index_count) as usize * 4;
            assert!(end <= all.scene.indices.len());
        }
    }

    /// F21-12: the detail the controller holds also picks the network's levels. The coarsest level
    /// draws fewer triangles than the finest, every visible object still drawn.
    #[test]
    fn the_detail_level_drives_the_network_levels() {
        let p = redes_core::api::demos::ciudad().unwrap();
        let mut cam = redes_core::api::escena::Camera {
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        cam.fit(&p);
        cam.distance *= 0.3;
        let mut g = Geometry::default();
        g.load(&p, Layers::default());
        g.set_camera(&cam);
        g.set_detail(crate::detail::LEVELS[crate::detail::LEVELS.len() - 1]);
        let fine = g.plan.clone();
        g.set_detail(crate::detail::LEVELS[0]);
        let coarse = g.plan.clone();
        assert!(
            coarse.triangles < fine.triangles,
            "{} vs {}",
            coarse.triangles,
            fine.triangles
        );
        assert_eq!(
            coarse.objects_per_lod.iter().sum::<usize>(),
            fine.objects_per_lod.iter().sum::<usize>(),
            "no object disappears"
        );
    }

    /// F21-06 part B: the scene never carries the terrain (its whole mesh took 5.6 GB at 5 M
    /// points); the terrain goes as the tiles the camera selects, and only with its layer on.
    #[test]
    fn the_terrain_goes_as_selected_tiles_not_in_the_scene() {
        let p = std::sync::Arc::new(redes_core::api::demos::ciudad().unwrap());
        let t = p.terrain.as_ref().expect("the city has a terrain");
        t.ensure_pyramid();
        let mut cam = redes_core::api::escena::Camera {
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        cam.fit(&p);
        let mut with = Geometry::default();
        with.load(&p, Layers::default());
        with.set_terrain(&p, true);
        with.set_camera(&cam);
        let mut without = Geometry::default();
        without.load(
            &p,
            Layers {
                terreno: false,
                ..Default::default()
            },
        );
        without.set_terrain(&p, false);
        without.set_camera(&cam);
        assert_eq!(
            with.scene.indices.len(),
            without.scene.indices.len(),
            "no terrain triangles in the scene"
        );
        let selected = with.terrain_selection();
        assert!(!selected.is_empty(), "the camera selects terrain tiles");
        assert!(with.terrain_triangles() > 0);
        assert!(
            with.terrain_triangles() <= redes_core::api::terreno::teselas::TERRAIN_TRIANGLE_BUDGET
        );
        assert!(
            without.terrain_selection().is_empty(),
            "layer off: no tiles"
        );
        let snap = with.take(0);
        assert!(snap.terrain.is_some() && snap.lod_view.is_some());
    }

    /// Rebuilding without changes in the pieces generates none (F14-06).
    #[test]
    fn the_second_rebuild_generates_no_pieces() {
        let p = redes_core::api::demos::ciudad().unwrap();
        let mut pieces = redes_core::api::escena::CachePiezas::default();
        let mut g = Geometry::default();
        g.load_with_models(&p, Layers::default(), &[], &Default::default(), &mut pieces);
        let first = pieces.generadas();
        assert!(first > 0, "the first rebuild generates the pieces");
        let layers = Layers {
            edificios: false,
            ..Default::default()
        };
        g.load_with_models(&p, layers, &[], &Default::default(), &mut pieces);
        g.load_with_models(&p, Layers::default(), &[], &Default::default(), &mut pieces);
        assert_eq!(pieces.generadas(), first, "0 new meshes");
        assert!(!g.scene.is_empty());
    }

    /// With the scene still the compositor uploads nothing (F14-03): the first take brings the
    /// scene (the same `Arc`, no copy) and later ones of the same generation bring nothing even
    /// if the camera moves; the plan follows the camera. A new scene is uploaded again.
    #[test]
    fn a_still_scene_is_not_uploaded_again() {
        let p = redes_core::api::demos::project().unwrap();
        let mut cam = redes_core::api::escena::Camera {
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        cam.fit(&p);
        let mut g = Geometry::default();
        g.load(&p, Layers::default());
        g.set_camera(&cam);

        let first = g.take(0);
        let scene = first.upload.expect("the first take uploads the scene");
        assert!(
            std::sync::Arc::ptr_eq(&scene, &g.scene),
            "shared, not copied"
        );
        let uploaded = first.generation;
        assert_ne!(uploaded, 0, "a loaded scene is never the empty generation");

        for _ in 0..3 {
            assert!(g.take(uploaded).upload.is_none(), "still frame: 0 copies");
        }
        cam.orbit(30.0, 5.0);
        g.set_camera(&cam);
        let moved = g.take(uploaded);
        assert!(moved.upload.is_none(), "moving the camera does not upload");
        assert_ne!(moved.view_proj, first.view_proj, "but the matrix changes");
        assert!(!std::sync::Arc::ptr_eq(&moved.plan, &first.plan));

        g.load(&p, Layers::default());
        assert!(g.take(uploaded).upload.is_some(), "a new scene is uploaded");
    }

    /// The comb network of the bench with `links` pipes, imported as a plan.
    fn comb_network(links: usize) -> redes_core::api::Project {
        use redes_core::api::{self, demos};
        let mut p = api::Project::new("Peine", demos::SITE_CRS);
        let plan = demos::bench_network_plan(links);
        let sources = api::FuentesMemoria::new().con("peine.json", plan);
        let import = api::Comando::ImportarPlan {
            archivo: api::ImportedFile::at("peine.json"),
            crs: Default::default(),
            sin_terrazas: false,
        };
        api::aplicar_con(&mut p, import, &sources).unwrap();
        p
    }

    /// VR-04, CA-04: a camera close to many cells does not get all their near pipes in one plan.
    /// The window asks for a share more with each frame, and a capture, which is one frame, for
    /// all of them before it; with none waiting nothing is planned again.
    #[test]
    fn ca04_near_pipes_come_a_share_per_frame_and_all_at_once_for_a_capture() {
        let p = comb_network(2_000);
        let centre = p.bbox().center();
        let cam = redes_core::api::escena::Camera {
            viewport: [900.0, 600.0],
            target: [centre.x - p.origin.x, centre.y - p.origin.y, p.z_range().0],
            distance: 8_000.0,
            elevation: 89.0,
            ..Default::default()
        };
        // Fine enough that every cell in view wants its near pipes, with room for them all.
        let fine = crate::detail::TerrainDetail {
            triangle_budget: usize::MAX,
            tolerance_px: 0.00015,
        };
        let mut g = Geometry {
            detail: fine,
            ..Default::default()
        };
        g.load(&p, Layers::default());
        g.set_camera(&cam);
        let first = g.plan.clone();
        assert!(first.near_pending > 0, "one plan built every near cell");
        assert!(
            !first.near_draws.is_empty(),
            "and the first plan brings some"
        );

        g.build_waiting_near_cells(false);
        let second = g.plan.clone();
        assert!(second.near_draws.len() > first.near_draws.len());
        assert!(second.near_pending > 0 && second.near_pending < first.near_pending);

        g.build_waiting_near_cells(true);
        let settled = g.plan.clone();
        assert_eq!(settled.near_pending, 0);
        assert_eq!(
            settled.near_draws.len(),
            first.near_draws.len() + first.near_pending
        );
        g.build_waiting_near_cells(true);
        g.build_waiting_near_cells(false);
        assert!(
            std::sync::Arc::ptr_eq(&settled, &g.plan),
            "with no cell waiting the plan stays"
        );

        g.load(&p, Layers::default());
        assert!(g.plan.near_pending > 0, "a new scene builds its own");
    }

    /// The unbaked chain with the camera of `--scene validar --objeto VL-110 --distancia 2.5`.
    fn chain_close_to_the_valve() -> Geometry {
        let p = redes_core::api::demos::cadena().unwrap();
        let valve = p.node_by_code("VL-110").unwrap();
        let cam = redes_core::api::escena::Camera {
            viewport: [SIDE as f32, SIDE as f32],
            target: [
                valve.pos.x - p.origin.x,
                valve.pos.y - p.origin.y,
                valve.z_invert,
            ],
            distance: 2.5,
            ..Default::default()
        };
        let mut g = Geometry::default();
        g.load(&p, Layers::default());
        g.set_camera(&cam);
        g
    }

    /// VR-04, CA-01: the near pipes a plan brings reach the device once, are drawn (the frame
    /// differs from the one without them) and are let go with the plan that stops drawing them.
    #[test]
    fn ca01_the_near_pipes_of_a_plan_are_uploaded_drawn_and_let_go() {
        let mut g = chain_close_to_the_valve();
        let close = g.plan.clone();
        assert!(!close.near_draws.is_empty(), "the close camera draws near");
        assert_eq!(close.near_pending, 0);
        let Some((device, queue)) = software_device() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut c = super::Compositor3d::with_streaming(crate::terrain_gpu::Streaming::Immediate);
        c.ensure(&device, &queue, (SIDE, SIDE), format);
        c.upload_scene(&device, &queue, &g.scene);
        let view = g.view();
        let frame = |c: &mut super::Compositor3d, plan: &std::sync::Arc<super::DrawPlan>| {
            let texture = square_target(&device, format);
            let target = texture.create_view(&Default::default());
            c.upload_plan(&device, &queue, plan);
            let mut encoder = device.create_command_encoder(&Default::default());
            c.draw_scene(
                &queue,
                &mut encoder,
                &target,
                [0, 0, SIDE, SIDE],
                &view,
                plan,
            );
            read_back(&device, &queue, encoder, &texture).expect("the frame")
        };
        let with_near = frame(&mut c, &close);
        assert_eq!(c.near_cells_uploaded(), close.near_draws.len());

        let mut bare = (*close).clone();
        bare.near_draws.clear();
        let without_near = frame(&mut c, &std::sync::Arc::new(bare));
        assert_eq!(
            c.near_cells_uploaded(),
            0,
            "a plan without them lets them go"
        );
        let differing = with_near
            .iter()
            .zip(&without_near)
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            differing > (SIDE * SIDE / 100) as usize,
            "the near pipes change {differing} pixels"
        );

        frame(&mut c, &close);
        assert_eq!(c.near_cells_uploaded(), close.near_draws.len());
        let mut cam_far = redes_core::api::escena::Camera {
            viewport: [SIDE as f32, SIDE as f32],
            ..Default::default()
        };
        cam_far.fit(&redes_core::api::demos::cadena().unwrap());
        g.set_camera(&cam_far);
        assert!(g.plan.near_draws.is_empty(), "the whole chain draws none");
        frame(&mut c, &g.plan.clone());
        assert_eq!(c.near_cells_uploaded(), 0);
    }

    /// Vertical exaggeration lives in the matrix, not in the vertices: the same point with the
    /// `z_scale` k matrix lands where the exaggerated vertex landed with the scale-1 matrix.
    #[test]
    fn vertical_exaggeration_lives_in_the_matrix() {
        let cam = redes_core::api::escena::Camera {
            viewport: [900.0, 600.0],
            target: [10.0, -4.0, 2500.0],
            distance: 80.0,
            z_scale: 2.6,
            ..Default::default()
        };
        let mut g = Geometry::default();
        g.set_camera(&cam);
        let m_k = g.view_proj;
        let m_1 = cam.matriz(1.5, 1.0);
        let m_k_ok = cam.matriz(1.5, 2.6);
        assert_eq!(m_k, m_k_ok, "set_camera uses the camera aspect and z_scale");
        let apply = |m: &[f32; 16], p: [f64; 3]| -> [f64; 3] {
            let c = |i: usize| -> f64 {
                (0..3).map(|j| m[j * 4 + i] as f64 * p[j]).sum::<f64>() + m[12 + i] as f64
            };
            let w = c(3);
            [c(0) / w, c(1) / w, c(2) / w]
        };
        let point = [3.0, 7.0, 2496.0];
        let exaggerated = [3.0, 7.0, (2496.0 - 2500.0) * 2.6 + 2500.0];
        let a = apply(&m_k_ok, point);
        let b = apply(&m_1, exaggerated);
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() < 1e-4, "axis {i}: {} vs {}", a[i], b[i]);
        }
    }

    /// A four-sided hill 200 m across, its terrain pyramid built.
    fn hill() -> std::sync::Arc<redes_core::api::Project> {
        let mut p = redes_core::api::Project::new("colina", "EPSG:32717");
        let points = (0..41)
            .flat_map(|j| {
                (0..41).map(move |i| {
                    let (x, y) = (i as f64 * 5.0, j as f64 * 5.0);
                    let d = (x - 100.0).abs().max((y - 100.0).abs());
                    redes_core::api::terreno::SurfacePoint::new(x, y, 140.0 - d * 0.4)
                })
            })
            .collect();
        let t = redes_core::api::terreno::Terrain::build("colina", points);
        t.ensure_pyramid();
        p.terrain = Some(t);
        std::sync::Arc::new(p)
    }

    const SIDE: u32 = 256;

    /// The hill seen in plan by the 3D pass on the software adapter (WARP), as luminance per pixel
    /// row by row; `None` without an adapter.
    fn render_hill(look: redes_core::api::terreno::TerrainLook) -> Option<Vec<f32>> {
        let pixels = render_plan(
            &hill(),
            look,
            wgpu::TextureFormat::Rgba8Unorm,
            Extras::default(),
        )?;
        Some(pixels.iter().map(|px| luminance(*px)).collect())
    }

    fn luminance(px: [u8; 4]) -> f32 {
        (0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2])) / 255.0
    }

    /// What `render_plan` draws besides the terrain.
    #[derive(Default)]
    struct Extras {
        works: Option<(
            std::sync::Arc<redes_core::api::escena::WorksMask>,
            redes_core::api::escena::WorksStyle,
        )>,
        /// Contours at this interval, every line an index line.
        contours_m: Option<f64>,
        /// The «Densidad» layer at this threshold.
        density_m: Option<f64>,
        /// Other surfaces shown (F21-07).
        surfaces: Vec<crate::surface_gpu::SurfaceDraw>,
        /// The camera this close to the middle instead of 420 m.
        distance_m: Option<f64>,
    }

    /// `p` seen in plan from above its middle by the 3D pass on the software adapter (WARP) into
    /// a `format` target, as the bytes of each pixel row by row; `None` without an adapter.
    fn render_plan(
        p: &std::sync::Arc<redes_core::api::Project>,
        mut look: redes_core::api::terreno::TerrainLook,
        format: wgpu::TextureFormat,
        extras: Extras,
    ) -> Option<Vec<[u8; 4]>> {
        let (device, queue) = software_device()?;
        let texture = square_target(&device, format);
        let view = texture.create_view(&Default::default());
        let contours = extras.contours_m.map(|m| {
            let t = p.terrain.as_ref().expect("a terrain");
            look.contours.shown = true;
            look.contours.interval_m = m;
            look.contours.index_every = 1;
            std::sync::Arc::new(redes_core::api::terreno::curvas::ContourSet::new(t, m).unwrap())
        });
        let (works, style) = match extras.works {
            Some((mask, style)) => (Some(mask), style),
            None => (None, Default::default()),
        };
        let mut geom = Geometry {
            terrain_look: look,
            works_style: style,
            contours,
            ..Default::default()
        };
        let cam = redes_core::api::escena::Camera {
            target: [100.0, 100.0, 120.0],
            azimuth: -90.0,
            elevation: 89.0,
            distance: extras.distance_m.unwrap_or(420.0),
            viewport: [SIDE as f32, SIDE as f32],
            z_scale: 1.0,
            ..Default::default()
        };
        geom.set_surfaces(p, true, extras.surfaces);
        geom.set_camera(&cam);
        let mut c = super::Compositor3d::with_streaming(crate::terrain_gpu::Streaming::Immediate);
        c.ensure(&device, &queue, (SIDE, SIDE), format);
        c.prepare_works_window(&device, &queue, works.as_ref(), style);
        let density = extras.density_m.map(|m| {
            let t = p.terrain.as_ref().expect("a terrain");
            let origin = redes_core::api::P2::new(p.origin.x, p.origin.y);
            std::sync::Arc::new(redes_core::api::terreno::calidad::SparseMask::build(
                t, origin, m, 512,
            ))
        });
        c.prepare_density(&device, &queue, density.as_ref());
        c.prepare_terrain(
            &device,
            &queue,
            geom.terrain.as_ref(),
            geom.lod_view.as_ref(),
            geom.z_scale,
            geom.surface_budget(),
            geom.visible_surfaces(),
            &geom.terrain_look,
        );
        c.prepare_surfaces(
            &device,
            &queue,
            geom.surfaces_of.as_ref(),
            &geom.other_surfaces,
            geom.lod_view.as_ref(),
            geom.z_scale,
            geom.surface_budget(),
            geom.visible_surfaces(),
            &geom.terrain_look,
        );
        c.prepare_contours(&device, &queue, &geom.take(geom.generation));
        c.prepare_photo(&device, &queue, &geom.take(geom.generation));
        let mut encoder = device.create_command_encoder(&Default::default());
        c.draw_scene(
            &queue,
            &mut encoder,
            &view,
            [0, 0, SIDE, SIDE],
            &geom.view(),
            &geom.plan,
        );
        read_back(&device, &queue, encoder, &texture)
    }

    /// The software adapter (WARP) and its device; `None` without one.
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
            label: Some("prueba-sombreado"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .ok()
    }

    /// A `SIDE` × `SIDE` target to draw into and copy out of.
    fn square_target(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("prueba-sombreado"),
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
        })
    }

    /// Submits `encoder` with a copy of `texture` and reads its pixels back, row by row.
    fn read_back(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut encoder: wgpu::CommandEncoder,
        texture: &wgpu::Texture,
    ) -> Option<Vec<[u8; 4]>> {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("prueba-sombreado-lectura"),
            size: u64::from(SIDE * SIDE * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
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
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        let data = slice.get_mapped_range().ok()?;
        Some(
            data.chunks_exact(4)
                .map(|px| [px[0], px[1], px[2], px[3]])
                .collect(),
        )
    }

    /// Mean luminance of a square of pixels around (`x`, `y`) and its spread (max − min).
    fn patch(lum: &[f32], x: u32, y: u32) -> (f32, f32) {
        let values: Vec<f32> = (y - 6..y + 6)
            .flat_map(|j| (x - 6..x + 6).map(move |i| lum[(j * SIDE + i) as usize]))
            .collect();
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        let max = values.iter().cloned().fold(f32::MIN, f32::max);
        let min = values.iter().cloned().fold(f32::MAX, f32::min);
        (mean, max - min)
    }

    /// What the painter puts on screen for a linear colour: Rune encodes it to sRGB.
    fn painter_bytes(c: [f32; 3]) -> [f32; 3] {
        c.map(|v| rune::color::srgb_encode(v) * 255.0)
    }

    /// The hill with a level platform over its middle as a second surface (F21-07).
    fn hill_with_platform() -> std::sync::Arc<redes_core::api::Project> {
        let mut p = (*hill()).clone();
        let points = (0..9)
            .flat_map(|j| {
                (0..9).map(move |i| {
                    let (x, y) = (60.0 + i as f64 * 10.0, 60.0 + j as f64 * 10.0);
                    redes_core::api::terreno::SurfacePoint::new(x, y, 150.0)
                })
            })
            .collect();
        let platform = redes_core::api::terreno::Terrain::build("proyectada", points);
        platform.ensure_pyramid();
        p.other_surfaces.push(platform);
        std::sync::Arc::new(p)
    }

    /// F21-07: the visible surfaces share the triangle budget of one, a hidden one takes none
    /// and with the terrain layer off no surface is drawn.
    #[test]
    fn visible_surfaces_share_one_surface_budget() {
        let p = hill_with_platform();
        let draw = crate::surface_gpu::SurfaceDraw {
            name: "proyectada".into(),
            colour: redes_core::api::terreno::surface_colour(0),
        };
        let mut g = Geometry::default();
        let whole = g.detail.triangle_budget;
        g.set_surfaces(&p, true, vec![draw.clone()]);
        assert_eq!(g.visible_surfaces(), 2);
        assert_eq!(g.surface_budget(), whole / 2);
        assert!(g.surfaces_of.is_some());
        g.set_surfaces(&p, true, Vec::new());
        assert_eq!((g.visible_surfaces(), g.surface_budget()), (1, whole));
        assert!(g.surfaces_of.is_none());
        g.set_surfaces(&p, false, vec![draw]);
        assert_eq!(g.visible_surfaces(), 0);
        assert!(g.other_surfaces.is_empty() && g.terrain.is_none());
    }

    /// F21-07: a shown surface is drawn over the ground in its colour, translucent, and leaves
    /// the ground around it as it was; hidden, it is not drawn at all.
    #[test]
    fn another_surface_tints_the_ground_in_its_colour() {
        use redes_core::api::terreno::{Ramp, TerrainLook};
        let look = TerrainLook {
            shading: false,
            ramp: Ramp::None,
            ..TerrainLook::default()
        };
        let p = hill_with_platform();
        let colour = redes_core::api::terreno::surface_colour(0);
        let shown = Extras {
            surfaces: vec![crate::surface_gpu::SurfaceDraw {
                name: "proyectada".into(),
                colour,
            }],
            ..Extras::default()
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let Some(with) = render_plan(&p, look, format, shown) else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let without = render_plan(&p, look, format, Extras::default()).unwrap();
        let middle = ((SIDE / 2) * SIDE + SIDE / 2) as usize;
        let edge = (SIDE / 2 * SIDE + 8) as usize;
        let ground = without[middle];
        let tinted = with[middle];
        // Magenta over grey-green: more red and less green than the ground.
        assert!(
            tinted[0] > ground[0] + 20 && tinted[1] + 20 < ground[1],
            "{tinted:?} over {ground:?}"
        );
        assert_eq!(
            with[edge], without[edge],
            "the ground away from the platform"
        );
    }

    /// F21-01b: a flat swatch of terrain and the canvas around it come out of the 3D pass with
    /// the bytes the painter and the legend give the same colours, into Rune's non-sRGB view and
    /// into an sRGB one. Written raw they were darker and more saturated.
    #[test]
    fn the_gpu_pass_shows_the_colours_of_the_painter() {
        use redes_core::api::terreno::{Ramp, TerrainLook};
        let look = TerrainLook {
            shading: false,
            ramp: Ramp::None,
            ..TerrainLook::default()
        };
        let painter_ground = painter_bytes(look.colour([0.0, 0.0, 1.0], 120.0, (100.0, 140.0)));
        let painter_canvas = painter_bytes(super::CANVAS_BACKGROUND);
        for format in [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ] {
            let Some(pixels) = render_plan(&hill(), look, format, Extras::default()) else {
                eprintln!("sin adaptador por software: prueba omitida");
                return;
            };
            let middle = pixels[((SIDE / 2) * SIDE + SIDE / 2) as usize];
            let corner = pixels[(2 * SIDE + 2) as usize];
            for (got, want, what) in [
                (middle, painter_ground, "ground"),
                (corner, painter_canvas, "canvas"),
            ] {
                for k in 0..3 {
                    assert!(
                        (f32::from(got[k]) - want[k]).abs() <= 2.0,
                        "{format:?} {what}: {got:?} vs painter {want:?}"
                    );
                }
            }
        }
    }

    /// F21-01: the GPU pass shades the hill by the light (north-west face bright, south-east
    /// dark, as the painter does) and a smooth face is even: no bands across it. With shading off
    /// and no ramp the faces are one colour.
    #[test]
    fn the_gpu_pass_shades_the_terrain_by_the_light() {
        use redes_core::api::terreno::{Ramp, TerrainLook};
        let Some(lit) = render_hill(TerrainLook {
            ramp: Ramp::None,
            ..TerrainLook::default()
        }) else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let q = SIDE / 4;
        let north = patch(&lit, 2 * q, q);
        let west = patch(&lit, q, 2 * q);
        let south = patch(&lit, 2 * q, 3 * q);
        let east = patch(&lit, 3 * q, 2 * q);
        assert!(
            north.0.min(west.0) > south.0.max(east.0) + 0.04,
            "N {north:?} W {west:?} S {south:?} E {east:?}"
        );
        for face in [north, west, south, east] {
            assert!(face.1 < 0.03, "a plane face is even: {face:?}");
        }
        let flat = render_hill(TerrainLook {
            shading: false,
            ramp: Ramp::None,
            ..TerrainLook::default()
        })
        .expect("the adapter was there a moment ago");
        let (n, s) = (patch(&flat, 2 * q, q), patch(&flat, 2 * q, 3 * q));
        assert!((n.0 - s.0).abs() < 0.01, "one colour: {n:?} {s:?}");
    }

    /// A grey strip at 120 m from 40 to 160 m east and from 70 to 130 m north, drawn by the
    /// pieces' pipeline under `plan_camera`, with the `west` normal on its west edge and the
    /// `east` one on its east edge; as luminance per pixel. `None` without an adapter.
    fn render_strip(west: [f32; 3], east: [f32; 3]) -> Option<Vec<f32>> {
        let (device, queue) = software_device()?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = square_target(&device, format);
        let view = texture.create_view(&Default::default());
        let mut geom = Geometry::default();
        geom.set_camera(&plan_camera());
        let mut c = super::Compositor3d::with_streaming(crate::terrain_gpu::Streaming::Immediate);
        c.ensure(&device, &queue, (SIDE, SIDE), format);
        let mut encoder = device.create_command_encoder(&Default::default());
        let side = [0, 0, SIDE, SIDE];
        c.draw_scene(&queue, &mut encoder, &view, side, &geom.view(), &geom.plan);
        let r = c.resources.as_ref()?;
        let corners = [
            ([40.0, 70.0, 120.0], west),
            ([160.0, 70.0, 120.0], east),
            ([160.0, 130.0, 120.0], east),
            ([40.0, 130.0, 120.0], west),
        ];
        let vertices: Vec<f32> = [0, 1, 2, 0, 2, 3]
            .into_iter()
            .flat_map(|k| {
                let (p, n) = corners[k];
                [p, n, [0.4, 0.4, 0.4]].into_iter().flatten()
            })
            .collect();
        // Offset, scale, rotation (cos, sin) and pitch (cos, sin): the identity.
        let instance = [0.0f32, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.0];
        assert_eq!(vertices.len() * 4, 6 * super::VERTEX_BYTES);
        assert_eq!(instance.len() * 4, super::INSTANCE_BYTES);
        let buffer = |bytes: &[u8]| {
            let b = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("prueba-tira"),
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&b, 0, bytes);
            b
        };
        let (vb, ib) = (
            buffer(super::bytemap(&vertices)),
            buffer(super::bytemap(&instance)),
        );
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("prueba-tira"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &r.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&r.pipeline);
            pass.set_bind_group(0, &r.bind, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_vertex_buffer(1, ib.slice(..));
            pass.draw(0..6, 0..1);
        }
        let pixels = read_back(&device, &queue, encoder, &texture)?;
        Some(pixels.iter().map(|px| luminance(*px)).collect())
    }

    /// F24-02: the pieces are lit per pixel on the interpolated normal. The strip's edges lean
    /// either side of the sun by the same angle, so lit per vertex (as before) its middle was the
    /// mean of its edges; per pixel the middle faces the sun and is the brightest.
    #[test]
    fn the_pieces_are_lit_per_pixel_on_the_interpolated_normal() {
        let sun = redes_core::api::terreno::TerrainLook::default()
            .light()
            .map(|c| c as f32);
        let across = [
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
            0.0,
        ];
        let lean = |sign: f32| -> [f32; 3] {
            let n: [f32; 3] = std::array::from_fn(|k| sun[k] + sign * 1.5 * across[k]);
            let len = n.iter().map(|c| c * c).sum::<f32>().sqrt();
            n.map(|c| c / len)
        };
        let Some(lum) = render_strip(lean(1.0), lean(-1.0)) else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let at = |x: f64| {
            let s = plan_camera().project([x, 100.0, 120.0]).expect("in view");
            patch(&lum, s[0] as u32, s[1] as u32).0
        };
        let (west, middle, east) = (at(50.0), at(100.0), at(150.0));
        assert!(
            middle > west.max(east) + 0.05,
            "west {west} middle {middle} east {east}"
        );
        assert!(
            (west - east).abs() < 0.02,
            "the edges lean alike: {west} {east}"
        );
    }

    /// The camera of `render_plan`, to find where a point of the hill lands on the image.
    fn plan_camera() -> redes_core::api::escena::Camera {
        redes_core::api::escena::Camera {
            target: [100.0, 100.0, 120.0],
            azimuth: -90.0,
            elevation: 89.0,
            distance: 420.0,
            viewport: [SIDE as f32, SIDE as f32],
            z_scale: 1.0,
            ..Default::default()
        }
    }

    /// F21-09: the works window is a mask over the right pixels. A 40 m square at the top of the
    /// hill comes out as the canvas, inside the square's image and nowhere else; the rest of the
    /// hill is the same as without the window.
    #[test]
    fn the_works_window_leaves_out_the_ground_over_the_works() {
        use redes_core::api::escena::{Footprint, WorksMask};
        use redes_core::api::terreno::{Ramp, TerrainLook};
        let look = TerrainLook {
            shading: false,
            ramp: Ramp::None,
            ..TerrainLook::default()
        };
        let square = Footprint {
            centre: [100.0, 100.0],
            axis: [1.0, 0.0],
            half_length: 20.0,
            half_width: 20.0,
        };
        let mask = std::sync::Arc::new(WorksMask::build(&[square], 4096).unwrap());
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let Some(whole) = render_plan(&hill(), look, format, Extras::default()) else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let hole = Extras {
            works: Some((mask, redes_core::api::escena::WorksStyle::Hole)),
            ..Extras::default()
        };
        let opened = render_plan(&hill(), look, format, hole).expect("the adapter was there");
        let cam = plan_camera();
        let corners: Vec<[f32; 2]> = square
            .corners()
            .iter()
            .filter_map(|c| {
                let d = (c[0] - 100.0).abs().max((c[1] - 100.0).abs());
                cam.project([c[0], c[1], 140.0 - d * 0.4])
            })
            .collect();
        assert_eq!(corners.len(), 4);
        let lo = corners
            .iter()
            .fold([f32::MAX; 2], |a, c| [a[0].min(c[0]), a[1].min(c[1])]);
        let hi = corners
            .iter()
            .fold([f32::MIN; 2], |a, c| [a[0].max(c[0]), a[1].max(c[1])]);
        let canvas = painter_bytes(super::CANVAS_BACKGROUND);
        let is_canvas = |px: [u8; 4]| (0..3).all(|k| (f32::from(px[k]) - canvas[k]).abs() <= 2.0);
        let (mut cut, mut kept) = (0, 0);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let i = (y * SIDE + x) as usize;
                let inside =
                    fx > lo[0] + 2.0 && fx < hi[0] - 2.0 && fy > lo[1] + 2.0 && fy < hi[1] - 2.0;
                let outside =
                    fx < lo[0] - 2.0 || fx > hi[0] + 2.0 || fy < lo[1] - 2.0 || fy > hi[1] + 2.0;
                if inside {
                    assert!(
                        is_canvas(opened[i]),
                        "ground left at ({x}, {y}): {:?}",
                        opened[i]
                    );
                    assert!(!is_canvas(whole[i]), "the hill is there without the window");
                    cut += 1;
                } else if outside {
                    assert_eq!(
                        opened[i], whole[i],
                        "only the window changes, at ({x}, {y})"
                    );
                    kept += 1;
                }
            }
        }
        assert!(cut > 400 && kept > cut, "{cut} cut, {kept} kept");
    }

    /// The hill with an orthophoto at 1 m/px over all of it: red west of x = 100, blue east.
    fn photographed_hill(name: &str) -> std::sync::Arc<redes_core::api::Project> {
        let dir = crate::scratch::scratch_dir(&format!("gpu-orto-{name}"));
        let png = dir.join("orto.png");
        redes_core::api::ortofoto::RgbaImage::from_fn(200, 200, |x, _| {
            redes_core::api::ortofoto::Rgba(if x < 100 {
                [200, 30, 30, 255]
            } else {
                [30, 30, 200, 255]
            })
        })
        .save(&png)
        .unwrap();
        std::fs::write(png.with_extension("pgw"), "1\n0\n0\n-1\n0.5\n199.5\n").unwrap();
        // The hill lies at local coordinates near (0, 0): a PROJ string carries no area of use
        // (RD-T4), where EPSG:32717 would refuse them as another hemisphere's numbers.
        const LOCAL_UTM: &str = "+proj=utm +zone=17 +south +datum=WGS84";
        let mut p = (*hill()).clone();
        p.crs = LOCAL_UTM.into();
        let comando = redes_core::api::Comando::ImportarOrtofoto {
            archivo: redes_core::api::ImportedFile::at(png.to_string_lossy()),
            world: None,
            crs: redes_core::api::importar::SourceCrs {
                crs: Some(LOCAL_UTM.into()),
                ..Default::default()
            },
            nota: None,
        };
        redes_core::api::aplicar_con(&mut p, comando, &redes_core::api::FuentesDisco).unwrap();
        // The tiles are written by the save; the views read them from the file it opens.
        let path = dir.join("colina.redes");
        redes_core::api::guardar(&p, &path).unwrap();
        std::sync::Arc::new(redes_core::api::abrir(&path).unwrap())
    }

    /// F21-03: the photo lies on the terrain where its world file says, over the terrain's
    /// colour; off, the terrain's own colour comes back; at half opacity, half of each.
    #[test]
    fn the_gpu_pass_drapes_the_photo_where_it_lies() {
        let p = photographed_hill("pase");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let Some(on) = render_plan(&p, flat_look(), format, Extras::default()) else {
            eprintln!("no adapter: the photo is not checked");
            return;
        };
        let at = |img: &[[u8; 4]], x: f64, y: f64| {
            let (i, j) = on_image(x, y);
            img[j * SIDE as usize + i]
        };
        let west = at(&on, 50.0, 100.0);
        let east = at(&on, 150.0, 100.0);
        assert!(
            west[0] > 180 && west[2] < 60,
            "red west of x = 100: {west:?}"
        );
        assert!(east[2] > 180 && east[0] < 60, "blue east of it: {east:?}");
        let mut off_look = flat_look();
        off_look.photo.shown = false;
        let off = render_plan(&p, off_look, format, Extras::default()).unwrap();
        let bare = render_plan(&hill(), flat_look(), format, Extras::default()).unwrap();
        assert_eq!(
            at(&off, 50.0, 100.0),
            at(&bare, 50.0, 100.0),
            "off: the terrain"
        );
        let mut half_look = flat_look();
        half_look.photo.opacity = 0.5;
        let half = render_plan(&p, half_look, format, Extras::default()).unwrap();
        let (h, b) = (at(&half, 50.0, 100.0), at(&bare, 50.0, 100.0));
        assert!(
            h[0] > b[0] && h[0] < west[0],
            "half: between {b:?} and {west:?}: {h:?}"
        );
    }

    /// F21-03k: seen from 20 m over the summit a delivered pixel of 1 m covers about 15 screen
    /// pixels. It keeps its own colour across them: the red–blue edge blends over a pixel or two,
    /// not over the whole delivered pixel as the bilinear filter smeared it.
    #[test]
    fn a_delivered_pixel_seen_close_keeps_its_colour() {
        let p = photographed_hill("cerca");
        let close = Extras {
            distance_m: Some(40.0),
            ..Extras::default()
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let Some(img) = render_plan(&p, flat_look(), format, close) else {
            eprintln!("no adapter: the photo is not checked");
            return;
        };
        let row = &img[(SIDE / 2 * SIDE) as usize..((SIDE / 2 + 1) * SIDE) as usize];
        let red = |px: &[u8; 4]| px[0] > 180 && px[2] < 60;
        let blue = |px: &[u8; 4]| px[2] > 180 && px[0] < 60;
        assert!(red(&row[2]) && blue(&row[SIDE as usize - 3]), "{row:?}");
        let blended = row.iter().filter(|px| !red(px) && !blue(px)).count();
        assert!(blended <= 2, "{blended} blended pixels across the edge");
    }

    fn flat_look() -> redes_core::api::terreno::TerrainLook {
        redes_core::api::terreno::TerrainLook {
            shading: false,
            ramp: redes_core::api::terreno::Ramp::None,
            ..Default::default()
        }
    }

    /// Where a plan point of the hill lands on the image of `render_plan`.
    fn on_image(x: f64, y: f64) -> (usize, usize) {
        let d = (x - 100.0).abs().max((y - 100.0).abs());
        let s = plan_camera()
            .project([x, y, 140.0 - d * 0.4])
            .expect("in view");
        (s[0] as usize, s[1] as usize)
    }

    /// F21-09b: by default the ground over the works is drawn translucent after them: a pixel
    /// of the window is the ground faded over what is behind it (here the canvas), neither the
    /// ground nor the canvas; outside the window nothing changes.
    #[test]
    fn the_works_window_is_translucent_by_default() {
        use redes_core::api::escena::{Footprint, TRANSLUCENT_ALPHA, WorksMask, WorksStyle};
        let square = Footprint {
            centre: [100.0, 100.0],
            axis: [1.0, 0.0],
            half_length: 20.0,
            half_width: 20.0,
        };
        let mask = std::sync::Arc::new(WorksMask::build(&[square], 4096).unwrap());
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let Some(whole) = render_plan(&hill(), flat_look(), format, Extras::default()) else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let faint = render_plan(
            &hill(),
            flat_look(),
            format,
            Extras {
                works: Some((mask, WorksStyle::default())),
                ..Extras::default()
            },
        )
        .expect("the adapter was there");
        let canvas = painter_bytes(super::CANVAS_BACKGROUND);
        let (x, y) = on_image(100.0, 100.0);
        let (inside, ground) = (faint[y * SIDE as usize + x], whole[y * SIDE as usize + x]);
        for k in 0..3 {
            let want =
                TRANSLUCENT_ALPHA * f32::from(ground[k]) + (1.0 - TRANSLUCENT_ALPHA) * canvas[k];
            assert!(
                (f32::from(inside[k]) - want).abs() <= 3.0,
                "channel {k}: {inside:?}, ground {ground:?}, canvas {canvas:?}"
            );
        }
        let (x, y) = on_image(150.0, 150.0);
        assert_eq!(
            faint[y * SIDE as usize + x],
            whole[y * SIDE as usize + x],
            "outside"
        );
    }

    /// F21-09c: with cells several pixels wide the hole's slanted edge is a straight line on
    /// screen, not steps of a cell: each row's first cut pixel sits within a pixel of the line
    /// through them all.
    #[test]
    fn the_works_window_edge_has_no_steps() {
        use redes_core::api::escena::{Footprint, WorksMask, WorksStyle};
        let slanted = Footprint {
            centre: [100.0, 100.0],
            axis: [0.866, 0.5],
            half_length: 40.0,
            half_width: 25.0,
        };
        let mask = std::sync::Arc::new(WorksMask::build(&[slanted], 24).unwrap());
        assert!(mask.cell_m > 3.0, "coarse cells: {} m", mask.cell_m);
        let Some(opened) = render_plan(
            &hill(),
            flat_look(),
            wgpu::TextureFormat::Rgba8Unorm,
            Extras {
                works: Some((mask, WorksStyle::Hole)),
                ..Extras::default()
            },
        ) else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let canvas = painter_bytes(super::CANVAS_BACKGROUND);
        let is_canvas = |px: [u8; 4]| (0..3).all(|k| (f32::from(px[k]) - canvas[k]).abs() <= 2.0);
        // The short side from the corner (77.9, 58.4) to (52.9, 101.6), away from both corners:
        // each image row there is scanned from the ground outside towards the inside.
        let side_at = |t: f64| on_image(77.9 - 25.0 * t, 58.35 + 43.3 * t);
        let (rows_from, rows_to) = (
            side_at(0.25).1.min(side_at(0.75).1),
            side_at(0.25).1.max(side_at(0.75).1),
        );
        let (outside_x, _) = on_image(20.0, 80.0);
        let (inside_x, _) = on_image(100.0, 80.0);
        let step: isize = if inside_x > outside_x { 1 } else { -1 };
        let mut edge: Vec<(f64, f64)> = Vec::new();
        for y in rows_from..=rows_to {
            let row = &opened[y * SIDE as usize..(y + 1) * SIDE as usize];
            let mut x = outside_x as isize;
            while x != inside_x as isize && !is_canvas(row[x as usize]) {
                x += step;
            }
            if x != inside_x as isize {
                edge.push((y as f64, x as f64));
            }
        }
        assert!(edge.len() > 15, "{} rows", edge.len());
        let n = edge.len() as f64;
        let (my, mx) = (
            edge.iter().map(|e| e.0).sum::<f64>() / n,
            edge.iter().map(|e| e.1).sum::<f64>() / n,
        );
        let slope = edge.iter().map(|e| (e.0 - my) * (e.1 - mx)).sum::<f64>()
            / edge.iter().map(|e| (e.0 - my).powi(2)).sum::<f64>();
        let worst = edge
            .iter()
            .map(|e| (e.1 - (mx + slope * (e.0 - my))).abs())
            .fold(0.0, f64::max);
        assert!(
            worst <= 1.2,
            "the edge strays {worst} px from a line: {edge:?}"
        );
    }

    /// F21-02: the contours of the four-sided hill are squares where its slope puts them: the
    /// 130 m line runs 25 m from the top, dark over the ground; between two lines the ground is
    /// untouched.
    #[test]
    fn the_gpu_pass_draws_the_contours_where_the_terrain_says() {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let Some(plain) = render_plan(&hill(), flat_look(), format, Extras::default()) else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let lined = render_plan(
            &hill(),
            flat_look(),
            format,
            Extras {
                contours_m: Some(10.0),
                ..Extras::default()
            },
        )
        .expect("the adapter was there");
        let darkest_near = |img: &[[u8; 4]], x: usize, y: usize| {
            (y - 1..=y + 1)
                .flat_map(|j| (x - 1..=x + 1).map(move |i| (i, j)))
                .map(|(i, j)| luminance(img[j * SIDE as usize + i]))
                .fold(f32::MAX, f32::min)
        };
        for (px, py) in [(125.0, 100.0), (100.0, 75.0), (75.0, 110.0)] {
            let (x, y) = on_image(px, py);
            let (on, off) = (darkest_near(&lined, x, y), darkest_near(&plain, x, y));
            assert!(
                on < off - 0.15,
                "line at ({px}, {py}): {on} vs ground {off}"
            );
        }
        let (x, y) = on_image(112.5, 100.0);
        assert_eq!(
            lined[y * SIDE as usize + x],
            plain[y * SIDE as usize + x],
            "between two lines"
        );
    }

    /// The hill with a 60 m patch where no point was taken.
    fn sparse_hill() -> std::sync::Arc<redes_core::api::Project> {
        let mut p = (*hill()).clone();
        let t = p.terrain.as_ref().unwrap();
        let points = t
            .points
            .iter()
            .copied()
            .filter(|q| !((125.0..175.0).contains(&q.e) && (45.0..95.0).contains(&q.n)))
            .collect();
        let t = redes_core::api::terreno::Terrain::build("colina-escasa", points);
        t.ensure_pyramid();
        p.terrain = Some(t);
        std::sync::Arc::new(p)
    }

    /// F21-04: the «Densidad» layer hatches the gap in the layer's colour and leaves the surveyed
    /// ground exactly as it was.
    #[test]
    fn the_gpu_pass_marks_the_sparse_zone_and_nothing_else() {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let Some(plain) = render_plan(&sparse_hill(), flat_look(), format, Extras::default())
        else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let marked = render_plan(
            &sparse_hill(),
            flat_look(),
            format,
            Extras {
                density_m: Some(20.0),
                ..Extras::default()
            },
        )
        .expect("the adapter was there");
        let magenta = |px: [u8; 4]| {
            let [r, g, b, _] = px.map(f32::from);
            r > g + 25.0 && b > g + 15.0
        };
        let (x, y) = on_image(150.0, 70.0);
        let around: Vec<[u8; 4]> = (y - 4..=y + 4)
            .flat_map(|j| (x - 4..=x + 4).map(move |i| (i, j)))
            .map(|(i, j)| marked[j * SIDE as usize + i])
            .collect();
        assert!(
            around.iter().filter(|px| magenta(**px)).count() > around.len() / 2,
            "the gap is hatched: {around:?}"
        );
        assert!(
            !magenta(plain[y * SIDE as usize + x]),
            "not without the layer"
        );
        for (px, py) in [(40.0, 40.0), (60.0, 160.0), (100.0, 130.0)] {
            let (x, y) = on_image(px, py);
            assert_eq!(
                marked[y * SIDE as usize + x],
                plain[y * SIDE as usize + x],
                "surveyed ground at ({px}, {py})"
            );
        }
    }

    /// F21-05: «Vista suavizada» bends only the ground of the gap (its triangles are ~50 m); the
    /// surveyed 5 m grid draws exactly as before, and the «Densidad» layer still hatches the gap
    /// of the surveyed TIN.
    #[test]
    fn the_gpu_pass_smooths_the_sparse_zone_and_nothing_else() {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let shaded = redes_core::api::terreno::TerrainLook::default();
        let smoothed_look = redes_core::api::terreno::TerrainLook {
            smoothing: true,
            ..shaded
        };
        let Some(plain) = render_plan(&sparse_hill(), shaded, format, Extras::default()) else {
            eprintln!("sin adaptador por software: prueba omitida");
            return;
        };
        let smoothed = render_plan(&sparse_hill(), smoothed_look, format, Extras::default())
            .expect("the adapter was there");
        let at = |img: &[[u8; 4]], px: f64, py: f64| {
            let (x, y) = on_image(px, py);
            img[y * SIDE as usize + x]
        };
        for (px, py) in [(40.0, 40.0), (60.0, 160.0), (100.0, 130.0), (30.0, 100.0)] {
            assert_eq!(
                at(&smoothed, px, py),
                at(&plain, px, py),
                "surveyed ground at ({px}, {py})"
            );
        }
        let gap_changed = (0..25)
            .map(|k| {
                (
                    128.0 + f64::from(k % 5) * 10.0,
                    48.0 + f64::from(k / 5) * 10.0,
                )
            })
            .filter(|&(px, py)| at(&smoothed, px, py) != at(&plain, px, py))
            .count();
        assert!(
            gap_changed > 3,
            "the gap is drawn smoothed: {gap_changed} of 25"
        );

        let flat_smoothed = redes_core::api::terreno::TerrainLook {
            smoothing: true,
            ..flat_look()
        };
        let unhatched = render_plan(&sparse_hill(), flat_smoothed, format, Extras::default())
            .expect("the adapter was there");
        let hatched = render_plan(
            &sparse_hill(),
            flat_smoothed,
            format,
            Extras {
                density_m: Some(20.0),
                ..Extras::default()
            },
        )
        .expect("the adapter was there");
        let magenta = |px: [u8; 4]| {
            let [r, g, b, _] = px.map(f32::from);
            r > g + 25.0 && b > g + 15.0
        };
        let (x, y) = on_image(150.0, 70.0);
        let around: Vec<[u8; 4]> = (y - 4..=y + 4)
            .flat_map(|j| (x - 4..=x + 4).map(move |i| (i, j)))
            .map(|(i, j)| hatched[j * SIDE as usize + i])
            .collect();
        assert!(
            around.iter().filter(|px| magenta(**px)).count() > around.len() / 2,
            "the surveyed gap is still hatched"
        );
        for (px, py) in [(40.0, 40.0), (60.0, 160.0), (100.0, 130.0)] {
            assert_eq!(at(&hatched, px, py), at(&unhatched, px, py), "({px}, {py})");
        }
    }
}
