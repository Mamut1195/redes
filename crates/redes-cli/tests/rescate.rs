//! The CLI and the app's rescue file (C5, D148) with the real binary: a command that saves the
//! `.redes` with another surface keeps the terrain files a rescue beside it cites, and without a
//! rescue prunes them as before. `proyecto rescate` reads the rescue only to show it («Paridad
//! CLI–app» 09, D148 as amended): whether there is one, the revision it started from, the
//! `.redes`'s, whether the window would offer it back and what it changes per object with the
//! shape of `proyecto diff`. No command loads, writes or removes a rescue.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Comando, EstadoObjeto, Project};
use serde_json::{Value, json};

fn ok(args: &[&str], dir: &Path) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {envelope}");
    envelope
}

/// A plane survey of 4 × 4 points 10 m apart at height `z`.
fn survey(dir: &Path, file: &str, z: f64) -> String {
    let mut puntos = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            puntos.push(json!({
                "numero": format!("{file}-{i}-{j}"),
                "e": 760_000.0 + i as f64 * 10.0, "n": 9_780_000.0 + j as f64 * 10.0, "z": z,
                "descripcion": "TN", "clase": "terreno"
            }));
        }
    }
    let doc = json!({
        "schema": "redes.topografia/1", "nombre": file, "crs": "EPSG:32717",
        "datum_vertical": "egm2008", "puntos": puntos
    });
    let path = dir.join(format!("{file}.topografia.json"));
    std::fs::write(&path, doc.to_string()).unwrap();
    path.to_str().unwrap().to_string()
}

fn terrain_files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".redes-terreno"))
        .collect();
    names.sort();
    names
}

/// A project with the survey `first` as its terrain, and the survey `second` to import over it.
fn project_with_terrain(dir: &Path) -> (String, String) {
    let p = dir.join("p.redes").to_str().unwrap().to_string();
    ok(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "p",
            "--crs",
            "EPSG:32717",
            "--salida",
            &p,
        ],
        dir,
    );
    let first = survey(dir, "lev", 100.0);
    ok(
        &["-p", &p, "importar", "topografia", "--archivo", &first],
        dir,
    );
    (p, survey(dir, "nuevo", 95.0))
}

