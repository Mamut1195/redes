//! Vista de cerca (VR-03, D151): the versioned chain demo is baked with every recipe, its pieces
//! beside it, and stays up to date with the recipes without Blender (D-3 (a)). Runs the real
//! binary, without Blender: a recipe that changed without baking the chain again needs Blender
//! and fails here. To bake it again: `scripts/hornear-cadena.ps1` (docs/04).

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::bake::LoadedRecipe;

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";
const CHAIN: &str = "cadena-completa.redes";
const DIVERGED: &str = "the versioned chain and `redes proyecto cadena` diverge: run scripts/hornear-cadena.ps1 (Blender 5.1)";
const REBAKE: &str = "the versioned chain is not up to date with the recipes: run scripts/hornear-cadena.ps1 (Blender 5.1)";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The recipes in the order `scripts/hornear-cadena.ps1` bakes them (as `empaquetar.ps1`): the
/// manhole first, the pipe last.
fn recipes() -> Vec<String> {
    let mut middle: Vec<String> = std::fs::read_dir(repo().join("tools/blender"))
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            name.strip_suffix(".receta.json").map(str::to_string)
        })
        .filter(|n| n != "build_manhole" && n != "build_pipe")
        .collect();
    middle.sort();
    let mut all = vec!["build_manhole".to_string()];
    all.extend(middle);
    all.push("build_pipe".to_string());
    all
}

/// Copies the versioned chain with what it cites (terrain, lock, catalogues, manifest and baked
/// pieces) to a scratch folder; returns the copied `.redes`.
fn copy_the_chain(name: &str) -> PathBuf {
    let dir = scratch_dir(name);
    let demo = repo().join("demo");
    for entry in std::fs::read_dir(&demo).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_file() && (file.starts_with("cadena-completa.") || file == "biblioteca.json") {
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

/// Every file under `dir` with its bytes, by its path relative to `dir`.
fn files_of(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let rel = path
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                files.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// `redes` on `project` without Blender, with the official layer of the repo and no shared
/// library of the user (F20-13).
fn redes(project: &Path, args: &[&str]) -> (i32, serde_json::Value) {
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
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    (out.status.code().unwrap_or(-1), v)
}

fn bake(project: &Path, recipe: &str, dry: bool) -> (i32, serde_json::Value) {
    let mut args = vec![];
    if dry {
        args.push("--dry-run");
    }
    args.extend([
        "biblioteca",
        "hornear",
        "--receta",
        recipe,
        "--sin-blend",
        "--sin-compartida",
    ]);
    // `--dry-run` is a global flag: it goes before `-p` too, but clap takes it anywhere.
    redes(project, &args)
}

/// CA-13: every recipe bakes the versioned chain from its cache, without Blender, and the
/// `.redes`, its manifest and every piece stay byte for byte (D-3 (a)).
#[test]
fn ca13_the_versioned_chain_rebakes_from_its_cache_without_blender_byte_for_byte() {
    let project = copy_the_chain("vista-cerca-ca13");
    let dir = project.parent().unwrap().to_path_buf();
    let before = files_of(&dir);
    assert!(
        before
            .keys()
            .any(|f| f.starts_with("biblioteca/horneado/") && f.ends_with(".glb")),
        "the chain is versioned with its baked pieces: {REBAKE}"
    );
    for recipe in recipes() {
        let (code, v) = bake(&project, &recipe, false);
        assert_eq!(code, 0, "{recipe}: {REBAKE}\n{v}");
        assert_eq!(v["ok"], true, "{recipe}: {v}");
        assert_eq!(
            v["data"]["horneado"]["horneadas"], 0,
            "{recipe}: everything served from the cache: {v}"
        );
    }
    let after = files_of(&dir);
    let changed: Vec<&String> = before
        .keys()
        .chain(after.keys())
        .filter(|f| before.get(*f) != after.get(*f))
        .collect();
    assert!(changed.is_empty(), "{REBAKE}: changed {changed:?}");
}

/// The chain `redes proyecto cadena` makes today, unbaked, in a scratch folder.
fn unbaked_chain(name: &str) -> PathBuf {
    let project = scratch_dir(name).join(CHAIN);
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(["--quiet", "proyecto", "cadena", "--salida"])
        .arg(&project)
        .env_remove("REDES_RECETAS")
        .env("REDES_BLENDER", NO_BLENDER)
        .output()
        .expect("runs the binary");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    project
}

fn saved(project: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(project).unwrap()).unwrap()
}

/// A node or link as saved, without the baked piece it draws.
fn without_piece(object: &serde_json::Value) -> serde_json::Value {
    let mut object = object.clone();
    if let Some(fields) = object.as_object_mut() {
        fields.remove("modelo");
    }
    object
}

/// What `field` (`nodes` or `links`) differs in between the two chains besides the piece, by code.
fn design_differences(
    raw: &serde_json::Value,
    baked: &serde_json::Value,
    field: &str,
) -> Vec<String> {
    let by_code = |v: &serde_json::Value| -> BTreeMap<String, serde_json::Value> {
        v[field]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| (o["code"].as_str().unwrap().to_string(), without_piece(o)))
            .collect()
    };
    let (raw, baked) = (by_code(raw), by_code(baked));
    raw.keys()
        .chain(baked.keys())
        .filter(|code| raw.get(*code) != baked.get(*code))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The findings of `redes validar` by rule, objects and measured value (mm).
fn findings(project: &Path) -> Vec<String> {
    let (code, v) = redes(project, &["validar"]);
    assert_eq!((code, &v["ok"]), (0, &serde_json::json!(true)), "{v}");
    let mut out: Vec<String> = v["data"]["hallazgos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            let measured = h["medido"].as_f64().map(|m| format!("{:.6}", m));
            format!("{} {} {:?}", h["regla"], h["objetos"], measured)
        })
        .collect();
    out.sort();
    out
}

/// The review state of every object, by code (`redes objeto lista`).
fn review_states(project: &Path) -> BTreeMap<String, String> {
    let (code, v) = redes(project, &["objeto", "lista"]);
    assert_eq!(code, 0, "{v}");
    v["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["codigo"].as_str().unwrap().to_string(),
                o["estado"].to_string(),
            )
        })
        .collect()
}

