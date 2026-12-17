//! «Paridad CLI–app», tickets 04 and 05: `redes objeto ver --codigo X` publishes the object's card
//! (D-0): its header, the ends of a link, the geometry, the imported data, the weight, the flume's
//! function, the attributes and what the origin did not bring (04); the drawing notes, the
//! element, the library piece, the baked piece, the breakdown, the catalogue, the sheets, the
//! provenance, the history and the survey's density (05). Each row carries the inspector's key
//! and text and, for a figure, its value, unit and source. Runs the real binary on copies of the
//! versioned chain demo and reads the `redes.envelope/1`. The texts are compared here with the
//! core's functions the inspector writes them with; the app compares them with its own card
//! (`redes-app`, `inspector/card_parity_tests.rs`).

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Project, SIN_DATO};
use serde_json::{Value as Json, json};

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";
const CHAIN: &str = "cadena-completa.redes";
const PIPE: &str = "TB-112";
const MANHOLE: &str = "PZ-201";
const FLUME: &str = "AF-001";
const TANK: &str = "TQ-002";
const DATA_SOURCE: &str = "SWMM (red.inp)";
const DENSITY_SOURCE: &str = "memoria de cálculo, tabla 3";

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

/// `redes -p project args…` without Blender nor a shared library of the user: the exit code, the
/// envelope (`Null` when nothing came out on stdout) and stderr.
fn redes(project: &Path, args: &[&str]) -> (i32, Json, String) {
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(project)
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_RECETAS")
        .env("REDES_BLENDER", NO_BLENDER)
        .env("REDES_BIBLIOTECA", dir.join("compartida-ausente"))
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

/// The card of `code`, which must come out `ok:true` with exit 0.
fn card(project: &Path, code: &str) -> Json {
    let (exit, env, err) = redes(project, &["objeto", "ver", "--codigo", code]);
    assert_eq!(exit, 0, "{env} {err}");
    assert_eq!(env["ok"], true, "{env}");
    assert_eq!(env["command"], "objeto.ver", "{env}");
    env["data"].clone()
}

/// The row keyed `key` in any section of the card.
fn row<'a>(card: &'a Json, key: &str) -> &'a Json {
    find_row(card, key).unwrap_or_else(|| panic!("row {key} in the card: {card:#}"))
}

fn find_row<'a>(card: &'a Json, key: &str) -> Option<&'a Json> {
    card["secciones"]
        .as_array()?
        .iter()
        .flat_map(|s| s["filas"].as_array().into_iter().flatten())
        .find(|r| r["clave"] == key)
}

fn section<'a>(card: &'a Json, key: &str) -> Option<&'a Json> {
    card["secciones"]
        .as_array()?
        .iter()
        .find(|s| s["clave"] == key)
}

fn text_of(card: &Json, key: &str) -> String {
    row(card, key)["texto"].as_str().unwrap().to_string()
}

/// Changes the copied `.redes` as a delivery would have brought it.
fn change(project: &Path, edit: impl FnOnce(&mut Json)) {
    let mut saved: Json = serde_json::from_str(&std::fs::read_to_string(project).unwrap()).unwrap();
    edit(&mut saved);
    std::fs::write(project, serde_json::to_string_pretty(&saved).unwrap()).unwrap();
}

fn object<'a>(saved: &'a mut Json, list: &str, code: &str) -> &'a mut Json {
    saved[list]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|o| o["code"] == code)
        .unwrap_or_else(|| panic!("{code} in {list}"))
}

fn open(project: &Path) -> Project {
    api::abrir(project).unwrap()
}

/// ING (D4): a figure carries its source and, when the row is missing, `null` and «—»; a value
/// is a number only with its unit or dimensionless, never a figure without where it comes from.
fn assert_every_figure_sourced(card: &Json) {
    for s in card["secciones"].as_array().unwrap() {
        for r in s["filas"].as_array().unwrap() {
            let what = format!("{} in {}", r["clave"], s["clave"]);
            assert!(r["texto"].is_string(), "{what}: {r}");
            match &r["valor"] {
                Json::Null => assert!(
                    r["texto"].as_str().unwrap().contains(SIN_DATO),
                    "{what}: a missing value reads «—»: {r}"
                ),
                Json::Number(_) => {
                    assert!(
                        r["fuente"].as_str().is_some_and(|f| !f.trim().is_empty()),
                        "{what}: a figure without source: {r}"
                    );
                    assert!(
                        r["unidad"].is_string() || r["unidad"].is_null(),
                        "{what}: {r}"
                    );
                }
                Json::String(_) => {}
                other => panic!("{what}: valor {other}"),
            }
        }
    }
}

