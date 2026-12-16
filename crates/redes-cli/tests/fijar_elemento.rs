//! F25-06 on the real binary: `redes biblioteca fijar --elemento <ref> (--codigo C… | --familia F)`
//! and the `op` `asignar_elemento` in `redes aplicar --comandos` (spec
//! docs/changes/2026-12-15-fijar-elemento, D136).
//!
//! Every test works in its own scratch folder with the three layers there (`oficial/`,
//! `empresa/`, `usuario/`) named by their variables and without `APPDATA`, so none reads or writes
//! the user's real profile.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

const VALVE_10: &str = "oficial/valvulas/compuerta-bridada@1.0";
const VALVE_11: &str = "oficial/valvulas/compuerta-bridada@1.1";
const VALVE_FAMILY: &str = "agua.valvula";
const LAYER_VARIABLES: [&str; 4] = [
    "REDES_BIBLIOTECA_OFICIAL",
    "REDES_BIBLIOTECA",
    "REDES_BIBLIOTECA_USUARIO",
    "APPDATA",
];

/// The binary with the three layers of one test under `dir`.
fn in_layers(args: &[&str], dir: &Path) -> (i32, Value) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_redes"));
    command
        .args(args)
        .current_dir(dir)
        .env("REDES_BIBLIOTECA_OFICIAL", dir.join("oficial"))
        .env("REDES_BIBLIOTECA", dir.join("empresa"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario"))
        .env_remove("APPDATA");
    envelope_of(&command.output().expect("runs the binary"))
}

/// The binary with no layer variable and no `APPDATA`: no library but the one beside the program.
fn without_layers(args: &[&str], dir: &Path) -> (i32, Value) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_redes"));
    command.args(args).current_dir(dir);
    for variable in LAYER_VARIABLES {
        command.env_remove(variable);
    }
    envelope_of(&command.output().expect("runs the binary"))
}

fn envelope_of(out: &std::process::Output) -> (i32, Value) {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope =
        serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout}"));
    (out.status.code().unwrap_or(-1), envelope)
}

/// A closed box from `lo` to `hi` (Z up) as one mesh node with its `redes_parte`, in glTF's
/// Y-up frame as Blender exports it.
fn box_glb(part: &str, lo: [f32; 3], hi: [f32; 3]) -> Vec<u8> {
    let corner = |i: usize| {
        let p = [
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ];
        [p[0], p[2], -p[1]]
    };
    let faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut bin = Vec::new();
    for [a, b, c, d] in faces {
        for i in [a, b, c, a, c, d] {
            for v in corner(i) {
                bin.extend(v.to_le_bytes());
            }
        }
    }
    let doc = json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": part, "mesh": 0,
                   "extras": {"redes_parte": part, "redes_material": "fundicion_gg25"}}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 36, "type": "VEC3"}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": bin.len()}],
        "buffers": [{"byteLength": bin.len()}],
    });
    let mut text = serde_json::to_vec(&doc).unwrap();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::new();
    for word in [
        0x4654_6C67u32,
        2,
        total as u32,
        text.len() as u32,
        0x4E4F_534A,
    ] {
        out.extend(word.to_le_bytes());
    }
    out.extend(text);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(0x004E_4942u32.to_le_bytes());
    out.extend(bin);
    out
}

/// The gate valve of docs/28 §5.5 at `version`: a level 1 element of `agua.valvula` whose body is
/// a box that holds both flanges.
fn valve(version: &str) -> Value {
    json!({
        "schema": "redes.biblioteca/1",
        "id": "valvulas/compuerta-bridada",
        "version": version,
        "nivel": 1,
        "nombre": "Válvula de compuerta bridada DN 150 PN 10",
        "familia_redes": VALVE_FAMILY,
        "subtipo": "compuerta",
        "unidades": "m",
        "modelo": "modelo.glb",
        "origen": { "herramienta": "blender", "version": "5.1" },
        "licencia": "CC-BY-4.0",
        "autor": "Redes",
        "ficha": {
            "material": "fundicion_gg25", "unidad_conteo": "u", "se_cuenta": true,
            "fuente": { "tipo": "norma", "cita": "EN 558-1 serie 14" }
        },
        "parametros": { "dn_mm": { "unidad": "mm", "valores": [150] },
                        "pn": { "unidad": "bar", "valores": [10, 16] } },
        "conexiones": [
            { "nombre": "entrada", "pos": [-0.105, 0, 0], "eje": [-1, 0, 0], "dn_mm": 150, "union": "brida" },
            { "nombre": "salida", "pos": [0.105, 0, 0], "eje": [1, 0, 0], "dn_mm": 150, "union": "brida" }
        ],
        "despiece": [{ "componente": "cuerpo", "descripcion": "cuerpo", "cantidad": 1, "unidad": "u",
                       "material": "fundicion_gg25", "fuente": "EN 558-1 serie 14" }],
        "triangulos": 12
    })
}

