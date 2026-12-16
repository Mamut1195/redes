//! The hierarchical library on the real binary (F25, docs/28).
//!
//! F25-01: `redes biblioteca validar --elemento` checks one element against `redes.biblioteca/1`:
//! a valid base piece is `estado: valido` with its triangles measured and nothing written; each
//! missing field gives its code with the file and the field.
//!
//! F25-02: a hostile element (a path or a junction out of its folder, an executable, an enormous
//! manifest) is refused with its code and the layer left intact; a recipe in `fuente/` is data and
//! is never run.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use serde_json::{Value, json};

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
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
                   "extras": {"redes_parte": part, "redes_material": "acero_8_8_galvanizado"}}],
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

/// The bolt of docs/28 §5.5: a base piece (level 0) with the 12 triangles of its box.
fn bolt() -> Value {
    json!({
        "schema": "redes.biblioteca/1",
        "id": "pernos/hexagonal-iso4017",
        "version": "1.0",
        "nivel": 0,
        "nombre": "Perno hexagonal de rosca completa ISO 4017",
        "unidades": "m",
        "modelo": "modelo.glb",
        "origen": { "herramienta": "blender", "version": "5.1" },
        "licencia": "CC-BY-4.0",
        "autor": "Redes",
        "ficha": {
            "material": "acero_8_8_galvanizado", "unidad_conteo": "u", "se_cuenta": true,
            "fuente": { "tipo": "norma", "cita": "ISO 4017:2022, tabla 1 (s, k, e por rosca)" }
        },
        "parametros": {
            "rosca": { "unidad": "-", "valores": ["M12", "M16", "M20", "M24", "M27"] },
            "largo_mm": { "unidad": "mm", "rango": [30, 200, 5] }
        },
        "despiece": [
            { "componente": "perno", "descripcion": "perno hexagonal", "cantidad": 1, "unidad": "u",
              "material": "acero_8_8_galvanizado", "fuente": "ISO 4017:2022" }
        ],
        "triangulos": 12
    })
}

/// A layer folder holding the element at `pernos/hexagonal-iso4017/1.0/`.
fn element(name: &str, manifest: &Value) -> (PathBuf, PathBuf) {
    let layer = scratch_dir(&format!("elemento-{name}"));
    let folder = layer.join("pernos").join("hexagonal-iso4017").join("1.0");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("elemento.json"),
        serde_json::to_string_pretty(manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(
        folder.join("modelo.glb"),
        box_glb("perno", [-0.01, -0.01, 0.0], [0.01, 0.01, 0.06]),
    )
    .unwrap();
    (layer, folder)
}

/// Every file under `dir` with its size and modification time.
fn tree(dir: &Path) -> BTreeMap<PathBuf, (u64, SystemTime)> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let meta = std::fs::metadata(&path).unwrap();
        if meta.is_dir() {
            out.extend(tree(&path));
        } else {
            out.insert(path, (meta.len(), meta.modified().unwrap()));
        }
    }
    out
}

fn validate(layer: &Path) -> (i32, Value) {
    run(
        &[
            "biblioteca",
            "validar",
            "--elemento",
            "pernos/hexagonal-iso4017/1.0",
        ],
        layer,
    )
}

fn codes(env: &Value) -> Vec<String> {
    env["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["code"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn a_valid_base_piece_is_valid_measured_and_nothing_is_written() {
    let (layer, _) = element("valido", &bolt());
    let before = tree(&layer);
    let (code, env) = validate(&layer);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["ok"], true, "{env}");
    assert_eq!(env["command"], "biblioteca.validar", "{env}");
    let data = &env["data"];
    assert_eq!(data["estado"], "valido", "{env}");
    assert_eq!(data["id"], "pernos/hexagonal-iso4017", "{env}");
    assert_eq!(data["nivel"], 0, "{env}");
    assert_eq!(data["triangulos"]["declarados"], 12, "{env}");
    assert_eq!(data["triangulos"]["medidos"], 12, "{env}");
    assert_eq!(data["triangulos"]["tope"], 20_000, "{env}");
    assert_eq!(data["despiece"]["estado"], "valido", "{env}");
    assert!(codes(&env).is_empty(), "{env}");
    assert_eq!(tree(&layer), before, "validar wrote in the layer");
}

#[test]
fn each_missing_field_gives_its_code_with_the_file_and_the_field() {
    for field in [
        "id",
        "version",
        "nivel",
        "nombre",
        "unidades",
        "origen",
        "licencia",
        "autor",
        "ficha",
        "triangulos",
    ] {
        let mut manifest = bolt();
        manifest.as_object_mut().unwrap().remove(field);
        let (layer, _) = element(&format!("sin-{field}"), &manifest);
        let (code, env) = validate(&layer);
        assert_ne!(code, 0, "{field}: {env}");
        assert_eq!(env["ok"], false, "{field}: {env}");
        assert_eq!(env["data"]["estado"], "invalido", "{field}: {env}");
        let error = &env["error"];
        assert_eq!(error["code"], "E_BIB_ELEMENTO_INVALIDO", "{field}: {env}");
        assert_eq!(error["field"], field, "{env}");
        assert_eq!(error["details"]["campo"], field, "{env}");
        let file = error["details"]["archivo"].as_str().unwrap();
        assert!(file.ends_with("elemento.json"), "{env}");
        let message = error["message"].as_str().unwrap();
        assert!(
            message.contains("elemento.json") && message.contains(&format!("«{field}»")),
            "{env}"
        );
    }
}

