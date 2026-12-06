//! `redes superficie`: the project's named surfaces (F21-07). Choosing the reference and taking a
//! surface out are commands of the change channel (F15-14c); here are the arguments and the
//! envelope.

use clap::Subcommand;
use redes_core::api::{self, Comando, Diagnostic, Envelope, Project, Severity};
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
pub const WARNING_CODES: &[(&str, &str, i32)] = &[(
    NO_REFERENCE,
    "aviso: el proyecto tiene varias superficies y ninguna es la de referencia; ninguna cota se lee del terreno hasta elegirla (superficie referencia)",
    0,
)];

/// Warning of `validar` and `perfil` when several surfaces have no reference (F21-07).
pub const NO_REFERENCE: &str = "W_SUPERFICIE_SIN_REFERENCIA";

pub fn id(c: &SuperficieCmd) -> &'static str {
    match c {
        SuperficieCmd::Listar => "superficie.listar",
        SuperficieCmd::Referencia { .. } => "superficie.referencia",
        SuperficieCmd::Quitar { .. } => "superficie.quitar",
    }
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

/// The change a subcommand asks for; listing asks for none.
fn command_of(cmd: &SuperficieCmd) -> Option<Comando> {
    match cmd {
        SuperficieCmd::Listar => None,
        SuperficieCmd::Referencia { nombre } => Some(Comando::ElegirSuperficieReferencia {
            nombre: nombre.clone(),
        }),
        SuperficieCmd::Quitar { nombre } => Some(Comando::QuitarSuperficie {
            nombre: nombre.clone(),
        }),
    }
}

pub fn ejecutar(p: &mut Project, cmd: &SuperficieCmd, dry: bool) -> Envelope {
    let command = id(cmd);
    let asked = command_of(cmd);
    // With --dry-run `p` is the copy `run` does not save (F15-14b).
    let done = asked.clone().map(|c| api::aplicar(p, c)).transpose();
    match done {
        Ok(_) => {
            let env = Envelope::ok(command).with_data(json!({
                "superficies": p.surface_summaries(),
                "referencia": p.reference_surface_name(),
                "dry_run": dry,
                "guardado": asked.is_some() && !dry,
            }));
            match no_reference_warning(p) {
                Some(w) => env.with_diagnostics(vec![w]),
                None => env,
            }
        }
        Err(e) => Envelope::from_error(
            command,
            &e,
            "Vea los nombres con `redes superficie listar`.",
        ),
    }
}
