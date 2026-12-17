//! «Paridad CLI–app», ticket 06: `redes proyecto historial [--codigo X] [--limite N]` lists the
//! journal newest first, each entry with its revision, when, who (only if the journal says, D2),
//! `op` and the whole command as the journal keeps it, ready to paste in a `redes.comandos/1`
//! batch. With `--codigo` it gives the entries of the inspector's «Historial» of that object.
//! Runs the real binary on copies of the versioned chain demo and reads the `redes.envelope/1`;
//! the object's history is compared with the core's function the inspector lists it with
//! (`api::inspector::object_history`), whose keys the app checks against its card
//! (`redes-app`, `inspector/value_keys_tests.rs` and `card_parity_tests.rs`).

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Project};
use serde_json::{Value as Json, json};

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";
const CHAIN: &str = "cadena-completa.redes";
const VALVE: &str = "VL-111";
const PIPE: &str = "TB-112";
const MANHOLE: &str = "PZ-201";
const UNTOUCHED: &str = "TQ-002";
const FLANGED_VALVE: &str = "oficial/valvulas/valvula-bridada@1.0";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Copies the versioned chain with what it cites (terrain, catalogues, manifest and baked pieces)
/// to a scratch folder, without a lock file; returns the copied `.redes`.
fn copy_the_chain(name: &str) -> PathBuf {
    let dir = scratch_dir(name);
    let demo = repo().join("demo");
    for entry in std::fs::read_dir(&demo).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let lock = file.contains(".cerrojo");
        if path.is_file()
            && !lock
            && (file.starts_with("cadena-completa.") || file == "biblioteca.json")
        {
            std::fs::copy(&path, dir.join(&file)).unwrap();
        }
    }
    copy_tree(&demo.join("biblioteca"), &dir.join("biblioteca"));
    copy_tree(&demo.join("catalogos"), &dir.join("catalogos"));
    dir.join(CHAIN)
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    std::fs::create_dir_all(to).unwrap();
    for entry in entries {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// `redes -p project args…` with the repo's official layer only and no user layers: the exit code,
/// the envelope (`Null` when nothing came out on stdout) and stderr.
fn redes(project: &Path, args: &[&str]) -> (i32, Json, String) {
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(project)
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_RECETAS")
        .env_remove("APPDATA")
        .env_remove("REDES_JOURNAL_USUARIO")
        .env("REDES_BLENDER", NO_BLENDER)
        .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let envelope = if stdout.trim().is_empty() {
        Json::Null
    } else {
        serde_json::from_str(&stdout)
            .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"))
    };
    let code = out.status.code().unwrap_or(-1);
    if let Some(ok) = envelope["ok"].as_bool() {
        assert_eq!(ok, code == 0, "ok:false ⇔ exit ≠ 0 (CA-26): {envelope}");
    }
    (
        code,
        envelope,
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

/// Runs a command that changes the project and must succeed.
fn change(project: &Path, args: &[&str]) {
    let (exit, env, err) = redes(project, args);
    assert_eq!(exit, 0, "{args:?}: {env} {err}");
}

/// `proyecto historial` with `extra`, which must come out `ok:true` with exit 0.
fn history(project: &Path, extra: &[&str]) -> Json {
    let mut args = vec!["proyecto", "historial"];
    args.extend_from_slice(extra);
    let (exit, env, err) = redes(project, &args);
    assert_eq!(exit, 0, "{env} {err}");
    assert_eq!(env["ok"], true, "{env}");
    assert_eq!(env["command"], "proyecto.historial", "{env}");
    env["data"].clone()
}

fn open(project: &Path) -> Project {
    api::abrir(project).unwrap()
}

fn saved(project: &Path) -> Json {
    serde_json::from_str(&std::fs::read_to_string(project).unwrap()).unwrap()
}

/// The copy of the chain of CA-12: VL-111 observed, its observation closed, approved and pinned to
/// the official flanged valve; TB-112 observed in between, so filtering by object matters.
fn reviewed_chain(name: &str) -> PathBuf {
    let project = copy_the_chain(name);
    let p = project.as_path();
    change(
        p,
        &[
            "objeto",
            "observar",
            "--codigo",
            VALVE,
            "--texto",
            "Revisar la cota",
        ],
    );
    change(
        p,
        &[
            "objeto",
            "observar",
            "--codigo",
            PIPE,
            "--texto",
            "Revisar el DN",
        ],
    );
    change(
        p,
        &[
            "objeto",
            "cerrar-observacion",
            "--codigo",
            VALVE,
            "--id",
            "1",
        ],
    );
    change(p, &["objeto", "aprobar", "--codigo", VALVE]);
    change(
        p,
        &[
            "biblioteca",
            "fijar",
            "--elemento",
            FLANGED_VALVE,
            "--codigo",
            VALVE,
        ],
    );
    project
}

fn entries(data: &Json) -> &Vec<Json> {
    data["entradas"].as_array().expect("data.entradas")
}

fn revisions(data: &Json) -> Vec<u64> {
    entries(data)
        .iter()
        .map(|e| e["revision"].as_u64().unwrap())
        .collect()
}

/// CA-12: every entry, newest first, with its revision, when, who (`null`: the journal did not
/// say, D2), `op` and the command exactly as the journal keeps it; `total` and `truncado`.
#[test]
fn ca12_the_journal_newest_first_with_the_whole_command() {
    let project = reviewed_chain("historial-ca12");
    let before = std::fs::read(&project).unwrap();
    let journal = saved(&project)["journal"].as_array().unwrap().clone();
    assert!(journal.len() > 2, "the chain journals its build");

    let data = history(&project, &[]);
    assert_eq!(data["total"], journal.len(), "{data}");
    assert_eq!(data["truncado"], false, "{data}");
    let listed = entries(&data);
    assert_eq!(listed.len(), journal.len());
    for (entry, kept) in listed.iter().zip(journal.iter().rev()) {
        let keys: Vec<&str> = entry
            .as_object()
            .unwrap()
            .keys()
            .map(|k| k.as_str())
            .collect();
        for key in ["revision", "cuando", "usuario", "op", "comando"] {
            assert!(keys.contains(&key), "{key} in {entry}");
        }
        assert_eq!(entry["revision"], kept["revision"], "newest first");
        assert_eq!(
            entry["comando"], kept["comando"],
            "the command as the journal keeps it"
        );
        assert_eq!(entry["op"], kept["comando"]["op"]);
        assert_eq!(entry["cuando"], kept["cuando"]);
        assert_eq!(
            entry["usuario"],
            Json::Null,
            "D2: no user unless journalled"
        );
    }
    let ops: Vec<&str> = listed[..5]
        .iter()
        .map(|e| e["op"].as_str().unwrap())
        .collect();
    assert_eq!(
        ops,
        [
            "asignar_elemento",
            "aprobar_objeto",
            "cerrar_observacion",
            "observar",
            "observar"
        ]
    );
    assert_eq!(listed[0]["revision"], open(&project).revision);

    let two = history(&project, &["--limite", "2"]);
    assert_eq!(revisions(&two), revisions(&data)[..2].to_vec());
    assert_eq!(two["total"], journal.len());
    assert_eq!(two["truncado"], true, "{two}");

    let all = history(&project, &["--limite", &journal.len().to_string()]);
    assert_eq!(all["truncado"], false, "exactly the total is not truncated");

    for bad in [["--limite", "0"], ["--limite", "-1"], ["--limite=-5", ""]] {
        let args: Vec<&str> = ["proyecto", "historial"]
            .into_iter()
            .chain(bad.into_iter().filter(|a| !a.is_empty()))
            .collect();
        let (exit, env, err) = redes(&project, &args);
        assert_eq!(exit, 2, "{bad:?}: {env} {err}");
        assert_eq!(env["ok"], false, "{env}");
        assert_eq!(env["command"], "proyecto.historial", "{env}");
        assert_eq!(env["diagnostics"][0]["code"], "E_ARG_INVALID", "{env}");
    }
    assert_eq!(std::fs::read(&project).unwrap(), before, "DAT: a reading");
}

/// CA-12, without `--limite`: 100 entries at most, the newest (puerta 2).
#[test]
fn ca12_without_a_limit_lists_the_newest_hundred() {
    let project = copy_the_chain("historial-ca12-cien");
    let mut kept = saved(&project);
    let journal = kept["journal"].as_array_mut().unwrap();
    let first = journal[0].clone();
    let base = journal.len() as u64;
    for i in 0..(120 - base) {
        let mut entry = first.clone();
        entry["revision"] = json!(base + 1 + i);
        journal.push(entry);
    }
    kept["revision"] = json!(120);
    std::fs::write(&project, serde_json::to_string_pretty(&kept).unwrap()).unwrap();

    let data = history(&project, &[]);
    assert_eq!(data["total"], 120);
    assert_eq!(data["truncado"], true);
    assert_eq!(revisions(&data), (21..=120).rev().collect::<Vec<u64>>());
}

/// SEG (D2, D43): the user comes out only when the journal has it; a path a command cites is
/// emitted as text, never opened.
#[test]
fn seg_the_user_only_if_journalled_and_a_cited_path_is_only_text() {
    let project = copy_the_chain("historial-seg");
    let foreign = "C:\\otra-maquina\\entregas\\no-existe\\plan.json";
    let mut kept = saved(&project);
    let journal = kept["journal"].as_array_mut().unwrap();
    let last = journal.len() - 1;
    journal[last]["usuario"] = json!("ana\u{1b}[31m");
    journal[0]["comando"]["receta"] = json!(foreign);
    std::fs::write(&project, serde_json::to_string_pretty(&kept).unwrap()).unwrap();

    let data = history(&project, &[]);
    let listed = entries(&data);
    assert_eq!(listed[0]["usuario"], "ana\u{1b}[31m", "{data}");
    assert!(listed[1..].iter().all(|e| e["usuario"].is_null()));
    let oldest = listed.last().unwrap();
    assert_eq!(oldest["comando"]["receta"], foreign, "{oldest}");
}

/// CA-13: `--codigo` gives the entries and order of the inspector's «Historial» of the object
/// (with its cap, `--limite 6`); an object without changes, the empty list; a code no longer in
/// the project but in the journal, its entries.
#[test]
fn ca13_by_object_the_entries_of_the_inspector() {
    let project = reviewed_chain("historial-ca13");
    let p = open(&project);
    let inspector: Vec<u64> =
        api::inspector::object_history(&p, VALVE, api::inspector::HISTORY_ROWS)
            .into_iter()
            .map(|e| e.revision)
            .collect();
    assert_eq!(inspector.len(), 4, "observed, closed, approved, pinned");

    let data = history(&project, &["--codigo", VALVE, "--limite", "6"]);
    assert_eq!(revisions(&data), inspector);
    assert_eq!(data["total"], 4);
    assert_eq!(data["truncado"], false);
    let ops: Vec<&str> = entries(&data)
        .iter()
        .map(|e| e["op"].as_str().unwrap())
        .collect();
    assert_eq!(
        ops,
        [
            "asignar_elemento",
            "aprobar_objeto",
            "cerrar_observacion",
            "observar"
        ]
    );
    let two = history(&project, &["--codigo", VALVE, "--limite", "2"]);
    assert_eq!(revisions(&two), inspector[..2].to_vec());
    assert_eq!(two["total"], 4);
    assert_eq!(two["truncado"], true);

    let pipe = history(&project, &["--codigo", PIPE]);
    assert_eq!(entries(&pipe).len(), 1);
    assert_eq!(entries(&pipe)[0]["comando"]["codigo"], PIPE);

    let none = history(&project, &["--codigo", UNTOUCHED]);
    assert_eq!(entries(&none).len(), 0, "{none}");
    assert_eq!(none["total"], 0);
    assert_eq!(none["truncado"], false);

    change(
        &project,
        &["objeto", "observar", "--codigo", MANHOLE, "--texto", "Tapa"],
    );
    let mut kept = saved(&project);
    for node in kept["nodes"].as_array_mut().unwrap() {
        if node["code"] == MANHOLE {
            node["code"] = json!("PZ-999");
        }
    }
    std::fs::write(&project, serde_json::to_string_pretty(&kept).unwrap()).unwrap();
    let gone = open(&project);
    assert!(
        gone.node_by_code(MANHOLE).is_none(),
        "{MANHOLE} is no longer in the project"
    );
    let data = history(&project, &["--codigo", MANHOLE]);
    assert_eq!(entries(&data).len(), 1, "{data}");
    assert_eq!(entries(&data)[0]["op"], "observar");
}

/// The warnings of a `proyecto historial` envelope with this code.
fn warned(env: &Json, code: &str) -> Vec<Json> {
    env["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["code"] == code)
        .cloned()
        .collect()
}

/// Revisar, ronda 1, observación 1: a code that is neither a live object nor in the journal still
/// lists nothing with `ok:true` (CA-13), and a warning says so with a hint that names `objeto
/// lista`; a live object without entries and a code only the journal keeps give no such warning.
#[test]
fn a_code_neither_live_nor_journalled_comes_with_a_hint() {
    let project = reviewed_chain("historial-desconocido");
    let (exit, env, err) = redes(&project, &["proyecto", "historial", "--codigo", "ZZ-999"]);
    assert_eq!(exit, 0, "{env} {err}");
    assert_eq!(env["ok"], true);
    assert_eq!(env["data"]["total"], 0);
    let unknown = warned(&env, "W_HISTORIAL_CODIGO_DESCONOCIDO");
    assert_eq!(unknown.len(), 1, "{env}");
    assert!(
        unknown[0]["message"].as_str().unwrap().contains("ZZ-999"),
        "{env}"
    );
    assert!(
        unknown[0]["hint"]
            .as_str()
            .unwrap()
            .contains("objeto lista"),
        "{env}"
    );

    for known in [UNTOUCHED, VALVE] {
        let (exit, env, _) = redes(&project, &["proyecto", "historial", "--codigo", known]);
        assert_eq!(exit, 0, "{env}");
        assert!(
            warned(&env, "W_HISTORIAL_CODIGO_DESCONOCIDO").is_empty(),
            "{known}: {env}"
        );
    }
    let mut kept = saved(&project);
    for link in kept["links"].as_array_mut().unwrap() {
        if link["code"] == PIPE {
            link["code"] = json!("TB-999");
        }
    }
    std::fs::write(&project, serde_json::to_string_pretty(&kept).unwrap()).unwrap();
    assert!(open(&project).link_by_code(PIPE).is_none());
    let (exit, env, _) = redes(&project, &["proyecto", "historial", "--codigo", PIPE]);
    assert_eq!(exit, 0, "{env}");
    assert!(env["data"]["total"].as_u64().unwrap() > 0, "{env}");
    assert!(
        warned(&env, "W_HISTORIAL_CODIGO_DESCONOCIDO").is_empty(),
        "only in the journal: {env}"
    );
}

/// CA-14: the `asignar_elemento` entry pasted in a batch and applied on another copy leaves
/// VL-111 pinned with the same reference and fingerprint as `biblioteca fijar`.
#[test]
fn ca14_an_entry_pasted_in_a_batch_does_what_its_command_did() {
    let pinned = reviewed_chain("historial-ca14");
    let data = history(&pinned, &[]);
    let entry = entries(&data)
        .iter()
        .find(|e| e["op"] == "asignar_elemento")
        .expect("the pinning in the history")
        .clone();
    assert!(entry["comando"]["huella"].is_string(), "{entry}");

    let other = copy_the_chain("historial-ca14-lote");
    let batch = other.parent().unwrap().join("lote.json");
    let text = json!({ "schema": "redes.comandos/1", "comandos": [entry["comando"]] });
    std::fs::write(&batch, serde_json::to_string_pretty(&text).unwrap()).unwrap();
    let (exit, env, err) = redes(&other, &["aplicar", "--comandos", "lote.json"]);
    assert_eq!(exit, 0, "{env} {err}");
    assert_eq!(env["data"]["efectos"][0]["op"], "asignar_elemento", "{env}");

    let (by_cli, by_batch) = (saved(&pinned), saved(&other));
    let node = |s: &Json| {
        s["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["code"] == VALVE)
            .unwrap()["elemento"]
            .clone()
    };
    assert!(!node(&by_cli).is_null());
    assert_eq!(node(&by_batch), node(&by_cli));
    assert_eq!(by_batch["elementos"], by_cli["elementos"]);
    let last = |s: &Json| s["journal"].as_array().unwrap().last().unwrap()["comando"].clone();
    assert_eq!(last(&by_batch), last(&by_cli));
}

/// A folder this user cannot write into: the write rights denied while it lives.
struct ReadOnlyFolder(PathBuf);

impl ReadOnlyFolder {
    fn new(dir: &Path) -> ReadOnlyFolder {
        #[cfg(windows)]
        {
            let user = std::env::var("USERNAME").unwrap();
            let out = Command::new("icacls")
                .arg(dir)
                .args(["/deny", &format!("{user}:(OI)(CI)(WD,AD,WEA,WA,DC)")])
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stdout)
            );
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        }
        ReadOnlyFolder(dir.to_path_buf())
    }
}

impl Drop for ReadOnlyFolder {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let user = std::env::var("USERNAME").unwrap();
            let _ = Command::new("icacls")
                .arg(&self.0)
                .args(["/remove:d", &user, "/t"])
                .output();
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
}

/// CA-27: the history keeps the `.redes`, its revision and journal, and in a folder where the
/// lock cannot be taken it still answers, saying so with `W_SIN_CERROJO` (D147).
#[test]
fn ca27_the_history_reads_without_the_lock_and_writes_nothing() {
    let project = copy_the_chain("historial-ca27");
    let before = std::fs::read(&project).unwrap();
    let revision = open(&project).revision;
    let locked = ReadOnlyFolder::new(project.parent().unwrap());
    let (exit, env, err) = redes(&project, &["proyecto", "historial", "--codigo", VALVE]);
    let (all_exit, all, _) = redes(&project, &["proyecto", "historial"]);
    drop(locked);
    assert_eq!(exit, 0, "{env} {err}");
    assert_eq!(all_exit, 0, "{all}");
    for env in [&env, &all] {
        let warned = env["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_SIN_CERROJO");
        assert!(warned, "{env}");
    }
    assert!(all["data"]["total"].as_u64().unwrap() > 0);
    assert_eq!(std::fs::read(&project).unwrap(), before);
    assert_eq!(open(&project).revision, revision);
}
