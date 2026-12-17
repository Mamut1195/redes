//! `redes proyecto diff`: compara dos entregas de un proyecto (REV-08, F13-05). The comparison of
//! two projects in memory ([`comparison`]) is apart from reading the two files, so
//! `proyecto rescate` shows a rescue against its `.redes` with this same shape.

use std::path::Path;

use redes_core::api::diferencias::{Clase, Diff, Opciones, a_csv, comparar};
use redes_core::api::{Envelope, Project, RedesError, redes_err};
use serde_json::{Value as Json, json};

const CMD: &str = "proyecto.diff";

fn falla(e: RedesError) -> Envelope {
    Envelope::from_error(
        CMD,
        &e,
        "Compare dos `.redes` con el mismo CRS: `redes proyecto diff --a viejo.redes --b nuevo.redes`.",
    )
}

pub fn ejecutar(
    a: &Path,
    b: &Path,
    tolerancia_pos: f64,
    solo: Option<&str>,
    salida: Option<&Path>,
    dry: bool,
) -> Envelope {
    let solo = match solo {
        None => None,
        Some("diseno") => Some(Clase::Diseno),
        Some("revision") => Some(Clase::Revision),
        Some(otro) => {
            return falla(redes_err!(
                ArgInvalid,
                "--solo admite `diseno` o `revision`, no `{otro}`"
            ));
        }
    };
    if !tolerancia_pos.is_finite() || tolerancia_pos < 0.0 {
        return falla(redes_err!(
            ArgInvalid,
            "--tolerancia-pos debe ser un numero >= 0"
        ));
    }
    let pa = match redes_core::api::abrir(a) {
        Ok(p) => p,
        Err(e) => return falla(e),
    };
    let pb = match redes_core::api::abrir(b) {
        Ok(p) => p,
        Err(e) => return falla(e),
    };
    let op = Opciones {
        tolerancia_pos,
        solo,
        ..Opciones::default()
    };
    let (d, data) = match comparison(Side::new(a, &pa), Side::new(b, &pb), &op) {
        Ok(compared) => compared,
        Err(e) => return falla(e),
    };
    let mut env = Envelope::ok(CMD)
        .with_project(&pb, &b.display().to_string())
        .with_data(data);
    if let Some(destino) = salida {
        if !dry && let Err(e) = std::fs::write(destino, a_csv(&d)) {
            return falla(RedesError::io_at(destino, &e));
        }
        env = env.with_artifact("csv", &destino.display().to_string());
    }
    env
}

/// One side of a comparison: the file it was read from and the project.
pub struct Side<'a> {
    file: &'a Path,
    project: &'a Project,
}

impl<'a> Side<'a> {
    pub fn new(file: &'a Path, project: &'a Project) -> Side<'a> {
        Side { file, project }
    }

    fn json(&self) -> Json {
        json!({
            "archivo": self.file.display().to_string(),
            "nombre": self.project.name,
            "revision": self.project.revision,
        })
    }
}

/// The changes per object from `a` to `b` and the `data` of `proyecto diff` that tells them.
pub fn comparison(a: Side<'_>, b: Side<'_>, op: &Opciones) -> Result<(Diff, Json), RedesError> {
    let d = comparar(a.project, b.project, op)?;
    let por_familia: serde_json::Map<String, Json> = d
        .por_familia()
        .into_iter()
        .map(|(k, v)| (k, json!(v)))
        .collect();
    let data = json!({
        "a": a.json(),
        "b": b.json(),
        "tolerancias": {
            "posicion_m": op.tolerancia_pos,
            "cota_m": op.tolerancia_cota,
        },
        "solo": op.solo.map(Clase::key),
        "resumen": {
            "altas": d.altas.len(),
            "bajas": d.bajas.len(),
            "modificados": d.modificados.len(),
            "cambios_diseno": d.cambios_de_diseno(),
            "cambios_revision": d.cambios_de_revision(),
            "sin_cambios": d.vacio(),
            "por_familia": por_familia,
        },
        "altas": d.altas,
        "bajas": d.bajas,
        "modificados": d.modificados,
    });
    Ok((d, data))
}
