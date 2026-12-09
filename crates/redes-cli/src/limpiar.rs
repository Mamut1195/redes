//! `redes biblioteca limpiar --compartida` (F20-13c): lists, and with `--borrar` removes, what
//! the shared library no longer needs. A project's own cache is never touched.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::biblioteca::{
    Leftover, SHARED_LIBRARY_ENV, SharedSurvey, clean_shared, library_root, survey_shared,
};
use redes_core::api::{self, Diagnostic, DiskStorage, Envelope, RedesError, Severity, redes_err};
use serde_json::{Value, json};

pub const CMD: &str = "biblioteca.limpiar";

pub const WARNING_CODES: &[(&str, &str, i32)] = &[(
    "W_COMPARTIDA_EN_USO",
    "biblioteca limpiar: otro proceso de Redes trabaja en la biblioteca compartida (sus temporales o su cerrojo siguen vivos): solo se quita lo de procesos que ya terminaron",
    0,
)];

/// What `biblioteca limpiar` was asked.
pub struct Pedido<'a> {
    pub projects: &'a [PathBuf],
    pub remove: bool,
    pub dry: bool,
}

pub fn ejecutar(pedido: &Pedido) -> Envelope {
    let Some(root) = library_root(std::env::var_os(SHARED_LIBRARY_ENV)) else {
        return fail(&redes_err!(
            SharedLibrary,
            "no se indicó ninguna biblioteca compartida (no hay carpeta por defecto); indíquela con $REDES_BIBLIOTECA"
        ));
    };
    let used = match used_pieces(pedido.projects) {
        Ok(used) => used,
        Err(e) => return fail(&e),
    };
    let processes = RefCell::new(ProcessTable::default());
    let alive = |pid: u32| processes.borrow_mut().is_alive(pid);
    let survey = match survey_shared(&DiskStorage, &root, used.as_ref(), &alive) {
        Ok(s) => s,
        Err(e) => return fail(&e),
    };
    let removed = if pedido.remove && !pedido.dry {
        match clean_shared(&DiskStorage, &root, &survey) {
            Ok(removed) => removed,
            Err(e) => return fail(&e),
        }
    } else {
        Vec::new()
    };
    let env = Envelope::ok(CMD).with_data(report(&root, &survey, pedido, &removed));
    if survey.busy() {
        env.with_diagnostics(vec![busy_warning(&survey)])
    } else {
        env
    }
}

fn fail(e: &RedesError) -> Envelope {
    Envelope::from_error(
        CMD,
        e,
        "Indique la biblioteca compartida con $REDES_BIBLIOTECA y los proyectos con --proyectos a.redes,b.redes.",
    )
}

/// The pieces the projects given draw (the `modelo` of their objects); `None` without projects.
fn used_pieces(projects: &[PathBuf]) -> Result<Option<BTreeSet<String>>, RedesError> {
    if projects.is_empty() {
        return Ok(None);
    }
    let mut used = BTreeSet::new();
    for path in projects {
        let p = api::abrir(path)?;
        let nodes = p.nodes.iter().filter(|n| !n.deleted).map(|n| &n.modelo);
        let links = p.links.iter().filter(|l| !l.deleted).map(|l| &l.modelo);
        used.extend(nodes.chain(links).flatten().cloned());
    }
    Ok(Some(used))
}

fn report(root: &Path, survey: &SharedSurvey, pedido: &Pedido, removed: &[PathBuf]) -> Value {
    let shown = |paths: &[PathBuf]| -> Vec<String> {
        paths.iter().map(|p| p.display().to_string()).collect()
    };
    let leftovers = |list: &[Leftover]| -> Vec<Value> {
        list.iter()
            .map(|l| json!({ "archivo": l.path.display().to_string(), "proceso": l.owner }))
            .collect()
    };
    json!({
        "compartida": root.display().to_string(),
        "piezas_huerfanas": shown(&survey.orphans),
        "temporales": leftovers(&survey.stale),
        "en_uso": leftovers(&survey.in_use),
        "sin_uso": if pedido.projects.is_empty() {
            Value::Null
        } else {
            survey.unused.iter().map(|u| json!({
                "id": u.id,
                "archivos": shown(&u.files),
            })).collect()
        },
        "proyectos": shown(pedido.projects),
        "borrar": pedido.remove && !pedido.dry,
        "borrados": shown(removed),
    })
}

fn busy_warning(survey: &SharedSurvey) -> Diagnostic {
    let owners: BTreeSet<String> = survey
        .in_use
        .iter()
        .map(|l| {
            l.owner
                .map_or("sin dueño legible".to_string(), |pid| pid.to_string())
        })
        .collect();
    Diagnostic::new(
        "W_COMPARTIDA_EN_USO",
        Severity::Warning,
        format!(
            "{} archivos de procesos que siguen vivos o sin dueño legible ({}): se conservan, y con ellos las piezas huérfanas y sin uso, porque un horneado copia una pieza antes de anotarla",
            survey.in_use.len(),
            owners.into_iter().collect::<Vec<_>>().join(", ")
        ),
    )
    .hint("Repita `redes biblioteca limpiar --compartida` cuando ningún `redes` esté horneando; un cerrojo sin dueño legible se borra a mano si ningún `redes` está horneando.")
}

/// Which processes run, asked once each to the system's process list.
#[derive(Default)]
struct ProcessTable {
    known: BTreeMap<u32, bool>,
}

impl ProcessTable {
    /// Whether process `pid` runs; when the system cannot be asked, it is taken as running, so
    /// nothing of it is removed.
    fn is_alive(&mut self, pid: u32) -> bool {
        *self.known.entry(pid).or_insert_with(|| ask_alive(pid))
    }
}

fn ask_alive(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    let listed = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output();
    match listed {
        Ok(out) if out.status.success() => {
            String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
        }
        _ => true,
    }
}