/// CA-15: baking is presentation. Against the chain `redes proyecto cadena` makes unbaked, the
/// versioned one only changes the piece each object draws (`modelo`): same design, same findings
/// of `validar`, same review state per object, a journal that only gains the bakes, and the same
/// design rows in `cantidades` plus the breakdown of every piece, each row with its source. If the
/// chain generator and the versioned chain diverge, the failure names the objects.
#[test]
fn ca15_the_baked_chain_is_the_same_network_as_the_unbaked_one() {
    let raw = unbaked_chain("vista-cerca-ca15-cruda");
    let baked = copy_the_chain("vista-cerca-ca15");

    let (code, diff) = redes(
        &baked,
        &[
            "proyecto",
            "diff",
            "--a",
            raw.to_str().unwrap(),
            "--b",
            baked.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{diff}");
    let summary = &diff["data"]["resumen"];
    assert_eq!(
        (
            &summary["altas"],
            &summary["bajas"],
            &summary["cambios_revision"]
        ),
        (
            &serde_json::json!(0),
            &serde_json::json!(0),
            &serde_json::json!(0)
        ),
        "{DIVERGED}: {summary}"
    );
    let not_the_piece: Vec<String> = diff["data"]["modificados"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|o| {
            o["cambios"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["campo"] != "modelo" || c["antes"] != "—")
                .map(move |c| format!("{}: {}", o["codigo"], c["campo"]))
        })
        .collect();
    assert!(
        not_the_piece.is_empty(),
        "{DIVERGED}: design changes {not_the_piece:?}"
    );

    let (raw_saved, baked_saved) = (saved(&raw), saved(&baked));
    for field in ["nodes", "links"] {
        let changed = design_differences(&raw_saved, &baked_saved, field);
        assert!(changed.is_empty(), "{DIVERGED}: {field} {changed:?} differ");
    }
    for (key, value) in raw_saved.as_object().unwrap() {
        if !["nodes", "links", "journal", "revision"].contains(&key.as_str()) {
            assert_eq!(&baked_saved[key], value, "{DIVERGED}: {key} differs");
        }
    }
    let gained: Vec<&String> = baked_saved
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| raw_saved.get(k.as_str()).is_none())
        .collect();
    assert_eq!(gained, ["biblioteca"], "{DIVERGED}");
    let non_bake = |v: &serde_json::Value| -> Vec<serde_json::Value> {
        v["journal"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["comando"]["op"] != "asignar_piezas_horneadas")
            .map(|e| e["comando"].clone())
            .collect()
    };
    assert_eq!(non_bake(&baked_saved), non_bake(&raw_saved), "{DIVERGED}");

    assert_eq!(findings(&baked), findings(&raw), "{DIVERGED}");
    assert_eq!(review_states(&baked), review_states(&raw), "{DIVERGED}");
    let review = |p: &Path| redes(p, &["proyecto", "info"]).1["data"]["revision_objetos"].clone();
    assert_eq!(review(&baked), review(&raw));

    let quantities = |p: &Path, group: &str| {
        let (code, v) = redes(p, &["cantidades", "--grupo", group]);
        assert_eq!(code, 0, "{v}");
        v["data"].clone()
    };
    assert_eq!(
        quantities(&baked, "todo"),
        quantities(&raw, "todo"),
        "{DIVERGED}: the design rows of cantidades differ"
    );
    let (raw_pieces, baked_pieces) = (quantities(&raw, "despiece"), quantities(&baked, "despiece"));
    assert_eq!(baked_pieces["uniones"], raw_pieces["uniones"]);
    assert_eq!(raw_pieces["objetos"].as_array().unwrap().len(), 0);
    let rows: Vec<&serde_json::Value> = baked_pieces["objetos"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|o| o["filas"].as_array().unwrap())
        .collect();
    assert!(!rows.is_empty(), "the baked pieces add their breakdown");
    for o in baked_pieces["objetos"].as_array().unwrap() {
        for row in o["filas"].as_array().unwrap() {
            let sourced = row["fuente"].as_str().is_some_and(|f| !f.trim().is_empty());
            let unknown_with_reason =
                row["cantidad"].is_null() && row["motivo"].as_str().is_some_and(|m| !m.is_empty());
            assert!(
                sourced || unknown_with_reason,
                "{}: a breakdown row without a source: {row}",
                o["codigo"]
            );
        }
    }
    for line in baked_pieces["despiece"].as_array().unwrap() {
        let sourced = line["fuentes"].as_array().is_some_and(|f| !f.is_empty());
        let reasoned = line["motivos"].as_array().is_some_and(|m| !m.is_empty());
        assert!(
            if line["cantidad"].is_null() {
                reasoned
            } else {
                sourced
            },
            "a breakdown line without its source or reason: {line}"
        );
    }
    for unbaked in baked_pieces["sin_despiece"].as_array().unwrap() {
        assert!(
            unbaked["motivo"].as_str().is_some_and(|m| !m.is_empty()),
            "{unbaked}"
        );
    }
}

const FLANGED_VALVE: &str = "oficial/valvulas/valvula-bridada@1.0";
/// The drawn end of a pipe and its mouth agree to this (m).
const ON_THE_MOUTH_M: f64 = 1e-3;

/// A copy of the chain with VL-111 pinned to the official flanged valve by the real binary, with
/// the repo's official layer only.
fn chain_with_the_flanged_valve(name: &str) -> PathBuf {
    let project = copy_the_chain(name);
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(&project)
        .args([
            "biblioteca",
            "fijar",
            "--elemento",
            FLANGED_VALVE,
            "--codigo",
            "VL-111",
        ])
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

/// CA-05 (D149): with VL-111 pinned to the official flanged valve, the scene draws TB-111 and
/// TB-112 from the valve's mouths: the drawn end of each pipe (the axis the scene lays them along)
/// is at its mouth ± 1 mm, its mouth placed by `model_placement`, the placement the views share
/// with the exports. The valve's `apoyo` would sit it 0.50 m lower: it is not applied.
#[test]
fn ca05_tb111_and_tb112_enter_the_flanges_of_the_pinned_valve() {
    use redes_core::bake::{model_placement, piece_anchors};
    use redes_core::library_placement::{drawn_piece_id, element_pieces};
    use redes_core::pipe_layout::{NodeAnchors, drawn_axis_local};

    let project = chain_with_the_flanged_valve("vista-cerca-ca05");
    let dir = project.parent().unwrap();
    let p = redes_core::project_io::load(&project).unwrap();
    let mut library =
        redes_core::biblioteca::Biblioteca::cargar(&dir.join("biblioteca.json")).unwrap();
    library.piezas.extend(element_pieces(&p, dir));
    let piece_of = |n: &redes_core::model::Node| {
        let id = drawn_piece_id(&p, n)?;
        library.piezas.iter().find(|e| e.id == id)
    };
    let mut anchors = NodeAnchors::default();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if let Some(piece) = piece_of(n).filter(|e| !e.anclas.is_empty()) {
            anchors.insert(n.id, piece_anchors(&p, n, piece));
        }
    }

    let valve = p.node_by_code("VL-111").unwrap();
    let piece = piece_of(valve).expect("VL-111 draws its pinned element");
    assert_eq!(piece.id, format!("elemento:{FLANGED_VALVE}"));
    let at = model_placement(&p, valve, piece);
    let turn = at.rotation_deg.to_radians();
    let valve_anchors = &anchors[&valve.id];
    for code in ["TB-111", "TB-112"] {
        let link = p.links.iter().find(|l| l.code == code).unwrap();
        let (name, mouth) = valve_anchors
            .iter()
            .find(|(name, _)| name.ends_with(&format!("__{code}")))
            .unwrap_or_else(|| panic!("{code} meets a connection of VL-111: {valve_anchors:?}"));
        let axis = drawn_axis_local(&p, link, &anchors);
        let end = if link.from == valve.id {
            axis[0]
        } else {
            axis[axis.len() - 1]
        };
        let [mx, my, mz] = mouth.map(f64::from);
        let expected = [
            valve.pos.x - p.origin.x + mx * turn.cos() - my * turn.sin(),
            valve.pos.y - p.origin.y + mx * turn.sin() + my * turn.cos(),
            at.base_m + mz,
        ];
        assert!(
            (end[2] - expected[2]).abs() < ON_THE_MOUTH_M,
            "{code} ends at {:.4} m, its mouth {name} is at {:.4} m",
            end[2],
            expected[2]
        );
        let plan = (end[0] - expected[0]).hypot(end[1] - expected[1]);
        assert!(
            plan < ON_THE_MOUTH_M,
            "{code} ends {plan:.4} m from {name} in plan"
        );
    }
    let placed = redes_core::library_placement::element_placement(&p, valve).unwrap();
    assert!(
        (placed.base_m - at.base_m).abs() < ON_THE_MOUTH_M,
        "the views and the exports place VL-111 alike"
    );
    let offset = placed.support_offset_m.expect("the valve has a support");
    assert!(
        (offset + 0.50).abs() < ON_THE_MOUTH_M,
        "the support would sit it 0.50 m lower, not applied: {offset}"
    );
}

/// CA-14: the versioned chain opens (`ok:true`, exit 0); every link draws a baked piece with its
/// file beside the chain, and every node a recipe draws has its piece or is reported unbaked with
/// `W_PARAMETRO_FALTANTE` and what it lacks.
#[test]
fn ca14_the_versioned_chain_opens_with_every_piece_or_its_warning() {
    let project = copy_the_chain("vista-cerca-ca14");
    let dir = project.parent().unwrap().to_path_buf();
    let (code, v) = redes(&project, &["proyecto", "info"]);
    assert_eq!((code, &v["ok"]), (0, &serde_json::json!(true)), "{v}");

    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&project).unwrap()).unwrap();
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("biblioteca.json")).expect(REBAKE)).unwrap();
    assert_eq!(saved["biblioteca"], "biblioteca.json", "{REBAKE}");
    let piece_file = |id: &str| -> Option<PathBuf> {
        let piece = manifest["piezas"]
            .as_array()?
            .iter()
            .find(|p| p["id"] == id)?;
        Some(dir.join(piece["archivo"].as_str()?))
    };
    let mut lacking_pieces = Vec::new();
    for link in saved["links"].as_array().unwrap() {
        let code = link["code"].as_str().unwrap();
        match link["modelo"].as_str() {
            Some(id) if piece_file(id).is_some_and(|f| f.is_file()) => {}
            other => lacking_pieces.push(format!("{code}: {other:?}")),
        }
    }
    assert!(
        lacking_pieces.is_empty(),
        "links without a baked piece: {lacking_pieces:?}"
    );

    let p = redes_core::project_io::load(&project).unwrap();
    for recipe in recipes() {
        let contract = repo().join(format!("tools/blender/{recipe}.receta.json"));
        let loaded = LoadedRecipe::load(&contract).unwrap();
        let (code, v) = bake(&project, &recipe, true);
        assert_eq!(code, 0, "{recipe}: {v}");
        let unbaked: Vec<&str> = v["data"]["sin_hornear"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|o| o["codigo"].as_str())
            .collect();
        let warned = |code: &str| {
            v["warnings"].as_array().unwrap().iter().any(|w| {
                w["code"] == "W_PARAMETRO_FALTANTE"
                    && w["message"]
                        .as_str()
                        .is_some_and(|m| m.starts_with(&format!("{code}: sin ")))
            })
        };
        for n in p
            .nodes
            .iter()
            .filter(|n| !n.deleted && loaded.recipe.applies_to(n))
        {
            match &n.modelo {
                Some(id) => assert!(
                    piece_file(id).is_some_and(|f| f.is_file()),
                    "{recipe}: {} draws {id}, which is not beside the chain",
                    n.code
                ),
                None => assert!(
                    unbaked.contains(&n.code.as_str()) && warned(&n.code),
                    "{recipe}: {} has no piece and no W_PARAMETRO_FALTANTE: {v}",
                    n.code
                ),
            }
        }
    }
}