/// Writes `manifest` and its model where its identity puts it in the layer `layer` under `dir`.
fn publish(dir: &Path, layer: &str, manifest: &Value) -> PathBuf {
    let mut folder = dir.join(layer);
    folder.extend(manifest["id"].as_str().unwrap().split('/'));
    folder.push(manifest["version"].as_str().unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("elemento.json"),
        serde_json::to_string_pretty(manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(
        folder.join("modelo.glb"),
        box_glb("cuerpo", [-0.105, -0.1, -0.1], [0.105, 0.1, 0.3]),
    )
    .unwrap();
    folder
}

/// A plan with `valves` in a row between two chambers on a DN 150 line, each asking for `@1.0`
/// with its parameters and its source.
fn valve_plan(dir: &Path, valves: &[&str]) -> String {
    let mut objects = vec![
        json!({ "tipo": "nodo", "codigo": "CA-1", "familia": "agua.camara",
                                   "e": 759990.0, "n": 9796000.0, "cota": 2499.0 }),
    ];
    let mut previous = "CA-1".to_string();
    let mut e = 759990.0;
    let mut chain: Vec<(String, f64)> = Vec::new();
    for code in valves {
        e += 10.0;
        objects.push(
            json!({ "tipo": "nodo", "codigo": code, "familia": VALVE_FAMILY,
            "subtipo": "compuerta", "e": e, "n": 9796000.0, "cota_eje": 2500.0,
            "attrs": { "diametro_nominal": 150 },
            "elemento": { "ref": VALVE_10, "parametros": { "dn_mm": 150, "pn": 10 },
                          "fuente": "Civil 3D, Pressure Network «Red alta», parte VC-150" } }),
        );
        chain.push(((*code).to_string(), e));
    }
    e += 10.0;
    objects.push(
        json!({ "tipo": "nodo", "codigo": "CA-2", "familia": "agua.camara",
                         "e": e, "n": 9796000.0, "cota": 2499.0 }),
    );
    chain.push(("CA-2".to_string(), e));
    let mut from_e = 759990.0;
    for (index, (to, to_e)) in chain.iter().enumerate() {
        objects.push(
            json!({ "tipo": "arco", "codigo": format!("TB-{}", index + 1),
            "familia": "agua.tuberia", "desde": previous, "hasta": to,
            "diametro_mm": 150, "referencia_z": "eje",
            "vertices": [[from_e, 9796000.0, 2500.0], [to_e, 9796000.0, 2500.0]] }),
        );
        previous = to.clone();
        from_e = *to_e;
    }
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "Válvula", "crs": "EPSG:32717", "fuente_app": "Civil 3D" },
        "objetos": objects,
    });
    std::fs::write(dir.join("plan.json"), plan.to_string()).unwrap();
    "plan.json".to_string()
}

/// A project `name` in `dir` imported from `valve_plan(valves)`: each valve pinned at `@1.0`.
fn imported(dir: &Path, name: &str, valves: &[&str]) {
    let plan = valve_plan(dir, valves);
    let new = [
        "proyecto",
        "nuevo",
        "--nombre",
        "Válvula",
        "--crs",
        "EPSG:32717",
        "--salida",
        name,
    ];
    let (code, env) = in_layers(&new, dir);
    assert_eq!(code, 0, "{env}");
    let (code, env) = in_layers(&["-p", name, "importar", "plan", "--archivo", &plan], dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["elementos_fijados"], valves.len(), "{env}");
}

/// A folder whose official layer has the valve at `@1.0` and `@1.1`, and `red.redes` with VL-111
/// pinned at `@1.0`.
fn pinned_at_10(name: &str) -> PathBuf {
    pinned_at_10_with(name, &["VL-111"])
}

fn pinned_at_10_with(name: &str, valves: &[&str]) -> PathBuf {
    let dir = scratch_dir(name);
    publish(&dir, "oficial", &valve("1.0"));
    publish(&dir, "oficial", &valve("1.1"));
    imported(&dir, "red.redes", valves);
    dir
}

fn fijar(dir: &Path, extra: &[&str]) -> (i32, Value) {
    let mut args = vec!["-p", "red.redes", "biblioteca", "fijar"];
    args.extend_from_slice(extra);
    in_layers(&args, dir)
}

fn saved(project: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(project).unwrap()).unwrap()
}