/// CA-01, CA-27: the header of TB-112 names its kind, family, subtype, state and network, and its
/// ends as the inspector's «Desde» and «Hasta»; reading leaves the `.redes` as it was.
#[test]
fn ca01_the_card_of_a_pipe_names_its_ends() {
    let project = copy_the_chain("objeto-ver-ca01");
    let before = std::fs::read(&project).unwrap();
    let p = open(&project);
    let l = p.link_by_code(PIPE).unwrap();
    let from = p.node(l.from).unwrap().code.clone();
    let to = p.node(l.to).unwrap().code.clone();

    let c = card(&project, PIPE);
    assert_eq!(c["codigo"], PIPE);
    assert_eq!(c["tipo"], "tramo");
    assert_eq!(c["familia"], l.family.as_str());
    assert_eq!(c["subtipo"], l.ty.as_str());
    assert_eq!(c["estado"], l.estado.key());
    assert_eq!(
        c["red"],
        api::escena::NetworkLayer::of(&l.family).key(),
        "the network of the app's tree"
    );
    assert_eq!(c["desde"], from.as_str());
    assert_eq!(c["hasta"], to.as_str());
    assert_eq!(text_of(&c, "inspector-desde"), from);
    assert_eq!(text_of(&c, "inspector-hasta"), to);
    assert_ne!(from, to);
    assert_eq!(std::fs::read(&project).unwrap(), before, "CA-27");

    let n = card(&project, MANHOLE);
    assert_eq!(n["tipo"], "nodo");
    assert!(n.get("desde").is_none() && n.get("hasta").is_none(), "{n}");
}

/// CA-02: the pipe's DN, path heights, lengths with their source, height reference and own
/// fields, with the inspector's texts; a pipe without a declared DN gives `null` and «—».
#[test]
fn ca02_the_pipe_geometry_with_its_figures_and_sources() {
    let project = copy_the_chain("objeto-ver-ca02");
    let p = open(&project);
    let l = p.link_by_code(PIPE).unwrap();
    let c = card(&project, PIPE);
    let dn = row(&c, "inspector-dn");
    assert_eq!(dn["texto"], format!("DN {}", l.dn().unwrap()));
    assert_eq!(dn["valor"], json!(f64::from(l.dn().unwrap())));
    assert_eq!(dn["unidad"], "mm");
    let (start, end) = l.cotas_trazado().unwrap();
    assert_eq!(
        text_of(&c, "inspector-cota-inicial"),
        api::inspector::elevation(start)
    );
    assert_eq!(
        text_of(&c, "inspector-cota-final"),
        api::inspector::elevation(end)
    );
    assert_eq!(row(&c, "inspector-cota-final")["unidad"], "m");
    for r in api::inspector::link_lengths(&p, l) {
        let card_row = row(&c, &format!("longitud-{}", r.key));
        assert_eq!(card_row["texto"], r.value_text(), "{}", r.key);
        assert_eq!(card_row["etiqueta"], r.label.as_str());
        assert_eq!(card_row["fuente"], json!(r.source), "{}", r.key);
    }
    let plan = row(&c, "longitud-longitud_planta");
    assert_eq!(
        plan["valor"],
        json!(format!("{:.2}", l.length_2d()).parse::<f64>().unwrap())
    );
    assert_eq!(plan["unidad"], "m");
    assert!(text_of(&c, "inspector-longitud-nota").contains("sin factor de escala"));
    let reference = row(&c, "tramo-referencia_z");
    let declared = l.height_reference.as_ref().unwrap();
    assert_eq!(reference["texto"], declared.value.key());
    assert_eq!(reference["fuente"], declared.source.as_str());
    for r in api::inspector::link_fields(&p, l) {
        assert_eq!(text_of(&c, &format!("tramo-{}", r.key)), r.value_text());
    }
    assert_eq!(
        row(&c, "tramo-vertices")["valor"].as_f64(),
        Some(l.path.len() as f64)
    );
    assert_every_figure_sourced(&c);

    change(&project, |saved| {
        let pipe = object(saved, "links", PIPE);
        pipe["sin_dato"] = json!(["diametro_nominal"]);
    });
    let c = card(&project, PIPE);
    let dn = row(&c, "inspector-dn");
    assert_eq!(dn["valor"], Json::Null, "{dn}");
    assert_eq!(dn["texto"], SIN_DATO);
    assert_every_figure_sourced(&c);
}

