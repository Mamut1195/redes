//! A synthetic orthophoto for the demos, the captures and the bench (F21-03).
//!
//! The repository has no real orthophoto, so this paints one, deterministically, from what the
//! demo holds: land cover from the terrain's height and slope (plots in the valley, pasture,
//! scrub, bare rock on the steep faces, páramo up high), the sun's shading of a photo taken at
//! mid-morning, tracks along every link and pads under the structures. It is **not a photograph**
//! and says so (`nota` of the project, the captures' `LEEME.md`). The PNG goes out with its world
//! file in the project's CRS, so it enters through `redes importar ortofoto` like any delivery.

use crate::error::RedesError;
use crate::redes_err;
use std::path::{Path, PathBuf};

use image::RgbaImage;

use crate::geom::P2;
use crate::model::Project;
use crate::orthophoto::Georef;

/// What the project and the captures say of the image.
pub const SYNTHETIC_NOTE: &str = "sintética: generada por redes_core::demo_orthophoto a partir del terreno y la red de la demo; no es una fotografía";

/// Pixels between the heights sampled on the TIN; the rest are interpolated.
const HEIGHT_STEP_PX: u32 = 4;

/// The synthetic photo of `p`'s terrain at `metres_per_px`, north-up in the project's CRS with
/// its georeference; `None` without terrain. Transparent where the TIN has no surface.
pub fn synthetic(p: &Project, metres_per_px: f64) -> Option<(RgbaImage, Georef)> {
    let t = p.terrain.as_ref()?;
    let b = t.bbox;
    let px = metres_per_px.max(1e-3);
    let width = (b.width() / px).ceil().max(1.0) as u32;
    let height = (b.height() / px).ceil().max(1.0) as u32;
    let (west, north) = (b.xmin, b.ymax);
    let heights = HeightGrid::sample(p, west, north, px, width, height);
    let (z_lo, z_hi) = t.z_range();
    let span = (z_hi - z_lo).max(1.0);
    let mut image = RgbaImage::new(width, height);
    let row_bytes = width as usize * 4;
    let rows_per = (height as usize).div_ceil(
        std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .max(1),
    );
    std::thread::scope(|scope| {
        for (chunk, rows) in image.chunks_mut(rows_per * row_bytes).enumerate() {
            let heights = &heights;
            scope.spawn(move || {
                for (r, row) in rows.chunks_mut(row_bytes).enumerate() {
                    let y = (chunk * rows_per + r) as u32;
                    for (x, out) in row.chunks_mut(4).enumerate() {
                        let x = x as u32;
                        let Some((z, slope, sun)) = heights.at(x, y) else {
                            continue;
                        };
                        let e = west + (f64::from(x) + 0.5) * px;
                        let n = north - (f64::from(y) + 0.5) * px;
                        let cover = land_cover(e, n, (z - z_lo) / span, slope);
                        let shade = (0.78 + 0.32 * sun) as f32;
                        let grain = 1.0 + 0.06 * (noise(e, n, 0.7) - 0.5) as f32;
                        let c = cover.map(|v| (v * shade * grain).clamp(0.0, 1.0));
                        out.copy_from_slice(&[
                            (c[0] * 255.0) as u8,
                            (c[1] * 255.0) as u8,
                            (c[2] * 255.0) as u8,
                            255,
                        ]);
                    }
                }
            });
        }
    });
    paint_network(p, &mut image, west, north, px);
    let georef = Georef {
        a: px,
        d: 0.0,
        b: 0.0,
        e: -px,
        c: west + px * 0.5,
        f: north - px * 0.5,
    };
    Some((image, georef))
}

/// Writes the synthetic photo of `p` as `png` with its world file (`.pgw`) beside it; returns
/// the world file's path.
pub fn write_synthetic(p: &Project, png: &Path, metres_per_px: f64) -> Result<PathBuf, RedesError> {
    let (image, g) = synthetic(p, metres_per_px).ok_or_else(|| {
        redes_err!(
            Orthophoto,
            "el proyecto no tiene terreno para pintar la ortofoto sintética"
        )
    })?;
    if let Some(dir) = png.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| RedesError::io(&e))?;
    }
    image
        .save_with_format(png, image::ImageFormat::Png)
        .map_err(|e| match e {
            image::ImageError::IoError(io) => RedesError::io_at(png, &io),
            other => redes_err!(IoFailed, "{}: {other}", png.display()),
        })?;
    let world = png.with_extension("pgw");
    let text = [g.a, g.d, g.b, g.e, g.c, g.f]
        .iter()
        .map(|v| format!("{v:.10}"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&world, text + "\n").map_err(|e| RedesError::io(&e))?;
    Ok(world)
}

