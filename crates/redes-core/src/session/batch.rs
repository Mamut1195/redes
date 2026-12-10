//! A batch of commands, `redes.comandos/1` (F15-14f, D46 P3, D58): a list of [`Comando`] applied
//! all or nothing, so an agent that reviews forty manholes makes one call and never leaves the
//! project half done.
//!
//! Each command is checked against its row of [`COMMAND_SPECS`] before serde reads it, so an
//! unknown `op`, a missing field and a field outside the contract each get their own code instead
//! of serde's message.

use serde_json::{Map, Value};

use super::{Efecto, apply_in_layers};
use crate::base::{COMMAND_SPECS, Comando, command_spec};
use crate::error::{ErrorCode, RedesError};
use crate::library_layers::LibraryRoots;
use crate::model::Project;
use crate::redes_err;
use crate::sources::Fuentes;

pub const BATCH_SCHEMA: &str = "redes.comandos/1";

/// Why a batch was refused: the error, and which command caused it when one did (its position in
/// `comandos`, from 0, and its `op` if it had a known one).
#[derive(Clone, Debug, PartialEq)]
pub struct BatchFailure {
    pub index: Option<usize>,
    pub op: Option<String>,
    pub error: RedesError,
}

impl BatchFailure {
    fn of_batch(error: RedesError) -> BatchFailure {
        BatchFailure {
            index: None,
            op: None,
            error,
        }
    }

    fn of_command(index: usize, op: Option<&str>, error: RedesError) -> BatchFailure {
        let place = match op {
            Some(op) => format!("comandos[{index}] (`{op}`)"),
            None => format!("comandos[{index}]"),
        };
        BatchFailure {
            index: Some(index),
            op: op.map(str::to_string),
            error: error.context(place),
        }
    }
}

/// Reads a `redes.comandos/1` batch: `{"schema": "redes.comandos/1", "comandos": [{"op": …}, …]}`.
pub fn parse_batch(text: &str) -> Result<Vec<Comando>, BatchFailure> {
    let batch: Value = serde_json::from_str(text).map_err(|e| {
        BatchFailure::of_batch(redes_err!(FormatParse, "el lote no es JSON legible: {e}"))
    })?;
    let Some(batch) = batch.as_object() else {
        return Err(BatchFailure::of_batch(redes_err!(
            FormatParse,
            "el lote es un objeto {{\"schema\": \"{BATCH_SCHEMA}\", \"comandos\": […]}}"
        )));
    };
    check_batch_keys(batch)?;
    let Some(commands) = batch.get("comandos").and_then(Value::as_array) else {
        return Err(BatchFailure::of_batch(redes_err!(
            ArgMissing,
            "el lote no trae la lista `comandos`"
        )));
    };
    commands
        .iter()
        .enumerate()
        .map(|(index, command)| parse_command(index, command))
        .collect()
}

fn check_batch_keys(batch: &Map<String, Value>) -> Result<(), BatchFailure> {
    match batch.get("schema").and_then(Value::as_str) {
        Some(BATCH_SCHEMA) => {}
        Some(other) => {
            return Err(BatchFailure::of_batch(redes_err!(
                FormatUnsupported,
                "el lote es `{other}` y Redes lee `{BATCH_SCHEMA}`"
            )));
        }
        None => {
            return Err(BatchFailure::of_batch(redes_err!(
                ArgMissing,
                "el lote no dice su `schema` (`{BATCH_SCHEMA}`)"
            )));
        }
    }
    match batch.keys().find(|k| *k != "schema" && *k != "comandos") {
        Some(key) => Err(BatchFailure::of_batch(redes_err!(
            FormatField,
            "el lote trae `{key}`, que no es de {BATCH_SCHEMA} (solo `schema` y `comandos`)"
        ))),
        None => Ok(()),
    }
}

fn parse_command(index: usize, command: &Value) -> Result<Comando, BatchFailure> {
    let fail = |op: Option<&str>, error| BatchFailure::of_command(index, op, error);
    let Some(fields) = command.as_object() else {
        return Err(fail(
            None,
            redes_err!(FormatParse, "un comando es un objeto {{\"op\": …}}"),
        ));
    };
    let Some(op) = fields.get("op").and_then(Value::as_str) else {
        return Err(fail(None, redes_err!(ArgMissing, "falta `op`")));
    };
    let Some(spec) = command_spec(op) else {
        return Err(fail(
            None,
            redes_err!(
                FormatUnsupported,
                "`{op}` no es un comando de Redes; los admitidos: {}",
                known_ops()
            ),
        ));
    };
    if let Some(field) = spec
        .fields
        .iter()
        .find(|f| f.required && fields.get(f.name).is_none_or(Value::is_null))
    {
        return Err(fail(
            Some(op),
            redes_err!(ArgMissing, "falta `{}` ({})", field.name, field.kind),
        ));
    }
    if let Some(key) = fields
        .keys()
        .find(|k| *k != "op" && spec.field(k).is_none())
    {
        let listed: Vec<&str> = spec.fields.iter().map(|f| f.name).collect();
        return Err(fail(
            Some(op),
            redes_err!(
                FormatField,
                "`{key}` no es un campo de `{op}` (admite: {})",
                listed.join(", ")
            ),
        ));
    }
    serde_json::from_value(command.clone()).map_err(|e| {
        fail(
            Some(op),
            RedesError::new(ErrorCode::ArgInvalid, format!("valor no admitido: {e}")),
        )
    })
}