/// CA-03: a manhole's east and north, its latitude and longitude on the project's datum, its
/// elevations, its measures with their source and its inner diameter; a project whose CRS gives
/// no latitude and longitude has no such rows.
#[test]
fn ca03_the_manhole_geometry_and_no_latitude_without_a_crs() {
    let project = copy_the_chain("objeto-ver-ca03");
    let p = open(&project);
    let n = p.node_by_code(MANHOLE).unwrap();
    let c = card(&project, MANHOLE);
    let east = row(&c, "inspector-este");
    assert_eq!(east["texto"], format!("{:.3} m", n.pos.x));
    assert_eq!(east["unidad"], "m");
    assert_eq!(text_of(&c, "inspector-norte"), format!("{:.3} m", n.pos.y));
    let (lat, lon, datum) = api::crs::latitude_longitude(&p.crs, n.pos.x, n.pos.y).unwrap();
    let latitude = row(&c, "inspector-latitud");
    assert_eq!(latitude["texto"], format!("{lat:.7} °"));
    assert_eq!(latitude["etiqueta"], format!("Latitud ({datum})"));
    assert_eq!(latitude["unidad"], "°");
    assert!(latitude["fuente"].as_str().unwrap().contains(&datum));
    assert_eq!(text_of(&c, "inspector-longitud"), format!("{lon:.7} °"));
    let elevation = |z: Option<f64>| z.map_or(SIN_DATO.to_string(), api::inspector::elevation);
    assert_eq!(
        text_of(&c, "inspector-cota-terreno"),
        elevation(n.cota_terreno())
    );
    assert_eq!(text_of(&c, "inspector-cota-tapa"), elevation(n.cota_tapa()));
    assert_eq!(
        text_of(&c, "inspector-cota-solera"),
        elevation(n.cota_solera())
    );
    let height = row(&c, "inspector-medida-altura");
    assert_eq!(
        height["fuente"],
        api::inspector::FROM_DESIGN_ELEVATIONS,
        "{height}"
    );
    let piece_box = row(&c, "inspector-medida-caja_pieza");
    assert_eq!(piece_box["fuente"], api::inspector::FROM_PIECE_MESH);
    assert_eq!(piece_box["unidad"], "m");
    let inner = row(&c, "inspector-diametro-interior");
    assert_eq!(
        inner["texto"],
        n.inner_diameter_m()
            .map_or(SIN_DATO.to_string(), |d| format!("{d:.2} m"))
    );
    assert_every_figure_sourced(&c);

    change(&project, |saved| saved["crs"] = json!(""));
    let c = card(&project, MANHOLE);
    assert!(find_row(&c, "inspector-latitud").is_none(), "never guessed");
    assert!(find_row(&c, "inspector-longitud").is_none());
    assert!(find_row(&c, "inspector-este").is_some());
}

/// CA-08: imported data with value, unit and source; the weight with its density and source, or
/// `null` and why; the attributes «N de M declarados», the declared first with their source and
/// the others `null` and «—»; what the origin did not bring; a flume without `funcion` says «—».
#[test]
fn ca08_data_weight_attributes_and_what_the_origin_did_not_bring() {
    let project = copy_the_chain("objeto-ver-ca08");
    let datum = |valor: f64, unidad: &str, fuente: &str| json!({ "valor": valor, "unidad": unidad, "fuente": fuente });
    change(&project, |saved| {
        let flume = object(saved, "nodes", FLUME);
        flume["datos"] = json!({
            "volumen_m3": datum(12.5, "m3", DATA_SOURCE),
            "densidad": datum(2.4, "t/m3", DENSITY_SOURCE),
            "caudal_diseno": datum(12.0, "L/s", DATA_SOURCE),
        });
        flume["attrs"].as_object_mut().unwrap().remove("funcion");
        flume["sin_dato"] = json!(["cota_tapa"]);
        let tank = object(saved, "nodes", TANK);
        tank["datos"] = json!({ "volumen_m3": datum(80.0, "m3", DATA_SOURCE) });
    });
    let p = open(&project);
    let n = p.node_by_code(FLUME).unwrap();
    let c = card(&project, FLUME);

    let flow = row(&c, "dato-caudal_diseno");
    assert_eq!(flow["texto"], "12 L/s");
    assert_eq!(flow["valor"], json!(12.0));
    assert_eq!(flow["unidad"], "L/s");
    assert_eq!(flow["fuente"], DATA_SOURCE);

    let weight = row(&c, "inspector-peso");
    assert_eq!(
        weight["texto"].as_str(),
        api::inspector::node_weight_text(n).as_deref()
    );
    assert_eq!(weight["valor"], json!(30.0), "12.5 m3 × 2.4 t/m3");
    assert_eq!(weight["unidad"], "t");
    assert_eq!(weight["fuente"], DENSITY_SOURCE);
    assert!(weight["texto"].as_str().unwrap().contains("2.40 t/m³"));

    let function = row(&c, "aforador-funcion");
    assert_eq!(function["texto"], SIN_DATO);
    assert_eq!(function["valor"], Json::Null);

    let attributes = api::inspector::node_attributes(&p, n);
    let declared = attributes.iter().filter(|r| r.value.is_some()).count();
    assert!(
        declared > 0 && declared < attributes.len(),
        "{attributes:?}"
    );
    let summary = format!("Atributos ({declared} de {} declarados)", attributes.len());
    assert_eq!(text_of(&c, "inspector-atributos"), summary);
    let listed: Vec<&Json> = section(&c, "atributos").unwrap()["filas"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["clave"].as_str().unwrap().starts_with("attr-"))
        .collect();
    assert_eq!(listed.len(), attributes.len());
    for (card_row, r) in listed.iter().zip(&attributes) {
        assert_eq!(
            card_row["clave"],
            format!("attr-{}", r.key),
            "declared first"
        );
        assert_eq!(card_row["texto"], r.value_text());
        assert_eq!(card_row["fuente"], json!(r.source));
        if r.value.is_none() {
            assert_eq!(card_row["valor"], Json::Null);
        }
    }
    assert_eq!(
        text_of(&c, "procedencia-sin-dato"),
        "Sin dato en el origen: cota_tapa"
    );
    assert_eq!(text_of(&c, "inspector-cota-tapa"), SIN_DATO);
    assert_every_figure_sourced(&c);

    let tank = card(&project, TANK);
    let weight = row(&tank, "inspector-peso");
    assert_eq!(weight["valor"], Json::Null);
    assert!(
        weight["texto"]
            .as_str()
            .unwrap()
            .contains(api::cantidades::NO_DECLARED_DENSITY),
        "{weight}"
    );
    assert!(find_row(&tank, "aforador-funcion").is_none(), "not a flume");
    assert_every_figure_sourced(&tank);

    let untouched = card(&project, MANHOLE);
    assert!(section(&untouched, "datos_importados").is_none());
    assert!(find_row(&untouched, "inspector-peso").is_none());
    assert!(find_row(&untouched, "procedencia-sin-dato").is_none());
}

