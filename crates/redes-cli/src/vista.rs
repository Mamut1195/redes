//! `redes vista`: the model in 3D as an SVG, without a GPU (for agents).

use std::path::PathBuf;

use clap::Args;
use redes_core::api::escena::{Camera, Layers};
use redes_core::api::{self, Envelope, Project, RedesError};
use serde_json::json;

use crate::{Answer, io_error, svg};

#[derive(Args)]
pub struct VistaArgs {
    #[arg(long)]
    salida: PathBuf,
    #[arg(long, default_value_t = -55.0)]
    azimut: f32,
    #[arg(long, default_value_t = 32.0)]
    elevacion: f32,
    /// Distancia de la cámara (0 = encuadrar automáticamente).
    #[arg(long, default_value_t = 0.0)]
    distancia: f64,
    #[arg(long, default_value_t = 1200.0)]
    ancho: f32,
    #[arg(long, default_value_t = 760.0)]
    alto: f32,
}

pub fn render(p: &Project, args: &VistaArgs, dry: bool) -> Answer {
    let salida = &args.salida;
    if dry {
        return Answer::AsIs(Envelope::ok("vista").with_data(json!({
            "dry_run": true,
            "salida": salida.display().to_string(),
        })));
    }
    let cam = camera(p, args);
    let scene = api::escena::build(p, &cam, Layers::default(), None);
    let text = svg::render(&scene, cam.viewport);
    if let Some(dir) = salida.parent()
        && !dir.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(dir);
    }
    Answer::Report(match std::fs::write(salida, text) {
        Ok(()) => Envelope::ok("vista")
            .with_data(json!({
                "salida": salida.display().to_string(),
                "primitivas": scene.prims.len(),
                "triangulos": scene.tri_count,
                "lineas": scene.line_count,
                "camara": { "azimut": cam.azimuth, "elevacion": cam.elevation, "distancia": cam.distance }
            }))
            .with_artifact("vista", &salida.display().to_string()),
        Err(e) => io_error("vista", &RedesError::io_at(salida, &e)),
    })
}

/// The camera the arguments ask for: framed on the project, then turned; a distance of 0 keeps
/// the framing's.
fn camera(p: &Project, args: &VistaArgs) -> Camera {
    let mut cam = Camera {
        viewport: [args.ancho, args.alto],
        ..Camera::default()
    };
    cam.fit(p);
    cam.azimuth = args.azimut;
    cam.elevation = args.elevacion;
    if args.distancia > 0.0 {
        cam.distance = args.distancia;
    }
    cam
}
