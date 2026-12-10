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