fn known_ops() -> String {
    COMMAND_SPECS
        .iter()
        .map(|s| s.op)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Applies `commands` in order on a copy of `p`, each one journalled on its own as
/// [`aplicar_con`] does, and keeps the copy only if all of them applied: on a failure `p` is
/// untouched and the failure names the command.
pub fn apply_batch(
    p: &mut Project,
    commands: Vec<Comando>,
    fuentes: &dyn Fuentes,
) -> Result<Vec<Efecto>, BatchFailure> {
    apply_batch_in_layers(p, commands, fuentes, None)
}

/// [`apply_batch`] whose plan imports look for their nodes' elements in the layers of `roots`
/// (F25-05).
pub fn apply_batch_in_layers(
    p: &mut Project,
    commands: Vec<Comando>,
    fuentes: &dyn Fuentes,
    roots: Option<&LibraryRoots>,
) -> Result<Vec<Efecto>, BatchFailure> {
    let mut copy = p.clone();
    let mut effects = Vec::with_capacity(commands.len());
    for (index, command) in commands.into_iter().enumerate() {
        let op = command.op();
        let effect = apply_in_layers(&mut copy, command, fuentes, roots)
            .map_err(|e| BatchFailure::of_command(index, Some(op), e))?;
        effects.push(effect);
    }
    *p = copy;
    Ok(effects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::aplicar_con;
    use crate::sources::{FuentesMemoria, SinFuentes};

    fn demo() -> Project {
        crate::demo::project().unwrap()
    }

    /// A demo whose remarks are stamped with one fixed time: the batch and its commands one by one
    /// must leave the same nodes, stamps included, however long apart they run. With a clock that
    /// reads the wall time (the core's own before F15-08b), a second ticking between the two runs
    /// made them differ under load.
    fn demo_stamped() -> Project {
        let mut p = demo();
        p.set_clock(crate::base::Clock::Fixed(1_796_651_109));
        p
    }

    fn first_node(p: &Project) -> String {
        p.nodes.iter().find(|n| !n.deleted).unwrap().code.clone()
    }

    fn batch(commands: &str) -> String {
        format!(r#"{{"schema": "redes.comandos/1", "comandos": [{commands}]}}"#)
    }

    fn refusal(text: &str) -> BatchFailure {
        parse_batch(text).unwrap_err()
    }

    #[test]
    fn a_batch_reads_its_commands_in_order() {
        let read = parse_batch(&batch(
            r#"{"op": "observar", "codigo": "PZ-1", "texto": "tapa"}, {"op": "aprobar_proyecto"}"#,
        ))
        .unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].op(), "observar");
        assert_eq!(read[1], Comando::AprobarProyecto);
        assert!(parse_batch(&batch("")).unwrap().is_empty());
    }

    #[test]
    fn an_unknown_op_is_unsupported_and_names_its_place() {
        let f = refusal(&batch(
            r#"{"op": "aprobar_proyecto"}, {"op": "borrar_objeto", "codigo": "PZ-1"}"#,
        ));
        assert_eq!(f.error.code(), ErrorCode::FormatUnsupported);
        assert_eq!((f.index, f.op.as_deref()), (Some(1), None));
        assert!(f.error.message().starts_with("comandos[1]"), "{f:?}");
        assert!(f.error.message().contains("observar"), "{f:?}");
    }

    #[test]
    fn a_missing_field_or_op_is_arg_missing() {
        let f = refusal(&batch(r#"{"op": "observar", "codigo": "PZ-1"}"#));
        assert_eq!(f.error.code(), ErrorCode::ArgMissing);
        assert_eq!((f.index, f.op.as_deref()), (Some(0), Some("observar")));
        assert!(f.error.message().contains("`texto`"), "{f:?}");
        let null = refusal(&batch(
            r#"{"op": "observar", "codigo": "PZ-1", "texto": null}"#,
        ));
        assert_eq!(null.error.code(), ErrorCode::ArgMissing);
        let no_op = refusal(&batch(r#"{"codigo": "PZ-1"}"#));
        assert_eq!(no_op.error.code(), ErrorCode::ArgMissing);
        assert_eq!(no_op.index, Some(0));
    }

    #[test]
    fn a_field_outside_the_contract_or_a_wrong_value_is_refused() {
        let extra = refusal(&batch(
            r#"{"op": "observar", "codigo": "PZ-1", "texto": "x", "color": "rojo"}"#,
        ));
        assert_eq!(extra.error.code(), ErrorCode::FormatField);
        assert!(extra.error.message().contains("`color`"), "{extra:?}");
        let wrong = refusal(&batch(
            r#"{"op": "cerrar_observacion", "codigo": "PZ-1", "id": "uno"}"#,
        ));
        assert_eq!(wrong.error.code(), ErrorCode::ArgInvalid);
        let not_object = refusal(&batch("3"));
        assert_eq!(not_object.error.code(), ErrorCode::FormatParse);
    }

    #[test]
    fn the_batch_itself_must_be_redes_comandos_1() {
        assert_eq!(refusal("no es json").error.code(), ErrorCode::FormatParse);
        assert_eq!(refusal("[]").error.code(), ErrorCode::FormatParse);
        let other = refusal(r#"{"schema": "redes.comandos/2", "comandos": []}"#);
        assert_eq!(other.error.code(), ErrorCode::FormatUnsupported);
        assert_eq!(other.index, None);
        assert_eq!(
            refusal(r#"{"comandos": []}"#).error.code(),
            ErrorCode::ArgMissing
        );
        assert_eq!(
            refusal(r#"{"schema": "redes.comandos/1"}"#).error.code(),
            ErrorCode::ArgMissing
        );
        assert_eq!(
            refusal(r#"{"schema": "redes.comandos/1", "comandos": [], "x": 1}"#)
                .error
                .code(),
            ErrorCode::FormatField
        );
    }

    #[test]
    fn a_batch_applies_every_command_each_in_its_journal_entry() {
        let mut p = demo_stamped();
        let code = first_node(&p);
        let revision = p.revision;
        let commands = vec![
            Comando::Observar {
                codigo: code.clone(),
                texto: "tapa".into(),
                ubicacion: None,
            },
            Comando::CerrarObservacion {
                codigo: code.clone(),
                id: 1,
                texto: None,
            },
            Comando::AprobarObjeto {
                codigo: code.clone(),
                cerrar_todas: None,
            },
        ];
        let effects = apply_batch(&mut p, commands.clone(), &SinFuentes).unwrap();
        assert_eq!(effects.len(), 3);
        assert_eq!(effects[2].revision, revision + 3);
        assert_eq!(p.revision, revision + 3);
        let journalled: Vec<Comando> = p
            .journal
            .iter()
            .rev()
            .take(3)
            .rev()
            .map(|e| e.command.clone())
            .collect();
        assert_eq!(journalled, commands);

        let stamped = &p.node_by_code(&code).unwrap().observaciones[0];
        assert!(stamped.fecha_utc.is_some() && stamped.cerrada_utc.is_some());

        let mut one_by_one = demo_stamped();
        for c in commands {
            aplicar_con(&mut one_by_one, c, &SinFuentes).unwrap();
        }
        assert_eq!(
            serde_json::to_value(&one_by_one.nodes).unwrap(),
            serde_json::to_value(&p.nodes).unwrap()
        );
        assert_eq!(one_by_one.revision, p.revision);
    }

    #[test]
    fn a_failing_command_leaves_the_project_as_it_was() {
        let mut p = demo();
        let code = first_node(&p);
        let before = serde_json::to_string(&p).unwrap();
        let failure = apply_batch(
            &mut p,
            vec![
                Comando::Observar {
                    codigo: code,
                    texto: "tapa".into(),
                    ubicacion: None,
                },
                Comando::ReabrirObjeto {
                    codigo: "NO-EXISTE".into(),
                },
            ],
            &SinFuentes,
        )
        .unwrap_err();
        assert_eq!(failure.index, Some(1));
        assert_eq!(failure.op.as_deref(), Some("reabrir_objeto"));
        assert_eq!(failure.error.code(), ErrorCode::StateNotFound);
        assert!(
            failure
                .error
                .message()
                .starts_with("comandos[1] (`reabrir_objeto`)")
        );
        assert_eq!(serde_json::to_string(&p).unwrap(), before);
    }

    #[test]
    fn an_import_in_a_batch_reads_through_the_sources() {
        let mut p = demo();
        let failure = apply_batch(
            &mut p,
            vec![Comando::ImportarPlan {
                archivo: crate::base::ImportedFile::at("falta.json"),
                crs: Default::default(),
                sin_terrazas: false,
            }],
            &FuentesMemoria::new(),
        )
        .unwrap_err();
        assert_eq!(failure.error.code(), ErrorCode::IoNotFound);
        assert_eq!(failure.index, Some(0));
    }
}
