//! How the terrain looks (F21-01): hillshade under a grazing light and a hypsometric ramp.
//!
//! Presentation only (D21, D4): nothing here touches `z_at`, the profile or `validar`. The GPU
//! pass and the CPU painter both colour the ground with [`TerrainLook::colour`], so the two views
//! read the same; the GPU gets the same numbers through [`TerrainLook::gpu_uniform`].

use serde::{Deserialize, Serialize};

use crate::orthophoto::PhotoSettings;
use crate::terrain::Terrain;
use crate::terrain_contours::ContourSettings;
use crate::terrain_quality::DensitySettings;

/// Light that does not depend on the sun's direction: an open sky, a little weaker on steep
/// slopes that see less of it.
const AMBIENT: f64 = 0.45;
/// Light from the sun, scaled by the hillshade (`cos` of the angle to the light). With the
/// conventional 45° sun, flat ground gets `AMBIENT + DIRECT · 0.71` ≈ 1.
const DIRECT: f64 = 0.75;
/// Brightness of the ground when shading is off: flat, as a plain coloured map.
const UNSHADED: f64 = 0.95;

/// Colour of the ground without a ramp: a neutral grey-green that leaves the orange sewers, the
/// blue water mains and the green selection standing out.
pub const SINGLE_COLOUR: [f32; 3] = [0.47, 0.49, 0.43];

/// Most stops a ramp has (the GPU uniform holds this many).
pub const MAX_STOPS: usize = 6;

/// Named colour ramps by elevation, low to high. Muted on purpose: the network is drawn in
/// saturated orange, blue and the selection in bright green, and must read over any of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ramp {
    /// No ramp: one colour ([`SINGLE_COLOUR`]).
    #[serde(rename = "sin")]
    None,
    /// Cartographic: valley greens, tan slopes, brown heights, pale peaks.
    #[default]
    #[serde(rename = "hipsometrica")]
    Hypsometric,
    /// Green to ochre, the ground of the views before F21-01.
    #[serde(rename = "verde-ocre")]
    GreenOchre,
    /// Greys: the relief alone, for prints and to judge the network's colours.
    #[serde(rename = "grises")]
    Greys,
}

impl Ramp {
    pub const ALL: [Ramp; 4] = [Ramp::None, Ramp::Hypsometric, Ramp::GreenOchre, Ramp::Greys];

    /// The name used in the `.redes`, the command line and the captures.
    pub fn name(self) -> &'static str {
        match self {
            Ramp::None => "sin",
            Ramp::Hypsometric => "hipsometrica",
            Ramp::GreenOchre => "verde-ocre",
            Ramp::Greys => "grises",
        }
    }

    /// The label of the app.
    pub fn label(self) -> &'static str {
        match self {
            Ramp::None => "Color único",
            Ramp::Hypsometric => "Hipsométrica",
            Ramp::GreenOchre => "Verde-ocre",
            Ramp::Greys => "Grises",
        }
    }

    pub fn from_name(name: &str) -> Option<Ramp> {
        Ramp::ALL.into_iter().find(|r| r.name() == name)
    }

    /// Stops as (position 0..1, colour), positions ascending, first at 0 and last at 1.
    pub fn stops(self) -> &'static [(f32, [f32; 3])] {
        match self {
            Ramp::None => &[(0.0, SINGLE_COLOUR), (1.0, SINGLE_COLOUR)],
            Ramp::Hypsometric => &[
                (0.0, [0.25, 0.37, 0.26]),
                (0.25, [0.38, 0.47, 0.31]),
                (0.50, [0.54, 0.53, 0.38]),
                (0.75, [0.53, 0.44, 0.36]),
                (1.0, [0.72, 0.70, 0.68]),
            ],
            Ramp::GreenOchre => &[(0.0, [0.26, 0.40, 0.26]), (1.0, [0.60, 0.56, 0.32])],
            Ramp::Greys => &[(0.0, [0.30, 0.31, 0.32]), (1.0, [0.72, 0.72, 0.72])],
        }
    }

    /// The colour at `t` (0 lowest, 1 highest; clamped), linear between stops.
    pub fn colour_at(self, t: f64) -> [f32; 3] {
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        } as f32;
        let stops = self.stops();
        let upper = stops
            .iter()
            .position(|(at, _)| *at >= t)
            .unwrap_or(stops.len() - 1)
            .max(1);
        let (a_at, a) = stops[upper - 1];
        let (b_at, b) = stops[upper];
        let f = ((t - a_at) / (b_at - a_at).max(1e-6)).clamp(0.0, 1.0);
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f)
    }
}

