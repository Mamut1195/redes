//! «Paridad CLI–app», ticket 11: the new reading commands on a hostile project. Every one of them
//! leaves the project's folder as it found it, byte for byte, and answers without the lock in a
//! folder it cannot write into (CA-27). Foreign texts (control characters and terminal escapes, a
//! 100 000-character note, a path of another machine cited by the journal) come out as JSON
//! strings, escaped and whole, and no file they name is opened (CA-28). Hostile codes, limits and
//! files fail with their code, `ok:false` ⇔ exit ≠ 0, never with a panic (SEG).
//!
//! Runs the real binary on copies of the versioned chain demo and reads the `redes.envelope/1`.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api;
use serde_json::{Value as Json, json};

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";
const CHAIN: &str = "cadena-completa.redes";
const MANHOLE: &str = "PZ-201";
const VALVE: &str = "VL-111";
const PIPE: &str = "TB-112";
const RUST_PANIC_EXIT: i32 = 101;

/// Control characters, a terminal escape that would paint the screen red and clear it, a BOM-like
/// zero width space, quotes and a backslash: all must come out as the same text.
const HOSTILE_TEXT: &str =
    "ROJO-HOSTIL\u{1b}[31m\u{1b}[2J\u{7}\u{0}fin\r\n\t\"comillas\" \\ \u{200b}\u{feff}ñ";
const FOREIGN_PATH: &str = "C:\\otra-maquina\\entregas\\no-existe\\receta.json";
const LONG_NOTE_CHARS: usize = 100_000;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Copies the versioned chain with what it cites (terrain, catalogues, manifest and baked pieces)
/// to a scratch folder, without a lock file; returns the copied `.redes`.
fn copy_the_chain(name: &str) -> PathBuf {
    let dir = scratch_dir(name).join("proyecto");
    std::fs::create_dir_all(&dir).unwrap();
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

/// What came out of one run of the binary.
struct Run {
    exit: i32,
    envelope: Json,
    stdout: String,
    stderr: String,
}

/// `redes -p project args…` with the repo's official layer only and no user layers. Whatever
/// comes out: no panic, and an envelope says `ok:false` exactly when the exit code is not 0.
fn redes(project: &Path, args: &[&str]) -> Run {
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
    let stdout = String::from_utf8(out.stdout).expect("SEG: the envelope is UTF-8");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let exit = out.status.code().unwrap_or(-1);
    let short = |s: &str| s.chars().take(2_000).collect::<String>();
    assert_ne!(
        exit,
        RUST_PANIC_EXIT,
        "{args:?} panicked: {}",
        short(&stderr)
    );
    assert!(!stderr.contains("panicked"), "{args:?}: {}", short(&stderr));
    let envelope = if stdout.trim().is_empty() {
        Json::Null
    } else {
        serde_json::from_str(&stdout)
            .unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {}", short(&stdout)))
    };
    if let Some(ok) = envelope["ok"].as_bool() {
        assert_eq!(ok, exit == 0, "SEG: ok:false ⇔ exit ≠ 0: {args:?}");
    }
    Run {
        exit,
        envelope,
        stdout,
        stderr,
    }
}

/// A reading that must succeed: its data.
fn read(project: &Path, args: &[&str]) -> Json {
    let run = redes(project, args);
    assert_eq!(run.exit, 0, "{args:?}: {} {}", run.envelope, run.stderr);
    run.envelope["data"].clone()
}

/// Every file under the project's folder but the lock's, with its bytes: what a reading must leave
/// as it found it (the `.redes` with its revision and journal among them).
fn fingerprint(project: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, into: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, into);
            } else if !path.to_string_lossy().contains(".cerrojo") {
                into.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(project.parent().unwrap(), &mut files);
    files
}

fn saved(project: &Path) -> Json {
    serde_json::from_str(&std::fs::read_to_string(project).unwrap()).unwrap()
}

fn write_saved(project: &Path, kept: &Json) {
    std::fs::write(project, serde_json::to_string_pretty(kept).unwrap()).unwrap();
}

fn object<'a>(kept: &'a mut Json, list: &str, code: &str) -> &'a mut Json {
    kept[list]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|o| o["code"] == code)
        .unwrap_or_else(|| panic!("{code} in {list}"))
}

/// Every string in a JSON value, keys and values.
fn strings(v: &Json) -> Vec<&str> {
    match v {
        Json::String(s) => vec![s.as_str()],
        Json::Array(items) => items.iter().flat_map(strings).collect(),
        Json::Object(map) => map
            .iter()
            .flat_map(|(k, v)| std::iter::once(k.as_str()).chain(strings(v)))
            .collect(),
        _ => Vec::new(),
    }
}

