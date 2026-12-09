//! Where the Blender scene sits and how its window opens on it (F19-01c, D95).
//!
//! A project in the mountains has heights of thousands of metres: with the E and N origin taken
//! away and Z left absolute, Blender opened looking at the origin with its default 1000 m of
//! clipping and showed nothing. The scene takes away a height origin too and says so in the scene,
//! its properties and the command's envelope; the `redes_*` properties keep the true heights.

use serde::Serialize;

use super::{Frame, SceneDoc, framing_distance, half_view_tangents, round_to};
use crate::model::Project;

/// The warning `exportar blender` gives with the scene's origin, so nobody takes a Blender Z for a
/// height.
pub const LOCAL_HEIGHTS_WARNING: &str = "W_ESCENA_COTA_LOCAL";

/// The lens of the opened 3D view: Blender's own default.
const VIEWPORT_LENS_MM: f64 = 50.0;
/// The near clipping of the opened 3D view: a pipe seen from a hand's width still shows.
const VIEWPORT_CLIP_START_M: f64 = 0.1;
/// The far clipping reaches past the network by this many of its diagonals.
const VIEWPORT_CLIP_DIAGONALS: f64 = 1.5;

/// The origin the scene's coordinates are measured from and the notice that says so.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LocalCoordinates {
    /// E, N and height taken away from every position of the scene.
    pub origen: [f64; 3],
    /// The sentence the scene, its properties and the envelope carry.
    pub aviso: String,
    /// The same, short enough for the name of a Blender object (63 bytes).
    pub rotulo: String,
}

impl LocalCoordinates {
    /// The project's plan origin and, as height origin, the whole metre under the lowest point of
    /// the network: every height keeps its decimals and the scene starts near Z = 0.
    pub(super) fn of(p: &Project, frame: &Frame) -> LocalCoordinates {
        let low = frame.min[2];
        let z = if low.is_finite() { low.floor() } else { 0.0 };
        let z = if z == 0.0 { 0.0 } else { z };
        let (e, n) = (p.origin.x, p.origin.y);
        LocalCoordinates {
            origen: [e, n, z],
            aviso: format!(
                "Coordenadas locales: la escena está en E − {e}, N − {n} y cota − {z} m; las \
                 propiedades redes_* guardan las cotas reales (D95)"
            ),
            rotulo: format!("Coordenadas locales: E-{e} N-{n} Z-{z} m"),
        }
    }

    pub fn height_origin(&self) -> f64 {
        self.origen[2]
    }
}

/// The 3D view the `.blend` opens with: from the iso direction, on the network's box, its
/// clipping from a hand's width to past the whole network.
#[derive(Serialize)]
pub(super) struct Viewport {
    objetivo: [f64; 3],
    posicion: [f64; 3],
    lente_mm: f64,
    recorte_inicio: f64,
    recorte_fin: f64,
}

impl Viewport {
    pub(super) fn of(frame: &Frame) -> Viewport {
        let centre = frame.centre();
        let distance = framing_distance(frame, centre, half_view_tangents(VIEWPORT_LENS_MM));
        let diagonal = (0..3)
            .map(|k| (frame.max[k] - frame.min[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        Viewport {
            objetivo: centre,
            posicion: super::looking_at(centre, distance),
            lente_mm: VIEWPORT_LENS_MM,
            recorte_inicio: VIEWPORT_CLIP_START_M,
            recorte_fin: round_to(distance + VIEWPORT_CLIP_DIAGONALS * diagonal, 1.0).ceil(),
        }
    }
}

impl SceneDoc {
    /// Every height of the scene measured from `z0`; properties and data keep the true ones.
    pub(super) fn lower_heights(&mut self, z0: f64) {
        let lower = |z: &mut f64| *z = round_to(*z - z0, 1e4);
        for o in &mut self.objetos {
            lower(&mut o.ubicacion[2]);
        }
        if let Some(t) = &mut self.terreno {
            t.vertices.iter_mut().skip(2).step_by(3).for_each(lower);
        }
        for q in self.revision.ejes.iter_mut().flat_map(|l| &mut l.puntos) {
            lower(&mut q[2]);
        }
        for c in &mut self.camaras {
            lower(&mut c.posicion[2]);
            lower(&mut c.objetivo[2]);
        }
        if let Some(v) = &mut self.vista {
            lower(&mut v.posicion[2]);
            lower(&mut v.objetivo[2]);
        }
    }
}