#[test]
fn units_connections_and_heavy_meshes_have_their_own_codes() {
    let mut manifest = bolt();
    manifest["unidades"] = json!("mm");
    let (layer, _) = element("milimetros", &manifest);
    let (code, env) = validate(&layer);
    assert_ne!(code, 0, "{env}");
    assert_eq!(codes(&env), ["E_BIB_UNIDADES"], "{env}");

    manifest = bolt();
    manifest["nivel"] = json!(1);
    manifest["conexiones"] = json!([
        {"nombre": "entrada", "pos": [-0.01, 0, 0.03], "eje": [-1, 0, 0], "union": "brida"}
    ]);
    let (layer, _) = element("conexion", &manifest);
    let (code, env) = validate(&layer);
    assert_ne!(code, 0, "{env}");
    assert_eq!(codes(&env), ["E_BIB_CONEXION"], "{env}");

    manifest = bolt();
    manifest["triangulos"] = json!(12);
    manifest["ficha"]["fuente"]["tipo"] = json!("dibujo");
    let (layer, _) = element("dibujo", &manifest);
    let (code, env) = validate(&layer);
    assert_eq!(code, 0, "warnings never fail: {env}");
    assert_eq!(env["ok"], true, "{env}");
    assert_eq!(env["data"]["estado"], "con_avisos", "{env}");
    assert_eq!(env["data"]["despiece"]["estado"], "invalido", "{env}");
    assert_eq!(codes(&env), ["W_DESPIECE_CANTIDAD"], "{env}");
}

#[test]
fn the_schema_publishes_the_codes_of_the_element() {
    let dir = scratch_dir("esquema-elemento");
    let (code, env) = run(&["esquema"], &dir);
    assert_eq!(code, 0, "{env}");
    let codes = env["data"]["codigos_error"].to_string();
    for c in [
        "E_BIB_ELEMENTO_INVALIDO",
        "E_BIB_UNIDADES",
        "E_BIB_CONEXION",
        "E_BIB_RUTA_FUERA",
        "E_BIB_ARCHIVO_NO_ADMITIDO",
        "E_BIB_ELEMENTO_GRANDE",
        "W_BIB_TRIANGULOS",
    ] {
        assert!(codes.contains(c), "missing {c}");
    }
    assert!(
        env["data"]["comandos"]
            .to_string()
            .contains("biblioteca validar"),
        "{env}"
    );
}

// F25-02: a hostile element, from the versioned fixtures of `tests/fixtures/elemento_hostil`.

fn hostile_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("elemento_hostil")
        .join(name)
}

fn error_code(env: &Value) -> &str {
    env["error"]["code"].as_str().unwrap_or_default()
}

#[test]
fn a_path_out_of_the_folder_is_refused_unread_and_the_layer_is_left_intact() {
    let fixture: Value =
        serde_json::from_slice(&std::fs::read(hostile_fixture("rutas_fuera.json")).unwrap())
            .unwrap();
    let paths = fixture["modelo"].as_array().unwrap();
    assert!(paths.len() >= 9, "{fixture}");
    for path in paths {
        let mut manifest = bolt();
        manifest["modelo"] = path.clone();
        let (layer, _) = element("ruta-fuera", &manifest);
        let outside = layer.join("pernos").join("otro");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(
            outside.join("x.glb"),
            box_glb("perno", [-0.01, -0.01, 0.0], [0.01, 0.01, 0.06]),
        )
        .unwrap();
        let before = tree(&layer);
        let (code, env) = validate(&layer);
        assert_ne!(code, 0, "{path}: {env}");
        assert_eq!(env["ok"], false, "{path}: {env}");
        assert_eq!(error_code(&env), "E_BIB_RUTA_FUERA", "{path}: {env}");
        assert_eq!(env["error"]["field"], "modelo", "{path}: {env}");
        assert_eq!(env["data"]["triangulos"]["medidos"], Value::Null, "{env}");
        assert_eq!(tree(&layer), before, "{path}: validar wrote in the layer");
    }
}

#[test]
fn a_junction_that_leads_out_of_the_folder_is_refused() {
    let mut manifest = bolt();
    manifest["modelo"] = json!("mallas/modelo.glb");
    let (layer, folder) = element("enlace", &manifest);
    let outside = layer.join("otro");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(
        outside.join("modelo.glb"),
        box_glb("perno", [-0.01, -0.01, 0.0], [0.01, 0.01, 0.06]),
    )
    .unwrap();
    let made = Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(folder.join("mallas"))
        .arg(&outside)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let before = tree(&layer);
    let (code, env) = validate(&layer);
    assert_ne!(code, 0, "{env}");
    assert_eq!(
        codes(&env),
        ["E_BIB_RUTA_FUERA", "E_BIB_RUTA_FUERA"],
        "{env}"
    );
    assert_eq!(env["data"]["triangulos"]["medidos"], Value::Null, "{env}");
    assert_eq!(tree(&layer), before, "validar wrote in the layer");
}

#[test]
fn an_executable_is_refused_and_a_recipe_in_its_source_folder_is_never_run() {
    let (layer, folder) = element("ejecutable", &bolt());
    std::fs::copy(hostile_fixture("instalar.bat"), folder.join("instalar.bat")).unwrap();
    let before = tree(&layer);
    let (code, env) = validate(&layer);
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["ok"], false, "{env}");
    assert_eq!(codes(&env), ["E_BIB_ARCHIVO_NO_ADMITIDO"], "{env}");
    assert!(
        env["error"]["message"]
            .as_str()
            .unwrap()
            .contains("instalar.bat"),
        "{env}"
    );
    assert_eq!(tree(&layer), before, "validar ran or wrote something");

    let (layer, folder) = element("receta", &bolt());
    std::fs::create_dir_all(folder.join("fuente")).unwrap();
    std::fs::copy(
        hostile_fixture("fuente/receta.py"),
        folder.join("fuente").join("receta.py"),
    )
    .unwrap();
    let before = tree(&layer);
    let (code, env) = validate(&layer);
    assert_eq!(code, 0, "a recipe in fuente/ is data: {env}");
    assert_eq!(env["data"]["estado"], "valido", "{env}");
    assert_eq!(
        tree(&layer),
        before,
        "the recipe ran: EJECUTADO.txt appeared"
    );
}