/// The user's settings for the terrain's look, saved in the project (`vista_terreno`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainLook {
    #[serde(rename = "sombreado")]
    pub shading: bool,
    /// Where the light comes from, clockwise from north, degrees.
    #[serde(rename = "luz_azimut_grados")]
    pub light_azimuth_deg: f64,
    /// Height of the light over the horizon, degrees.
    #[serde(rename = "luz_altura_grados")]
    pub light_altitude_deg: f64,
    #[serde(rename = "rampa")]
    pub ramp: Ramp,
    /// Elevation of the ramp's first colour; `None`: the terrain's lowest point.
    #[serde(
        rename = "rampa_cota_min",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub ramp_min: Option<f64>,
    /// Elevation of the ramp's last colour; `None`: the terrain's highest point.
    #[serde(
        rename = "rampa_cota_max",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub ramp_max: Option<f64>,
    /// How much of the ramp shows over the single colour, 0..1.
    #[serde(rename = "rampa_opacidad")]
    pub ramp_opacity: f64,
    /// Contour lines (F21-02). Optional in the `.redes`: absent, they are off.
    #[serde(
        rename = "curvas",
        default,
        skip_serializing_if = "ContourSettings::is_default"
    )]
    pub contours: ContourSettings,
    /// The «Densidad» layer (F21-04). Optional in the `.redes`: absent, it is off.
    #[serde(
        rename = "densidad",
        default,
        skip_serializing_if = "DensitySettings::is_default"
    )]
    pub density: DensitySettings,
    /// The orthophoto over the terrain (F21-03). Optional in the `.redes`: absent, it shows as
    /// delivered, at full opacity and without the hillshade over it.
    #[serde(
        rename = "ortofoto",
        default,
        skip_serializing_if = "PhotoSettings::is_default"
    )]
    pub photo: PhotoSettings,
    /// «Vista suavizada» (F21-05): the near tiles of a sparse survey drawn smoother in the GPU
    /// view, and labelled so. Optional in the `.redes`: absent, it is off.
    #[serde(rename = "suavizado", default, skip_serializing_if = "is_false")]
    pub smoothing: bool,
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// Cartographic hillshade's convention: light from the north-west, 45° over the horizon.
pub const DEFAULT_AZIMUTH_DEG: f64 = 315.0;
pub const DEFAULT_ALTITUDE_DEG: f64 = 45.0;
/// The light never goes under this height: at the horizon every slope away from it is black.
pub const MIN_ALTITUDE_DEG: f64 = 5.0;

impl Default for TerrainLook {
    fn default() -> Self {
        TerrainLook {
            shading: true,
            light_azimuth_deg: DEFAULT_AZIMUTH_DEG,
            light_altitude_deg: DEFAULT_ALTITUDE_DEG,
            ramp: Ramp::default(),
            ramp_min: None,
            ramp_max: None,
            ramp_opacity: 1.0,
            contours: ContourSettings::default(),
            density: DensitySettings::default(),
            photo: PhotoSettings::default(),
            smoothing: false,
        }
    }
}

/// A unit vector towards the light in (east, north, up), from its azimuth (clockwise from north)
/// and altitude.
pub fn light_direction(azimuth_deg: f64, altitude_deg: f64) -> [f64; 3] {
    let az = azimuth_deg.to_radians();
    let alt = altitude_deg.clamp(MIN_ALTITUDE_DEG, 90.0).to_radians();
    [az.sin() * alt.cos(), az.cos() * alt.cos(), alt.sin()]
}

/// The cartographic hillshade of a surface with unit `normal`: the cosine of its angle to the
/// light, 0 when it faces away.
pub fn hillshade(normal: [f64; 3], light: [f64; 3]) -> f64 {
    (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2]).max(0.0)
}

impl TerrainLook {
    /// Settings with every number inside its range (a hand-edited `.redes` may bring anything).
    pub fn sanitised(self) -> TerrainLook {
        let finite = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
        let (min, max) = match (
            self.ramp_min.filter(|v| v.is_finite()),
            self.ramp_max.filter(|v| v.is_finite()),
        ) {
            (Some(a), Some(b)) if a > b => (Some(b), Some(a)),
            other => other,
        };
        TerrainLook {
            light_azimuth_deg: finite(self.light_azimuth_deg, DEFAULT_AZIMUTH_DEG)
                .rem_euclid(360.0),
            light_altitude_deg: finite(self.light_altitude_deg, DEFAULT_ALTITUDE_DEG)
                .clamp(MIN_ALTITUDE_DEG, 90.0),
            ramp_opacity: finite(self.ramp_opacity, 1.0).clamp(0.0, 1.0),
            ramp_min: min,
            ramp_max: max,
            contours: self.contours.sanitised(),
            density: self.density.sanitised(),
            photo: self.photo.sanitised(),
            ..self
        }
    }

    pub fn light(&self) -> [f64; 3] {
        light_direction(self.light_azimuth_deg, self.light_altitude_deg)
    }

    /// The elevations of the ramp's ends: the user's, else the terrain's own range. Never empty.
    pub fn ramp_range(&self, terrain_range: (f64, f64)) -> (f64, f64) {
        let lo = self.ramp_min.unwrap_or(terrain_range.0);
        let hi = self.ramp_max.unwrap_or(terrain_range.1);
        let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
        (lo, hi.max(lo + 1e-3))
    }