/// The reading commands of this change, as CA-27 lists them, on the chain. `terreno aspecto` with
/// an option asks for the contours as they already are: no change.
fn readings(project: &Path) -> Vec<Vec<String>> {
    let look = read(project, &["terreno", "aspecto"]);
    let contours = look["aspecto"]["curvas"]["visibles"]
        .as_bool()
        .unwrap_or_else(|| panic!("aspecto.curvas.visibles: {look}"));
    let same = if contours { "si" } else { "no" };
    [
        vec!["objeto", "ver", "--codigo", VALVE],
        vec!["objeto", "ver", "--codigo", PIPE],
        vec!["objeto", "lista"],
        vec!["objeto", "lista", "--red", "agua"],
        vec!["proyecto", "historial"],
        vec!["proyecto", "historial", "--codigo", VALVE],
        vec!["terreno", "aspecto"],
        vec!["terreno", "aspecto", "--curvas", same],
        vec!["perfil", "--colector", PIPE],
        vec!["proyecto", "rescate"],
    ]
    .into_iter()
    .map(|args| args.into_iter().map(str::to_string).collect())
    .collect()
}

fn as_strs(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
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

/// CA-27: every reading of this change leaves the project's folder byte for byte (the `.redes`
/// with its revision and journal, its terrain and catalogues), and in a folder where the lock
/// cannot be taken every one answers `ok:true`, saying so with `W_SIN_CERROJO` (D147).
#[test]
fn ca27_every_reading_leaves_the_project_as_it_was() {
    let project = copy_the_chain("lectura-ca27");
    let commands = readings(&project);
    let before = fingerprint(&project);
    let revision = api::abrir(&project).unwrap().revision;
    for args in &commands {
        read(&project, &as_strs(args));
        assert_eq!(fingerprint(&project), before, "CA-27: {args:?}");
    }
    assert_eq!(api::abrir(&project).unwrap().revision, revision);

    let locked = ReadOnlyFolder::new(project.parent().unwrap());
    let runs: Vec<(Vec<String>, Run)> = commands
        .iter()
        .map(|args| (args.clone(), redes(&project, &as_strs(args))))
        .collect();
    drop(locked);
    for (args, run) in &runs {
        assert_eq!(run.exit, 0, "{args:?}: {} {}", run.envelope, run.stderr);
        assert_eq!(run.envelope["ok"], true, "{args:?}");
        let warned = run.envelope["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_SIN_CERROJO");
        assert!(warned, "CA-27, D147: {args:?} {}", run.envelope);
    }
    assert_eq!(fingerprint(&project), before, "CA-27 without the lock");
}

/// A file outside the project that exists and that no reading may open: held with no sharing
/// while it lives, so any open of it by the binary fails.
struct NotToBeRead {
    path: PathBuf,
    bytes: Vec<u8>,
    _held: std::fs::File,
}

impl NotToBeRead {
    fn new(dir: &Path) -> NotToBeRead {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join("receta.json");
        let bytes = b"{\"secreto\": \"CONTENIDO-QUE-NO-SE-LEE\"}".to_vec();
        std::fs::write(&path, &bytes).unwrap();
        let mut open = std::fs::OpenOptions::new();
        open.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            open.share_mode(0);
        }
        let held = open.open(&path).unwrap();
        NotToBeRead {
            path,
            bytes,
            _held: held,
        }
    }
}

/// The chain made hostile: a text attribute and an undeclared one of PZ-201 with control
/// characters and terminal escapes, a 100 000-character note as an attribute and as an observation
/// of PZ-201 (with its journal entry), and journal entries that cite a path of another machine and an existing file outside
/// the project.
fn hostile_chain(name: &str, cited: &Path) -> (PathBuf, String) {
    let project = copy_the_chain(name);
    let note: String = "NOTA-LARGA «nota» \u{1b}[0m "
        .chars()
        .cycle()
        .take(LONG_NOTE_CHARS)
        .collect();
    let run = redes(
        &project,
        &[
            "objeto", "observar", "--codigo", MANHOLE, "--texto", "corta",
        ],
    );
    assert_eq!(run.exit, 0, "{}", run.envelope);
    let mut kept = saved(&project);
    let manhole = object(&mut kept, "nodes", MANHOLE);
    manhole["attrs"]["material"] = json!(HOSTILE_TEXT);
    manhole["attrs"]["origen\u{1b}[1m"] = json!(HOSTILE_TEXT);
    manhole["attrs"]["nota_larga"] = json!(note);
    manhole["observaciones"][0]["texto"] = json!(note);
    let journal = kept["journal"].as_array_mut().unwrap();
    let last = journal.len() - 1;
    journal[last]["comando"]["texto"] = json!(note);
    journal[last]["usuario"] = json!(HOSTILE_TEXT);
    journal[0]["comando"]["receta"] = json!(FOREIGN_PATH);
    journal[1]["comando"]["receta"] = json!(cited.display().to_string());
    write_saved(&project, &kept);
    (project, note)
}

