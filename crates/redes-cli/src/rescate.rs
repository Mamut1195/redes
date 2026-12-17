//! `redes proyecto rescate`: the rescue file a window left beside the open `.redes` (D148 as
//! amended by Paridad CLI–app, D-2 (a)), shown without touching it. Whether there is one, the
//! revision it started from, the `.redes`'s, whether the window would offer it back (the core's
//! rule, [`api::Rescate::recoverable`]) and what it changes per object with the shape of
//! `proyecto diff`. Its path comes from the `.redes`'s; it is read with a `.redes`'s checks, never
//! loaded into the project, written nor removed. Recuperar, Descartar and Conservar stay the
//! window's.

use std::path::Path;

use redes_core::api::diferencias::Opciones;
use redes_core::api::{self, Envelope, Project, RedesError};
use serde_json::json;

use crate::diff::{Side, comparison};

pub const COMMAND: &str = "proyecto.rescate";
const HINT: &str = "El rescate se deja como está: la CLI no lo carga, no lo borra ni lo cambia. Ábralo en la app para Recuperar, Descartar o Conservar; si no se puede leer, la app tampoco lo carga y el próximo cierre con cambios lo reemplaza.";

/// `p` is the `.redes` at `path` as it was opened, at its revision on disk.
pub fn ejecutar(p: &Project, path: &Path) -> Envelope {
    let file = api::ruta_de_rescate(path);
    let found = match api::leer_rescate(path) {
        Ok(found) => found,
        Err(e) => return failed(&e),
    };
    let Some(rescue) = found else {
        return Envelope::ok(COMMAND).with_data(json!({
            "existe": false,
            "archivo": file.display().to_string(),
            "revision_base": null,
            "revision_redes": p.revision,
            "recuperable": false,
            "cambios": null,
            "diferencias": null,
        }));
    };
    let differences = comparison(
        Side::new(path, p),
        Side::new(&file, &rescue.project),
        &Opciones::default(),
    );
    let (_, differences) = match differences {
        Ok(compared) => compared,
        Err(e) => return failed(&e),
    };
    Envelope::ok(COMMAND).with_data(json!({
        "existe": true,
        "archivo": file.display().to_string(),
        "revision_base": rescue.revision_base,
        "revision_redes": p.revision,
        "recuperable": rescue.recoverable(p.revision),
        "cambios": rescue.changes(),
        "diferencias": differences,
    }))
}

fn failed(e: &RedesError) -> Envelope {
    Envelope::from_error(COMMAND, e, HINT)
}