fn node(project: &Value, code: &str) -> Value {
    project["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["code"] == code)
        .unwrap_or_else(|| panic!("no {code}"))
        .clone()
}

fn journal(project: &Value) -> Vec<Value> {
    project["journal"].as_array().cloned().unwrap_or_default()
}

/// The command of the journal's last entry.
fn last_command(project: &Value) -> Value {
    journal(project).last().unwrap()["comando"].clone()
}

/// Every file of the project's folder but the layers and the lock, with its bytes: the `.redes`,
/// the copies of its elements and anything else a command could write beside it.
fn project_files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            let first = relative.components().next().unwrap().as_os_str();
            if ["oficial", "empresa", "usuario"]
                .iter()
                .any(|l| first == *l)
                || relative.to_string_lossy().contains(".cerrojo")
            {
                continue;
            }
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                out.insert(relative, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn codes(env: &Value) -> Vec<String> {
    env["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["code"].as_str().map(str::to_string))
        .collect()
}

fn first_error(env: &Value) -> &Value {
    env["diagnostics"]
        .as_array()
        .and_then(|d| d.iter().find(|d| d["severity"] == "error"))
        .unwrap_or_else(|| panic!("no error in {env}"))
}

/// The fingerprint `biblioteca lista --versiones` gives for `reference`.
fn listed_fingerprint(dir: &Path, reference: &str) -> String {
    let (code, env) = in_layers(&["biblioteca", "lista", "--versiones"], dir);
    assert_eq!(code, 0, "{env}");
    env["data"]["elementos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["referencia"] == reference)
        .unwrap_or_else(|| panic!("{reference} not listed in {env}"))["huella"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Writes a `redes.comandos/1` batch with `commands` and gives its name.
fn batch(dir: &Path, name: &str, commands: &[Value]) -> String {
    let text = json!({ "schema": "redes.comandos/1", "comandos": commands });
    std::fs::write(dir.join(name), text.to_string()).unwrap();
    name.to_string()
}

/// A refused `fijar`: `ok:false` with an exit other than 0, and the project's folder as it was.
fn assert_refused_intact(dir: &Path, extra: &[&str]) -> Value {
    let before = project_files(dir);
    let (code, env) = fijar(dir, extra);
    assert_eq!(env["ok"], false, "{extra:?}: {env}");
    assert_ne!(code, 0, "{extra:?}: {env}");
    assert_eq!(
        project_files(dir),
        before,
        "{extra:?}: the .redes, its copies and its journal are left as they were"
    );
    env
}

#[test]
fn ca01_fijar_moves_vl111_to_the_new_version_with_its_tree_copy_revision_and_journal() {
    let dir = pinned_at_10("fijar-ca01");
    let before = saved(&dir.join("red.redes"));
    let old_copy = before["elementos"][VALVE_10]["modelo"]
        .as_str()
        .unwrap()
        .to_string();
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["ok"], true, "{env}");
    assert_eq!(env["command"], "biblioteca.fijar", "{env}");
    let data = &env["data"];
    assert_eq!(data["aplicados"], 1, "{env}");
    assert_eq!(data["codigos"], json!(["VL-111"]), "{env}");
    assert_eq!(data["referencia"], VALVE_11, "{env}");
    let fingerprint = listed_fingerprint(&dir, VALVE_11);
    assert_eq!(data["huella"], fingerprint, "{env}");
    assert_eq!(data["guardado"], true, "{env}");

    let after = saved(&dir.join("red.redes"));
    let element = &node(&after, "VL-111")["elemento"];
    let element_before = &node(&before, "VL-111")["elemento"];
    assert_eq!(element["referencia"], VALVE_11);
    assert_eq!(element["parametros"], element_before["parametros"]);
    assert_eq!(element["fuente"], element_before["fuente"]);
    let tree = &after["elementos"][VALVE_11];
    assert_eq!(tree["arbol"][0]["referencia"], VALVE_11, "{tree}");
    assert_eq!(tree["arbol"][0]["huella"], fingerprint, "{tree}");
    assert!(
        after["elementos"].get(VALVE_10).is_none(),
        "no node uses @1.0 any more"
    );
    let copy = tree["modelo"].as_str().unwrap();
    assert_eq!(
        std::fs::read(dir.join(copy)).unwrap(),
        std::fs::read(dir.join("oficial/valvulas/compuerta-bridada/1.1/modelo.glb")).unwrap(),
        "the copy of @1.1 beside the project"
    );
    assert!(
        !dir.join(&old_copy).exists(),
        "the copy of @1.0 no tree cites leaves with the save"
    );
    assert_eq!(after["revision"], before["revision"].as_u64().unwrap() + 1);
    let entries = journal(&after);
    assert_eq!(entries.len(), journal(&before).len() + 1);
    let entry = &entries.last().unwrap()["comando"];
    assert_eq!(entry["op"], "asignar_elemento", "{entry}");
    assert_eq!(entry["elemento"], VALVE_11, "{entry}");
    assert_eq!(entry["huella"], fingerprint, "{entry}");
    assert_eq!(entry["codigos"], json!(["VL-111"]), "{entry}");
}

#[test]
fn ca07_a_reference_or_an_element_that_cannot_be_pinned_is_refused_and_nothing_changes() {
    let dir = pinned_at_10("fijar-ca07");
    let mut invalid = valve("1.2");
    invalid.as_object_mut().unwrap().remove("licencia");
    publish(&dir, "oficial", &invalid);
    let mut narrow = valve("1.3");
    narrow["parametros"]["dn_mm"]["valores"] = json!([200]);
    publish(&dir, "oficial", &narrow);
    let mut hydrant = valve("1.4");
    hydrant["familia_redes"] = json!("agua.hidrante");
    publish(&dir, "oficial", &hydrant);
    let cases = [
        ("no-es-una-referencia", "no-es-una-referencia"),
        ("oficial/valvulas/inexistente@1.0", "inexistente"),
        ("oficial/valvulas/compuerta-bridada@1", "compuerta-bridada"),
        (
            "oficial/valvulas/compuerta-bridada@1.2",
            "compuerta-bridada",
        ),
        ("oficial/valvulas/compuerta-bridada@1.3", "VL-111"),
        ("oficial/valvulas/compuerta-bridada@1.4", "VL-111"),
    ];
    for (reference, named) in cases {
        let env = assert_refused_intact(&dir, &["--elemento", reference, "--codigo", "VL-111"]);
        let error = first_error(&env);
        let code = error["code"].as_str().unwrap();
        assert!(
            code.starts_with("E_BIB_") || code == "E_ARG_INVALID",
            "{reference}: a code of the table: {env}"
        );
        assert!(
            error["message"].as_str().unwrap().contains(named),
            "{reference}: the message names «{named}»: {env}"
        );
    }
}

#[test]
fn ux_a_reference_not_in_the_layers_names_it_and_the_node_and_points_to_the_versions() {
    let dir = pinned_at_10("fijar-ux");
    let asked = "oficial/valvulas/compuerta-bridada@2.0";
    let env = assert_refused_intact(&dir, &["--elemento", asked, "--codigo", "VL-111"]);
    let error = first_error(&env);
    assert_eq!(error["code"], "E_BIB_REFERENCIA", "{env}");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("compuerta-bridada@2.0"), "{env}");
    assert!(message.contains("VL-111"), "the node: {env}");
    assert!(
        error["hint"]
            .as_str()
            .unwrap_or_default()
            .contains("biblioteca lista --versiones"),
        "{env}"
    );
}

#[test]
fn ca08_targets_that_name_no_node_or_ask_both_or_neither_are_refused_and_nothing_changes() {
    let dir = pinned_at_10_with("fijar-ca08", &["VL-111", "VL-112"]);
    let cases: [&[&str]; 5] = [
        &["--codigo", "XX-999"],
        &["--familia", "agua.hidrante"],
        &["--codigo", "VL-111", "--familia", VALVE_FAMILY],
        &[],
        &[
            "--codigo", "VL-111", "--codigo", "XX-999", "--codigo", "VL-112",
        ],
    ];
    for targets in cases {
        let mut args = vec!["--elemento", VALVE_11];
        args.extend_from_slice(targets);
        let env = assert_refused_intact(&dir, &args);
        let code = first_error(&env)["code"].as_str().unwrap().to_string();
        assert!(
            ["E_STATE_NOT_FOUND", "E_ARG_INVALID"].contains(&code.as_str()),
            "{targets:?}: {env}"
        );
    }
}

#[test]
fn seg_hostile_requests_are_refused_and_write_nothing() {
    let dir = pinned_at_10("fijar-hostil");
    let cases: [&[&str]; 4] = [
        &[
            "--elemento",
            "oficial/../valvulas/compuerta-bridada@1.1",
            "--codigo",
            "VL-111",
        ],
        &[
            "--elemento",
            "oficial/valvulas/../../secreto@1.1",
            "--codigo",
            "VL-111",
        ],
        &["--elemento", VALVE_11, "--familia", ""],
        &["--elemento", "", "--codigo", "VL-111"],
    ];
    for args in cases {
        assert_refused_intact(&dir, args);
    }
}

/// A code asked twice is one node: it changes once and the journal names it once.
#[test]
fn seg_a_code_asked_twice_is_one_node_journalled_once() {
    let dir = pinned_at_10("fijar-repetido");
    let (code, env) = fijar(
        &dir,
        &[
            "--elemento",
            VALVE_11,
            "--codigo",
            "VL-111",
            "--codigo",
            "vl-111",
        ],
    );
    assert_eq!((code, &env["ok"]), (0, &json!(true)), "{env}");
    assert_eq!(env["data"]["codigos"], json!(["VL-111"]), "{env}");
    let entries = journal(&saved(&dir.join("red.redes")));
    assert_eq!(
        entries.last().unwrap()["comando"]["codigos"],
        json!(["VL-111"])
    );
}

#[test]
fn ca11_the_reference_vl111_already_has_changes_nothing_and_saves_nothing() {
    let dir = pinned_at_10("fijar-ca11");
    let before = project_files(&dir);
    let (code, env) = fijar(&dir, &["--elemento", VALVE_10, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["ok"], true, "{env}");
    assert_eq!(env["data"]["aplicados"], 0, "{env}");
    assert_eq!(env["data"]["guardado"], false, "{env}");
    assert_eq!(
        project_files(&dir),
        before,
        "no revision, no entry, no save"
    );
}

/// The copy folder of `reference` beside the `red.redes` of `dir`, relative to `dir`.
fn copy_of(dir: &Path, reference: &str) -> String {
    let fingerprint = pinned_fingerprint(dir, reference);
    format!("biblioteca/elementos/{}", &fingerprint[..16])
}

/// B2 (r1-adv-4): a copy that another process keeps open cannot be taken out once the `.redes` is
/// written; `fijar` went in all the same: `ok:true`, exit 0, and `data.copias_sin_borrar` names
/// the copy by its folder beside the project, without the folder of the project.
#[cfg(windows)]
#[test]
fn b2_a_copy_held_open_stays_and_fijar_is_ok_naming_it_without_the_project_folder() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = pinned_at_10("fijar-b2-copia-abierta");
    let old = copy_of(&dir, VALVE_10);
    // Read and shared only for reading: removing it fails while it is open (os error 32).
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(dir.join(&old).join("elemento.json"))
        .unwrap();
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--codigo", "VL-111"]);
    drop(held);
    assert_eq!((code, &env["ok"]), (0, &json!(true)), "{env}");
    assert_eq!(env["data"]["guardado"], true, "{env}");
    assert_eq!(env["data"]["copias_sin_borrar"][0]["copia"], old, "{env}");
    let folder = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        !env.to_string().contains(&folder),
        "no path of the project's folder: {env}"
    );
    let project = saved(&dir.join("red.redes"));
    assert_eq!(node(&project, "VL-111")["elemento"]["referencia"], VALVE_11);
    assert!(dir.join(&old).is_dir(), "the copy stayed");
}

/// B1 (r1-adv-3): a project of the folder named in capitals (`otro.REDES`) cites its copies as any
/// other: `fijar` on `red.redes` leaves the copy of `@1.0` it still cites.
#[test]
fn b1_a_project_named_in_capitals_keeps_the_copy_it_cites() {
    let dir = pinned_at_10("fijar-b1-mayusculas");
    let old = copy_of(&dir, VALVE_10);
    std::fs::copy(dir.join("red.redes"), dir.join("otro.REDES")).unwrap();
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "{env}");
    assert!(dir.join(&old).is_dir(), "otro.REDES cites {old}");
    let (code, info) = in_layers(&["-p", "otro.REDES", "proyecto", "info"], &dir);
    assert_eq!(code, 0, "{info}");
    assert_eq!(info["data"]["copias_danadas"], json!([]), "{info}");
}

#[test]
fn ca14_dry_run_gives_the_same_envelope_unsaved_and_changes_no_file() {
    let dir = pinned_at_10("fijar-ca14");
    let before = project_files(&dir);
    let args = ["--elemento", VALVE_11, "--codigo", "VL-111"];
    let mut dry = vec!["--dry-run"];
    dry.extend_from_slice(&args);
    let (code, rehearsed) = fijar(&dir, &dry);
    assert_eq!(code, 0, "{rehearsed}");
    assert_eq!(rehearsed["data"]["guardado"], false, "{rehearsed}");
    assert_eq!(project_files(&dir), before, "--dry-run writes nothing");

    let (code, done) = fijar(&dir, &args);
    assert_eq!(code, 0, "{done}");
    assert_eq!(done["data"]["guardado"], true, "{done}");
    let mut unsaved = done["data"].clone();
    unsaved["guardado"] = json!(false);
    assert_eq!(rehearsed["data"], unsaved, "the same but for guardado");
    assert_eq!(rehearsed["diagnostics"], done["diagnostics"]);
}

#[test]
fn ca06_by_family_the_three_valves_change_with_one_tree_and_one_entry_without_codes() {
    let dir = pinned_at_10_with("fijar-ca06", &["VL-111", "VL-112", "VL-113"]);
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--familia", VALVE_FAMILY]);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["aplicados"], 3, "{env}");
    assert_eq!(
        env["data"]["codigos"],
        json!(["VL-111", "VL-112", "VL-113"]),
        "{env}"
    );
    let after = saved(&dir.join("red.redes"));
    for code in ["VL-111", "VL-112", "VL-113"] {
        assert_eq!(node(&after, code)["elemento"]["referencia"], VALVE_11);
    }
    let trees: Vec<&String> = after["elementos"].as_object().unwrap().keys().collect();
    assert_eq!(trees, vec![VALVE_11], "one tree for the three");
    let entry = &last_command(&after);
    assert_eq!(entry["familia"], VALVE_FAMILY, "{entry}");
    assert!(
        entry
            .get("codigos")
            .is_none_or(|c| c.as_array().is_some_and(Vec::is_empty)),
        "{entry}"
    );
}

#[test]
fn ca09_the_users_layer_shadows_the_official_and_the_journal_keeps_it() {
    let dir = pinned_at_10("fijar-ca09");
    publish(&dir, "usuario", &valve("1.1"));
    let unlayered = "valvulas/compuerta-bridada@1.1";
    let (code, env) = fijar(&dir, &["--elemento", unlayered, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "{env}");
    assert!(
        codes(&env).contains(&"W_ELEMENTO_SOMBREADO".to_string()),
        "{env}"
    );
    let won = "usuario/valvulas/compuerta-bridada@1.1";
    assert_eq!(env["data"]["referencia"], won, "{env}");
    let after = saved(&dir.join("red.redes"));
    assert_eq!(node(&after, "VL-111")["elemento"]["referencia"], won);
    assert_eq!(node(&after, "VL-111")["elemento"]["pedida"], unlayered);
    let entry = &last_command(&after);
    assert_eq!(entry["elemento"], won, "{entry}");
    assert_eq!(entry["huella"], listed_fingerprint(&dir, won), "{entry}");
}

#[test]
fn ca04_the_batch_leaves_the_project_as_fijar_and_a_failing_second_command_leaves_it_intact() {
    let dir = pinned_at_10("fijar-ca04");
    imported(&dir, "lote.redes", &["VL-111"]);
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "{env}");
    let asked = json!({ "op": "asignar_elemento", "elemento": VALVE_11, "codigos": ["VL-111"] });
    let lote = batch(&dir, "lote.json", std::slice::from_ref(&asked));
    let (code, env) = in_layers(&["-p", "lote.redes", "aplicar", "--comandos", &lote], &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["efectos"][0]["op"], "asignar_elemento", "{env}");
    let (by_cli, by_batch) = (
        saved(&dir.join("red.redes")),
        saved(&dir.join("lote.redes")),
    );
    assert_eq!(by_batch["elementos"], by_cli["elementos"]);
    assert_eq!(node(&by_batch, "VL-111"), node(&by_cli, "VL-111"));
    assert_eq!(by_batch["revision"], by_cli["revision"]);
    assert_eq!(
        journal(&by_batch).last().unwrap()["comando"],
        journal(&by_cli).last().unwrap()["comando"]
    );

    imported(&dir, "intacto.redes", &["VL-111"]);
    let failing = json!({ "op": "asignar_elemento", "elemento": VALVE_11, "codigos": ["XX-999"] });
    let lote = batch(&dir, "falla.json", &[asked, failing]);
    let before = std::fs::read(dir.join("intacto.redes")).unwrap();
    let (code, env) = in_layers(
        &["-p", "intacto.redes", "aplicar", "--comandos", &lote],
        &dir,
    );
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["ok"], false, "{env}");
    assert_eq!(env["data"]["indice"], 1, "the second command fails: {env}");
    assert_eq!(std::fs::read(dir.join("intacto.redes")).unwrap(), before);
}

#[test]
fn ca05_the_journal_entry_pins_the_same_elsewhere_and_is_refused_once_the_bytes_changed() {
    let dir = pinned_at_10("fijar-ca05");
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "{env}");
    let entry = journal(&saved(&dir.join("red.redes"))).last().unwrap()["comando"].clone();
    let fingerprint = entry["huella"].as_str().unwrap().to_string();
    let lote = batch(&dir, "copiado.json", std::slice::from_ref(&entry));

    imported(&dir, "otro.redes", &["VL-111"]);
    let (code, env) = in_layers(&["-p", "otro.redes", "aplicar", "--comandos", &lote], &dir);
    assert_eq!(code, 0, "{env}");
    let other = saved(&dir.join("otro.redes"));
    assert_eq!(node(&other, "VL-111")["elemento"]["referencia"], VALVE_11);
    assert_eq!(
        other["elementos"][VALVE_11]["arbol"][0]["huella"],
        fingerprint
    );

    imported(&dir, "tercero.redes", &["VL-111"]);
    let mut altered = valve("1.1");
    altered["autor"] = json!("otro autor");
    publish(&dir, "oficial", &altered);
    let now = listed_fingerprint(&dir, VALVE_11);
    assert_ne!(now, fingerprint);
    let before = std::fs::read(dir.join("tercero.redes")).unwrap();
    let (code, env) = in_layers(
        &["-p", "tercero.redes", "aplicar", "--comandos", &lote],
        &dir,
    );
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["ok"], false, "{env}");
    let message = first_error(&env)["message"].as_str().unwrap();
    assert!(
        message.contains(&fingerprint) && message.contains(&now),
        "both fingerprints: {env}"
    );
    assert_eq!(std::fs::read(dir.join("tercero.redes")).unwrap(), before);
}

