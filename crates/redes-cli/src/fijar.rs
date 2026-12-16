//! `redes biblioteca fijar --elemento <ref> (--codigo C… | --familia F [--subtipo S])
//! [--sin-oficial]`: an element of the layers, at its exact version, for some nodes (F25-06, D136,
//! docs/28 §6.3).
//!
//! The CLI only finds the layers and hands the `op` `asignar_elemento` to the channel; the core
//! resolves, validates and pins it, all or nothing, and `run` saves it with its copies under the
//! `.redes`'s lock (D147), as for any other order (D50).

use redes_core::api::{self, Comando, Envelope, ErrorCode, FuentesDisco, Project};
use serde_json::json;

pub const CMD: &str = "biblioteca.fijar";

/// What `fijar` was asked.
pub struct Pedido {
    pub elemento: String,
    pub codigos: Vec<String>,
    pub familia: Option<String>,
    pub subtipo: Option<String>,
    pub sin_oficial: bool,
}

/// With `--dry-run`, `p` is the copy `run` does not save: the envelope is the same but for
/// `guardado`.
pub fn ejecutar(p: &mut Project, pedido: Pedido, dry: bool) -> Envelope {
    let roots = crate::layers::roots(pedido.sin_oficial);
    let comando = Comando::AsignarElemento {
        elemento: pedido.elemento,
        codigos: pedido.codigos,
        familia: pedido.familia,
        subtipo: pedido.subtipo,
        huella: None,
    };
    match api::aplicar_con_bibliotecas(p, comando, &FuentesDisco, &roots) {
        Ok(efecto) => {
            let changed = efecto.aplicados.unwrap_or(0);
            Envelope::ok(CMD)
                .with_diagnostics(efecto.avisos)
                .with_data(json!({
                    "aplicados": changed,
                    "codigos": efecto.codigos,
                    "referencia": efecto.referencia,
                    "huella": efecto.huella,
                    "revision": efecto.revision,
                    "guardado": !dry && changed > 0,
                }))
        }
        Err(e) => Envelope::from_error(CMD, &e, hint(e.code())),
    }
}

fn hint(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::LibraryVersionPublished => {
            "Esa versión cambió en la capa después de fijarse: `redes biblioteca validar --capa <raíz>` dice qué cambió; el proyecto sigue con su copia."
        }
        ErrorCode::StateNotFound | ErrorCode::ArgInvalid => {
            "Indique los nodos con --codigo (se repite) o con --familia [--subtipo], no los dos; `redes objeto lista --familia <familia>` dice qué nodos hay. Nada se escribió."
        }
        _ => {
            "`redes biblioteca lista --versiones` dice qué elementos y versiones traen las capas encendidas; la referencia va como [capa/]familia/nombre@MAYOR.MENOR. Nada se escribió."
        }
    }
}
