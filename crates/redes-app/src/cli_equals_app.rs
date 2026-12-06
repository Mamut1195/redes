//! The window changes the project only through the session, like the CLI (F15-14c, docs/25 §1.2
//! and §3.1): the same commands leave the same project, and the reference surface and the
//! terrain's look are undone like the review (D46 P7).

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Comando, Project};
use rune::{Env, Runtime};

use crate::{State, view};

fn runtime(st: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        st,
        view,
        (1280.0, 1400.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: &str) {
    // A pause between presses: several in a row count as a multi-click.
    rt.frame(1.0);
    rt.frame(1.0 / 60.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} mounted"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The water chain with its proposed surface: a realistic project with two surfaces.
fn chain_with_two_surfaces() -> Project {
    let mut p = api::demos::cadena().unwrap();
    api::demos::add_proposed_surface(&mut p).unwrap();
    p
}

fn saved_at(p: &Project, dir: &Path) -> PathBuf {
    let path = dir.join("p.redes");
    api::guardar(p, &path).unwrap();
    path
}

/// The CLI built beside this test (`cargo test --workspace` builds it first).
fn redes_binary() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().and_then(Path::parent).unwrap();
    let bin = dir.join(format!("redes{}", std::env::consts::EXE_SUFFIX));
    assert!(
        bin.is_file(),
        "{} missing: build the CLI first (cargo build -p redes-cli; cargo test --workspace does it)",
        bin.display()
    );
    bin
}

fn redes(args: &[&str]) {
    let out = Command::new(redes_binary()).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "redes {args:?}: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// The saved document without the moments things happened, the only thing two runs may differ in.
fn without_dates(mut v: serde_json::Value) -> serde_json::Value {
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(map) => {
                map.retain(|k, _| !matches!(k.as_str(), "cuando" | "fecha_utc" | "cerrada_utc"));
                map.values_mut().for_each(strip);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut v);
    v
}

fn document(path: &Path) -> serde_json::Value {
    without_dates(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
}

fn last_commands(path: &Path, n: usize) -> Vec<Comando> {
    let p = api::abrir(path).unwrap();
    p.journal[p.journal.len() - n..]
        .iter()
        .map(|e| e.command.clone())
        .collect()
}

/// docs/25 §3.1: the review and the reference surface from the window and from the binary leave
/// the same journal and the same project, dates aside.
#[test]
fn the_cli_and_the_app_leave_the_same_project_for_the_same_commands() {
    let p = chain_with_two_surfaces();
    let code = p.nodes[0].code.clone();
    let (app_dir, cli_dir) = (tempdir("canal-app"), tempdir("canal-cli"));
    let (app_path, cli_path) = (saved_at(&p, &app_dir), saved_at(&p, &cli_dir));

    let opened = api::abrir(&app_path).unwrap();
    let mut st = State::open(opened, Some(app_path.clone()), None);
    st.sel = Some(code.clone());
    st.rebuild();
    let mut rt = runtime(st);
    rt.state.obs_texto = rune::TextEdit::new("Tapa desplazada");
    press(&mut rt, "btn-anadir-obs");
    rt.state.obs_texto = rune::TextEdit::new("Corregido");
    press(&mut rt, "btn-cerrar-obs-1");
    press(&mut rt, "btn-aprobar");
    press(&mut rt, "superficie-referencia-proyectada");
    rt.state.save();
    rt.state.finish_saving();

    let cli = cli_path.to_str().unwrap();
    redes(&[
        "-p",
        cli,
        "objeto",
        "observar",
        "--codigo",
        &code,
        "--texto",
        "Tapa desplazada",
    ]);
    redes(&[
        "-p",
        cli,
        "objeto",
        "cerrar-observacion",
        "--codigo",
        &code,
        "--id",
        "1",
        "--texto",
        "Corregido",
    ]);
    redes(&["-p", cli, "objeto", "aprobar", "--codigo", &code]);
    redes(&["-p", cli, "superficie", "referencia", "proyectada"]);

    let app_commands = last_commands(&app_path, 4);
    assert_eq!(app_commands, last_commands(&cli_path, 4));
    assert_eq!(
        app_commands[3],
        Comando::ElegirSuperficieReferencia {
            nombre: "proyectada".into()
        }
    );
    assert_eq!(document(&app_path), document(&cli_path));
    let _ = std::fs::remove_dir_all(&app_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
}

/// D46 P7, the acceptance of F15-14c: choosing the reference surface in the panel is undone and
/// redone with the bar's buttons, the journal included, and the views follow it.
#[test]
fn choosing_the_reference_surface_and_undoing_gives_it_back() {
    let p = chain_with_two_surfaces();
    let first = p.reference_surface_name().unwrap().to_string();
    let original = serde_json::to_string(&p).unwrap();
    let mut rt = runtime(State::open(p, None, None));
    let heights = rt.state.terrain_heights;

    press(&mut rt, "superficie-referencia-proyectada");
    assert_eq!(
        rt.state.project.reference_surface_name(),
        Some("proyectada")
    );
    assert!(rt.state.dirty);
    assert_eq!(
        rt.state.project.journal.last().unwrap().command,
        Comando::ElegirSuperficieReferencia {
            nombre: "proyectada".into()
        }
    );
    assert_ne!(
        rt.state.terrain_heights, heights,
        "the ramp reads the new one"
    );
    assert!(
        rt.find(&format!("superficie-referencia-{first}")).is_some(),
        "the former reference is now among the others"
    );

    press(&mut rt, "btn-deshacer");
    assert_eq!(
        rt.state.project.reference_surface_name(),
        Some(first.as_str())
    );
    assert_eq!(serde_json::to_string(&*rt.state.project).unwrap(), original);
    assert_eq!(
        rt.state.terrain_heights, heights,
        "the views follow the undo"
    );
    assert!(rt.find("superficie-referencia-proyectada").is_some());

    press(&mut rt, "btn-rehacer");
    assert_eq!(
        rt.state.project.reference_surface_name(),
        Some("proyectada")
    );
}

/// D46 P7: a change of the terrain's look is a journalled command, undone like the review.
#[test]
fn the_terrain_look_is_journalled_and_undone() {
    let p = chain_with_two_surfaces();
    let mut rt = runtime(State::open(p, None, None));
    assert_eq!(rt.state.project.terrain_look, None);
    let revision = rt.state.project.revision;

    press(&mut rt, "curvas-si");
    let look = rt.state.terrain_look;
    assert!(look.contours.shown);
    assert_eq!(rt.state.project.terrain_look, Some(look));
    assert_eq!(rt.state.project.revision, revision + 1);
    assert_eq!(
        rt.state.project.journal.last().unwrap().command,
        Comando::AspectoTerreno { aspecto: look }
    );

    press(&mut rt, "btn-deshacer");
    assert_eq!(rt.state.project.terrain_look, None);
    assert!(
        !rt.state.terrain_look.contours.shown,
        "the panel shows the look undone"
    );
    press(&mut rt, "btn-rehacer");
    assert_eq!(rt.state.terrain_look, look);
}

/// The code before its unit tests, without comments.
fn production_code(text: &str) -> String {
    let mut code = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]"
            && lines
                .peek()
                .is_some_and(|next| next.trim_start().starts_with("mod ") && next.ends_with('{'))
        {
            break;
        }
        code.push_str(line.find("//").map_or(line, |at| &line[..at]));
        code.push('\n');
    }
    code
}

/// docs/25 §1.2: the four paths the window had (a copy and `commit_edit`, the model, `make_mut`
/// on the reference surface, the look written on save) are one: `State::apply` and the session.
#[test]
fn the_window_changes_the_project_only_through_the_session() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut commits = 0;
    let mut assignments = 0;
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        // The terrain bench builds its own projects from imports (F15-14d), not the window's; this
        // file names what it forbids.
        if path.extension().is_none_or(|e| e != "rs")
            || name == "banco_terreno.rs"
            || name == "cli_equals_app.rs"
        {
            continue;
        }
        let code = production_code(&std::fs::read_to_string(&path).unwrap());
        for forbidden in [
            "make_mut(&mut self.project)",
            "make_mut(&mut s.project)",
            "commit_edit",
            "set_reference_surface(",
            "remove_surface(",
            "reglas_validacion =",
            ".terrain_look = Some",
            "History",
        ] {
            assert!(!code.contains(forbidden), "{name} uses {forbidden}");
        }
        commits += code.matches(".commit(").count();
        assignments += code.matches("self.project = ").count();
    }
    assert_eq!(
        commits, 1,
        "only the model picker journals by hand, until F15-14e"
    );
    assert_eq!(
        assignments, 1,
        "only take_session_project replaces the project"
    );
}