/// The finding of `rule` on `code` in a `redes validar` envelope.
fn finding_of<'a>(v: &'a serde_json::Value, rule: &str, code: &str) -> &'a serde_json::Value {
    v["data"]["hallazgos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["regla"] == rule && h["objetos"][0] == code)
        .unwrap_or_else(|| panic!("no {rule} on {code}: {v}"))
}

/// The summary row of `rule`: (evaluated, failing).
fn summary_of(v: &serde_json::Value, rule: &str) -> (u64, u64) {
    let row = v["data"]["resumen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["regla"] == rule)
        .unwrap_or_else(|| panic!("no {rule} in the summary: {v}"));
    (
        row["evaluados"].as_u64().unwrap(),
        row["incumplen"].as_u64().unwrap(),
    )
}

/// CA-03 (D149, D-1 (a)): on the chain with VL-111 pinned to the official flanged valve,
/// `redes validar` warns that its support would sit it 0.50 m off its mouths on the axis, with the
/// threshold, its source and its unit, and corrects nothing: `ok:true`, exit 0 and the `.redes`
/// byte for byte without `--guardar`. A `--reglas` file sets the threshold and is named.
#[test]
fn ca03_validar_tells_the_support_off_the_axis_of_vl111_and_corrects_nothing() {
    let project = chain_with_the_flanged_valve("vista-cerca-ca03");
    let dir = project.parent().unwrap().to_path_buf();
    let before = std::fs::read(&project).unwrap();

    let (code, v) = redes(&project, &["validar"]);
    assert_eq!((code, &v["ok"]), (0, &serde_json::json!(true)), "{v}");
    let h = finding_of(&v, "elemento_apoyo", "VL-111");
    assert_eq!(h["severidad"], "aviso", "{h}");
    assert!((h["medido"].as_f64().unwrap() - 0.50).abs() < 1e-3, "{h}");
    assert_eq!(h["umbral"], 0.01, "{h}");
    assert_eq!(h["unidad"], "m", "{h}");
    assert_eq!(h["fuente_umbral"], "referencia de Redes, no norma", "{h}");
    let message = h["mensaje"].as_str().unwrap();
    assert!(message.contains("no se corrige"), "{message}");
    assert!(message.contains("TB-111 y TB-112"), "{message}");
    assert_eq!(summary_of(&v, "elemento_apoyo"), (1, 1));
    assert_eq!(
        std::fs::read(&project).unwrap(),
        before,
        "validar does not save"
    );

    std::fs::write(
        dir.join("dibujo.json"),
        r#"{ "elemento_apoyo_tolerancia_m": 0.6 }"#,
    )
    .unwrap();
    let (code, v) = redes(
        &project,
        &[
            "validar",
            "--reglas",
            "dibujo.json",
            "--solo",
            "elemento_apoyo",
        ],
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        summary_of(&v, "elemento_apoyo"),
        (1, 0),
        "0.6 m covers it: {v}"
    );

    std::fs::write(
        dir.join("dibujo.json"),
        r#"{ "elemento_apoyo_tolerancia_m": 0.3 }"#,
    )
    .unwrap();
    let (code, v) = redes(
        &project,
        &[
            "validar",
            "--reglas",
            "dibujo.json",
            "--solo",
            "elemento_apoyo",
        ],
    );
    assert_eq!(code, 0, "{v}");
    let h = finding_of(&v, "elemento_apoyo", "VL-111");
    assert_eq!(h["umbral"], 0.3, "{h}");
    assert!(
        h["fuente_umbral"]
            .as_str()
            .is_some_and(|s| s.contains("dibujo.json")),
        "{h}"
    );
    assert_eq!(
        std::fs::read(&project).unwrap(),
        before,
        "validar does not save"
    );
}

/// DAT: rules saved in the project before the new key read its reference value; saved with
/// `--guardar` they keep the user's value and its file on reopening.
#[test]
fn rules_saved_without_the_support_tolerance_read_its_reference() {
    let project = chain_with_the_flanged_valve("vista-cerca-ca03-dat");
    let dir = project.parent().unwrap().to_path_buf();
    std::fs::write(
        dir.join("dibujo.json"),
        r#"{ "elemento_apoyo_tolerancia_m": 0.3 }"#,
    )
    .unwrap();
    let (code, v) = redes(
        &project,
        &["validar", "--reglas", "dibujo.json", "--guardar"],
    );
    assert_eq!(code, 0, "{v}");
    let mut saved = saved(&project);
    assert_eq!(
        saved["reglas_validacion"]["elemento_apoyo_tolerancia_m"],
        0.3
    );
    let (_, v) = redes(&project, &["validar", "--solo", "elemento_apoyo"]);
    let h = finding_of(&v, "elemento_apoyo", "VL-111");
    assert_eq!(h["umbral"], 0.3, "{h}");
    assert!(
        h["fuente_umbral"].as_str().unwrap().contains("dibujo.json"),
        "{h}"
    );

    let rules = saved["reglas_validacion"].as_object_mut().unwrap();
    rules.remove("elemento_apoyo_tolerancia_m");
    rules.remove("fuentes");
    std::fs::write(&project, serde_json::to_vec_pretty(&saved).unwrap()).unwrap();
    let (code, v) = redes(&project, &["validar", "--solo", "elemento_apoyo"]);
    assert_eq!(code, 0, "{v}");
    let h = finding_of(&v, "elemento_apoyo", "VL-111");
    assert_eq!(h["umbral"], 0.01, "{h}");
    assert_eq!(h["fuente_umbral"], "referencia de Redes, no norma", "{h}");
}

/// B5 of the review (`dat/proyecto-danado`): every piece `demo/biblioteca.json` cites is versioned
/// beside the chain, its `.glb` and its breakdown.
#[test]
fn b5_every_piece_the_versioned_manifest_cites_is_beside_the_chain() {
    let demo = repo().join("demo");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(demo.join("biblioteca.json")).unwrap()).unwrap();
    let mut missing = Vec::new();
    for piece in manifest["piezas"].as_array().unwrap() {
        let glb = demo.join(piece["archivo"].as_str().unwrap());
        let breakdown = glb.with_extension("despiece.json");
        for file in [glb, breakdown] {
            if !file.is_file() {
                missing.push(file.display().to_string());
            }
        }
    }
    assert!(missing.is_empty(), "{REBAKE}: missing {missing:?}");
}

