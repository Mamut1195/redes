//! The urban context of a scene: streets with their sidewalks laid on the terrain, and blocks as
//! extruded buildings.

use super::{Canvas, Frame, Prim, Proyector, fogged, recortar_a_bbox};
use crate::geom::{P2, P3};

/// Wall length each façade is cut into, so the depth sort of the painter works on them.
const WALL_PIECE_M: f64 = 12.0;

pub(super) fn paint(
    ent: &crate::city::Entorno,
    terrains: [Option<&crate::terrain::Terrain>; 2],
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let ground = Ground { terrains };
    for calle in &ent.calles {
        let half = calle.ancho * 0.5;
        for w in calle.eje.windows(2) {
            paint_street_segment(w[0].p2(), w[1].p2(), half, &ground, frame, canvas);
        }
    }
    for mz in &ent.manzanas {
        paint_block(mz, &ground, frame, canvas);
    }
}

/// The terrain streets and buildings stand on: the drawn one first, then the project's.
struct Ground<'a> {
    terrains: [Option<&'a crate::terrain::Terrain>; 2],
}

impl Ground<'_> {
    /// Height under a point. A point outside the TIN is pulled to its edge; if there is still no
    /// height the element is not drawn (never at height 0).
    fn z_at(&self, q: P2) -> Option<f64> {
        for tr in self.terrains.into_iter().flatten() {
            let bb = tr.bbox;
            let dentro = recortar_a_bbox(q, (bb.xmin, bb.xmax, bb.ymin, bb.ymax));
            if let Some(z) = tr.z_at(dentro) {
                return Some(z);
            }
        }
        None
    }
}

/// A quad on screen and its mean depth, or `None` if a corner is behind the camera.
fn project_quad(pr: &Proyector, corners: [[f64; 3]; 4]) -> Option<([[f32; 2]; 4], f32)> {
    let mut pts = [[0.0f32; 2]; 4];
    let mut prof = [0.0f64; 4];
    for (i, q) in corners.into_iter().enumerate() {
        let (s, d) = pr.proyectar(q)?;
        pts[i] = s;
        prof[i] = d;
    }
    Some((pts, prof.iter().sum::<f64>() as f32 / 4.0))
}

/// A plan quad laid `lift` metres over the terrain and projected; `None` without terrain under
/// a corner or with a corner behind the camera.
fn draped_quad(
    corners: [P2; 4],
    lift: f64,
    ground: &Ground,
    frame: &Frame,
) -> Option<([[f32; 2]; 4], f32)> {
    let mut local = [[0.0f64; 3]; 4];
    for (i, q) in corners.into_iter().enumerate() {
        let z = ground.z_at(q)?;
        local[i] = frame.to_local(P3::new(q.x, q.y, z + lift));
    }
    project_quad(&frame.pr, local)
}

/// A stretch of carriageway, slightly raised so it does not fight the TIN, and the sidewalks on
/// both sides. Without the carriageway there are no sidewalks.
fn paint_street_segment(
    a: P2,
    b: P2,
    half: f64,
    ground: &Ground,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let d = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    if d < 0.01 {
        return;
    }
    let nx = -(b.y - a.y) / d * half;
    let ny = (b.x - a.x) / d * half;
    let esquinas = [
        P2::new(a.x + nx, a.y + ny),
        P2::new(b.x + nx, b.y + ny),
        P2::new(b.x - nx, b.y - ny),
        P2::new(a.x - nx, a.y - ny),
    ];
    let Some((pts, depth)) = draped_quad(esquinas, 0.22, ground, frame) else {
        return;
    };
    if frame.pantalla.ve(&pts) {
        canvas.roads.push(Prim::Poly {
            pts: pts.to_vec(),
            fill: [0.175, 0.185, 0.205, 1.0],
            depth,
        });
    } else {
        canvas.dropped += 1;
    }
    for lado in [-1.0f64, 1.0] {
        paint_sidewalk(a, b, d, half, lado, ground, frame, canvas);
    }
}

/// A light strip along one side of the carriageway.
#[allow(clippy::too_many_arguments)]
fn paint_sidewalk(
    a: P2,
    b: P2,
    d: f64,
    half: f64,
    lado: f64,
    ground: &Ground,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let off = lado * (half + 1.2);
    let ancho_acera = 2.2;
    let sx = -(b.y - a.y) / d;
    let sy = (b.x - a.x) / d;
    let corners = [
        P2::new(a.x + sx * off, a.y + sy * off),
        P2::new(b.x + sx * off, b.y + sy * off),
        P2::new(
            b.x + sx * (off + lado * ancho_acera),
            b.y + sy * (off + lado * ancho_acera),
        ),
        P2::new(
            a.x + sx * (off + lado * ancho_acera),
            a.y + sy * (off + lado * ancho_acera),
        ),
    ];
    let Some((pts, depth)) = draped_quad(corners, 0.26, ground, frame) else {
        return;
    };
    if !frame.pantalla.ve(&pts) {
        canvas.dropped += 1;
        return;
    }
    canvas.roads.push(Prim::Poly {
        pts: pts.to_vec(),
        fill: [0.42, 0.42, 0.43, 1.0],
        depth,
    });
}

