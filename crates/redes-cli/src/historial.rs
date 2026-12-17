//! `redes proyecto historial [--codigo X] [--limite N]`: the journal of the open project, newest
//! first (Paridad CLI–app). Each entry carries the command exactly as the journal keeps it, so it
//! can be pasted in a `redes.comandos/1` batch. With `--codigo`, the entries the inspector's
//! «Historial» lists for that object, by the core's same predicate (`object_history`), which reads
//! the journal only: an object since deleted keeps its history. The code is found without regard
//! to case, like every code of the CLI (D11; `typed_code_history`). A reading: nothing changes and
//! nothing is written; a path a command cites is emitted as text, never opened.

use redes_core::api::inspector::typed_code_history;
use redes_core::api::{Envelope, JournalEntry, Project, redes_err};
use serde_json::{Value as Json, json};

pub const COMMAND: &str = "proyecto.historial";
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
    let listed: Vec<Json> = matching.into_iter().take(limit).map(entry_json).collect();
    Envelope::ok(COMMAND).with_data(json!({
        "codigo": codigo,
        "total": total,
        "truncado": total > listed.len(),
        "entradas": listed,
    }))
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