/// A copy of what `scripts/hornear-cadena.ps1` reads (the script, the recipes, the official layer
/// and the chain in `demo/`) in a scratch folder, and a stand-in for `redes` that runs the real
/// binary and then does `after` (PowerShell) once the last recipe is baked.
fn script_bench(name: &str, after: &str) -> (PathBuf, PathBuf) {
    let root = scratch_dir(name);
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::copy(
        repo().join("scripts/hornear-cadena.ps1"),
        root.join("scripts/hornear-cadena.ps1"),
    )
    .unwrap();
    copy_tree(&repo().join("tools/blender"), &root.join("tools/blender"));
    copy_tree(
        &repo().join("biblioteca-oficial"),
        &root.join("biblioteca-oficial"),
    );
    let chain = copy_the_chain(&format!("{name}-demo"));
    copy_tree(chain.parent().unwrap(), &root.join("demo"));
    let stand_in = root.join("redes-de-prueba.ps1");
    std::fs::write(
        &stand_in,
        format!(
            "$salida = & $env:REDES_REAL @args\n$codigo = $LASTEXITCODE\nif ($args -contains 'build_pipe') {{ {after} }}\n$salida\nexit $codigo\n"
        ),
    )
    .unwrap();
    (root, stand_in)
}

/// Runs the copied `hornear-cadena.ps1` with the stand-in for `redes`, without Blender.
fn run_the_script(root: &Path, stand_in: &Path) -> (i32, String) {
    let out = Command::new("pwsh")
        .args(["-NoProfile", "-File"])
        .arg(root.join("scripts/hornear-cadena.ps1"))
        .arg("-Redes")
        .arg(stand_in)
        .current_dir(root)
        .env("REDES_REAL", env!("CARGO_BIN_EXE_redes"))
        .env("REDES_BLENDER", NO_BLENDER)
        .env("REDES_BIBLIOTECA", root.join("compartida-ausente"))
        .env_remove("REDES_RECETAS")
        .output()
        .expect("runs pwsh");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), said)
}

