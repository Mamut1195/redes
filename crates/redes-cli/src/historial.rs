//! `redes proyecto historial [--codigo X] [--limite N]`: the journal of the open project, newest
//! first (Paridad CLI–app). Each entry carries the command exactly as the journal keeps it, so it
//! can be pasted in a `redes.comandos/1` batch. With `--codigo`, the entries the inspector's
//! «Historial» lists for that object, by the core's same predicate (`object_history`), which reads
//! the journal only: an object since deleted keeps its history. The code is found without regard
//! to case, like every code of the CLI (D11; `typed_code_history`). A reading: nothing changes and
//! nothing is written; a path a command cites is emitted as text, never opened.

use redes_core::api::inspector::typed_code_history;
use redes_core::api::{Diagnostic, Envelope, JournalEntry, Project, Severity, redes_err};
use serde_json::{Value as Json, json};

pub const COMMAND: &str = "proyecto.historial";
/// The warning of a code no object has, live or in the journal (its row of [`WARNING_CODES`]).
const UNKNOWN_CODE: &str = WARNING_CODES[0].0;
const UNKNOWN_CODE_HINT: &str = "Vea los códigos del proyecto con `redes objeto lista` (o `--codigo-prefijo` con su comienzo); el código se busca sin distinguir mayúsculas.";

/// Own warning codes, for `redes esquema`.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[(
    "W_HISTORIAL_CODIGO_DESCONOCIDO",
    "proyecto historial --codigo: el código no es de ningún objeto del proyecto ni aparece en su journal; la lista sale vacía (ok:true) y la pista nombra objeto lista",
    0,
)];
/// How many entries come out when `--limite` is not given (puerta 2 of Paridad CLI–app).
pub const DEFAULT_LIMIT: i64 = 100;
const LIMIT_HINT: &str =
    "Omita --limite para las 100 más nuevas, o dé cuántas quiere (--limite 6).";

pub fn ejecutar(p: &Project, codigo: Option<&str>, limite: i64) -> Envelope {
    let Some(limit) = usize::try_from(limite).ok().filter(|&n| n > 0) else {
        return Envelope::from_error(
            COMMAND,
            &redes_err!(
                ArgInvalid,
                "--limite debe ser un entero mayor que 0; se dio {limite}"
            ),
            LIMIT_HINT,
        );
    };
    let (codigo, matching): (Option<String>, Vec<&JournalEntry>) = match codigo {
        Some(typed) => {
            let (code, entries) = typed_code_history(p, typed);
            (Some(code), entries)
        }
        None => (None, p.journal.iter().rev().collect()),
    };
    let total = matching.len();
    let unknown = codigo.as_deref().filter(|code| {
        total == 0 && p.node_by_code(code).is_none() && p.link_by_code(code).is_none()
    });
    let listed: Vec<Json> = matching.into_iter().take(limit).map(entry_json).collect();
    let mut env = Envelope::ok(COMMAND).with_data(json!({
        "codigo": codigo,
        "total": total,
        "truncado": total > listed.len(),
        "entradas": listed,
    }));
    if let Some(code) = unknown {
        env.warnings.push(unknown_code_warning(code));
    }
    env
}

/// The code given is of no object, live or in the journal: maybe mistyped.
fn unknown_code_warning(code: &str) -> Diagnostic {
    Diagnostic::new(
        UNKNOWN_CODE,
        Severity::Warning,
        format!(
            "«{}» no es de ningún objeto del proyecto ni aparece en su journal",
            code.escape_debug()
        ),
    )
    .hint(UNKNOWN_CODE_HINT)
}

/// An entry as the journal keeps it: who only if the journal says (D2, D43).
fn entry_json(e: &JournalEntry) -> Json {
    json!({
        "revision": e.revision,
        "cuando": e.cuando,
        "usuario": e.usuario,
        "op": e.command.op(),
        "comando": e.command,
    })
}