/// Copies the project and its pinned copies, nothing of the layers, to `to`.
fn copy_project(from: &Path, to: &Path) {
    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let target = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy_dir(&path, &target);
            } else {
                std::fs::copy(&path, &target).unwrap();
            }
        }
    }
    std::fs::create_dir_all(to).unwrap();
    std::fs::copy(from.join("red.redes"), to.join("red.redes")).unwrap();
    copy_dir(&from.join("biblioteca"), &to.join("biblioteca"));
}

#[test]
fn ca13_the_project_copied_elsewhere_counts_the_same_without_any_layer() {
    let dir = pinned_at_10("fijar-ca13");
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "{env}");
    let elsewhere = scratch_dir("fijar-ca13-copia");
    copy_project(&dir, &elsewhere);

    let bill = ["-p", "red.redes", "cantidades", "--grupo", "despiece"];
    let (code, here) = without_layers(&bill, &dir);
    assert_eq!(code, 0, "{here}");
    let (code, there) = without_layers(&bill, &elsewhere);
    assert_eq!(code, 0, "{there}");
    assert_eq!(there["data"], here["data"]);

    let again = [
        "-p",
        "red.redes",
        "biblioteca",
        "fijar",
        "--sin-oficial",
        "--elemento",
        VALVE_11,
        "--codigo",
        "VL-111",
    ];
    let (code, env) = without_layers(&again, &elsewhere);
    assert_eq!(
        code, 0,
        "the pinned reference is taken without layers: {env}"
    );
    assert_eq!(env["data"]["aplicados"], 0, "{env}");
}

