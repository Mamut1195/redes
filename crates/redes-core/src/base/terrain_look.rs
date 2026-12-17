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

/// The numbers a `vista_terreno` admits, one range per field. The one table both readings use:
/// the saneo of a `.redes` read brings a number into its range, and an order that asks for a
/// look ([`TerrainLook::validated`]) is refused outside it (puerta 2 of Paridad CLI–app).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookRange {
    /// The field as `vista_terreno` names it, `curvas.intervalo_m` for a nested one.
    pub field: &'static str,
    pub min: f64,
    pub min_included: bool,
    pub max: f64,
    pub max_included: bool,
}

impl LookRange {
    /// `v` is a finite number inside the range.
    pub fn admits(&self, v: f64) -> bool {
        let above = if self.min_included {
            v >= self.min
        } else {
            v > self.min
        };
        let below = if self.max_included {
            v <= self.max
        } else {
            v < self.max
        };
        v.is_finite() && above && below
    }

    /// The range in words, for the hint of a refusal.
    pub fn admitted(&self) -> String {
        let (lo, hi) = (self.min.is_finite(), self.max.is_finite());
        match (lo, hi) {
            (true, true) if self.max_included => format!("de {} a {}", self.min, self.max),
            (true, true) => format!("de {} a menos de {}", self.min, self.max),
            (true, false) if self.min_included => format!("{} o más", self.min),
            (true, false) => format!("mayor que {}", self.min),
            _ => "un número finito".to_string(),
        }
    }
}

const fn closed(field: &'static str, min: f64, max: f64) -> LookRange {
    LookRange {
        field,
        min,
        min_included: true,
        max,
        max_included: true,
    }
}

pub const LIGHT_AZIMUTH_RANGE: LookRange = LookRange {
    max_included: false,
    ..closed("luz_azimut_grados", 0.0, 360.0)
};
pub const LIGHT_ALTITUDE_RANGE: LookRange = closed("luz_altura_grados", MIN_ALTITUDE_DEG, 90.0);
pub const RAMP_MIN_RANGE: LookRange = closed("rampa_cota_min", f64::NEG_INFINITY, f64::INFINITY);
pub const RAMP_MAX_RANGE: LookRange = closed("rampa_cota_max", f64::NEG_INFINITY, f64::INFINITY);
pub const RAMP_OPACITY_RANGE: LookRange = closed("rampa_opacidad", 0.0, 1.0);
pub const CONTOUR_INTERVAL_RANGE: LookRange =
    closed("curvas.intervalo_m", MIN_INTERVAL_M, f64::INFINITY);
pub const INDEX_EVERY_RANGE: LookRange = closed("curvas.maestra_cada", 1.0, 100.0);
pub const DENSITY_MAX_EDGE_RANGE: LookRange = LookRange {
    min_included: false,
    ..closed("densidad.lado_max_m", 0.0, f64::INFINITY)
};
pub const PHOTO_OPACITY_RANGE: LookRange = closed("ortofoto.opacidad", 0.0, 1.0);

/// Every range of `vista_terreno`, in the order of its fields.
pub const LOOK_RANGES: [LookRange; 9] = [
    LIGHT_AZIMUTH_RANGE,
    LIGHT_ALTITUDE_RANGE,
    RAMP_MIN_RANGE,
    RAMP_MAX_RANGE,
    RAMP_OPACITY_RANGE,
    CONTOUR_INTERVAL_RANGE,
    INDEX_EVERY_RANGE,
    DENSITY_MAX_EDGE_RANGE,
    PHOTO_OPACITY_RANGE,
];

/// Why [`TerrainLook::validated`] refused a look: the first field outside its range.
#[derive(Clone, Debug, PartialEq)]
pub struct LookOutOfRange {
    /// The field as `vista_terreno` names it.
    pub field: &'static str,
    pub value: f64,
    /// What the field admits, in words.
    pub admitted: String,
}

impl std::fmt::Display for LookOutOfRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} = {} fuera de rango; admite {}",
            self.field, self.value, self.admitted
        )
    }
}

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
                self.interval_m.max(CONTOUR_INTERVAL_RANGE.min)
            } else {
                1.0
            },
            index_every: self
                .index_every
                .clamp(INDEX_EVERY_RANGE.min as u32, INDEX_EVERY_RANGE.max as u32),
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
            max_edge_m: if DENSITY_MAX_EDGE_RANGE.admits(self.max_edge_m) {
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
                self.opacity
                    .clamp(PHOTO_OPACITY_RANGE.min, PHOTO_OPACITY_RANGE.max)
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
        let (altitude, opacity) = (LIGHT_ALTITUDE_RANGE, RAMP_OPACITY_RANGE);
        let turn = LIGHT_AZIMUTH_RANGE.max;
        // `rem_euclid` of a hair under 0 rounds to exactly a full turn, which the range leaves out.
        let azimuth = finite(self.light_azimuth_deg, DEFAULT_AZIMUTH_DEG).rem_euclid(turn);
        TerrainLook {
            light_azimuth_deg: if azimuth < turn { azimuth } else { 0.0 },
            light_altitude_deg: finite(self.light_altitude_deg, DEFAULT_ALTITUDE_DEG)
                .clamp(altitude.min, altitude.max),
            ramp_opacity: finite(self.ramp_opacity, 1.0).clamp(opacity.min, opacity.max),
            ramp_min: min,
            ramp_max: max,
            contours: self.contours.sanitised(),
            density: self.density.sanitised(),
            photo: self.photo.sanitised(),
            ..self
        }
    }

    /// The look as it is if every number is inside its range of [`LOOK_RANGES`] and the ramp's
    /// lowest end is not above its highest; else the first field that is not. What an order asks
    /// is refused, never brought into range: only a `.redes` read is sanitised.
    pub fn validated(self) -> Result<TerrainLook, LookOutOfRange> {
        let ramp_end = |r: LookRange, v: Option<f64>| v.map(|v| (r, v));
        let numbers = [
            Some((LIGHT_AZIMUTH_RANGE, self.light_azimuth_deg)),
            Some((LIGHT_ALTITUDE_RANGE, self.light_altitude_deg)),
            ramp_end(RAMP_MIN_RANGE, self.ramp_min),
            ramp_end(RAMP_MAX_RANGE, self.ramp_max),
            Some((RAMP_OPACITY_RANGE, self.ramp_opacity)),
            Some((CONTOUR_INTERVAL_RANGE, self.contours.interval_m)),
            Some((INDEX_EVERY_RANGE, f64::from(self.contours.index_every))),
            Some((DENSITY_MAX_EDGE_RANGE, self.density.max_edge_m)),
            Some((PHOTO_OPACITY_RANGE, self.photo.opacity)),
        ];
        if let Some((range, value)) = numbers.into_iter().flatten().find(|(r, v)| !r.admits(*v)) {
            return Err(LookOutOfRange {
                field: range.field,
                value,
                admitted: range.admitted(),
            });
        }
        if let (Some(min), Some(max)) = (self.ramp_min, self.ramp_max)
            && min > max
        {
            return Err(LookOutOfRange {
                field: RAMP_MIN_RANGE.field,
                value: min,
                admitted: format!("una cota no mayor que {} ({max})", RAMP_MAX_RANGE.field),
            });
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests;
