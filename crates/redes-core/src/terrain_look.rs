//! How the terrain looks (F21-01): hillshade under a grazing light and a hypsometric ramp.
//!
//! Presentation only (D21, D4): nothing here touches `z_at`, the profile or `validar`. The GPU
//! pass and the CPU painter both colour the ground with [`TerrainLook::colour`], so the two views
//! read the same; the GPU gets the same numbers through [`TerrainLook::gpu_uniform`]. The settings
//! themselves live in `base`, where the project and the `aspecto_terreno` command store them
//! (F15-14c).

pub use crate::base::{
    DEFAULT_ALTITUDE_DEG, DEFAULT_AZIMUTH_DEG, MAX_STOPS, MIN_ALTITUDE_DEG, Ramp, SINGLE_COLOUR,
    TerrainLook,
};
use crate::terrain::Terrain;

/// Light that does not depend on the sun's direction: an open sky, a little weaker on steep
/// slopes that see less of it.
const AMBIENT: f64 = 0.45;
/// Light from the sun, scaled by the hillshade (`cos` of the angle to the light). With the
/// conventional 45° sun, flat ground gets `AMBIENT + DIRECT · 0.71` ≈ 1.
const DIRECT: f64 = 0.75;
/// Brightness of the ground when shading is off: flat, as a plain coloured map.
const UNSHADED: f64 = 0.95;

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