/// The first piece `demo/biblioteca.json` cites, by its file name.
fn first_cited_piece(demo: &Path) -> String {
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(demo.join("biblioteca.json")).unwrap()).unwrap();
    let file = manifest["piezas"][0]["archivo"].as_str().unwrap();
    Path::new(file)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// B5 of the review (r1-adv-7): when a piece the baked chain cites is not among what the script
/// copies to `demo/`, it fails (exit ≠ 0), says which, and leaves `demo/` as it was.
#[test]
fn b5_hornear_cadena_fails_and_leaves_demo_when_a_cited_piece_is_not_copied() {
    let piece = first_cited_piece(&repo().join("demo"));
    let (root, stand_in) = script_bench(
        "vista-cerca-b5-falta",
        &format!("Remove-Item -LiteralPath 'out/hornear-cadena/biblioteca/horneado/{piece}'"),
    );
    let before = files_of(&root.join("demo"));
    let (code, said) = run_the_script(&root, &stand_in);
    assert_ne!(code, 0, "{said}");
    assert!(said.contains(&piece), "it names the piece: {said}");
    assert_eq!(files_of(&root.join("demo")), before, "demo/ as it was");
}

/// B5 of the review (r1-adv-7, case B): a `demo/` without a piece its manifest cites is not «the
/// same chain»: once the bake has the piece, the script puts it back in `demo/`.
#[test]
fn b5_hornear_cadena_puts_back_a_piece_demo_lacks() {
    let piece = first_cited_piece(&repo().join("demo"));
    let (root, stand_in) = script_bench("vista-cerca-b5-repone", "");
    let versioned = root.join("demo/biblioteca/horneado").join(&piece);
    let kept = root.join(&piece);
    std::fs::rename(&versioned, &kept).unwrap();
    // The stand-in for Blender: the bake finds the piece in its cache.
    let stand_in_text = std::fs::read_to_string(&stand_in).unwrap().replace(
        "$salida = ",
        &format!(
            "Copy-Item -LiteralPath '{}' 'out/hornear-cadena/biblioteca/horneado/' -ErrorAction SilentlyContinue\n$salida = ",
            kept.display()
        ),
    );
    std::fs::write(&stand_in, stand_in_text).unwrap();
    let (code, said) = run_the_script(&root, &stand_in);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        std::fs::read(&versioned).ok(),
        Some(std::fs::read(&kept).unwrap()),
        "the piece is back in demo/: {said}"
    );
}