#[test]
fn an_enormous_manifest_is_not_parsed() {
    let (layer, folder) = element("enorme", &bolt());
    let mut text = serde_json::to_vec(&bolt()).unwrap();
    text.resize(8 * 1024 * 1024 + 1, b' ');
    std::fs::write(folder.join("elemento.json"), text).unwrap();
    let (code, env) = validate(&layer);
    assert_ne!(code, 0, "{env}");
    assert_eq!(codes(&env), ["E_BIB_ELEMENTO_GRANDE"], "{env}");
    assert_eq!(env["data"]["id"], Value::Null, "{env}");
}

// F25-03: the layers, their versions and their index. The tests name every layer's folder, so
// none reads or writes the user's real profile.

/// The binary with the three layers of one test: `oficial/`, `empresa/elementos/` and `usuario/`
/// under `dir`.
fn in_layers(args: &[&str], dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_redes"));
    command
        .args(args)
        .current_dir(dir)
        .env("REDES_BIBLIOTECA_OFICIAL", dir.join("oficial"))
        .env("REDES_BIBLIOTECA", dir.join("empresa"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario"))
        .env_remove("APPDATA");
    command
}

fn run_in_layers(args: &[&str], dir: &Path) -> (i32, Value) {
    envelope_of(&in_layers(args, dir).output().expect("runs the binary"))
}

fn envelope_of(out: &std::process::Output) -> (i32, Value) {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope =
        serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout}"));
    (out.status.code().unwrap_or(-1), envelope)
}

/// Copies the element in `from` into `to`.
fn copy_element(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for file in ["elemento.json", "modelo.glb"] {
        std::fs::copy(from.join(file), to.join(file)).unwrap();
    }
}

/// The bolt at `version`, delivered in `dir/entrega/<version>/pernos/hexagonal-iso4017/<version>`.
fn delivered_bolt(dir: &Path, version: &str) -> PathBuf {
    let folder = dir
        .join("entrega")
        .join(version)
        .join("pernos")
        .join("hexagonal-iso4017")
        .join(version);
    std::fs::create_dir_all(&folder).unwrap();
    let mut manifest = bolt();
    manifest["version"] = json!(version);
    std::fs::write(
        folder.join("elemento.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(
        folder.join("modelo.glb"),
        box_glb("perno", [-0.01, -0.01, 0.0], [0.01, 0.01, 0.06]),
    )
    .unwrap();
    folder
}

fn import_args<'a>(folder: &'a Path, layer: &'a str) -> [&'a str; 6] {
    [
        "biblioteca",
        "importar",
        "--elemento",
        folder.to_str().unwrap(),
        "--capa",
        layer,
    ]
}

fn import(dir: &Path, folder: &Path, layer: &str) -> (i32, Value) {
    run_in_layers(&import_args(folder, layer), dir)
}

/// Layer, version and shadowing layer of each element `lista` gives.
fn listed(env: &Value) -> Vec<(String, String, Value)> {
    env["data"]["elementos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["capa"].as_str().unwrap().to_string(),
                e["version"].as_str().unwrap().to_string(),
                e["sombreado_por"].clone(),
            )
        })
        .collect()
}

fn versions_listed(env: &Value) -> Vec<String> {
    listed(env).into_iter().map(|(_, v, _)| v).collect()
}

#[test]
fn importing_an_element_copies_it_into_the_layer_and_indexes_it() {
    let dir = scratch_dir("capas-importar");
    let folder = delivered_bolt(&dir, "1.0");
    let (code, env) = import(&dir, &folder, "usuario");
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["command"], "biblioteca.importar", "{env}");
    assert_eq!(
        env["data"]["referencia"], "usuario/pernos/hexagonal-iso4017@1.0",
        "{env}"
    );
    let copy = dir
        .join("usuario")
        .join("pernos")
        .join("hexagonal-iso4017")
        .join("1.0");
    assert_eq!(
        std::fs::read(copy.join("modelo.glb")).unwrap(),
        std::fs::read(folder.join("modelo.glb")).unwrap()
    );
    let index: Value =
        serde_json::from_slice(&std::fs::read(dir.join("usuario").join("indice.json")).unwrap())
            .unwrap();
    assert_eq!(index["schema"], "redes.biblioteca.indice/1", "{index}");
    assert_eq!(
        index["elementos"][0]["ruta"],
        "pernos/hexagonal-iso4017/1.0"
    );

    let (code, env) = run_in_layers(&["biblioteca", "lista", "--capa", "usuario"], &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(
        listed(&env),
        [("usuario".into(), "1.0".into(), Value::Null)]
    );
    assert_eq!(env["data"]["capas"][0]["indice"], "usado", "{env}");

    let (code, env) = import(&dir, &folder, "usuario");
    assert_eq!(code, 0, "the same version again is not an edit: {env}");
    assert_eq!(env["data"]["ya_estaba"], true, "{env}");
}

