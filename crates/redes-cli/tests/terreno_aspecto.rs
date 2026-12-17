//! «Paridad CLI–app», ticket 07: `redes terreno aspecto` reads the terrain's look (`vista_terreno`)
//! whole, the defaults included, with what the «Densidad» layer's legend says; with options it
//! changes only what was asked through one `aspecto_terreno` of the channel, saves only if the look
//! changed, and refuses a value outside the ranges the core sanitises a `.redes` with.
//! Runs the real binary on copies of the versioned chain demo and reads the `redes.envelope/1`; the
//! app's chip leaving the same project is `redes-app`'s `cli_equals_app.rs` (CA-16).

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Project};
use serde_json::{Value as Json, json};

const CHAIN: &str = "cadena-completa.redes";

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
        if path.is_file()
            && !file.contains(".cerrojo")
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

/// `redes -p project args…`: the exit code and the envelope; `ok:false` ⇔ exit ≠ 0 (CA-26).
fn redes(project: &Path, args: &[&str]) -> (i32, Json) {
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(project)
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_RECETAS")
        .env_remove("APPDATA")
        .env_remove("REDES_JOURNAL_USUARIO")
        .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let envelope: Json = serde_json::from_str(&stdout).unwrap_or_else(|e| {
        panic!(
            "not an envelope ({e}): {stdout:?} {}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        envelope["ok"] == true,
        code == 0,
        "ok:false ⇔ exit ≠ 0 (CA-26): {envelope}"
    );
    (code, envelope)
}

/// `terreno aspecto` with `extra`, which must come out `ok:true`.
fn aspect(project: &Path, extra: &[&str]) -> Json {
    let mut args = vec!["terreno", "aspecto"];
    args.extend_from_slice(extra);
    let (exit, env) = redes(project, &args);
    assert_eq!(exit, 0, "{args:?}: {env}");
    assert_eq!(env["command"], "terreno.aspecto", "{env}");
    env
}

fn open(project: &Path) -> Project {
    api::abrir(project).unwrap()
}

/// The look of a chain that never changed it: every default, the ramp's ends following the
/// terrain.
fn default_look() -> Json {
    json!({
        "sombreado": true,
        "luz_azimut_grados": 315.0,
        "luz_altura_grados": 45.0,
        "rampa": "hipsometrica",
        "rampa_cota_min": "auto",
        "rampa_cota_max": "auto",
        "rampa_opacidad": 1.0,
        "curvas": {"visibles": false, "intervalo_m": 1.0, "maestra_cada": 5, "rotulos": true},
        "densidad": {"visible": false, "lado_max_m": 50.0},
        "ortofoto": {"mostrar": true, "opacidad": 1.0, "sombreado": false},
        "suavizado": false,
    })
}

/// What the «Densidad» legend of the app counts: the mask the app builds over the reference
/// surface, with `max_edge_m`.
fn legend_count(p: &Project, max_edge_m: f64) -> usize {
    let origin = api::P2::new(p.origin.x, p.origin.y);
    api::terreno::calidad::SparseMask::build(
        p.terrain.as_ref().expect("the chain has a terrain"),
        origin,
        max_edge_m,
        api::terreno::calidad::SPARSE_MASK_SIDE,
    )
    .long_triangles
}

/// CA-15: without options the whole look in force comes out, the defaults included, with the
/// names of the `.redes`, with the threshold of the «Densidad» layer and the triangles over it as
/// its legend counts them; the `.redes` stays byte for byte.
#[test]
fn ca15_without_options_the_whole_look_and_the_density_legend_come_out() {
    let project = copy_the_chain("aspecto-ca15");
    let before = std::fs::read(&project).unwrap();
    let p = open(&project);
    assert_eq!(p.terrain_look, None, "the chain keeps every default");

    let env = aspect(&project, &[]);
    let data = &env["data"];
    assert_eq!(data["aspecto"], default_look(), "{env}");
    assert_eq!(data["cambiado"], false);
    assert_eq!(data["guardado"], false);
    assert_eq!(data["densidad"]["lado_max_m"], 50.0);
    let legend = legend_count(&p, 50.0);
    assert_eq!(data["densidad"]["triangulos_largos"], legend, "{env}");
    assert_eq!(std::fs::read(&project).unwrap(), before);

    // The threshold in force is the one counted, and a ramp's end the user set is a number.
    aspect(
        &project,
        &["--densidad-lado-max", "10", "--rampa-min", "-12.5"],
    );
    let env = aspect(&project, &[]);
    let data = &env["data"];
    assert_eq!(data["aspecto"]["rampa_cota_min"], -12.5, "{env}");
    assert_eq!(data["aspecto"]["rampa_cota_max"], "auto", "{env}");
    assert_eq!(data["densidad"]["lado_max_m"], 10.0);
    let legend = legend_count(&open(&project), 10.0);
    assert!(legend > 0, "the chain's terrain has triangles over 10 m");
    assert_eq!(data["densidad"]["triangulos_largos"], legend, "{env}");
}

/// CA-16 (CLI): with the contours off, `--curvas si` applies one `aspecto_terreno` whose look
/// differs from the one in force only in `curvas.visibles`; the revision goes up by one and the
/// journal gains that entry.
#[test]
fn ca16_curvas_si_applies_one_look_differing_only_in_the_contours() {
    let project = copy_the_chain("aspecto-ca16");
    let before = open(&project);
    let env = aspect(&project, &["--curvas", "si"]);
    let mut expected = default_look();
    expected["curvas"]["visibles"] = json!(true);
    assert_eq!(env["data"]["aspecto"], expected, "{env}");
    assert_eq!(env["data"]["cambiado"], true);
    assert_eq!(env["data"]["guardado"], true);

    let after = open(&project);
    assert_eq!(after.revision, before.revision + 1);
    assert_eq!(after.journal.len(), before.journal.len() + 1);
    let mut look = before.effective_terrain_look();
    look.contours.shown = true;
    assert_eq!(
        after.journal.last().unwrap().command,
        api::Comando::AspectoTerreno { aspecto: look }
    );
    assert_eq!(after.terrain_look, Some(look));
}

/// CA-17: the values in force change nothing (no revision, no journal, no write); `--dry-run`
/// gives the resulting look without saving; a value not admitted is `E_ARG_INVALID`, exit 2, with
/// the admitted range in its hint, and the `.redes` stays byte for byte.
#[test]
fn ca17_the_same_values_a_dry_run_and_a_refusal_write_nothing() {
    let project = copy_the_chain("aspecto-ca17");
    let before = std::fs::read(&project).unwrap();
    let revision = open(&project).revision;

    let env = aspect(
        &project,
        &[
            "--curvas",
            "no",
            "--rampa",
            "hipsometrica",
            "--luz-azimut",
            "315",
            "--rampa-opacidad",
            "1",
            "--rampa-max",
            "auto",
        ],
    );
    assert_eq!(env["data"]["cambiado"], false, "{env}");
    assert_eq!(env["data"]["guardado"], false);
    assert_eq!(env["project"]["revision"], revision);
    assert_eq!(std::fs::read(&project).unwrap(), before);

    let env = aspect(
        &project,
        &["--dry-run", "--curvas", "si", "--rampa", "grises"],
    );
    let mut expected = default_look();
    expected["curvas"]["visibles"] = json!(true);
    expected["rampa"] = json!("grises");
    assert_eq!(env["data"]["aspecto"], expected, "{env}");
    assert_eq!(env["data"]["dry_run"], true);
    assert_eq!(env["data"]["cambiado"], true);
    assert_eq!(env["data"]["guardado"], false);
    assert_eq!(env["project"]["revision"], revision);
    assert_eq!(std::fs::read(&project).unwrap(), before);

    for (args, hint) in [
        (vec!["--luz-altura", "NaN"], "de 5 a 90"),
        (vec!["--rampa-opacidad", "1.5"], "de 0 a 1"),
        (vec!["--ortofoto-opacidad", "-0.2"], "de 0 a 1"),
        (vec!["--curvas-intervalo", "0"], "0.1 o más"),
        (vec!["--curvas-maestra-cada", "0"], "de 1 a 100"),
        (vec!["--curvas-maestra-cada", "-3"], "de 1 a 100"),
        (vec!["--luz-azimut", "360"], "de 0 a menos de 360"),
        (vec!["--densidad-lado-max", "0"], "mayor que 0"),
        (vec!["--rampa-min", "inf"], "un número finito"),
        (vec!["--rampa", "arcoiris"], "hipsometrica, verde-ocre"),
        (vec!["--rampa-min", "bajo"], "auto"),
        (
            vec!["--rampa-min", "2500", "--rampa-max", "2400"],
            "rampa_cota_max",
        ),
        (
            vec!["--curvas", "si", "--rampa-opacidad", "1.5"],
            "de 0 a 1",
        ),
    ] {
        let mut all = vec!["terreno", "aspecto"];
        all.extend(args.iter().copied());
        let (exit, env) = redes(&project, &all);
        assert_eq!(exit, 2, "{all:?}: {env}");
        assert_eq!(env["error"]["code"], "E_ARG_INVALID", "{all:?}: {env}");
        let given = env["error"]["hint"].as_str().unwrap();
        assert!(given.contains(hint), "{all:?}: {given}");
        assert_eq!(std::fs::read(&project).unwrap(), before, "{all:?} wrote");
    }
    assert_eq!(open(&project).revision, revision);
}

/// Revisar, ronda 1, B1 (CA-15, CA-27): an azimuth a hand or another program left a hair under 0
/// (or at 360) in the `.redes` reads as 0 and does not stop a change: without options the look
/// comes out `ok:true` with the `.redes` byte for byte, and `--curvas si` applies.
#[test]
fn a_read_azimuth_a_hair_under_zero_reads_and_takes_a_change() {
    for (i, azimuth) in [-1e-14, -1e-300, 360.0].into_iter().enumerate() {
        let project = copy_the_chain(&format!("aspecto-azimut-{i}"));
        let mut saved: Json =
            serde_json::from_str(&std::fs::read_to_string(&project).unwrap()).unwrap();
        let mut look = serde_json::to_value(api::terreno::TerrainLook::default()).unwrap();
        look["luz_azimut_grados"] = json!(azimuth);
        saved["vista_terreno"] = look;
        std::fs::write(&project, serde_json::to_string_pretty(&saved).unwrap()).unwrap();
        let before = std::fs::read(&project).unwrap();

        let read = aspect(&project, &[]);
        assert_eq!(
            read["data"]["aspecto"]["luz_azimut_grados"], 0.0,
            "{azimuth}: {read}"
        );
        assert_eq!(read["data"]["cambiado"], false, "{azimuth}: {read}");
        assert_eq!(
            std::fs::read(&project).unwrap(),
            before,
            "{azimuth}: a read wrote"
        );

        let changed = aspect(&project, &["--curvas", "si"]);
        assert_eq!(changed["data"]["cambiado"], true, "{azimuth}: {changed}");
        assert_eq!(changed["data"]["aspecto"]["curvas"]["visibles"], true);
        assert_eq!(changed["data"]["aspecto"]["luz_azimut_grados"], 0.0);
        let after = open(&project).terrain_look.expect("the look saved");
        assert!(after.contours.shown, "{azimuth}");
        assert_eq!(after.light_azimuth_deg, 0.0, "{azimuth}");
    }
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

/// CA-27: without changes `terreno aspecto` reads in a folder where the lock cannot be taken,
/// saying so with `W_SIN_CERROJO` (D147); a change there is refused and writes nothing.
#[test]
fn ca27_the_look_reads_without_the_lock_and_a_change_there_writes_nothing() {
    let project = copy_the_chain("aspecto-ca27");
    let before = std::fs::read(&project).unwrap();
    let locked = ReadOnlyFolder::new(project.parent().unwrap());
    let (exit, env) = redes(&project, &["terreno", "aspecto"]);
    let (same_exit, same) = redes(&project, &["terreno", "aspecto", "--curvas", "no"]);
    let (changed_exit, changed) = redes(&project, &["terreno", "aspecto", "--curvas", "si"]);
    drop(locked);
    for (exit, env) in [(exit, &env), (same_exit, &same)] {
        assert_eq!(exit, 0, "{env}");
        let warned = env["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_SIN_CERROJO");
        assert!(warned, "{env}");
    }
    assert_eq!(env["data"]["aspecto"], default_look());
    assert_ne!(changed_exit, 0, "{changed}");
    assert_eq!(changed["ok"], false);
    assert_eq!(std::fs::read(&project).unwrap(), before);
}
