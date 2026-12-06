//! The terrain's look as the project saves it (`vista_terreno`, F21-01) and as the
//! `aspecto_terreno` command carries it (F15-14c, D46 P7).
//!
//! Only the settings live here, so the project and its journal can store them (D47); how they
//! colour the ground is `terrain_look`, `terrain_contours`, `terrain_quality` and `orthophoto`.
//! Presentation only (D21, D4).

use serde::{Deserialize, Serialize};

/// Colour of the ground without a ramp: a neutral grey-green that leaves the orange sewers, the
/// blue water mains and the green selection standing out.
pub const SINGLE_COLOUR: [f32; 3] = [0.47, 0.49, 0.43];

/// Most stops a ramp has (the GPU uniform holds this many).
pub const MAX_STOPS: usize = 6;

/// Cartographic hillshade's convention: light from the north-west, 45° over the horizon.
pub const DEFAULT_AZIMUTH_DEG: f64 = 315.0;
pub const DEFAULT_ALTITUDE_DEG: f64 = 45.0;
/// The light never goes under this height: at the horizon every slope away from it is black.
pub const MIN_ALTITUDE_DEG: f64 = 5.0;

/// Lowest contour interval accepted: below it a large survey would make a line per centimetre.
pub const MIN_INTERVAL_M: f64 = 0.1;

/// Longest triangle edge the «Densidad» layer accepts before marking a sparse zone, metres.
pub const DEFAULT_MAX_EDGE_M: f64 = 50.0;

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

/// The user's contour settings, saved with the terrain's look (`vista_terreno.curvas`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContourSettings {
    #[serde(rename = "visibles")]
    pub shown: bool,
    #[serde(rename = "intervalo_m")]
    pub interval_m: f64,
    /// Every how many lines an index line comes.
    #[serde(rename = "maestra_cada")]
    pub index_every: u32,
    /// Elevation labels on the index lines.
    #[serde(rename = "rotulos")]
    pub labels: bool,
}

impl Default for ContourSettings {
    fn default() -> Self {
        ContourSettings {
            shown: false,
            interval_m: 1.0,
            index_every: 5,
            labels: true,
        }
    }
}

impl ContourSettings {
    pub fn is_default(&self) -> bool {
        *self == ContourSettings::default()
    }

    /// Settings with every number in range (a hand-edited `.redes` may bring anything).
    pub fn sanitised(self) -> ContourSettings {
        ContourSettings {
            interval_m: if self.interval_m.is_finite() {
                self.interval_m.max(MIN_INTERVAL_M)
            } else {
                1.0
            },
            index_every: self.index_every.clamp(1, 100),
            ..self
        }
    }
}

/// The user's settings of the «Densidad» layer, saved in `vista_terreno.densidad` (optional).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DensitySettings {
    #[serde(rename = "visible")]
    pub shown: bool,
    #[serde(rename = "lado_max_m")]
    pub max_edge_m: f64,
}

impl Default for DensitySettings {
    fn default() -> Self {
        DensitySettings {
            shown: false,
            max_edge_m: DEFAULT_MAX_EDGE_M,
        }
    }
}

impl DensitySettings {
    pub fn is_default(&self) -> bool {
        *self == DensitySettings::default()
    }

    pub fn sanitised(self) -> DensitySettings {
        DensitySettings {
            max_edge_m: if self.max_edge_m.is_finite() && self.max_edge_m > 0.0 {
                self.max_edge_m
            } else {
                DEFAULT_MAX_EDGE_M
            },
            ..self
        }
    }
}

/// How the views draw the orthophoto (`vista_terreno.ortofoto`). Presentation only.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhotoSettings {
    #[serde(rename = "mostrar")]
    pub shown: bool,
    /// How much of the photo covers the terrain's own colour, 0..1.
    #[serde(rename = "opacidad")]
    pub opacity: f64,
    /// The terrain's hillshade over the photo (relief reads in 3D), or the photo as delivered (by
    /// default: a photo already carries the sun's shadows).
    #[serde(rename = "sombreado")]
    pub shading: bool,
}

impl Default for PhotoSettings {
    fn default() -> Self {
        PhotoSettings {
            shown: true,
            opacity: 1.0,
            shading: false,
        }
    }
}

impl PhotoSettings {
    pub fn is_default(&self) -> bool {
        *self == PhotoSettings::default()
    }

    pub fn sanitised(self) -> PhotoSettings {
        PhotoSettings {
            opacity: if self.opacity.is_finite() {
                self.opacity.clamp(0.0, 1.0)
            } else {
                1.0
            },
            ..self
        }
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
}