/// CA-08: with a rescue beside the `.redes` citing the first terrain, importing another surface
/// over it keeps that terrain file and the rescue as it was; without a rescue the save prunes it.
#[test]
fn ca08_a_cli_save_keeps_the_terrain_a_rescue_cites() {
    let d = scratch_dir("rescate_cli");
    let (p, second) = project_with_terrain(&d);
    let cited = terrain_files(&d);
    assert_eq!(cited.len(), 1, "{cited:?}");
    let redes: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    let rescue = json!({
        "schema": "redes.rescate/1",
        "revision_base": redes["revision"],
        "proyecto": redes,
    })
    .to_string();
    let rescue_path = d.join("p.redes.rescate");
    std::fs::write(&rescue_path, &rescue).unwrap();

    ok(
        &["-p", &p, "importar", "topografia", "--archivo", &second],
        &d,
    );
    let now = terrain_files(&d);
    assert_eq!(now.len(), 2, "{now:?}");
    assert!(now.contains(&cited[0]), "the rescued terrain went: {now:?}");
    assert_eq!(
        std::fs::read_to_string(&rescue_path).unwrap(),
        rescue,
        "the CLI touched the rescue"
    );

    std::fs::remove_file(&rescue_path).unwrap();
    let third = survey(&d, "otro", 90.0);
    ok(
        &["-p", &p, "importar", "topografia", "--archivo", &third],
        &d,
    );
    assert_eq!(
        terrain_files(&d).len(),
        1,
        "without a rescue the old terrains go"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// `redes -p project args…` in the project's folder: the exit code, the envelope (`Null` when
/// nothing came out on stdout) and stderr. Every envelope keeps `ok:false` ⇔ exit ≠ 0 (CA-26).
fn redes(project: &Path, args: &[&str]) -> (i32, Value, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(project)
        .args(args)
        .current_dir(project.parent().unwrap())
        .env_remove("REDES_JOURNAL_USUARIO")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let envelope = if stdout.trim().is_empty() {
        Value::Null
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

/// `proyecto rescate` on `project`, which must come out `ok:true` with exit 0.
fn rescue_shown(project: &Path) -> Value {
    let (exit, env, err) = redes(project, &["proyecto", "rescate"]);
    assert_eq!(exit, 0, "{env} {err}");
    assert_eq!(env["ok"], true, "{env}");
    assert_eq!(env["command"], "proyecto.rescate", "{env}");
    env
}

/// The demo project in a scratch folder.
fn demo(name: &str) -> PathBuf {
    let dir = scratch_dir(name);
    let p = dir.join("p.redes");
    ok(&["proyecto", "demo", "--salida", p.to_str().unwrap()], &dir);
    p
}

/// Every file in the project's folder but the lock's, with its bytes: what a reading must leave
/// as it found it.
fn fingerprint(project: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(project.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), p))
        .filter(|(name, _)| !name.contains(".cerrojo"))
        .map(|(name, p)| (name, std::fs::read(p).unwrap()))
        .collect()
}

/// The window's work not saved, as the facade writes it on closing: one observation and one
/// approval over the `.redes` opened from disk, rescued from `revision_base`. Returns the
/// rescued project and the two codes.
fn rescue_from(project: &Path, revision_base: u64) -> (Project, String, String) {
    let mut p = api::abrir(project).unwrap();
    let pending: Vec<String> = p
        .nodes
        .iter()
        .filter(|n| n.estado == EstadoObjeto::Pendiente)
        .map(|n| n.code.clone())
        .collect();
    let (observed, approved) = (pending[0].clone(), pending[1].clone());
    api::aplicar(
        &mut p,
        Comando::Observar {
            codigo: observed.clone(),
            texto: "Tapa rota".into(),
            ubicacion: None,
        },
    )
    .unwrap();
    api::aplicar(
        &mut p,
        Comando::AprobarObjeto {
            codigo: approved.clone(),
            cerrar_todas: None,
        },
    )
    .unwrap();
    api::escribir_rescate(&p, project, revision_base).unwrap();
    (p, observed, approved)
}

/// CA-21: a rescue written by the facade from the revision on disk, with an observation and an
/// approval not saved, is shown as recoverable with both revisions, and its changes per object are
/// those `proyecto diff` gives between the `.redes` and that project saved apart; the rescue and
/// the `.redes` keep every byte.
#[test]
fn ca21_a_rescue_from_the_revision_on_disk_is_recoverable_with_its_changes() {
    let project = demo("rescate-ca21-actual");
    let on_disk = api::abrir(&project).unwrap().revision;
    let (rescued, observed, approved) = rescue_from(&project, on_disk);
    let before = fingerprint(&project);
    assert!(
        before.contains_key("p.redes.rescate"),
        "{:?}",
        before.keys()
    );

    let env = rescue_shown(&project);
    let data = &env["data"];
    assert_eq!(data["existe"], true, "{env}");
    assert_eq!(data["revision_base"], on_disk, "{env}");
    assert_eq!(data["revision_redes"], on_disk, "{env}");
    assert_eq!(data["recuperable"], true, "{env}");
    assert_eq!(data["cambios"], rescued.revision - on_disk, "{env}");
    assert_eq!(
        data["archivo"],
        api::ruta_de_rescate(&project).display().to_string(),
        "{env}"
    );
    let changed: Vec<&str> = data["diferencias"]["modificados"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["codigo"].as_str().unwrap())
        .collect();
    assert!(
        changed.contains(&observed.as_str()) && changed.contains(&approved.as_str()),
        "{changed:?}: {env}"
    );

    // The same comparison `proyecto diff` makes with the rescued project saved as a `.redes`.
    let apart = project.parent().unwrap().join("aparte");
    std::fs::create_dir_all(&apart).unwrap();
    let saved_apart = apart.join("rescatado.redes");
    api::guardar(&rescued, &saved_apart).unwrap();
    let (exit, diff, err) = redes(
        &project,
        &[
            "proyecto",
            "diff",
            "--a",
            project.to_str().unwrap(),
            "--b",
            saved_apart.to_str().unwrap(),
        ],
    );
    assert_eq!(exit, 0, "{diff} {err}");
    let shown = &data["diferencias"];
    for field in [
        "tolerancias",
        "solo",
        "resumen",
        "altas",
        "bajas",
        "modificados",
    ] {
        assert_eq!(shown[field], diff["data"][field], "{field}: {env}");
    }
    for (side, file) in [("a", &project), ("b", &api::ruta_de_rescate(&project))] {
        assert_eq!(shown[side]["archivo"], file.display().to_string(), "{env}");
    }
    assert_eq!(shown["a"]["revision"], on_disk);
    assert_eq!(shown["b"]["revision"], rescued.revision);
    assert_eq!(shown["b"]["nombre"], diff["data"]["b"]["nombre"]);

    assert_eq!(fingerprint(&project), before, "the reading changed a file");
}

/// CA-21: a rescue written from another revision (someone saved the `.redes` after the window
/// opened it) is shown, not recoverable; nothing is written.
#[test]
fn ca21_a_rescue_from_another_revision_is_not_recoverable() {
    let project = demo("rescate-ca21-otra");
    let base = api::abrir(&project).unwrap().revision;
    let (_, observed, _) = rescue_from(&project, base);
    ok(
        &[
            "-p",
            project.to_str().unwrap(),
            "objeto",
            "observar",
            "--codigo",
            &observed,
            "--texto",
            "Otra mano",
        ],
        project.parent().unwrap(),
    );
    let on_disk = api::abrir(&project).unwrap().revision;
    assert_ne!(on_disk, base);
    let before = fingerprint(&project);

    let env = rescue_shown(&project);
    let data = &env["data"];
    assert_eq!(data["existe"], true, "{env}");
    assert_eq!(data["revision_base"], base, "{env}");
    assert_eq!(data["revision_redes"], on_disk, "{env}");
    assert_eq!(data["recuperable"], false, "{env}");
    assert_eq!(data["diferencias"]["a"]["revision"], on_disk, "{env}");
    assert_eq!(fingerprint(&project), before);
}

/// CA-21: without a rescue the answer says there is none, `ok:true`, and none appears.
#[test]
fn ca21_without_a_rescue_it_says_there_is_none() {
    let project = demo("rescate-ca21-sin");
    let before = fingerprint(&project);
    let env = rescue_shown(&project);
    let data = &env["data"];
    assert_eq!(data["existe"], false, "{env}");
    assert_eq!(data["recuperable"], false, "{env}");
    assert_eq!(data["revision_base"], Value::Null, "{env}");
    assert_eq!(data["diferencias"], Value::Null, "{env}");
    assert_eq!(
        data["revision_redes"],
        api::abrir(&project).unwrap().revision,
        "{env}"
    );
    assert_eq!(fingerprint(&project), before);
}

/// CA-21 and FIA: a rescue that does not read fails with the code reading it gives, exit ≠ 0,
/// and stays where it was, every byte kept.
#[test]
fn ca21_an_unreadable_rescue_fails_with_its_code_and_stays() {
    let project = demo("rescate-ca21-ilegible");
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&project).unwrap()).unwrap();
    let other_schema = json!({
        "schema": "redes.rescate/9",
        "revision_base": saved["revision"],
        "proyecto": saved,
    })
    .to_string();
    for (bytes, code) in [
        (
            "{\"schema\": \"redes.rescate/1\", \"revision_ba".to_string(),
            "E_FMT_PARSE",
        ),
        (other_schema, "E_PROJ_SCHEMA"),
    ] {
        std::fs::write(api::ruta_de_rescate(&project), &bytes).unwrap();
        let before = fingerprint(&project);
        let (exit, env, err) = redes(&project, &["proyecto", "rescate"]);
        assert_ne!(exit, 0, "{env} {err}");
        assert_eq!(env["ok"], false, "{env}");
        assert_eq!(env["command"], "proyecto.rescate", "{env}");
        assert_eq!(env["diagnostics"][0]["code"], code, "{env}");
        assert_eq!(fingerprint(&project), before, "{code}");
        assert_eq!(
            std::fs::read_to_string(api::ruta_de_rescate(&project)).unwrap(),
            bytes
        );
    }
}