/// CA-11: an unknown code fails with `E_STATE_NOT_FOUND`, exit 4 and a hint naming `objeto
/// lista`; without `--codigo` the command does not run (exit 2); neither touches the `.redes`.
#[test]
fn ca11_an_unknown_code_or_none_changes_nothing() {
    let project = copy_the_chain("objeto-ver-ca11");
    let before = std::fs::read(&project).unwrap();
    let (exit, env, _) = redes(&project, &["objeto", "ver", "--codigo", "NO-EXISTE"]);
    assert_eq!(exit, 4, "{env}");
    assert_eq!(env["ok"], false);
    assert_eq!(env["command"], "objeto.ver");
    let d = &env["diagnostics"][0];
    assert_eq!(d["code"], "E_STATE_NOT_FOUND", "{env}");
    assert!(
        d["hint"].as_str().unwrap().contains("objeto lista"),
        "{env}"
    );
    assert!(
        d["message"].as_str().unwrap().contains("NO-EXISTE"),
        "{env}"
    );

    let (exit, env, err) = redes(&project, &["objeto", "ver"]);
    assert_eq!(exit, 2, "{env} {err}");
    assert_ne!(env["ok"], true, "{env}");
    assert!(err.contains("--codigo"), "{err}");
    assert_eq!(std::fs::read(&project).unwrap(), before);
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

/// CA-27: reading the card keeps the `.redes`, its revision and journal, and in a folder where the
/// lock cannot be taken it still answers, saying so with `W_SIN_CERROJO` (D147).
#[test]
fn ca27_the_card_reads_without_the_lock_and_writes_nothing() {
    let project = copy_the_chain("objeto-ver-ca27");
    let before = std::fs::read(&project).unwrap();
    let revision = open(&project).revision;
    let locked = ReadOnlyFolder::new(project.parent().unwrap());
    let (exit, env, err) = redes(&project, &["objeto", "ver", "--codigo", PIPE]);
    drop(locked);
    assert_eq!(exit, 0, "{env} {err}");
    let warned = env["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "W_SIN_CERROJO");
    assert!(warned, "{env}");
    // Revisar, ronda 1, observación 1: the hint lists the readings, this one among them.
    let hint = env["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == "W_SIN_CERROJO")
        .and_then(|w| w["hint"].as_str())
        .unwrap_or_default();
    assert!(hint.contains("objeto ver"), "{hint}");
    assert!(env["data"]["desde"].is_string(), "{env}");
    assert_eq!(std::fs::read(&project).unwrap(), before);
    assert_eq!(open(&project).revision, revision);
}

const FLANGED_VALVE: &str = "oficial/valvulas/valvula-bridada@1.0";
const FITTING: &str = "AX-001";

/// A copy of the chain with VL-111 pinned to the official flanged valve by the real binary, with
/// the repo's official layer only (as `vista_de_cerca.rs`).
fn chain_with_the_flanged_valve(name: &str) -> PathBuf {
    let project = copy_the_chain(name);
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(&project)
        .args(["biblioteca", "fijar", "--elemento", FLANGED_VALVE])
        .args(["--codigo", "VL-111"])
        .current_dir(dir)
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
        .env_remove("APPDATA")
        .output()
        .expect("runs the binary");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    project
}

fn rows_of(card: &Json, section_key: &str) -> Vec<Json> {
    section(card, section_key)
        .and_then(|s| s["filas"].as_array().cloned())
        .unwrap_or_default()
}

fn texts_of(card: &Json, section_key: &str) -> Vec<String> {
    rows_of(card, section_key)
        .iter()
        .map(|r| r["texto"].as_str().unwrap().to_string())
        .collect()
}

/// CA-04 (D149): VL-111 pinned says its mouths go on the axis of TB-111 and TB-112 and gives the
/// discrepancy of its support with its figure in m, reported and not corrected; VL-110, with no
/// element, the notes of its fallback piece; none of VL-111's speaks of the fallback.
#[test]
fn ca04_the_drawing_notes_of_a_pinned_valve_and_of_its_fallback() {
    let project = chain_with_the_flanged_valve("objeto-ver-ca04");
    let before = std::fs::read(&project).unwrap();
    let p = open(&project);
    let rules = p.reglas_validacion.clone().unwrap_or_default();
    let notes = |code: &str| -> Vec<String> {
        let n = p.node_by_code(code).unwrap();
        api::escena::drawing_notes(&p, n, &rules)
            .iter()
            .map(|note| api::inspector::drawing_note_line(note))
            .collect()
    };

    let c = card(&project, "VL-111");
    let shown = texts_of(&c, "dibujo");
    assert_eq!(shown, notes("VL-111"), "the inspector's notes, in order");
    assert!(
        shown
            .iter()
            .any(|n| n.contains("bocas en el eje dibujado de TB-111 y TB-112")),
        "{shown:?}"
    );
    assert!(
        !shown
            .iter()
            .any(|n| n.contains("centrado en el eje dibujado de los tramos conectados")),
        "{shown:?}"
    );
    let discrepancy = rows_of(&c, "dibujo")
        .into_iter()
        .find(|r| {
            r["texto"]
                .as_str()
                .unwrap()
                .contains("discrepancia del apoyo")
        })
        .unwrap_or_else(|| panic!("the support's discrepancy: {shown:?}"));
    let offset = discrepancy["valor"].as_f64().expect("its figure");
    assert!((offset.abs() - 0.5).abs() < 1e-9, "{discrepancy}");
    let text = discrepancy["texto"].as_str().unwrap();
    assert!(text.contains(&format!("{:.3} m", offset.abs())), "{text}");
    let lower = text.contains("más abajo");
    assert_eq!(offset < 0.0, lower, "its sign says where: {discrepancy}");
    assert_eq!(discrepancy["unidad"], "m");
    assert!(text.contains("no se corrige"), "{text}");
    assert_eq!(
        discrepancy["fuente"],
        redes_core::validar::SUPPORT_DISCREPANCY_SOURCE
    );
    let n = p.node_by_code("VL-111").unwrap();
    assert_eq!(
        redes_core::validar::support_discrepancy(&p, n, &rules),
        Some(offset),
        "the same figure `validar` judges"
    );
    assert_every_figure_sourced(&c);

    assert_eq!(
        std::fs::read(&project).unwrap(),
        before,
        "D149: nothing corrected"
    );

    // VL-110, without an element and drawn with its fallback piece (its baked piece taken away).
    change(&project, |saved| {
        object(saved, "nodes", "VL-110")["modelo"] = Json::Null
    });
    let p = open(&project);
    let n = p.node_by_code("VL-110").unwrap();
    let expected: Vec<String> = api::escena::fallback_drawing_notes(&p, n)
        .iter()
        .map(|note| api::inspector::drawing_note_line(note))
        .collect();
    assert!(
        expected
            .iter()
            .any(|n| n.contains("centrado en el eje dibujado de los tramos conectados")),
        "{expected:?}"
    );
    assert_eq!(texts_of(&card(&project, "VL-110"), "dibujo"), expected);
}

/// CA-05: VL-111's element with its reference, name, licence and source; one the project does not
/// hold, `encontrado:false` with what was asked; a node without one, `null`; a link, none.
#[test]
fn ca05_the_element_found_not_found_or_none() {
    let project = chain_with_the_flanged_valve("objeto-ver-ca05");
    let p = open(&project);
    let n = p.node_by_code("VL-111").unwrap();
    let (reference, pinned) = api::biblioteca::pinned_element_of(&p, n).unwrap();
    let c = card(&project, "VL-111");
    let element = &c["elemento"];
    assert_eq!(element["encontrado"], true, "{element}");
    assert_eq!(element["referencia"], reference);
    assert!(reference.contains("valvula-bridada"), "{reference}");
    assert_eq!(element["nombre"], pinned.name.as_str());
    assert_eq!(element["licencia"], pinned.licence.as_str());
    assert_eq!(
        element["fuente"],
        n.elemento.as_ref().unwrap().source.as_str()
    );
    assert_eq!(
        text_of(&c, "elemento-referencia"),
        format!("{reference} · {} · {}", pinned.name, pinned.licence)
    );
    assert!(text_of(&c, "elemento-fuente").starts_with("fuente: "));

    let asked = "oficial/valvulas/no-existe@1.0";
    change(&project, |saved| {
        object(saved, "nodes", "VL-110")["elemento"] =
            json!({ "pedida": asked, "fuente": "Civil 3D, parte VL-110" });
    });
    let c = card(&project, "VL-110");
    assert_eq!(
        c["elemento"],
        json!({ "encontrado": false, "pedido": asked, "fuente": "Civil 3D, parte VL-110" })
    );
    assert_eq!(
        text_of(&c, "elemento-no-encontrado"),
        format!("elemento no encontrado: {asked}")
    );
    assert_eq!(
        text_of(&c, "elemento-fuente"),
        "fuente: Civil 3D, parte VL-110"
    );

    let none = card(&project, MANHOLE);
    assert_eq!(none["elemento"], Json::Null, "{none}");
    assert!(none.get("elemento").is_some(), "a node always says it");
    assert_eq!(
        text_of(&none, "elemento-ninguno"),
        api::inspector::NO_ELEMENT
    );
    let pipe = card(&project, PIPE);
    assert!(pipe.get("elemento").is_none(), "a link has no element");
}

/// The rows `cantidades --grupo despiece` gives the object `code`.
fn bill_rows(project: &Path, code: &str) -> Vec<Json> {
    let (exit, env, err) = redes(project, &["cantidades", "--grupo", "despiece"]);
    assert_eq!(exit, 0, "{env} {err}");
    env["data"]["objetos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["codigo"] == code)
        .map(|o| o["filas"].as_array().unwrap().clone())
        .unwrap_or_default()
}

/// CA-06: on the baked chain, the fitting's model with its library and key, each value of its
/// baked piece with its source, and its breakdown, the same as `cantidades --grupo despiece`;
/// a flume's breakdown with its weight.
#[test]
fn ca06_the_piece_its_library_and_its_breakdown() {
    let project = copy_the_chain("objeto-ver-ca06");
    let p = open(&project);
    let library =
        api::biblioteca::Biblioteca::cargar(&project.with_file_name("biblioteca.json")).unwrap();
    let n = p.node_by_code(FITTING).unwrap();
    let modelo = n.modelo.as_deref().expect("the baked chain");
    let piece = library.piezas.iter().find(|x| x.id == modelo).unwrap();
    let c = card(&project, FITTING);

    let shelf = row(&c, "pieza-biblioteca");
    assert_eq!(shelf["valor"], modelo, "the model behind the line");
    assert_eq!(
        shelf["texto"].as_str(),
        api::biblioteca::piece_library_line(piece).as_deref()
    );
    assert!(
        shelf["texto"].as_str().unwrap().starts_with("biblioteca "),
        "{shelf}"
    );

    let (source, values) = api::inspector::piece_lines(piece).expect("read from the catalogue");
    let expected: Vec<String> = values
        .iter()
        .map(|l| l.text.clone())
        .chain(
            api::inspector::adaptable_lines(piece)
                .into_iter()
                .map(|l| l.text),
        )
        .chain([api::inspector::piece_source_line(&source)])
        .collect();
    assert_eq!(texts_of(&c, "pieza_horneada"), expected);
    assert_eq!(row(&c, "pieza-valor-0")["texto"], values[0].text.as_str());

    for code in [FITTING, FLUME] {
        let c = card(&project, code);
        let bill = bill_rows(&project, code);
        assert!(!bill.is_empty(), "{code} has a breakdown");
        for line in &bill {
            let name = line["componente"].as_str().unwrap();
            let shown = row(&c, &format!("despiece-{name}"));
            assert_eq!(shown["valor"], line["cantidad"], "{code} {name}");
            if line["cantidad"].is_null() {
                assert_eq!(
                    shown["unidad"],
                    Json::Null,
                    "no figure, no unit: {code} {name}"
                );
                assert_eq!(shown["fuente"], line["motivo"], "{code} {name}");
            } else {
                assert_eq!(shown["unidad"], line["unidad"], "{code} {name}");
                assert_eq!(shown["fuente"], line["fuente"], "{code} {name}");
            }
            match line["peso"]["peso_t"].as_f64() {
                Some(t) => {
                    let weight = row(&c, &format!("despiece-peso-{name}"));
                    assert_eq!(weight["valor"].as_f64(), Some(t), "{code} {name}");
                    assert_eq!(weight["unidad"], "t");
                }
                None if !line["peso"].is_null() => {
                    let weight = row(&c, &format!("despiece-peso-{name}"));
                    assert_eq!(weight["valor"], Json::Null);
                    assert_eq!(weight["fuente"], line["peso"]["motivo"]);
                }
                None => assert!(find_row(&c, &format!("despiece-peso-{name}")).is_none()),
            }
        }
        let card_lines = rows_of(&c, "despiece")
            .iter()
            .filter(|r| !r["clave"].as_str().unwrap().starts_with("despiece-peso-"))
            .count();
        assert_eq!(card_lines, bill.len(), "{code}: one row per component");
        assert_every_figure_sourced(&c);
    }
    let weighed = rows_of(&card(&project, FLUME), "despiece")
        .iter()
        .any(|r| r["clave"].as_str().unwrap().starts_with("despiece-peso-"));
    assert!(weighed, "the flume's breakdown carries its weight lines");
}

/// CA-07: with the PVC catalogue the chain imported for water, a covered fitting says the
/// catalogue and the level it was assigned at, and one the catalogue does not cover «sin
/// catálogo» and why; without catalogues in the project the section is not there.
#[test]
fn ca07_the_catalogue_of_a_fitting_or_why_none() {
    let project = copy_the_chain("objeto-ver-ca07");
    let p = open(&project);
    assert!(!p.catalogos.is_empty(), "the chain imported its catalogue");
    let n = p.node_by_code(FITTING).unwrap();
    let assigned = api::catalogo::catalogue_of_node(&p, n).expect("AX-001 is covered");
    let c = card(&project, FITTING);
    assert_eq!(
        text_of(&c, "catalogo-titulo"),
        api::inspector::catalogue_title_line(assigned)
    );
    assert_eq!(text_of(&c, "catalogo-nivel"), assigned.asignacion.label());

    change(&project, |saved| {
        object(saved, "nodes", "AX-003")["attrs"]
            .as_object_mut()
            .unwrap()
            .remove("material");
    });
    let p = open(&project);
    let why = api::catalogo::catalogue_of_node(&p, p.node_by_code("AX-003").unwrap())
        .expect_err("not covered");
    let c = card(&project, "AX-003");
    assert!(find_row(&c, "catalogo-titulo").is_none());
    assert_eq!(
        text_of(&c, "catalogo-nivel"),
        api::inspector::no_catalogue_line(&why)
    );
    assert!(text_of(&c, "catalogo-nivel").starts_with("sin catálogo: "));
    assert!(
        section(&card(&project, MANHOLE), "catalogo").is_none(),
        "not a fitting"
    );
    assert!(
        section(&card(&project, PIPE), "catalogo").is_some(),
        "a pipe"
    );

    change(&project, |saved| saved["catalogos"] = json!([]));
    assert!(section(&card(&project, FITTING), "catalogo").is_none());
    assert!(section(&card(&project, PIPE), "catalogo").is_none());
}

/// CA-09: the family sheet and its topic sheets, path and status as `redes ficha` finds them, by
/// default or with `--fichas`; the provenance of the project and the object's history as the
/// inspector lists them.
#[test]
fn ca09_sheets_provenance_and_history() {
    let project = chain_with_the_flanged_valve("objeto-ver-ca09");
    let p = open(&project);
    let n = p.node_by_code(MANHOLE).unwrap();
    let (exit, sheet, err) = redes(&project, &["ficha", &n.family, &n.ty]);
    assert_eq!(exit, 0, "{sheet} {err}");
    let found = &sheet["data"]["ficha"];
    let c = card(&project, MANHOLE);
    let own = row(&c, "ficha-archivo");
    assert_eq!(
        own["texto"],
        format!(
            "{} · {}",
            found["archivo"].as_str().unwrap(),
            sheet["data"]["estado"].as_str().unwrap()
        )
    );
    assert_eq!(own["valor"], found["ruta"]);
    let sheets_dir = repo().join(api::familias::SHEETS_DIR);
    let declared: Vec<&str> = n.attrs.keys().map(String::as_str).collect();
    let topics = api::familias::topic_sheets(Some(&sheets_dir), &n.family, &declared);
    for topic in &topics {
        let shown = row(&c, &format!("ficha-tema-{}", topic.file));
        assert_eq!(
            shown["texto"],
            api::familias::SheetLine::Found(topic.clone()).text()
        );
    }
    assert_eq!(rows_of(&c, "fichas").len(), 1 + topics.len());
    // TB-112, declaring its joint, opens the topic sheet of the joints.
    change(&project, |saved| {
        object(saved, "links", PIPE)["attrs"]["tipo_junta"] = json!("espiga_campana");
    });
    let with_joint = open(&project);
    let l = with_joint.link_by_code(PIPE).unwrap();
    let declared: Vec<&str> = l.attrs.keys().map(String::as_str).collect();
    let topics = api::familias::topic_sheets(Some(&sheets_dir), &l.family, &declared);
    assert!(!topics.is_empty(), "{declared:?}");
    let pipe = card(&project, PIPE);
    for topic in &topics {
        let shown = row(&pipe, &format!("ficha-tema-{}", topic.file));
        assert_eq!(
            shown["texto"],
            api::familias::SheetLine::Found(topic.clone()).text()
        );
        let path = shown["valor"].as_str().unwrap();
        assert!(
            Path::new(path).ends_with(&topic.file) && Path::new(path).is_file(),
            "{shown}"
        );
    }

    let dir = sheets_dir.display().to_string();
    let (_, given, _) = redes(
        &project,
        &["objeto", "ver", "--codigo", MANHOLE, "--fichas", &dir],
    );
    assert_eq!(
        given["data"]["secciones"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["clave"] == "fichas")
            .unwrap()["filas"][0]["texto"],
        own["texto"]
    );
    let missing_dir = project.with_file_name("sin-fichas").display().to_string();
    let (exit, missing, _) = redes(
        &project,
        &[
            "objeto",
            "ver",
            "--codigo",
            MANHOLE,
            "--fichas",
            &missing_dir,
        ],
    );
    assert_eq!(exit, 0, "{missing}");
    let line = missing["data"]["secciones"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["clave"] == "fichas")
        .unwrap()["filas"][0]["texto"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(line.starts_with(api::familias::NO_SHEET), "{line}");

    let provenance: Vec<String> = p
        .fuentes
        .iter()
        .map(api::inspector::delivery_line)
        .collect();
    let shown: Vec<String> = rows_of(&c, "procedencia")
        .iter()
        .filter(|r| r["clave"] != "procedencia-sin-dato")
        .map(|r| r["texto"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(shown, provenance);
    assert_eq!(text_of(&c, "procedencia-0"), provenance[0]);

    let history: Vec<(String, String)> =
        api::inspector::object_history(&p, "VL-111", api::inspector::HISTORY_ROWS)
            .into_iter()
            .map(|e| {
                (
                    format!("historial-{}", e.revision),
                    api::inspector::history_line(e),
                )
            })
            .collect();
    assert!(
        !history.is_empty(),
        "the pinning is a review change of VL-111"
    );
    assert!(history[0].1.starts_with("Elemento fijado"), "{history:?}");
    let shown: Vec<(String, String)> = rows_of(&card(&project, "VL-111"), "historial")
        .iter()
        .map(|r| {
            (
                r["clave"].as_str().unwrap().to_string(),
                r["texto"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(shown, history);
    let quiet = rows_of(&c, "historial");
    if api::inspector::object_history(&p, MANHOLE, 1).is_empty() {
        assert_eq!(quiet.len(), 1);
        assert_eq!(quiet[0]["clave"], "historial-ninguno");
        assert_eq!(quiet[0]["texto"], api::inspector::NO_HISTORY);
    }
}

/// CA-10: the chain's terrain gives the survey's density at a node in pts/ha with the longest
/// side of the look in force, named in its source; off the surface, `null` and «—».
#[test]
fn ca10_the_density_with_the_side_in_force_and_off_the_surface() {
    let project = copy_the_chain("objeto-ver-ca10");
    let side = 10.0;
    change(&project, |saved| {
        let mut look = api::terreno::TerrainLook::default();
        look.density.max_edge_m = side;
        saved["vista_terreno"] = serde_json::to_value(look).unwrap();
    });
    let p = open(&project);
    let terrain = p.terrain.as_ref().expect("the chain carries its terrain");
    let n = p.node_by_code(MANHOLE).unwrap();
    let expected = redes_core::terrain_quality::survey_density_at(terrain, p.origin, side, n.pos);
    let c = card(&project, MANHOLE);
    let density = row(&c, "inspector-densidad");
    assert_eq!(
        density["texto"],
        api::inspector::survey_density_text(expected)
    );
    let shown = expected.expect("PZ-201 is on the surface");
    assert_eq!(density["valor"].as_f64(), Some(shown.round()));
    assert_eq!(density["unidad"], "pts/ha");
    assert!(
        density["fuente"]
            .as_str()
            .unwrap()
            .contains(&format!("lado máximo {side} m")),
        "{density}"
    );
    assert_eq!(density["etiqueta"], "densidad levantamiento");

    change(&project, |saved| {
        let far = object(saved, "nodes", MANHOLE);
        far["pos"]["x"] = json!(100_000.0);
        far["pos"]["y"] = json!(1_000_000.0);
    });
    let off = card(&project, MANHOLE);
    let density = row(&off, "inspector-densidad");
    assert_eq!(density["valor"], Json::Null, "{density}");
    assert_eq!(density["texto"], SIN_DATO);

    change(&project, |saved| saved["terrain"] = Json::Null);
    assert!(find_row(&card(&project, MANHOLE), "inspector-densidad").is_none());
}