#[test]
fn a_refused_element_leaves_the_layer_intact() {
    let dir = scratch_dir("capas-rechazado");
    let (code, env) = import(&dir, &delivered_bolt(&dir, "1.0"), "usuario");
    assert_eq!(code, 0, "{env}");
    let folder = delivered_bolt(&dir, "1.1");
    std::fs::write(folder.join("instalar.bat"), "echo hola").unwrap();
    let layer = dir.join("usuario");
    let before = tree(&layer);
    let (code, env) = import(&dir, &folder, "usuario");
    assert_ne!(code, 0, "{env}");
    assert_eq!(error_code(&env), "E_BIB_ARCHIVO_NO_ADMITIDO", "{env}");
    assert_eq!(env["data"]["destino"], Value::Null, "{env}");
    assert_eq!(tree(&layer), before, "a refused element touched the layer");

    let republished = delivered_bolt(&dir.join("otra"), "1.0");
    let mut manifest = bolt();
    manifest["autor"] = json!("otro autor");
    std::fs::write(
        republished.join("elemento.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let (code, env) = import(&dir, &republished, "usuario");
    assert_eq!(code, 5, "{env}");
    assert_eq!(error_code(&env), "E_BIB_VERSION_PUBLICADA", "{env}");
    assert_eq!(tree(&layer), before, "a published version was touched");
}

#[test]
fn the_user_shadows_the_official_and_without_official_it_takes_no_part() {
    let dir = scratch_dir("capas-sombra");
    let delivered = delivered_bolt(&dir, "1.0");
    let official = dir
        .join("oficial")
        .join("pernos")
        .join("hexagonal-iso4017")
        .join("1.0");
    copy_element(&delivered, &official);
    let (code, env) = import(&dir, &delivered, "usuario");
    assert_eq!(code, 0, "{env}");

    let (code, env) = run_in_layers(&["biblioteca", "lista", "--capa", "todas"], &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(
        listed(&env),
        [
            ("usuario".into(), "1.0".into(), Value::Null),
            ("oficial".into(), "1.0".into(), json!("usuario")),
        ],
        "{env}"
    );
    let (code, env) = run_in_layers(&["biblioteca", "lista", "--sin-oficial"], &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(
        listed(&env),
        [("usuario".into(), "1.0".into(), Value::Null)]
    );
    assert_eq!(env["data"]["sin_oficial"], true, "{env}");

    let (code, env) = run_in_layers(
        &["biblioteca", "lista", "--capa", "oficial", "--sin-oficial"],
        &dir,
    );
    assert_eq!(code, 2, "{env}");
    assert_eq!(error_code(&env), "E_BIB_CAPA", "{env}");
}

#[test]
fn two_imports_at_once_keep_both() {
    let dir = scratch_dir("capas-a-la-vez");
    let versions = ["1.0", "1.1", "1.2", "1.3"];
    let folders: Vec<PathBuf> = versions.iter().map(|v| delivered_bolt(&dir, v)).collect();
    let children: Vec<_> = folders
        .iter()
        .map(|folder| {
            in_layers(&import_args(folder, "empresa"), &dir)
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    for child in children {
        let (code, env) = envelope_of(&child.wait_with_output().unwrap());
        assert_eq!(code, 0, "{env}");
    }
    let (code, env) = run_in_layers(
        &["biblioteca", "lista", "--capa", "empresa", "--versiones"],
        &dir,
    );
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["capas"][1]["indice"], "usado", "{env}");
    assert_eq!(versions_listed(&env), versions, "{env}");
    let (_, env) = run_in_layers(&["biblioteca", "lista", "--capa", "empresa"], &dir);
    assert_eq!(versions_listed(&env), ["1.3"], "the highest only: {env}");
}

#[test]
fn a_layer_is_validated_and_indexed_and_a_stale_index_warns() {
    let dir = scratch_dir("capas-validar");
    let layer = dir.join("capa");
    let bolts = layer.join("pernos").join("hexagonal-iso4017");
    copy_element(&delivered_bolt(&dir, "1.0"), &bolts.join("1.0"));
    let (code, env) = run_in_layers(&["biblioteca", "validar", "--capa", "capa"], &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["indice"], "ausente", "{env}");
    assert_eq!(env["data"]["elementos"][0]["estado"], "valido", "{env}");
    assert!(
        !layer.join("indice.json").exists(),
        "written without --indexar"
    );

    let indexing = ["biblioteca", "validar", "--capa", "capa", "--indexar"];
    let (code, env) = run_in_layers(&indexing, &dir);
    assert_eq!(code, 0, "{env}");
    assert!(layer.join("indice.json").exists(), "{env}");
    let (_, env) = run_in_layers(&["biblioteca", "validar", "--capa", "capa"], &dir);
    assert_eq!(env["data"]["indice"], "al_dia", "{env}");

    copy_element(&delivered_bolt(&dir, "1.1"), &bolts.join("1.1"));
    let (code, env) = run_in_layers(&["biblioteca", "validar", "--capa", "capa"], &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["indice"], "desactualizado", "{env}");
    assert_eq!(codes(&env), ["W_BIB_INDICE_DESACTUALIZADO"], "{env}");

    // A broken element keeps the index from being written.
    std::fs::write(bolts.join("1.1").join("elemento.json"), "{").unwrap();
    let before = std::fs::read(layer.join("indice.json")).unwrap();
    let (code, env) = run_in_layers(&indexing, &dir);
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["data"]["indexado"], Value::Null, "{env}");
    assert_eq!(std::fs::read(layer.join("indice.json")).unwrap(), before);
}

#[test]
fn the_company_layer_needs_its_folder() {
    let dir = scratch_dir("capas-sin-empresa");
    let folder = delivered_bolt(&dir, "1.0");
    let out = in_layers(&import_args(&folder, "empresa"), &dir)
        .env_remove("REDES_BIBLIOTECA")
        .output()
        .unwrap();
    let (code, env) = envelope_of(&out);
    assert_eq!(code, 2, "{env}");
    assert_eq!(error_code(&env), "E_BIB_CAPA", "{env}");
    assert!(!dir.join("empresa").exists());
}

#[test]
fn the_schema_publishes_the_codes_of_the_layers() {
    let (code, env) = run(&["esquema"], &scratch_dir("capas-esquema"));
    assert_eq!(code, 0, "{env}");
    let text = env.to_string();
    for c in [
        "E_BIB_VERSION_PUBLICADA",
        "E_BIB_CAPA",
        "W_ELEMENTO_SOMBREADO",
        "W_BIB_INDICE_DESACTUALIZADO",
        "W_BIB_ELEMENTO_ILEGIBLE",
    ] {
        assert!(text.contains(c), "{c} missing from esquema");
    }
}

// F25-04: assemblies resolved down to their base pieces, read only.

/// Writes `manifest` where its identity puts it in the layer `layer` under `dir`; the resolver
/// reads manifests only, so no model goes with it.
fn publish(dir: &Path, layer: &str, manifest: &Value) {
    let mut folder = dir.join(layer);
    folder.extend(manifest["id"].as_str().unwrap().split('/'));
    folder.push(manifest["version"].as_str().unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("elemento.json"),
        serde_json::to_string_pretty(manifest).unwrap(),
    )
    .unwrap();
}

/// A valve that holds eight bolts of `bolt_ref`.
fn assembled_valve(bolt_ref: &str) -> Value {
    let mut valve = bolt();
    valve["id"] = json!("valvulas/compuerta-bridada");
    valve["nivel"] = json!(1);
    valve.as_object_mut().unwrap().remove("parametros");
    let instances: Vec<Value> = (0..8)
        .map(|i| json!({ "pos": [0.01 * f64::from(i), 0.0, 0.2], "giro": [0, 0, 0, 1] }))
        .collect();
    valve["componentes"] = json!([{ "parte": "pernos_bonete", "ref": bolt_ref,
        "parametros": { "rosca": "M16", "largo_mm": 60 }, "cantidad": 8, "instancias": instances }]);
    valve["conexiones"] = json!([
        { "nombre": "entrada", "pos": [-0.105, 0, 0], "eje": [-1, 0, 0], "dn_mm": 150, "union": "brida" },
        { "nombre": "salida", "pos": [0.105, 0, 0], "eje": [1, 0, 0], "dn_mm": 150, "union": "brida" }
    ]);
    valve
}

/// The test room: two valves of the official layer, joined outlet to inlet.
fn assembled_room() -> Value {
    let mut room = bolt();
    room["id"] = json!("salas/camara-prueba");
    room["nivel"] = json!(2);
    room.as_object_mut().unwrap().remove("parametros");
    room["componentes"] = json!([
        { "parte": "valvula_1", "ref": "oficial/valvulas/compuerta-bridada@1.0", "cantidad": 1,
          "instancias": [{ "pos": [0, 0, 0], "giro": [0, 0, 0, 1] }] },
        { "parte": "valvula_2", "ref": "oficial/valvulas/compuerta-bridada@1.0", "cantidad": 1,
          "instancias": [{ "pos": [1, 0, 0], "giro": [0, 0, 0, 1] }] }
    ]);
    room["uniones"] = json!([{ "a": "valvula_1.salida", "b": "valvula_2.entrada" }]);
    room
}

/// A folder whose official layer has the bolt at 1.0 and 1.1, the valve (asking the bolt by `@1`
/// and without layer) and the room.
fn assembled_layer(name: &str) -> PathBuf {
    let dir = scratch_dir(name);
    let mut newer = bolt();
    newer["version"] = json!("1.1");
    for manifest in [
        bolt(),
        newer,
        assembled_valve("pernos/hexagonal-iso4017@1"),
        assembled_room(),
    ] {
        publish(&dir, "oficial", &manifest);
    }
    dir
}

#[test]
fn a_room_resolves_to_the_same_tree_twice_and_nothing_is_written() {
    let dir = assembled_layer("ensamble-sala");
    let before = tree(&dir);
    let args = ["biblioteca", "resolver", "oficial/salas/camara-prueba@1.0"];
    let (code, first) = run_in_layers(&args, &dir);
    assert_eq!(code, 0, "{first}");
    let (_, second) = run_in_layers(&args, &dir);
    assert_eq!(first["data"], second["data"]);
    assert_eq!(tree(&dir), before, "resolver writes nothing");
    let data = &first["data"];
    assert_eq!(data["instancias_resueltas"], 18, "{data}");
    assert_eq!(data["instancias_dibujadas"], 18, "{data}");
    assert_eq!(data["profundidad"], 2);
    let elements = data["elementos"].as_array().unwrap();
    let pinned: Vec<&str> = elements
        .iter()
        .map(|e| e["referencia"].as_str().unwrap())
        .collect();
    assert_eq!(
        pinned,
        [
            "oficial/pernos/hexagonal-iso4017@1.1",
            "oficial/salas/camara-prueba@1.0",
            "oficial/valvulas/compuerta-bridada@1.0",
        ]
    );
    assert!(
        elements
            .iter()
            .all(|e| e["huella"].as_str().unwrap().len() == 64)
    );
    let last = &data["instancias"][17];
    assert_eq!(last["subpieza"], "pernos_bonete/16", "{last}");
    assert_eq!(last["ruta"], "valvula_2 1 › pernos_bonete 8");
    let x = last["pos"][0].as_f64().unwrap();
    assert!((x - 1.07).abs() < 1e-12, "{last}");
}

#[test]
fn the_tree_multiplies_the_quantities_down_to_the_base_pieces() {
    let dir = assembled_layer("ensamble-arbol");
    let (code, env) = run_in_layers(&["biblioteca", "arbol", "salas/camara-prueba@1"], &dir);
    assert_eq!(code, 0, "{env}");
    let root = &env["data"]["arbol"];
    assert_eq!(root["elemento"], "oficial/salas/camara-prueba@1.0");
    let valve = &root["componentes"][1];
    assert_eq!(valve["parte"], "valvula_2");
    let bolts = &valve["elemento"]["componentes"][0];
    assert_eq!(bolts["cantidad"], 8);
    assert_eq!(bolts["dibujadas"], 8);
    assert_eq!(
        bolts["elemento"]["ficha"]["fuente"]["cita"],
        "ISO 4017:2022, tabla 1 (s, k, e por rosca)"
    );
    assert_eq!(bolts["elemento"]["parametros"]["rosca"], "M16");
    assert_eq!(root["uniones"][0]["b"], "valvula_2.entrada");
}

#[test]
fn the_total_quantity_multiplies_down_the_levels() {
    let dir = assembled_layer("ensamble-total");
    let mut room = assembled_room();
    room["componentes"] = json!([{ "parte": "valvulas",
        "ref": "oficial/valvulas/compuerta-bridada@1.0", "cantidad": 3 }]);
    room["uniones"] = json!([]);
    room["id"] = json!("salas/tres");
    publish(&dir, "oficial", &room);
    let (code, env) = run_in_layers(&["biblioteca", "arbol", "salas/tres@1.0"], &dir);
    assert_eq!(code, 0, "{env}");
    let valves = &env["data"]["arbol"]["componentes"][0];
    assert_eq!(valves["cantidad_total"], 3);
    assert_eq!(valves["dibujadas"], 0, "counted, not drawn");
    let bolts = &valves["elemento"]["componentes"][0];
    assert_eq!(bolts["cantidad"], 8);
    assert_eq!(bolts["cantidad_total"], 24);
    assert_eq!(env["data"]["instancias_resueltas"], 27);
}

#[test]
fn a_cycle_a_higher_level_or_a_parameter_out_of_range_is_refused() {
    let dir = assembled_layer("ensamble-rechazos");
    // A level-1 valve that holds the level-2 room.
    let mut cyclic = assembled_valve("oficial/salas/camara-prueba@1.0");
    cyclic["id"] = json!("valvulas/ciclo");
    let holder = cyclic["componentes"][0].as_object_mut().unwrap();
    holder.remove("parametros");
    holder.remove("instancias");
    holder.insert("cantidad".into(), json!(1));
    publish(&dir, "oficial", &cyclic);
    let (code, env) = run_in_layers(&["biblioteca", "arbol", "valvulas/ciclo@1.0"], &dir);
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["ok"], false);
    assert_eq!(error_code(&env), "E_BIB_REFERENCIA", "{env}");
    // A room that holds that valve, now of level 2, which holds the room.
    let mut room = assembled_room();
    room["id"] = json!("salas/camara-ciclo");
    room["componentes"] = json!([{ "parte": "v", "ref": "valvulas/ciclo@1.0", "cantidad": 1 }]);
    room["uniones"] = json!([]);
    publish(&dir, "oficial", &room);
    cyclic["nivel"] = json!(2);
    cyclic["componentes"][0]["ref"] = json!("oficial/salas/camara-ciclo@1.0");
    publish(&dir, "oficial", &cyclic);
    let (code, env) = run_in_layers(&["biblioteca", "arbol", "salas/camara-ciclo@1.0"], &dir);
    assert_ne!(code, 0, "{env}");
    assert_eq!(error_code(&env), "E_BIB_CICLO", "{env}");
    let message = env["diagnostics"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("valvulas/ciclo") && message.contains("salas/camara-ciclo"),
        "{message}"
    );

    std::fs::write(dir.join("p.json"), r#"{"largo_mm": 62}"#).unwrap();
    let (code, env) = run_in_layers(
        &[
            "biblioteca",
            "resolver",
            "pernos/hexagonal-iso4017@1.0",
            "--parametros",
            "p.json",
        ],
        &dir,
    );
    assert_ne!(code, 0, "{env}");
    assert_eq!(error_code(&env), "E_BIB_REFERENCIA", "{env}");
    assert_eq!(
        env["diagnostics"][0]["details"]["campo"],
        "parametros.largo_mm"
    );
    let (code, env) = run_in_layers(&["biblioteca", "resolver", "pernos@1.0"], &dir);
    assert_ne!(code, 0, "{env}");
    assert_eq!(error_code(&env), "E_BIB_REFERENCIA", "{env}");
}

#[test]
fn more_than_a_million_instances_is_refused_before_it_is_built() {
    let dir = assembled_layer("ensamble-grande");
    let mut heavy = assembled_room();
    heavy["id"] = json!("salas/pesada");
    heavy["componentes"] = json!([{ "parte": "pernos", "ref": "pernos/hexagonal-iso4017@1",
        "cantidad": 1_000_001 }]);
    heavy["uniones"] = json!([]);
    publish(&dir, "oficial", &heavy);
    let (code, env) = run_in_layers(&["biblioteca", "resolver", "salas/pesada@1.0"], &dir);
    assert_ne!(code, 0, "{env}");
    assert_eq!(error_code(&env), "E_BIB_ENSAMBLE_GRANDE", "{env}");
}

#[test]
fn the_schema_publishes_the_assembly_commands_and_codes() {
    let (code, env) = run(&["esquema"], &scratch_dir("ensamble-esquema"));
    assert_eq!(code, 0, "{env}");
    let text = env.to_string();
    for c in [
        "E_BIB_REFERENCIA",
        "E_BIB_CICLO",
        "E_BIB_ENSAMBLE_GRANDE",
        "biblioteca resolver",
        "biblioteca arbol",
    ] {
        assert!(text.contains(c), "{c} missing from esquema");
    }
}

// F25-05: the element a plan node names, pinned with a copy beside the project, or the fallback.

const PINNED_VALVE: &str = "oficial/valvulas/compuerta-bridada@1.0";

/// The gate valve of docs/28 §5.5 as a level 1 element of the official layer under `dir`, its
/// body a box that holds both flanges.
fn publish_valve(dir: &Path) {
    let mut valve = bolt();
    valve["id"] = json!("valvulas/compuerta-bridada");
    valve["nivel"] = json!(1);
    valve["nombre"] = json!("Válvula de compuerta bridada DN 150 PN 10");
    valve["familia_redes"] = json!("agua.valvula");
    valve["subtipo"] = json!("compuerta");
    valve["parametros"] = json!({ "dn_mm": { "unidad": "mm", "valores": [150] },
                                  "pn": { "unidad": "bar", "valores": [10, 16] } });
    valve["conexiones"] = json!([
        { "nombre": "entrada", "pos": [-0.105, 0, 0], "eje": [-1, 0, 0], "dn_mm": 150, "union": "brida" },
        { "nombre": "salida", "pos": [0.105, 0, 0], "eje": [1, 0, 0], "dn_mm": 150, "union": "brida" }
    ]);
    valve["despiece"] = json!([{ "componente": "cuerpo", "descripcion": "cuerpo", "cantidad": 1,
        "unidad": "u", "material": "fundicion_gg25", "fuente": "EN 558-1 serie 14" }]);
    valve["modelo"] = json!("modelo.glb");
    valve["triangulos"] = json!(12);
    publish(dir, "oficial", &valve);
    let folder = dir.join("oficial/valvulas/compuerta-bridada/1.0");
    std::fs::write(
        folder.join("modelo.glb"),
        box_glb("cuerpo", [-0.105, -0.1, -0.1], [0.105, 0.1, 0.3]),
    )
    .unwrap();
}

/// A plan with VL-111 between two chambers on a DN 150 line, asking for `reference`.
fn valve_plan(dir: &Path, name: &str, reference: &str) -> String {
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "Válvula", "crs": "EPSG:32717", "fuente_app": "Civil 3D" },
        "objetos": [
            { "tipo": "nodo", "codigo": "CA-1", "familia": "agua.camara", "e": 759990.0, "n": 9796000.0, "cota": 2499.0 },
            { "tipo": "nodo", "codigo": "VL-111", "familia": "agua.valvula", "subtipo": "compuerta",
              "e": 760000.0, "n": 9796000.0, "cota_eje": 2500.0, "attrs": { "diametro_nominal": 150 },
              "elemento": { "ref": reference, "parametros": { "dn_mm": 150, "pn": 10 },
                            "fuente": "Civil 3D, Pressure Network «Red alta», parte VC-150" } },
            { "tipo": "nodo", "codigo": "CA-2", "familia": "agua.camara", "e": 760010.0, "n": 9796000.0, "cota": 2499.0 },
            { "tipo": "arco", "codigo": "TB-1", "familia": "agua.tuberia", "desde": "CA-1", "hasta": "VL-111",
              "diametro_mm": 150, "referencia_z": "eje",
              "vertices": [[759990.0, 9796000.0, 2500.0], [760000.0, 9796000.0, 2500.0]] },
            { "tipo": "arco", "codigo": "TB-2", "familia": "agua.tuberia", "desde": "VL-111", "hasta": "CA-2",
              "diametro_mm": 150, "referencia_z": "eje",
              "vertices": [[760000.0, 9796000.0, 2500.0], [760010.0, 9796000.0, 2500.0]] }
        ]
    });
    std::fs::write(dir.join(name), plan.to_string()).unwrap();
    name.to_string()
}

fn rule<'a>(env: &'a Value, name: &str) -> &'a Value {
    env["data"]["resumen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["regla"] == name)
        .unwrap_or_else(|| panic!("{name} not in {env}"))
}