#[test]
fn without_official_the_official_layer_takes_no_part_in_fijar() {
    let dir = pinned_at_10("fijar-sin-oficial");
    let env = assert_refused_intact(
        &dir,
        &[
            "--sin-oficial",
            "--elemento",
            VALVE_11,
            "--codigo",
            "VL-111",
        ],
    );
    assert_eq!(first_error(&env)["code"], "E_BIB_REFERENCIA", "{env}");
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "with the official layer it is pinned: {env}");
}

#[test]
fn the_schema_publishes_biblioteca_fijar() {
    let (code, env) = in_layers(&["esquema"], &scratch_dir("fijar-esquema"));
    assert_eq!(code, 0, "{env}");
    let text = env.to_string();
    assert!(text.contains("\"biblioteca fijar\""), "the order");
    assert!(text.contains("asignar_elemento"), "the op");
}

/// CA-15: `asignar_elemento` took the place of `asignar_modelo`, with the same number of `op` as
/// before the change, and `biblioteca aplicar` is no longer published as a command.
#[test]
fn ca15_the_schema_has_seventeen_ops_with_asignar_elemento_and_no_biblioteca_aplicar() {
    let (code, env) = in_layers(&["esquema"], &scratch_dir("fijar-ca15"));
    assert_eq!(code, 0, "{env}");
    let ops = env["data"]["comandos_lote"]["ops"].as_array().unwrap();
    let names: Vec<&str> = ops.iter().filter_map(|o| o["op"].as_str()).collect();
    assert_eq!(ops.len(), 17, "{names:?}");
    assert!(!names.contains(&"asignar_modelo"), "{names:?}");
    let op = ops.iter().find(|o| o["op"] == "asignar_elemento").unwrap();
    let fields: Vec<&str> = op["campos"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["nombre"].as_str())
        .collect();
    assert_eq!(
        fields,
        ["elemento", "codigos", "familia", "subtipo", "huella"],
        "{op}"
    );
    assert!(!op["descripcion"].as_str().unwrap().is_empty(), "{op}");
    let commands: Vec<&str> = env["data"]["comandos"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["nombre"].as_str())
        .collect();
    assert!(commands.contains(&"biblioteca fijar"), "{commands:?}");
    assert!(!commands.contains(&"biblioteca aplicar"), "{commands:?}");
}