/// CA-28: wherever a row of the card shows the printable beginning of `whole`, in its text or its
/// value, it shows all of it: nothing cut, no character dropped; and some row shows it.
fn assert_whole(rows: &[&Json], whole: &str) {
    let head: String = whole.chars().take(10).collect();
    let mut shown = 0;
    for row in rows {
        for field in ["texto", "valor"] {
            if let Some(text) = row[field].as_str().filter(|t| t.contains(&head)) {
                assert!(
                    text.contains(whole),
                    "CA-28: {field} of {} cut to {} characters",
                    row["clave"],
                    text.chars().count()
                );
                shown += 1;
            }
        }
    }
    assert!(shown > 0, "CA-28: no row shows {head:?} whole");
}

/// CA-28: `objeto ver` and `proyecto historial` on the hostile chain give valid JSON with the
/// foreign texts escaped and whole; the paths the journal cites come out as text and neither the
/// missing one nor the existing one is opened (the existing one is held with no sharing, and its
/// content never shows); nothing panics and nothing changes.
#[test]
fn ca28_foreign_texts_come_out_escaped_and_whole_and_no_cited_file_is_opened() {
    let cited = NotToBeRead::new(&scratch_dir("lectura-ca28").join("fuera-del-proyecto"));
    let (project, note) = hostile_chain("lectura-ca28", &cited.path);
    let before = fingerprint(&project);

    let card = redes(&project, &["objeto", "ver", "--codigo", MANHOLE]);
    assert_eq!(card.exit, 0, "{} {}", card.envelope, card.stderr);
    for raw in ['\u{1b}', '\u{7}', '\u{0}', '\r'] {
        assert!(
            !card.stdout.contains(raw),
            "CA-28: {raw:?} is escaped, never written raw"
        );
    }
    let rows: Vec<&Json> = card.envelope["data"]["secciones"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["filas"].as_array().unwrap())
        .collect();
    assert_whole(&rows, HOSTILE_TEXT);
    assert_whole(&rows, &note);
    let texts = strings(&card.envelope["data"]);
    assert!(
        texts.iter().any(|t| t.contains("origen\u{1b}[1m")),
        "CA-28: the hostile key whole in the card"
    );

    let history = redes(&project, &["proyecto", "historial", "--codigo", MANHOLE]);
    assert_eq!(history.exit, 0, "{}", history.stderr);
    assert!(!history.stdout.contains('\u{1b}'), "CA-28: escaped");
    let entry = &history.envelope["data"]["entradas"][0];
    let kept_note = entry["comando"]["texto"].as_str().unwrap();
    assert_eq!(kept_note.chars().count(), LONG_NOTE_CHARS, "CA-28: whole");
    assert_eq!(kept_note, note);
    assert_eq!(entry["usuario"], HOSTILE_TEXT);

    let all = redes(&project, &["proyecto", "historial", "--limite", "1000"]);
    assert_eq!(all.exit, 0, "{}", all.stderr);
    let recipes: Vec<&str> = all.envelope["data"]["entradas"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["comando"]["receta"].as_str())
        .collect();
    assert!(recipes.contains(&FOREIGN_PATH), "CA-28: the path as text");
    let existing = cited.path.display().to_string();
    assert!(recipes.contains(&existing.as_str()), "{recipes:?}");
    for run in [&card, &history, &all] {
        assert!(
            !run.stdout.contains("CONTENIDO-QUE-NO-SE-LEE"),
            "CA-28: a cited file is never read"
        );
    }
    assert_eq!(fingerprint(&project), before, "CA-27 on the hostile chain");
    let NotToBeRead { path, bytes, _held } = cited;
    drop(_held);
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "the cited file as it was"
    );
}