/// Heights sampled on the TIN every [`HEIGHT_STEP_PX`] pixels, with slope and the sun's light.
struct HeightGrid {
    columns: u32,
    rows: u32,
    step_m: f64,
    z: Vec<f64>,
}

impl HeightGrid {
    fn sample(p: &Project, west: f64, north: f64, px: f64, width: u32, height: u32) -> HeightGrid {
        let t = p.terrain.as_ref().expect("a terrain");
        let step = HEIGHT_STEP_PX;
        let (columns, rows) = (width / step + 2, height / step + 2);
        let step_m = f64::from(step) * px;
        let mut z = vec![f64::NAN; (columns * rows) as usize];
        let per = (rows as usize).div_ceil(
            std::thread::available_parallelism()
                .map_or(1, |n| n.get())
                .max(1),
        );
        std::thread::scope(|scope| {
            for (chunk, part) in z.chunks_mut(per * columns as usize).enumerate() {
                scope.spawn(move || {
                    for (i, v) in part.iter_mut().enumerate() {
                        let k = chunk * per * columns as usize + i;
                        let (gx, gy) =
                            ((k % columns as usize) as f64, (k / columns as usize) as f64);
                        *v = t
                            .z_at(P2::new(west + gx * step_m, north - gy * step_m))
                            .unwrap_or(f64::NAN);
                    }
                });
            }
        });
        HeightGrid {
            columns,
            rows,
            step_m,
            z,
        }
    }

    fn get(&self, gx: u32, gy: u32) -> f64 {
        self.z[(gy.min(self.rows - 1) * self.columns + gx.min(self.columns - 1)) as usize]
    }

    /// Height, slope (rise over run) and the sun's light (0..1, from the north-east at 50°) at
    /// pixel (`x`, `y`); `None` off the surface.
    fn at(&self, x: u32, y: u32) -> Option<(f64, f64, f64)> {
        let s = f64::from(HEIGHT_STEP_PX);
        let (fx, fy) = ((f64::from(x) + 0.5) / s, (f64::from(y) + 0.5) / s);
        let (gx, gy) = (fx.floor() as u32, fy.floor() as u32);
        let (tx, ty) = (fx - f64::from(gx), fy - f64::from(gy));
        let corners = [
            self.get(gx, gy),
            self.get(gx + 1, gy),
            self.get(gx, gy + 1),
            self.get(gx + 1, gy + 1),
        ];
        if corners.iter().any(|v| v.is_nan()) {
            return None;
        }
        let z = corners[0] * (1.0 - tx) * (1.0 - ty)
            + corners[1] * tx * (1.0 - ty)
            + corners[2] * (1.0 - tx) * ty
            + corners[3] * tx * ty;
        let dzdx = ((corners[1] - corners[0]) + (corners[3] - corners[2])) / (2.0 * self.step_m);
        let dzdn = -((corners[2] - corners[0]) + (corners[3] - corners[1])) / (2.0 * self.step_m);
        let slope = dzdx.hypot(dzdn);
        let normal = [-dzdx, -dzdn, 1.0];
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + 1.0).sqrt();
        let sun = crate::terrain_look::light_direction(45.0, 50.0);
        let lit = (normal[0] * sun[0] + normal[1] * sun[1] + normal[2] * sun[2]) / len;
        Some((z, slope, lit.max(0.0)))
    }
}

/// A value in 0..1 that varies smoothly over cells of `cell_m` metres, the same for the same
/// place.
fn noise(e: f64, n: f64, cell_m: f64) -> f64 {
    let (u, v) = (e / cell_m, n / cell_m);
    let (i, j) = (u.floor(), v.floor());
    let (fu, fv) = (u - i, v - j);
    let (su, sv) = (fu * fu * (3.0 - 2.0 * fu), fv * fv * (3.0 - 2.0 * fv));
    let h = |di: f64, dj: f64| hash01(i + di, j + dj);
    let top = h(0.0, 0.0) * (1.0 - su) + h(1.0, 0.0) * su;
    let bottom = h(0.0, 1.0) * (1.0 - su) + h(1.0, 1.0) * su;
    top * (1.0 - sv) + bottom * sv
}