/// CA-18, D-2 (a): `biblioteca aplicar` is still recognised only to fail with the hint of
/// `biblioteca fijar`, with or without a project, and writes nothing.
#[test]
fn ca18_biblioteca_aplicar_fails_pointing_to_fijar_and_writes_nothing() {
    let dir = pinned_at_10("fijar-ca18-aplicar");
    let before = project_files(&dir);
    for args in [
        &[
            "-p",
            "red.redes",
            "biblioteca",
            "aplicar",
            "--modelo",
            "pozo-tipo",
            "--codigo",
            "VL-111",
        ][..],
        &["biblioteca", "aplicar", "--familia", VALVE_FAMILY][..],
        &["biblioteca", "aplicar"][..],
    ] {
        let (code, env) = in_layers(args, &dir);
        assert_eq!(env["ok"], false, "{args:?}: {env}");
        assert_ne!(code, 0, "{args:?}: {env}");
        let hint = env["error"]["hint"].as_str().unwrap_or_default();
        assert!(hint.contains("redes biblioteca fijar"), "{args:?}: {env}");
        assert_eq!(project_files(&dir), before, "{args:?}: nothing is written");
    }
}

/// `red.redes` of `dir` written again as `name` with the schema of the version before
/// (`redes.project/10`) and, if `journalled`, an `asignar_modelo` entry in its journal.
fn as_version_10(dir: &Path, name: &str, journalled: bool) {
    let mut project = saved(&dir.join("red.redes"));
    project["schema"] = json!("redes.project/10");
    if journalled {
        let mut entries = journal(&project);
        entries.push(json!({
            "revision": project["revision"],
            "comando": {
                "op": "asignar_modelo", "modelo": "pozo-tipo", "codigos": ["VL-111"],
                "biblioteca": "biblioteca.json"
            }
        }));
        project["journal"] = Value::Array(entries);
    }
    std::fs::write(
        dir.join(name),
        serde_json::to_string_pretty(&project).unwrap(),
    )
    .unwrap();
}

/// CA-19, D-3 (a): a `.redes` of the version before, with or without `asignar_modelo` in its
/// journal, is refused with `E_PROJ_SCHEMA` (exit 4) saying the version it has, the one Redes
/// opens and that it is made again by importing the delivery.
#[test]
fn ca19_a_project_of_the_version_before_is_refused_with_both_versions_and_the_hint() {
    let dir = pinned_at_10("fijar-ca19");
    for (name, journalled) in [("sin.redes", false), ("con-modelo.redes", true)] {
        as_version_10(&dir, name, journalled);
        let (code, env) = in_layers(&["-p", name, "proyecto", "info"], &dir);
        assert_eq!(code, 4, "{name}: {env}");
        assert_eq!(env["ok"], false, "{name}: {env}");
        let error = first_error(&env);
        assert_eq!(error["code"], "E_PROJ_SCHEMA", "{name}: {env}");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains("redes.project/10"), "{name}: {message}");
        assert!(message.contains("redes.project/11"), "{name}: {message}");
        assert!(message.contains("reimportando"), "{name}: {message}");
    }
    let current = saved(&dir.join("red.redes"));
    assert_eq!(current["schema"], "redes.project/11");
}

/// CA-19: the `.redes` the repository keeps open in the version of today.
#[test]
fn ca19_the_projects_of_the_repository_open_in_the_current_version() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let dir = scratch_dir("fijar-ca19-demo");
    let mut projects = 0;
    for entry in std::fs::read_dir(&demo).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.ends_with(".redes") || name.ends_with(".redes-terreno") {
            std::fs::copy(&path, dir.join(&name)).unwrap();
            projects += usize::from(name.ends_with(".redes"));
        }
    }
    assert!(projects >= 4, "{projects}");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        if !name.ends_with(".redes") {
            continue;
        }
        assert_eq!(
            saved(&dir.join(&name))["schema"],
            "redes.project/11",
            "{name}"
        );
        let (code, env) = without_layers(&["-p", &name, "proyecto", "info"], &dir);
        assert_eq!(code, 0, "{name}: {env}");
    }
}

// ---- W_ELEMENTO_ALTERADO on opening (ticket 07: CA-10, CA-03, D-1 (a)) ----

const ALTERED: &str = "W_ELEMENTO_ALTERADO";

