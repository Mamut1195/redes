//! `redes superficie`: the project's named surfaces (F21-07). The model lives in
//! `redes_core::surfaces`; here are the arguments and the envelope.

use clap::Subcommand;
use redes_core::envelope::{Diagnostic, Envelope, Severity};
use redes_core::model::Project;
use serde_json::json;

#[derive(Subcommand)]
pub enum SuperficieCmd {
    /// Lista las superficies: nombre, si es la de referencia, puntos, triángulos, archivo y fuentes.
    Listar,
    /// Elige la superficie de referencia: la que leen las cotas, `validar`, la rasante del perfil
    /// y el sombreado de la vista. Las demás se dibujan y se perfilan, nunca dan una cota.
    Referencia {
        /// Nombre de la superficie (`redes superficie listar`).
        nombre: String,
    },
    /// Quita una superficie del proyecto (su archivo de terreno se borra al guardar). Si queda
    /// una sola, pasa a ser la de referencia; si quedan varias y se quitó la de referencia,
    /// ninguna lo es hasta elegirla.
    Quitar { nombre: String },
}

/// Own error codes, for `redes esquema`.
pub const CODIGOS: &[(&str, &str, i32)] = &[
    (
        "E_SUPERFICIE_NO_EXISTE",
        "superficie: no hay ninguna con ese nombre (el mensaje lista las del proyecto)",
        1,
    ),
    (
        NO_REFERENCE,
        "aviso: el proyecto tiene varias superficies y ninguna es la de referencia; ninguna cota se lee del terreno hasta elegirla (superficie referencia)",
        0,
    ),
    (
        "E_SUPERFICIE_NOMBRE",
        "superficie: nombre vacío, de más de 64 caracteres o con caracteres de control, o dos superficies con el mismo nombre en el .redes",
        1,
    ),
    (
        "E_SUPERFICIE_AMBIGUA",
        "superficie: el proyecto tiene varias y ninguna es la de referencia; importar topografia necesita --superficie",
        1,
    ),
    (
        "E_SUPERFICIE_AGREGAR",
        "importar topografia --agregar: la superficie no guarda los puntos de su levantamiento, una de las dos es una malla de elevación o las dos traen contorno",
        1,
    ),
];

/// Warning of `validar` and `perfil` when several surfaces have no reference (F21-07).
pub const NO_REFERENCE: &str = "W_SUPERFICIE_SIN_REFERENCIA";

pub fn id(c: &SuperficieCmd) -> &'static str {
    match c {
        SuperficieCmd::Listar => "superficie.listar",
        SuperficieCmd::Referencia { .. } => "superficie.referencia",
        SuperficieCmd::Quitar { .. } => "superficie.quitar",
    }
}

pub fn mutates(id: &str) -> bool {
    matches!(id, "superficie.referencia" | "superficie.quitar")
}

/// The warning that heights are read from no surface, when that is the case.
pub fn no_reference_warning(p: &Project) -> Option<Diagnostic> {
    p.reference_unchosen().then(|| {
        Diagnostic::new(
            NO_REFERENCE,
            Severity::Warning,
            format!(
                "el proyecto tiene {} superficies ({}) y ninguna es la de referencia: ninguna cota se lee del terreno",
                p.surface_count(),
                p.surface_names().join(", ")
            ),
        )
        .hint("Elija una con `redes superficie referencia <nombre>`.")
    })
}

pub fn ejecutar(p: &mut Project, cmd: &SuperficieCmd, dry: bool) -> Envelope {
    let command = id(cmd);
    let done = match cmd {
        SuperficieCmd::Listar => Ok(None),
        SuperficieCmd::Referencia { nombre } => {
            p.set_reference_surface(nombre).map(|()| Some(nombre))
        }
        SuperficieCmd::Quitar { nombre } => p.remove_surface(nombre).map(|_| Some(nombre)),
    };
    match done {
        Ok(changed) => {
            if changed.is_some() && !dry {
                p.commit(command);
            }
            let env = Envelope::ok(command).with_data(json!({
                "superficies": p.surface_summaries(),
                "referencia": p.reference_surface_name(),
                "dry_run": dry,
                "guardado": changed.is_some() && !dry,
            }));
            match no_reference_warning(p) {
                Some(w) => env.with_diagnostics(vec![w]),
                None => env,
            }
        }
        Err(e) => {
            let code = e.split(':').next().unwrap_or("E_SUPERFICIE_NO_EXISTE");
            Envelope::fail(
                command,
                vec![
                    Diagnostic::new(code, Severity::Error, e.clone())
                        .hint("Vea los nombres con `redes superficie listar`."),
                ],
            )
        }
    }
}