    /// Where `z` falls on the ramp, 0..1: below the minimum it takes the first colour, above the
    /// maximum the last.
    pub fn ramp_fraction(&self, z: f64, terrain_range: (f64, f64)) -> f64 {
        let (lo, hi) = self.ramp_range(terrain_range);
        ((z - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    /// The ground's colour before the light: the ramp at `z` over the single colour.
    pub fn base_colour(&self, z: f64, terrain_range: (f64, f64)) -> [f32; 3] {
        let ramp = self.ramp.colour_at(self.ramp_fraction(z, terrain_range));
        let o = self.ramp_opacity.clamp(0.0, 1.0) as f32;
        [0, 1, 2].map(|k| SINGLE_COLOUR[k] + (ramp[k] - SINGLE_COLOUR[k]) * o)
    }

    /// How much light a surface with unit `normal` gets: ambient (less on steep slopes) plus the
    /// sun by its hillshade; flat when shading is off.
    pub fn brightness(&self, normal: [f64; 3]) -> f64 {
        if !self.shading {
            return UNSHADED;
        }
        let sky = 0.7 + 0.3 * normal[2].clamp(0.0, 1.0);
        AMBIENT * sky + DIRECT * hillshade(normal, self.light())
    }

    /// The colour the ground shows at height `z` with unit `normal` (in the exaggerated space of
    /// the view, so the light sees the relief the user sees).
    pub fn colour(&self, normal: [f64; 3], z: f64, terrain_range: (f64, f64)) -> [f32; 3] {
        let base = self.base_colour(z, terrain_range);
        let b = self.brightness(normal) as f32;
        base.map(|c| (c * b).min(1.0))
    }

    /// [`TerrainLook::colour`] with the orthophoto's sample under it (linear RGB and coverage;
    /// coverage 0 leaves the terrain's own colour).
    pub fn colour_over_photo(
        &self,
        normal: [f64; 3],
        z: f64,
        terrain_range: (f64, f64),
        photo: [f32; 4],
    ) -> [f32; 3] {
        let base = self.base_colour(z, terrain_range);
        let b = self.brightness(normal) as f32;
        crate::orthophoto::colour_with_photo(base, b, photo, &self.photo)
    }

    /// The legend of the ramp: `rows` elevations from the highest to the lowest with their colour
    /// (no light). Empty without a ramp.
    pub fn legend(&self, terrain_range: (f64, f64), rows: usize) -> Vec<(f64, [f32; 3])> {
        if self.ramp == Ramp::None || self.ramp_opacity <= 0.0 || rows < 2 {
            return Vec::new();
        }
        let (lo, hi) = self.ramp_range(terrain_range);
        (0..rows)
            .map(|i| {
                let z = hi - (hi - lo) * i as f64 / (rows - 1) as f64;
                (z, self.base_colour(z, terrain_range))
            })
            .collect()
    }

    /// The numbers the GPU's terrain shader reads, in `vec4`s: the light and whether it shades,
    /// the ramp's range and opacity, the light's weights, the single colour, then [`MAX_STOPS`]
    /// stops (colour, position), the last repeated to fill.
    pub fn gpu_uniform(&self, terrain_range: (f64, f64)) -> [f32; GPU_UNIFORM_FLOATS] {
        let mut u = [0f32; GPU_UNIFORM_FLOATS];
        let l = self.light();
        u[0..4].copy_from_slice(&[
            l[0] as f32,
            l[1] as f32,
            l[2] as f32,
            if self.shading { 1.0 } else { 0.0 },
        ]);
        let (lo, hi) = self.ramp_range(terrain_range);
        u[4..8].copy_from_slice(&[
            lo as f32,
            (1.0 / (hi - lo)) as f32,
            self.ramp_opacity.clamp(0.0, 1.0) as f32,
            self.ramp.stops().len() as f32,
        ]);
        u[8..12].copy_from_slice(&[AMBIENT as f32, DIRECT as f32, UNSHADED as f32, 0.0]);
        u[12..15].copy_from_slice(&SINGLE_COLOUR);
        let stops = self.ramp.stops();
        for i in 0..MAX_STOPS {
            let (at, c) = stops[i.min(stops.len() - 1)];
            let at = if i < stops.len() { at } else { 1.0 + i as f32 };
            u[16 + i * 4..20 + i * 4].copy_from_slice(&[c[0], c[1], c[2], at]);
        }
        u
    }
}

/// Floats of [`TerrainLook::gpu_uniform`]: four `vec4` and the stops.
pub const GPU_UNIFORM_FLOATS: usize = 16 + 4 * MAX_STOPS;

/// The elevations of the whole terrain, from its pyramid's root when there is one (no pass over
/// millions of points), else from its points.
pub fn terrain_height_range(t: &Terrain) -> (f64, f64) {
    t.pyramid()
        .and_then(|p| p.root().map(|r| p.nodes()[r as usize].bounds))
        .map(|b| (b.min[2], b.max[2]))
        .unwrap_or_else(|| t.z_range())
}

#[cfg(test)]
mod tests;