fn new_project(dir: &Path, name: &str) {
    let args = [
        "proyecto",
        "nuevo",
        "--nombre",
        "Válvula",
        "--crs",
        "EPSG:32717",
        "--salida",
        name,
    ];
    let (code, env) = run(&args, dir);
    assert_eq!(code, 0, "{env}");
}

fn saved(project: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(project).unwrap()).unwrap()
}

fn valve_node(project: &Path) -> Value {
    saved(project)["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["code"] == "VL-111")
        .unwrap()
        .clone()
}

#[test]
fn a_plan_with_the_official_valve_pins_it_and_the_project_opens_without_libraries() {
    let dir = scratch_dir("elemento-plan");
    publish_valve(&dir);
    let plan = valve_plan(&dir, "plan.json", PINNED_VALVE);
    new_project(&dir, "red.redes");
    new_project(&dir, "otra.redes");
    let args = ["-p", "red.redes", "importar", "plan", "--archivo", &plan];
    let (code, env) = run_in_layers(&args, &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["elementos_fijados"], 1, "{env}");
    assert!(!codes(&env).contains(&"W_ELEMENTO_NO_ENCONTRADO".to_string()));
    let node = valve_node(&dir.join("red.redes"));
    assert_eq!(node["elemento"]["referencia"], PINNED_VALVE);
    let project = saved(&dir.join("red.redes"));
    assert_eq!(project["schema"], "redes.project/11");
    let model = project["elementos"][PINNED_VALVE]["modelo"]
        .as_str()
        .unwrap();
    assert_eq!(
        std::fs::read(dir.join(model)).unwrap(),
        std::fs::read(dir.join("oficial/valvulas/compuerta-bridada/1.0/modelo.glb")).unwrap(),
        "the copy beside the project"
    );

    std::fs::remove_dir_all(dir.join("oficial")).unwrap();
    let (code, env) = run_in_layers(&["-p", "red.redes", "validar"], &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(
        rule(&env, "elemento_sin_biblioteca")["incumplen"],
        0,
        "{env}"
    );
    assert_eq!(rule(&env, "elemento_conexion")["incumplen"], 0, "{env}");
    assert_eq!(rule(&env, "elemento_parametro")["incumplen"], 0, "{env}");

    publish_valve(&dir);
    let again = ["-p", "otra.redes", "importar", "plan", "--archivo", &plan];
    assert_eq!(run_in_layers(&again, &dir).0, 0);
    let diff = ["proyecto", "diff", "--a", "red.redes", "--b", "otra.redes"];
    let (code, env) = run_in_layers(&diff, &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["resumen"]["sin_cambios"], true, "{env}");
}

/// Audit DAT-05, DAT-14 on the real binary: `proyecto info` says in `copias_danadas` which pinned
/// copy beside the project is changed or missing, and where; a sound copy says nothing.
#[test]
fn project_info_names_a_changed_or_missing_pinned_copy() {
    let dir = scratch_dir("elemento-copia-danada");
    publish_valve(&dir);
    let plan = valve_plan(&dir, "plan.json", PINNED_VALVE);
    new_project(&dir, "red.redes");
    let args = ["-p", "red.redes", "importar", "plan", "--archivo", &plan];
    assert_eq!(run_in_layers(&args, &dir).0, 0);
    let model = saved(&dir.join("red.redes"))["elementos"][PINNED_VALVE]["modelo"]
        .as_str()
        .unwrap()
        .to_string();
    let info = || {
        let (code, env) = run(&["-p", "red.redes", "proyecto", "info"], &dir);
        assert_eq!(code, 0, "the project opens: {env}");
        env["data"]["copias_danadas"]
            .as_array()
            .unwrap_or_else(|| panic!("no copias_danadas in {env}"))
            .iter()
            .map(|w| w.as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert!(info().is_empty(), "a sound copy is not damaged");

    let copy = dir.join(&model);
    let mut bytes = std::fs::read(&copy).unwrap();
    *bytes.last_mut().unwrap() ^= 0xff;
    std::fs::write(&copy, &bytes).unwrap();
    let changed = info();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(
        changed[0].contains(&model) && changed[0].contains("BLAKE3"),
        "{changed:?}"
    );

    std::fs::remove_file(&copy).unwrap();
    let missing = info();
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert!(
        missing[0].contains(&model) && missing[0].contains("falta"),
        "{missing:?}"
    );
    assert!(
        missing[0].contains("restaure la copia"),
        "the hint mends it: {missing:?}"
    );
}

#[test]
fn a_missing_element_is_ok_with_its_warning_its_finding_and_a_line_without_data() {
    let dir = scratch_dir("elemento-inexistente");
    publish_valve(&dir);
    let plan = valve_plan(&dir, "plan.json", "oficial/bombas/inexistente@1.0");
    new_project(&dir, "red.redes");
    let args = ["-p", "red.redes", "importar", "plan", "--archivo", &plan];
    let (code, env) = run_in_layers(&args, &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["ok"], true);
    assert!(
        codes(&env).contains(&"W_ELEMENTO_NO_ENCONTRADO".to_string()),
        "{env}"
    );
    assert_eq!(env["data"]["elementos_no_encontrados"], 1);
    let node = valve_node(&dir.join("red.redes"));
    assert_eq!(node["elemento"]["pedida"], "oficial/bombas/inexistente@1.0");
    assert!(node["elemento"]["referencia"].is_null());

    let (_, env) = run_in_layers(&["-p", "red.redes", "validar"], &dir);
    let finding = env["data"]["hallazgos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["regla"] == "elemento_sin_biblioteca")
        .unwrap_or_else(|| panic!("no finding in {env}"));
    assert_eq!(finding["objetos"][0], "VL-111");
    assert!(finding["mensaje"].as_str().unwrap().contains("inexistente"));

    let bill = ["-p", "red.redes", "cantidades", "--grupo", "despiece"];
    let (code, env) = run_in_layers(&bill, &dir);
    assert_eq!(code, 0, "{env}");
    let line = env["data"]["despiece"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["componente"] == "elemento")
        .unwrap_or_else(|| panic!("no line in {env}"));
    assert!(
        line["cantidad"].is_null(),
        "«sin dato», never summed: {line}"
    );
    assert_eq!(line["objetos"], 1);
}

#[test]
fn the_schema_publishes_the_element_warning() {
    let (code, env) = run(&["esquema"], &scratch_dir("elemento-esquema"));
    assert_eq!(code, 0, "{env}");
    assert!(env.to_string().contains("W_ELEMENTO_NO_ENCONTRADO"));
}