/// SEG: the rescue's path comes from the `.redes`'s; the command takes no path of its own.
#[test]
fn seg_the_rescue_path_is_not_an_option() {
    let project = demo("rescate-seg-ruta");
    let (exit, env, err) = redes(
        &project,
        &["proyecto", "rescate", "--archivo", "otro.rescate"],
    );
    assert_eq!(exit, 2, "{env} {err}");
    assert_eq!(env, Value::Null, "a usage error, no envelope: {env}");
}

/// CA-27: in a folder it cannot write to, the reading answers `ok:true` with `W_SIN_CERROJO`
/// and leaves the `.redes`, its revision and the rescue as they were.
#[test]
fn ca27_the_rescue_reads_without_the_lock_and_writes_nothing() {
    let project = demo("rescate-ca27");
    let on_disk = api::abrir(&project).unwrap().revision;
    rescue_from(&project, on_disk);
    let before = fingerprint(&project);
    let locked = ReadOnlyFolder::new(project.parent().unwrap());
    let (exit, env, err) = redes(&project, &["proyecto", "rescate"]);
    drop(locked);
    assert_eq!(exit, 0, "{env} {err}");
    assert_eq!(env["data"]["existe"], true, "{env}");
    assert_eq!(env["data"]["recuperable"], true, "{env}");
    let warned = env["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "W_SIN_CERROJO");
    assert!(warned, "{env}");
    assert_eq!(fingerprint(&project), before);
    assert_eq!(api::abrir(&project).unwrap().revision, on_disk);
}

/// A folder this user cannot write into until it is dropped.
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