/// CA-28, SEG: hostile codes. A code of 10 000 characters, codes that look like paths, carry
/// escapes or letters that only look like ASCII: `E_STATE_NOT_FOUND`, never opened as a file. A
/// code in another case finds the object, like every code of the CLI (D11); its history is the
/// inspector's under the object's own code.
#[test]
fn ca28_hostile_codes_are_not_found_and_case_does_not_matter() {
    let project = copy_the_chain("lectura-codigos");
    let before = fingerprint(&project);
    let long = "PZ-".to_string() + &"9".repeat(9_997);
    assert_eq!(long.chars().count(), 10_000);
    let win_ini = "C:\\Windows\\win.ini";
    for code in [
        long.as_str(),
        "..\\..\\..\\Windows\\win.ini",
        win_ini,
        "\u{1b}[31mPZ-201",
        "ＰＺ-201",
        "PZ-201\u{301}",
        " ",
    ] {
        let run = redes(&project, &["objeto", "ver", "--codigo", code]);
        assert_eq!(run.envelope["ok"], false, "{code:?}");
        assert_ne!(run.exit, 0);
        assert_eq!(
            run.envelope["diagnostics"][0]["code"], "E_STATE_NOT_FOUND",
            "{code:?}"
        );
        let history = read(&project, &["proyecto", "historial", "--codigo", code]);
        assert_eq!(history["total"], 0, "{code:?}");
        assert_eq!(history["codigo"], code, "the code as typed when not live");
    }
    let card = read(&project, &["objeto", "ver", "--codigo", "pz-201"]);
    assert_eq!(card["codigo"], MANHOLE);
    assert_eq!(fingerprint(&project), before, "CA-27 with hostile codes");

    let run = redes(
        &project,
        &["objeto", "observar", "--codigo", "vl-111", "--texto", "x"],
    );
    assert_eq!(run.exit, 0, "{}", run.envelope);
    let p = api::abrir(&project).unwrap();
    let inspector: Vec<u64> =
        api::inspector::object_history(&p, VALVE, api::inspector::HISTORY_ROWS)
            .into_iter()
            .map(|e| e.revision)
            .collect();
    assert!(!inspector.is_empty());
    for typed in ["vl-111", "Vl-111", VALVE] {
        let history = read(&project, &["proyecto", "historial", "--codigo", typed]);
        assert_eq!(history["codigo"], VALVE, "D11: the object's own code");
        let revisions: Vec<u64> = history["entradas"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["revision"].as_u64().unwrap())
            .collect();
        assert_eq!(revisions, inspector, "D11: {typed} lists the inspector's");
    }
}

/// SEG: hostile limits. The largest `--limite` is admitted and lists everything; one past it is a
/// usage error with its code 2, without an envelope or a panic; 0 and negatives, `E_ARG_INVALID`.
#[test]
fn seg_hostile_limits_fail_with_their_code() {
    let project = copy_the_chain("lectura-limites");
    let before = fingerprint(&project);
    let all = read(
        &project,
        &["proyecto", "historial", "--limite", &i64::MAX.to_string()],
    );
    assert_eq!(all["truncado"], false);
    assert_eq!(
        all["entradas"].as_array().unwrap().len() as u64,
        all["total"].as_u64().unwrap()
    );

    let past = redes(
        &project,
        &["proyecto", "historial", "--limite", "9223372036854775808"],
    );
    assert_eq!(past.exit, 2, "{}", past.stderr);
    for bad in ["0", "-9223372036854775808"] {
        let run = redes(&project, &["proyecto", "historial", "--limite", bad]);
        assert_eq!(run.exit, 2);
        assert_eq!(
            run.envelope["diagnostics"][0]["code"], "E_ARG_INVALID",
            "{bad}"
        );
    }
    assert_eq!(fingerprint(&project), before);
}

/// SEG, FIA: a hostile `.redes` (nested a million deep, or cut) makes every reading fail with its
/// code, without a panic and without touching it; a hostile rescue beside a sound `.redes` makes
/// `proyecto rescate` fail the same way and stays where it was.
#[test]
fn seg_hostile_files_fail_with_their_code_without_a_panic() {
    let project = copy_the_chain("lectura-archivos");
    let commands = readings(&project);
    let deep = "[".repeat(1_000_000);
    let rescue = api::ruta_de_rescate(&project);
    std::fs::write(&rescue, &deep).unwrap();
    let before = fingerprint(&project);
    let run = redes(&project, &["proyecto", "rescate"]);
    assert_eq!(run.envelope["ok"], false, "{}", run.envelope);
    assert_eq!(run.envelope["diagnostics"][0]["code"], "E_FMT_PARSE");
    assert_eq!(fingerprint(&project), before, "the rescue stays");
    std::fs::remove_file(&rescue).unwrap();

    let sound = std::fs::read_to_string(&project).unwrap();
    for hostile in [deep, sound[..sound.len() / 2].to_string()] {
        std::fs::write(&project, &hostile).unwrap();
        let before = fingerprint(&project);
        for args in &commands {
            let run = redes(&project, &as_strs(args));
            assert_ne!(run.exit, 0, "{args:?}");
            assert_eq!(run.envelope["ok"], false, "{args:?}");
            let code = run.envelope["diagnostics"][0]["code"].as_str().unwrap();
            assert!(code.starts_with("E_"), "{args:?}: {code}");
        }
        assert_eq!(
            fingerprint(&project),
            before,
            "a hostile .redes is not touched"
        );
    }
}