fn hash01(i: f64, j: f64) -> f64 {
    let mut x = (i as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (j as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// The ground's colour (sRGB 0..1) at a place with height fraction `h` (0 lowest, 1 highest)
/// and `slope`: plots on the gentle low ground, pasture, scrub, bare rock on the steep faces and
/// páramo up high, with field edges.
fn land_cover(e: f64, n: f64, h: f64, slope: f64) -> [f32; 3] {
    const PLOTS: [[f32; 3]; 6] = [
        [0.42, 0.50, 0.25],
        [0.55, 0.58, 0.30],
        [0.62, 0.55, 0.36],
        [0.36, 0.45, 0.22],
        [0.50, 0.44, 0.31],
        [0.46, 0.54, 0.28],
    ];
    let patch = noise(e, n, 60.0);
    let mut c = if slope > 0.9 {
        [0.52, 0.48, 0.43]
    } else if h > 0.82 {
        [0.66, 0.62, 0.42]
    } else if slope > 0.45 || patch > 0.72 {
        [0.27, 0.34, 0.20]
    } else if slope < 0.25 && h < 0.7 {
        let (cos, sin) = (17f64.to_radians().cos(), 17f64.to_radians().sin());
        let (u, v) = (e * cos + n * sin, -e * sin + n * cos);
        let (cu, cv) = ((u / 38.0).floor(), (v / 24.0).floor());
        let plot = PLOTS[(hash01(cu, cv) * PLOTS.len() as f64) as usize % PLOTS.len()];
        let edge = (u - cu * 38.0).min((cu + 1.0) * 38.0 - u) < 0.9
            || (v - cv * 24.0).min((cv + 1.0) * 24.0 - v) < 0.9;
        if edge { [0.30, 0.36, 0.20] } else { plot }
    } else {
        [0.48, 0.52, 0.30]
    };
    let tone = (0.9 + 0.2 * noise(e, n, 7.0)) as f32;
    for v in &mut c {
        *v *= tone;
    }
    c
}

/// Tracks along every link and pads under the nodes, larger under the structures.
fn paint_network(p: &Project, image: &mut RgbaImage, west: f64, north: f64, px: f64) {
    const TRACK: [u8; 3] = [168, 148, 112];
    const PAD: [u8; 3] = [176, 174, 168];
    let (w, h) = (image.width() as i64, image.height() as i64);
    let mut stamp = |e: f64, n: f64, radius_m: f64, colour: [u8; 3], square: bool| {
        let (cx, cy) = ((e - west) / px, (north - n) / px);
        let r = radius_m / px;
        let (x0, x1) = ((cx - r).floor() as i64, (cx + r).ceil() as i64);
        let (y0, y1) = ((cy - r).floor() as i64, (cy + r).ceil() as i64);
        for y in y0.max(0)..=y1.min(h - 1) {
            for x in x0.max(0)..=x1.min(w - 1) {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                let inside = if square {
                    dx.abs() <= r && dy.abs() <= r
                } else {
                    dx * dx + dy * dy <= r * r
                };
                let px = image.get_pixel_mut(x as u32, y as u32);
                if inside && px.0[3] > 0 {
                    px.0 = [colour[0], colour[1], colour[2], 255];
                }
            }
        }
    };
    for l in p.links.iter().filter(|l| !l.deleted) {
        for s in l.path.windows(2) {
            let (a, b) = (s[0], s[1]);
            let len = (b.x - a.x).hypot(b.y - a.y);
            let steps = (len / (px * 0.7)).ceil().max(1.0) as usize;
            for k in 0..=steps {
                let t = k as f64 / steps as f64;
                stamp(
                    a.x + (b.x - a.x) * t,
                    a.y + (b.y - a.y) * t,
                    1.8,
                    TRACK,
                    false,
                );
            }
        }
    }
    for node in p.nodes.iter().filter(|n| !n.deleted) {
        let structure = [
            "planta", "tanque", "reserv", "captac", "desaren", "sediment", "filtr", "flocul",
            "clor", "bocatoma", "laguna", "ptar", "reactor", "caseta",
        ]
        .iter()
        .any(|k| node.family.contains(k) || node.ty.contains(k));
        let half = if structure { 7.0 } else { 1.6 };
        stamp(node.pos.x, node.pos.y, half, PAD, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_synthetic_photo_is_deterministic_and_placed_on_the_terrain() {
        let p = crate::demo_city::ciudad();
        let (a, g) = synthetic(&p, 4.0).expect("the city has a terrain");
        let (b, _) = synthetic(&p, 4.0).expect("again");
        assert_eq!(a.as_raw(), b.as_raw(), "same project, same pixels");
        let t = p.terrain.as_ref().unwrap();
        assert!((g.c - (t.bbox.xmin + 2.0)).abs() < 1e-9 && g.is_north_up());
        let opaque = a.pixels().filter(|p| p.0[3] == 255).count();
        assert!(
            opaque as f64 > 0.5 * a.pixels().len() as f64,
            "most of it is ground"
        );
    }
}