/// A block as a building: walls cut in pieces and a roof fanned from the centroid.
fn paint_block(mz: &crate::city::Manzana, ground: &Ground, frame: &Frame, canvas: &mut Canvas) {
    if mz.poligono.len() < 3 {
        return;
    }
    let cotas: Vec<f64> = mz.poligono.iter().filter_map(|q| ground.z_at(*q)).collect();
    if cotas.len() < 3 {
        return;
    }
    // The building starts at the lowest height (buried 1 m on the high side) and the roof is
    // level over the highest one: so it does not float on a slope.
    let base = cotas.iter().fold(f64::INFINITY, |a, b| a.min(*b)) - 1.0;
    let cota_alta = cotas.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b));
    let top = cota_alta + mz.altura.max(3.0);
    let (wr, wg, wb) = if mz.uso == "comercio" {
        (0.50, 0.55, 0.62)
    } else {
        (0.70, 0.64, 0.55)
    };
    let v = 0.80 + 0.32 * mz.tono;
    let wall_colour = [wr * v, wg * v, wb * v];
    let n = mz.poligono.len();
    for i in 0..n {
        paint_wall(
            mz.poligono[i],
            mz.poligono[(i + 1) % n],
            (base, top),
            wall_colour,
            frame,
            canvas,
        );
    }
    paint_roof(&mz.poligono, top, frame, canvas);
}

/// One façade from `p1` to `p2`, cut into pieces of [`WALL_PIECE_M`].
fn paint_wall(
    p1: P2,
    p2: P2,
    (base, top): (f64, f64),
    colour: [f32; 3],
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let largo = ((p2.x - p1.x).powi(2) + (p2.y - p1.y).powi(2)).sqrt();
    if largo < 0.1 {
        return;
    }
    let shade = 0.70 + 0.30 * (((p2.x - p1.x) as f32 / 18.0).cos().abs());
    let shaded = colour.map(|c| c * shade);
    let trozos = (largo / WALL_PIECE_M).ceil() as usize;
    for s in 0..trozos {
        let t0 = s as f64 / trozos as f64;
        let t1 = (s + 1) as f64 / trozos as f64;
        let a = P2::new(p1.x + (p2.x - p1.x) * t0, p1.y + (p2.y - p1.y) * t0);
        let b = P2::new(p1.x + (p2.x - p1.x) * t1, p1.y + (p2.y - p1.y) * t1);
        let quad = [
            frame.to_local(P3::new(a.x, a.y, base)),
            frame.to_local(P3::new(b.x, b.y, base)),
            frame.to_local(P3::new(b.x, b.y, top)),
            frame.to_local(P3::new(a.x, a.y, top)),
        ];
        let Some((pts, depth)) = project_quad(&frame.pr, quad) else {
            continue;
        };
        if !frame.pantalla.ve(&pts) {
            canvas.dropped += 1;
            continue;
        }
        canvas.city.push(Prim::Poly {
            pts: pts.to_vec(),
            fill: fogged(shaded, frame.fog(depth), 1.0),
            depth,
        });
    }
}

/// A flat roof at `top`, fanned from the centroid of the block.
fn paint_roof(poligono: &[P2], top: f64, frame: &Frame, canvas: &mut Canvas) {
    let n = poligono.len();
    let cx = poligono.iter().map(|q| q.x).sum::<f64>() / n as f64;
    let cy = poligono.iter().map(|q| q.y).sum::<f64>() / n as f64;
    let centro = frame.to_local(P3::new(cx, cy, top));
    let Some((cs, cd)) = frame.pr.proyectar(centro) else {
        return;
    };
    for i in 0..n {
        let q1 = poligono[i];
        let q2 = poligono[(i + 1) % n];
        let a = frame.to_local(P3::new(q1.x, q1.y, top));
        let b = frame.to_local(P3::new(q2.x, q2.y, top));
        let (Some((sa, da)), Some((sb, db))) = (frame.pr.proyectar(a), frame.pr.proyectar(b))
        else {
            continue;
        };
        if !frame.pantalla.ve(&[cs, sa, sb]) {
            canvas.dropped += 1;
            continue;
        }
        let depth = ((cd + da + db) / 3.0) as f32;
        canvas.city.push(Prim::Poly {
            pts: vec![cs, sa, sb],
            fill: fogged([0.40, 0.38, 0.36], frame.fog(depth), 1.0),
            depth,
        });
    }
}
