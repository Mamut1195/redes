//! One writer per `.redes` (D147, change C4) with the real binary: every command that opens a
//! project holds its `.redes` from before the opening to after the save, so commands run at once
//! on one project follow each other and none loses what another saved; `--dry-run` takes no hold.
//! The holder of CA-07 and CA-08 is this test binary run again as a child that takes the lock by
//! the facade.

mod comun;
use comun::scratch_dir;

use serde_json::{Value, json};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

fn redes(args: &[&str], dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_redes"));
    command.args(args).current_dir(dir);
    command
}

fn envelope_of(out: &Output) -> (i32, Value) {
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "not one envelope ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        envelope["ok"] == false,
        code != 0,
        "ok:false ⇔ exit ≠ 0: {envelope}"
    );
    (code, envelope)
}

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    envelope_of(&redes(args, dir).output().expect("runs the binary"))
}

/// Starts the commands at once and waits for all of them.
fn at_once(commands: Vec<Vec<String>>, dir: &Path) -> Vec<(i32, Value)> {
    let children: Vec<Child> = commands
        .iter()
        .map(|args| {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            redes(&args, dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    children
        .into_iter()
        .map(|c| envelope_of(&c.wait_with_output().unwrap()))
        .collect()
}

fn saved(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The demo project and the codes of its first nodes.
fn demo(dir: &Path) -> (PathBuf, Vec<String>) {
    let path = dir.join("p.redes");
    let (code, j) = run(&["proyecto", "demo", "--salida", "p.redes"], dir);
    assert_eq!(code, 0, "{j}");
    let codes = saved(&path)["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .take(6)
        .map(|n| n["code"].as_str().unwrap().to_string())
        .collect();
    (path, codes)
}

fn observe_batch(dir: &Path, name: &str, code: &str) -> PathBuf {
    let path = dir.join(name);
    let batch = json!({ "schema": "redes.comandos/1", "comandos": [
        { "op": "observar", "codigo": code, "texto": format!("observado por {name}") }
    ]});
    std::fs::write(&path, serde_json::to_string_pretty(&batch).unwrap()).unwrap();
    path
}

fn remarks(path: &Path) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for node in saved(path)["nodes"].as_array().unwrap() {
        for remark in node["observaciones"].as_array().into_iter().flatten() {
            found.push(remark["texto"].as_str().unwrap_or_default().to_string());
        }
    }
    found.sort();
    found
}

/// CA-01: two `redes aplicar --comandos` at once, each observing another object: both answer
/// `ok:true`, the `.redes` has both remarks and its revision went up by two. Three rounds, so a
/// lost save cannot hide behind a lucky order.
#[test]
fn ca01_two_batches_at_once_keep_both_remarks() {
    let d = scratch_dir("ca01");
    let (path, codes) = demo(&d);
    for round in 0..3 {
        let before = saved(&path)["revision"].as_u64().unwrap();
        let commands = (0..2)
            .map(|i| {
                let batch = observe_batch(&d, &format!("r{round}-{i}.json"), &codes[round * 2 + i]);
                vec![
                    "-p".to_string(),
                    path.display().to_string(),
                    "aplicar".to_string(),
                    "--comandos".to_string(),
                    batch.display().to_string(),
                ]
            })
            .collect();
        for (code, j) in at_once(commands, &d) {
            assert_eq!(code, 0, "{j}");
        }
        assert_eq!(
            saved(&path)["revision"].as_u64().unwrap(),
            before + 2,
            "round {round}: a save was lost"
        );
        for i in 0..2 {
            let text = format!("observado por r{round}-{i}.json");
            assert!(remarks(&path).contains(&text), "round {round}: {text} lost");
        }
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../redes-core/tests/fixtures")
        .join(name)
}

/// The survey of the gully with every height raised `dz` metres: another terrain.
fn raised_survey(dir: &Path, dz: f64) -> PathBuf {
    let mut survey: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture("topografia_quebrada.topografia.json")).unwrap(),
    )
    .unwrap();
    for point in survey["puntos"].as_array_mut().unwrap() {
        let z = point["z"].as_f64().unwrap();
        point["z"] = json!(z + dz);
    }
    let path = dir.join(format!("topografia-{dz}.topografia.json"));
    std::fs::write(&path, serde_json::to_string(&survey).unwrap()).unwrap();
    path
}

/// The terrain file a `.redes` cites, by its hash.
fn cited_terrain(path: &Path) -> String {
    saved(path)["terrain"]["datos"]["blake3"]
        .as_str()
        .unwrap_or_else(|| panic!("no terrain cited: {}", saved(path)["terrain"]))
        .to_string()
}

/// CA-02: on a `.redes` with a surface, two commands that each import another survey at once:
/// the `.redes` opens, cites a terrain file that exists, and it is the one of the command that
/// saved last.
#[test]
fn ca02_two_surveys_at_once_leave_the_terrain_of_the_last_save() {
    let d = scratch_dir("ca02");
    let base = d.join("base.redes");
    let (code, j) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "t",
            "--crs",
            "EPSG:32717",
            "--salida",
            base.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let first = fixture("topografia_quebrada.topografia.json");
    let import = |project: &Path, survey: &Path| {
        vec![
            "-p".to_string(),
            project.display().to_string(),
            "importar".to_string(),
            "topografia".to_string(),
            "--archivo".to_string(),
            survey.display().to_string(),
        ]
    };
    let args = import(&base, &first);
    let (code, j) = run(&args.iter().map(String::as_str).collect::<Vec<_>>(), &d);
    assert_eq!(code, 0, "{j}");
    let surveys = [raised_survey(&d, 10.0), raised_survey(&d, 20.0)];

    // What each import alone cites, on its own copy of the project.
    let alone: Vec<String> = surveys
        .iter()
        .enumerate()
        .map(|(i, survey)| {
            let dir = d.join(format!("solo-{i}"));
            std::fs::create_dir_all(&dir).unwrap();
            let copy = dir.join("base.redes");
            std::fs::copy(&base, &copy).unwrap();
            for entry in std::fs::read_dir(&d).unwrap() {
                let entry = entry.unwrap().path();
                if entry.to_string_lossy().ends_with(".redes-terreno") {
                    std::fs::copy(&entry, dir.join(entry.file_name().unwrap())).unwrap();
                }
            }
            let args = import(&copy, survey);
            let (code, j) = run(&args.iter().map(String::as_str).collect::<Vec<_>>(), &d);
            assert_eq!(code, 0, "{j}");
            cited_terrain(&copy)
        })
        .collect();
    assert_ne!(alone[0], alone[1]);

    for round in 0..3 {
        let answers = at_once(surveys.iter().map(|s| import(&base, s)).collect(), &d);
        let revisions: Vec<u64> = answers
            .iter()
            .map(|(code, j)| {
                assert_eq!(*code, 0, "{j}");
                j["project"]["revision"].as_u64().unwrap()
            })
            .collect();
        let last = if revisions[0] > revisions[1] { 0 } else { 1 };
        let (code, info) = run(&["-p", base.to_str().unwrap(), "proyecto", "info"], &d);
        assert_eq!(code, 0, "round {round}: the .redes does not open: {info}");
        let cited = cited_terrain(&base);
        assert_eq!(
            cited, alone[last],
            "round {round}: not the last save's terrain"
        );
        let file = std::fs::read_dir(&d).unwrap().any(|e| {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            name.ends_with(".redes-terreno") && name.contains(&cited[..16])
        });
        assert!(file, "round {round}: the cited terrain file is gone");
    }
}

/// What a child does when this binary is run again for it: holds the `.redes` named by
/// `REDES_PRUEBA_RETENER` by the facade, says so, and keeps it `REDES_PRUEBA_RETENER_MS`.
/// Without the variable, nothing.
#[test]
fn holder_child() {
    let Ok(target) = std::env::var("REDES_PRUEBA_RETENER") else {
        return;
    };
    let ms: u64 = std::env::var("REDES_PRUEBA_RETENER_MS")
        .unwrap()
        .parse()
        .unwrap();
    let held = redes_core::api::retener_proyecto(&redes_core::api::DiskStorage, Path::new(&target))
        .unwrap();
    println!("tomado");
    std::thread::sleep(Duration::from_millis(ms));
    drop(held);
}

/// A child holding `target` for `ms`, once it says it holds it.
fn holder(target: &Path, ms: u64) -> Child {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["holder_child", "--exact", "--nocapture", "--test-threads=1"])
        .env("REDES_PRUEBA_RETENER", target)
        .env("REDES_PRUEBA_RETENER_MS", ms.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    for line in lines.by_ref() {
        if line.unwrap().ends_with("tomado") {
            // The rest is drained, so the child never writes into a closed pipe.
            std::thread::spawn(move || lines.for_each(drop));
            return child;
        }
    }
    let _ = child.wait();
    panic!("the holder ended without taking the lock");
}

fn observe(path: &Path, code: &str, dry: bool) -> Vec<String> {
    let mut args = vec!["-p".to_string(), path.display().to_string()];
    if dry {
        args.push("--dry-run".into());
    }
    args.extend(["objeto", "observar", "--codigo", code, "--texto", "Tapa"].map(String::from));
    args
}

/// CA-07 (first half) and UX: a command that finds the `.redes` held waits, runs once it is
/// released, and prints nothing but its envelope.
#[test]
fn ca07_a_command_waits_for_the_holder_and_then_runs() {
    let d = scratch_dir("ca07-espera");
    let (path, codes) = demo(&d);
    let before = saved(&path)["revision"].as_u64().unwrap();
    let mut held = holder(&path, 1_500);
    let start = Instant::now();
    let args = observe(&path, &codes[0], false);
    let out = redes(&args.iter().map(String::as_str).collect::<Vec<_>>(), &d)
        .output()
        .unwrap();
    let waited = start.elapsed();
    held.wait().unwrap();
    let (code, j) = envelope_of(&out);
    assert_eq!(code, 0, "{j}");
    assert!(
        waited >= Duration::from_millis(1_000),
        "did not wait: {waited:?}"
    );
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(saved(&path)["revision"].as_u64().unwrap(), before + 1);
}

/// CA-07 (second half): one same holder past 10 s ends the command with `E_IO_BLOQUEADO`, exit 7,
/// naming the file, and the `.redes` stays byte for byte; a command that only reads too, at the
/// same time: a held lock is no lock it cannot take (C4-R1). The one test that pays the 10 s.
#[test]
fn ca07_one_same_holder_past_ten_seconds_ends_with_e_io_bloqueado() {
    let d = scratch_dir("ca07-plazo");
    let (path, codes) = demo(&d);
    let before = std::fs::read(&path).unwrap();
    let mut held = holder(&path, 14_000);
    let reads = ["-p", path.to_str().unwrap(), "validar"]
        .map(String::from)
        .to_vec();
    let answers = at_once(vec![observe(&path, &codes[0], false), reads], &d);
    let _ = held.kill();
    let _ = held.wait();
    for (code, j) in answers {
        assert_eq!(code, 7, "{j}");
        let diagnostic = &j["diagnostics"][0];
        assert_eq!(diagnostic["code"], "E_IO_BLOQUEADO", "{j}");
        assert!(
            diagnostic["message"]
                .as_str()
                .unwrap()
                .contains("p.redes.cerrojo"),
            "names the file: {j}"
        );
        assert!(
            diagnostic["hint"]
                .as_str()
                .unwrap()
                .contains("vuelva a correr"),
            "{j}"
        );
    }
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// CA-08: a process that took the lock and died without releasing it does not block the next
/// command.
#[test]
fn ca08_a_dead_holder_does_not_block() {
    let d = scratch_dir("ca08");
    let (path, codes) = demo(&d);
    let mut held = holder(&path, 60_000);
    held.kill().unwrap();
    held.wait().unwrap();
    let start = Instant::now();
    let (code, j) = run(
        &observe(&path, &codes[0], false)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

/// CA-09: a command with `--dry-run` runs without waiting while another holds the `.redes`, and
/// writes nothing.
#[test]
fn ca09_a_dry_run_does_not_wait_for_the_holder() {
    let d = scratch_dir("ca09");
    let (path, codes) = demo(&d);
    let before = std::fs::read(&path).unwrap();
    let mut held = holder(&path, 20_000);
    let start = Instant::now();
    let (code, j) = run(
        &observe(&path, &codes[0], true)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        &d,
    );
    let took = start.elapsed();
    let _ = held.kill();
    let _ = held.wait();
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["dry_run"], true, "{j}");
    assert!(took < Duration::from_secs(5), "waited: {took:?}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// A folder nobody can write into while this value lives: no new file, no change to the ones in it.
struct ReadOnlyFolder(PathBuf);

impl ReadOnlyFolder {
    fn new(dir: &Path) -> ReadOnlyFolder {
        #[cfg(windows)]
        {
            let user = std::env::var("USERNAME").unwrap();
            // The write rights one by one: the generic W, and an inherited D, also keep the files
            // from being read.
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
            for entry in std::fs::read_dir(dir).unwrap() {
                let file = entry.unwrap().path();
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
            }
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

/// The demo project alone in a folder of its own, with no lock file beside it: as a project copied
/// to a read-only share arrives.
fn demo_without_lock_file(dir: &Path) -> (PathBuf, Vec<String>) {
    let (path, codes) = demo(dir);
    for suffix in [".cerrojo", ".cerrojo-dueno"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
    (path, codes)
}

/// FIA-02 (C4-R1): in a folder it cannot write into, a command that only reads (`validar`,
/// `proyecto info`, `cantidades`) runs as it did before the lock, without one and saying so with
/// `W_SIN_CERROJO`; one that saves still fails and leaves the `.redes` as it was.
#[test]
fn a_command_that_only_reads_runs_in_a_read_only_folder() {
    let d = scratch_dir("solo-lectura");
    let (path, codes) = demo_without_lock_file(&d);
    let p = path.display().to_string();
    let before = std::fs::read(&path).unwrap();
    let locked = ReadOnlyFolder::new(&d);
    for args in [
        vec!["-p", &p, "validar"],
        vec!["-p", &p, "proyecto", "info"],
        vec!["-p", &p, "cantidades"],
    ] {
        let (code, j) = run(&args, &d);
        assert_eq!(code, 0, "{args:?}: {j}");
        let warned = j["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_SIN_CERROJO");
        assert!(
            warned,
            "{args:?} does not say it runs without the lock: {j}"
        );
    }
    let (code, j) = run(
        &observe(&path, &codes[0], false)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        &d,
    );
    drop(locked);
    assert_eq!(code, 7, "{j}");
    assert_eq!(j["diagnostics"][0]["code"], "E_IO_PERMISSION", "{j}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// The files in `dir` and its subfolders, with their bytes.
fn files_in(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_in(&path));
        } else {
            found.push((path.clone(), std::fs::read(&path).unwrap()));
        }
    }
    found.sort();
    found
}

/// DAT-05 (C4-R3): without the lock a command that writes a file does not run, even into a folder
/// it can write. A view, a CSV and an export aimed outside a read-only project folder, and a bake
/// in a project folder it can write whose lock cannot be taken (its path is a folder, as on a
/// share without locks): the bake would write the manifest and prune it unheld (D147). Each fails
/// with why the lock could not be taken, and nothing changes where it would write.
#[test]
fn a_command_that_writes_files_does_not_run_without_the_lock() {
    let d = scratch_dir("escribe-sin-cerrojo");
    let project_dir = d.join("proyecto");
    let out = d.join("salidas");
    std::fs::create_dir_all(&project_dir).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let (path, _) = demo_without_lock_file(&project_dir);
    let p = path.display().to_string();
    let before = std::fs::read(&path).unwrap();
    let at = |name: &str| out.join(name).display().to_string();
    let locked = ReadOnlyFolder::new(&project_dir);
    for args in [
        ["vista", "--salida", &at("vista.svg")].as_slice(),
        ["cantidades", "--csv", &at("cantidades.csv")].as_slice(),
        ["exportar", "geojson", "--salida", &at("red.geojson")].as_slice(),
    ] {
        let args: Vec<&str> = ["-p", &p].into_iter().chain(args.iter().copied()).collect();
        let (code, j) = run(&args, &d);
        assert_eq!(code, 7, "{args:?}: {j}");
        assert_eq!(
            j["diagnostics"][0]["code"], "E_IO_PERMISSION",
            "{args:?}: {j}"
        );
        assert!(
            files_in(&out).is_empty(),
            "{args:?} wrote {:?}",
            files_in(&out)
        );
    }
    drop(locked);
    assert_eq!(std::fs::read(&path).unwrap(), before);

    std::fs::create_dir(format!("{p}.cerrojo")).unwrap();
    let untouched = files_in(&project_dir);
    let recipe = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/blender/build_elbow.receta.json")
        .display()
        .to_string();
    let (code, j) = run(
        &[
            "-p",
            &p,
            "biblioteca",
            "hornear",
            "--receta",
            &recipe,
            "--sin-compartida",
            "--sin-blend",
            "--blender",
            "Z:/no-blender-here/blender.exe",
        ],
        &d,
    );
    assert_ne!(code, 0, "a bake without the lock ran: {j}");
    assert!(
        j["diagnostics"][0]["code"]
            .as_str()
            .unwrap()
            .starts_with("E_IO"),
        "{j}"
    );
    assert_eq!(
        files_in(&project_dir),
        untouched,
        "a bake without the lock wrote: {j}"
    );
}

/// FIA-01 (C4-R1): `-p` to a project that does not exist ends with `E_IO_NOT_FOUND` and creates
/// nothing on disk: neither its folders nor a lock file.
#[test]
fn a_project_that_does_not_exist_leaves_nothing_on_disk() {
    let d = scratch_dir("no-existe");
    let missing = d.join("no").join("hay").join("red.redes");
    let (code, j) = run(&["-p", missing.to_str().unwrap(), "proyecto", "info"], &d);
    assert_eq!(code, 7, "{j}");
    assert_eq!(j["diagnostics"][0]["code"], "E_IO_NOT_FOUND", "{j}");
    assert!(!d.join("no").exists(), "created {}", d.join("no").display());
}

/// Feature test of `un-escritor` (docs/02 §12.1, the demo `demos/un-escritor.tape`): two
/// `redes aplicar` at once on one `.redes`, and `objeto lista --estado observado` lists both
/// objects with the revision up by two (CA-01); two `biblioteca importar` at once beside it, and
/// the manifest has both pieces (CA-11).
#[test]
fn feature_un_escritor_two_writers_at_once_lose_nothing() {
    let d = scratch_dir("feature-un-escritor");
    let (path, codes) = demo(&d);
    let p = path.display().to_string();
    let before = saved(&path)["revision"].as_u64().unwrap();
    let commands = (0..2)
        .map(|i| {
            let batch = observe_batch(&d, &format!("lote-{i}.json"), &codes[i]);
            ["-p", &p, "aplicar", "--comandos", batch.to_str().unwrap()]
                .map(String::from)
                .to_vec()
        })
        .collect();
    for (code, j) in at_once(commands, &d) {
        assert_eq!(code, 0, "{j}");
    }
    let (code, listed) = run(&["-p", &p, "objeto", "lista", "--estado", "observado"], &d);
    assert_eq!(code, 0, "{listed}");
    let items = listed["data"]["items"].to_string();
    for code in &codes[..2] {
        assert!(
            items.contains(&format!("\"{code}\"")),
            "{code} not observed: {items}"
        );
    }
    assert_eq!(saved(&path)["revision"].as_u64().unwrap(), before + 2);

    let imports = ["valvula-a", "valvula-b"]
        .map(|name| {
            let glb = d.join(format!("{name}.glb"));
            std::fs::write(&glb, box_glb()).unwrap();
            [
                "biblioteca",
                "importar",
                "--glb",
                glb.to_str().unwrap(),
                "--familia",
                "agua.valvula",
                "--carpeta",
                d.to_str().unwrap(),
            ]
            .map(String::from)
            .to_vec()
        })
        .to_vec();
    for (code, j) in at_once(imports, &d) {
        assert_eq!(code, 0, "{j}");
    }
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(d.join("biblioteca.json")).unwrap()).unwrap();
    let ids: Vec<&str> = manifest["piezas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["valvula-a", "valvula-b"]);
}

/// A closed box, as a `.glb`.
fn box_glb() -> Vec<u8> {
    use redes_core::gltf::{Vertice, glb_desde_vertices};
    let v = [
        [-0.5, 0.0, -0.5],
        [0.5, 0.0, -0.5],
        [0.5, 0.0, 0.5],
        [-0.5, 0.0, 0.5],
        [-0.5, 1.0, -0.5],
        [0.5, 1.0, -0.5],
        [0.5, 1.0, 0.5],
        [-0.5, 1.0, 0.5],
    ];
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 6, 5],
        [4, 7, 6],
        [0, 4, 5],
        [0, 5, 1],
        [1, 5, 6],
        [1, 6, 2],
        [2, 6, 7],
        [2, 7, 3],
        [3, 7, 4],
        [3, 4, 0],
    ];
    let verts = faces
        .iter()
        .flatten()
        .map(|i| Vertice {
            pos: v[*i],
            normal: [0.0, 0.0, 1.0],
            color: [0.6, 0.6, 0.6],
        })
        .collect();
    glb_desde_vertices(&std::collections::BTreeMap::from([(
        "modelo".to_string(),
        verts,
    )]))
    .unwrap()
}