/// Rewrites the index of the official layer under `dir`, as whoever publishes does.
fn reindex(dir: &Path) {
    let layer = dir.join("oficial");
    let (code, env) = in_layers(
        &[
            "biblioteca",
            "validar",
            "--capa",
            layer.to_str().unwrap(),
            "--indexar",
        ],
        dir,
    );
    assert_eq!(code, 0, "{env}");
    assert!(layer.join("indice.json").is_file(), "{env}");
}

/// The `W_ELEMENTO_ALTERADO` diagnostics of `env`.
fn altered_warnings(env: &Value) -> Vec<Value> {
    env["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["code"] == ALTERED)
        .cloned()
        .collect()
}

/// The fingerprint `red.redes` under `dir` pinned for `reference`.
fn pinned_fingerprint(dir: &Path, reference: &str) -> String {
    saved(&dir.join("red.redes"))["elementos"][reference]["arbol"][0]["huella"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn ca10_an_altered_and_reindexed_version_warns_on_opening_and_the_project_stays_with_its_copy() {
    let dir = pinned_at_10("alterado-ca10");
    reindex(&dir);
    let pinned = pinned_fingerprint(&dir, VALVE_10);
    let bill = ["-p", "red.redes", "cantidades", "--grupo", "despiece"];
    let (code, counted_before) = in_layers(&bill, &dir);
    assert_eq!(code, 0, "{counted_before}");
    assert!(
        altered_warnings(&counted_before).is_empty(),
        "the layer as pinned: {counted_before}"
    );

    let mut altered = valve("1.0");
    altered["autor"] = json!("otro autor");
    publish(&dir, "oficial", &altered);
    reindex(&dir);
    let now = listed_fingerprint(&dir, VALVE_10);
    assert_ne!(now, pinned);
    let files_before = project_files(&dir);

    for order in [
        &bill[..],
        &["-p", "red.redes", "validar"][..],
        &["-p", "red.redes", "proyecto", "info"][..],
    ] {
        let (code, env) = in_layers(order, &dir);
        assert_eq!(code, 0, "{order:?}: {env}");
        let warnings = altered_warnings(&env);
        assert_eq!(warnings.len(), 1, "{order:?}: one warning: {env}");
        let warning = &warnings[0];
        assert_eq!(warning["severity"], "warning", "{env}");
        let message = warning["message"].as_str().unwrap();
        for part in [VALVE_10, "VL-111", pinned.as_str(), now.as_str()] {
            assert!(message.contains(part), "{order:?}: {part} in {message}");
        }
        let layer_root = dir.join("oficial").display().to_string();
        assert!(
            !env.to_string().contains(&layer_root.replace('\\', "\\\\")),
            "SEG: the layer's folder is not named: {env}"
        );
        assert_eq!(warning["details"]["referencia"], VALVE_10, "{env}");
        assert_eq!(warning["details"]["nodos"], json!(["VL-111"]), "{env}");
        assert_eq!(warning["details"]["huella_proyecto"], pinned, "{env}");
        assert_eq!(warning["details"]["huella_capa"], now, "{env}");
        if order == &bill[..] {
            assert_eq!(
                env["data"], counted_before["data"],
                "counted the same with its copy"
            );
        }
    }
    assert_eq!(
        project_files(&dir),
        files_before,
        "no file of the project changes"
    );
    assert_eq!(pinned_fingerprint(&dir, VALVE_10), pinned);
}

#[test]
fn ca03_publishing_11_without_pinning_changes_neither_the_project_nor_its_bill_nor_warns() {
    let dir = scratch_dir("alterado-ca03");
    publish(&dir, "oficial", &valve("1.0"));
    imported(&dir, "red.redes", &["VL-111"]);
    reindex(&dir);
    let bill = ["-p", "red.redes", "cantidades", "--grupo", "despiece"];
    let (code, before) = in_layers(&bill, &dir);
    assert_eq!(code, 0, "{before}");
    std::fs::copy(dir.join("red.redes"), dir.join("anterior.redes")).unwrap();
    let files_before = project_files(&dir);

    publish(&dir, "oficial", &valve("1.1"));
    reindex(&dir);
    let (code, after) = in_layers(&bill, &dir);
    assert_eq!(code, 0, "{after}");
    assert_eq!(
        after["data"].to_string(),
        before["data"].to_string(),
        "the same bill byte for byte"
    );
    assert_eq!(codes(&after), codes(&before), "no new warning: {after}");
    assert!(altered_warnings(&after).is_empty(), "{after}");
    let project = saved(&dir.join("red.redes"));
    assert_eq!(node(&project, "VL-111")["elemento"]["referencia"], VALVE_10);
    assert_eq!(project_files(&dir), files_before, "nothing rewritten");

    let (code, diff) = in_layers(
        &[
            "proyecto",
            "diff",
            "--a",
            "anterior.redes",
            "--b",
            "red.redes",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{diff}");
    assert_eq!(diff["data"]["resumen"]["sin_cambios"], true, "{diff}");
}

#[test]
fn fia_an_unreadable_index_or_no_layers_or_without_official_give_no_warning_and_the_order_runs() {
    let dir = pinned_at_10("alterado-fia");
    let mut altered = valve("1.0");
    altered["autor"] = json!("otro autor");
    publish(&dir, "oficial", &altered);
    reindex(&dir);
    let info = ["-p", "red.redes", "proyecto", "info"];
    let (_, env) = in_layers(&info, &dir);
    assert_eq!(altered_warnings(&env).len(), 1, "the setting warns: {env}");

    let (code, env) = without_layers(&info, &dir);
    assert_eq!(code, 0, "{env}");
    assert!(altered_warnings(&env).is_empty(), "without layers: {env}");

    // Refused, because the reference is the official layer's, and without that layer's warning.
    let (_, env) = fijar(
        &dir,
        &[
            "--sin-oficial",
            "--elemento",
            VALVE_10,
            "--codigo",
            "VL-111",
        ],
    );
    assert_eq!(first_error(&env)["code"], "E_BIB_REFERENCIA", "{env}");
    assert!(
        altered_warnings(&env).is_empty(),
        "the official layer takes no part with --sin-oficial: {env}"
    );

    std::fs::write(dir.join("oficial").join("indice.json"), b"{ no es json").unwrap();
    let (code, env) = in_layers(&info, &dir);
    assert_eq!(code, 0, "{env}");
    assert!(altered_warnings(&env).is_empty(), "unreadable index: {env}");
}

#[test]
fn fia_a_project_without_pinned_elements_reads_no_layer() {
    let dir = scratch_dir("alterado-sin-fijados");
    std::fs::create_dir_all(dir.join("oficial")).unwrap();
    std::fs::write(dir.join("oficial").join("indice.json"), b"{ no es json").unwrap();
    let (code, env) = in_layers(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "Vacío",
            "--crs",
            "EPSG:32717",
            "--salida",
            "red.redes",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{env}");
    let (code, env) = in_layers(&["-p", "red.redes", "proyecto", "info"], &dir);
    assert_eq!(code, 0, "{env}");
    assert!(
        codes(&env).is_empty(),
        "no layer read, nothing warned: {env}"
    );
}

#[test]
fn ca15_the_schema_publishes_w_elemento_alterado() {
    let (code, env) = in_layers(&["esquema"], &scratch_dir("alterado-ca15"));
    assert_eq!(code, 0, "{env}");
    assert!(env.to_string().contains(ALTERED), "{env}");
}

// ---- Feature test (ticket 08) ----

/// Feature test of `fijar-elemento` (docs/02 §8, the demo `demos/fijar-elemento.tape`), in the
/// demo's order: VL-111 and VL-112 pinned at `@1.0`; publishing `@1.1` leaves the bill byte for
/// byte (CA-03); `biblioteca fijar` moves VL-111 to `@1.1` with its fingerprint in the envelope and
/// in one journal entry (CA-01); that entry copied to a batch pins the same elsewhere (CA-04,
/// CA-05); and once `@1.0` is altered in the layer and reindexed, opening warns
/// `W_ELEMENTO_ALTERADO` for VL-112, which still has it, and counts the same (CA-10).
#[test]
fn feature_fijar_elemento_a_new_version_is_pinned_by_hand_journalled_and_an_altered_one_warns() {
    let dir = scratch_dir("feature-fijar-elemento");
    publish(&dir, "oficial", &valve("1.0"));
    imported(&dir, "red.redes", &["VL-111", "VL-112"]);
    imported(&dir, "otra.redes", &["VL-111"]);
    reindex(&dir);
    let bill = ["-p", "red.redes", "cantidades", "--grupo", "despiece"];
    let (code, counted_at_10) = in_layers(&bill, &dir);
    assert_eq!(code, 0, "{counted_at_10}");

    // CA-03: publishing @1.1 changes nothing until someone pins it.
    publish(&dir, "oficial", &valve("1.1"));
    reindex(&dir);
    let (code, counted) = in_layers(&bill, &dir);
    assert_eq!(code, 0, "{counted}");
    assert_eq!(
        counted["data"].to_string(),
        counted_at_10["data"].to_string(),
        "CA-03: the same bill byte for byte"
    );
    assert!(altered_warnings(&counted).is_empty(), "{counted}");

    // CA-01: fijar moves VL-111 alone, with the fingerprint of @1.1 in the envelope and the journal.
    let before = saved(&dir.join("red.redes"));
    let (code, env) = fijar(&dir, &["--elemento", VALVE_11, "--codigo", "VL-111"]);
    assert_eq!(code, 0, "{env}");
    let fingerprint = listed_fingerprint(&dir, VALVE_11);
    assert_eq!(env["data"]["aplicados"], 1, "{env}");
    assert_eq!(env["data"]["huella"], fingerprint, "{env}");
    let after = saved(&dir.join("red.redes"));
    assert_eq!(node(&after, "VL-111")["elemento"]["referencia"], VALVE_11);
    assert_eq!(node(&after, "VL-112")["elemento"]["referencia"], VALVE_10);
    assert_eq!(journal(&after).len(), journal(&before).len() + 1);
    let entry = last_command(&after);
    assert_eq!(entry["op"], "asignar_elemento", "{entry}");
    assert_eq!(entry["elemento"], VALVE_11, "{entry}");
    assert_eq!(entry["huella"], fingerprint, "{entry}");
    assert_eq!(entry["codigos"], json!(["VL-111"]), "{entry}");

    // CA-04, CA-05: the entry copied to a batch pins the same reference and fingerprint elsewhere.
    let lote = batch(&dir, "lote.json", std::slice::from_ref(&entry));
    let (code, env) = in_layers(&["-p", "otra.redes", "aplicar", "--comandos", &lote], &dir);
    assert_eq!(code, 0, "{env}");
    let other = saved(&dir.join("otra.redes"));
    assert_eq!(node(&other, "VL-111")["elemento"]["referencia"], VALVE_11);
    assert_eq!(other["elementos"][VALVE_11], after["elementos"][VALVE_11]);
    assert_eq!(last_command(&other), entry);

    // CA-10: @1.0 altered in the layer and reindexed; VL-112 still has it.
    let pinned = pinned_fingerprint(&dir, VALVE_10);
    let (code, counted_before) = in_layers(&bill, &dir);
    assert_eq!(code, 0, "{counted_before}");
    let mut altered = valve("1.0");
    altered["autor"] = json!("otro autor");
    publish(&dir, "oficial", &altered);
    reindex(&dir);
    let now = listed_fingerprint(&dir, VALVE_10);
    assert_ne!(now, pinned);
    let files_before = project_files(&dir);
    let (code, env) = in_layers(&bill, &dir);
    assert_eq!(code, 0, "{env}");
    let warnings = altered_warnings(&env);
    assert_eq!(warnings.len(), 1, "{env}");
    assert_eq!(warnings[0]["details"]["referencia"], VALVE_10, "{env}");
    assert_eq!(warnings[0]["details"]["nodos"], json!(["VL-112"]), "{env}");
    assert_eq!(warnings[0]["details"]["huella_proyecto"], pinned, "{env}");
    assert_eq!(warnings[0]["details"]["huella_capa"], now, "{env}");
    assert_eq!(
        env["data"], counted_before["data"],
        "counted the same with its copy"
    );
    assert_eq!(
        project_files(&dir),
        files_before,
        "no file of the project changes"
    );
}
