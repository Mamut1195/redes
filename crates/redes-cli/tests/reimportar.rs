//! Contrato de `redes importar reimportar` con el binario real (F13-06, D9).

mod comun;
use comun::scratch_dir;

use std::path::Path;
use std::process::Command;

fn corre(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("ejecuta el binario");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("no es un sobre ({e}): {stdout:?}"));
    let codigo = out.status.code().unwrap_or(-1);
    assert_eq!(
        v["ok"].as_bool() == Some(false),
        codigo != 0,
        "ok:false ⇔ código ≠ 0: {v}"
    );
    (codigo, v)
}

const PZ1: &str = r#"{ "tipo": "nodo", "codigo": "PZ-1", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
  "e": 758010.0, "n": 9797010.0, "cota": 2498.4, "cota_terreno": 2500.1 }"#;
const PZ2: &str = r#"{ "tipo": "nodo", "codigo": "PZ-2", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
  "e": 758040.0, "n": 9797012.0, "cota": 2497.9, "cota_terreno": 2499.8 }"#;

fn cl1(cota: f64) -> String {
    format!(
        r#"{{ "tipo": "arco", "codigo": "CL-1", "familia": "saneamiento.tuberia",
  "subtipo": "colector_sanitario", "desde": "PZ-1", "hasta": "PZ-2", "diametro_mm": 200,
  "cota_solera_inicio": {cota}, "cota_solera_fin": 2497.9 }}"#
    )
}

fn plan(objetos: &[&str]) -> String {
    format!(
        r#"{{ "schema": "redes.plan/1", "proyecto": {{ "nombre": "R", "crs": "EPSG:32717" }},
  "objetos": [{}] }}"#,
        objetos.join(",")
    )
}

fn estado(dir: &Path, codigo: &str) -> String {
    let (_, v) = corre(
        &[
            "-p",
            "p.redes",
            "objeto",
            "observaciones",
            "--codigo",
            codigo,
        ],
        dir,
    );
    v["data"]["estado"].as_str().unwrap_or_default().to_string()
}

#[test]
fn reimportar_conserva_la_revision_y_reinicia_lo_que_cambio() {
    let dir = scratch_dir("reimportar");
    let base = plan(&[PZ1, PZ2, &cl1(2498.4)]);
    std::fs::write(dir.join("v1.json"), &base).unwrap();
    std::fs::write(dir.join("v1b.json"), &base).unwrap();
    std::fs::write(dir.join("v2.json"), plan(&[PZ1, PZ2, &cl1(2498.1)])).unwrap();
    std::fs::write(dir.join("v3.json"), plan(&[PZ2])).unwrap();
    let p = ["-p", "p.redes"];
    let con = |extra: &[&str]| -> Vec<String> {
        p.iter()
            .chain(extra)
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    };
    let run = |extra: &[&str]| {
        let a = con(extra);
        let r: Vec<&str> = a.iter().map(String::as_str).collect();
        corre(&r, &dir)
    };

    assert_eq!(
        corre(
            &[
                "proyecto",
                "nuevo",
                "--nombre",
                "R",
                "--crs",
                "EPSG:32717",
                "--salida",
                "p.redes"
            ],
            &dir
        )
        .0,
        0
    );
    assert_eq!(run(&["importar", "plan", "--archivo", "v1.json"]).0, 0);
    assert_eq!(run(&["objeto", "aprobar", "--codigo", "CL-1"]).0, 0);
    assert_eq!(run(&["objeto", "aprobar", "--codigo", "PZ-2"]).0, 0);
    assert_eq!(
        run(&["objeto", "observar", "--codigo", "PZ-1", "--texto", "Tapa"]).0,
        0
    );

    // La misma entrega: nada cambia.
    let (c, v) = run(&["importar", "reimportar", "--archivo", "v1b.json"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(v["command"], "importar.reimportar");
    let r = &v["data"]["resumen"];
    assert_eq!(r["revision_conservada"], 3, "{v}");
    assert_eq!(r["revision_reiniciada"], 0);
    assert_eq!(r["cambiados"], 0);
    assert_eq!(r["observaciones_conservadas"], 1);
    assert_eq!(estado(&dir, "CL-1"), "aprobado");
    assert_eq!(estado(&dir, "PZ-1"), "observado");

    // En seco: el informe completo y el archivo intacto.
    let antes = std::fs::read(dir.join("p.redes")).unwrap();
    let (c, v) = run(&[
        "--dry-run",
        "importar",
        "reimportar",
        "--archivo",
        "v2.json",
    ]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(v["data"]["reiniciados"], serde_json::json!(["CL-1"]));
    assert_eq!(v["data"]["guardado"], false);
    assert_eq!(v["data"]["revision"]["aprobados"], 1, "lo que quedaría");
    assert_eq!(std::fs::read(dir.join("p.redes")).unwrap(), antes);

    // De verdad: CL-1 vuelve a pendiente y la revisión del proyecto sube.
    let (c, v) = run(&["importar", "reimportar", "--archivo", "v2.json"]);
    assert_eq!(c, 0, "{v}");
    let cambiado = &v["data"]["cambiados"][0];
    assert_eq!(cambiado["codigo"], "CL-1");
    assert_eq!(cambiado["revision"], "reiniciada");
    assert_eq!(estado(&dir, "CL-1"), "pendiente");
    assert_eq!(estado(&dir, "PZ-2"), "aprobado");

    // Bajas con revisión: falla con E_STATE_BAJAS_CON_REVISION y no escribe.
    let antes = std::fs::read(dir.join("p.redes")).unwrap();
    let (c, v) = run(&["importar", "reimportar", "--archivo", "v3.json"]);
    assert_eq!(c, 3, "{v}");
    assert_eq!(v["error"]["code"], "E_STATE_BAJAS_CON_REVISION");
    let bajas = v["data"]["bajas"].as_array().unwrap();
    let pz1 = bajas.iter().find(|b| b["codigo"] == "PZ-1").unwrap();
    assert_eq!(pz1["estado"], "observado");
    assert_eq!(pz1["observaciones"][0]["texto"], "Tapa");
    assert_eq!(std::fs::read(dir.join("p.redes")).unwrap(), antes);

    let (c, v) = run(&[
        "importar",
        "reimportar",
        "--archivo",
        "v3.json",
        "--aceptar-bajas",
    ]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(v["data"]["resumen"]["bajas"], 2);
    assert_eq!(estado(&dir, "PZ-2"), "aprobado");

    // Un formato desconocido es un error de argumento.
    let (c, v) = run(&[
        "importar",
        "reimportar",
        "--archivo",
        "v3.json",
        "--formato",
        "dwg",
    ]);
    assert_eq!(c, 2, "{v}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn el_esquema_lista_reimportar_y_su_codigo() {
    let dir = scratch_dir("reimportar-esquema");
    let (c, v) = corre(&["esquema"], &dir);
    assert_eq!(c, 0);
    let comandos = v["data"]["comandos"].as_array().unwrap();
    let cmd = comandos
        .iter()
        .find(|x| x["nombre"] == "importar reimportar")
        .expect("importar reimportar en el esquema");
    let args: Vec<&str> = cmd["argumentos"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a["nombre"].as_str())
        .collect();
    for a in ["archivo", "formato", "aceptar-bajas", "tolerancia-pos"] {
        assert!(args.contains(&a), "{a} en {args:?}");
    }
    let codigos = v["data"]["codigos_error"].to_string();
    assert!(codigos.contains("E_STATE_BAJAS_CON_REVISION"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The model stored for `codigo` in the project file, as `biblioteca hornear` saved it.
fn modelo_guardado(dir: &Path, codigo: &str) -> Option<String> {
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("p.redes")).unwrap()).unwrap();
    doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["code"] == codigo)
        .map(|n| n["modelo"].as_str().unwrap_or_default().to_string())
}

/// A manhole of the plan with the data the manhole recipe needs to bake it.
fn pozo_completo(codigo: &str, e: f64) -> String {
    format!(
        r#"{{ "tipo": "nodo", "codigo": "{codigo}", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
  "e": {e}, "n": 9797010.0, "cota": 2497.9, "cota_tapa": 2499.8, "cota_terreno": 2499.8,
  "diametro": 1.2, "attrs": {{ "espesor_pared": 0.15, "material": "hormigon" }} }}"#
    )
}

/// The manhole recipe's contract.
fn receta_de_pozo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender/build_manhole.receta.json")
}

/// A breakdown that follows the manhole contract, as `build_manhole.py` writes it (D24).
fn despiece_de_pozo() -> String {
    let receta = redes_core::bake::LoadedRecipe::load(&receta_de_pozo()).unwrap();
    let motivo = receta.recipe.breakdown["anillos"].reason.clone();
    let fila = |nombre: &str, cantidad: serde_json::Value, unidad: &str| {
        serde_json::json!({
            "componente": nombre, "descripcion": nombre, "cantidad": cantidad, "unidad": unidad,
            "material": "hormigon", "dn_mm": null, "clase": null, "fuente": "receta",
            "motivo": if cantidad.is_null() { serde_json::json!(motivo) } else { serde_json::Value::Null },
        })
    };
    serde_json::json!({
        "schema": "redes.despiece/1",
        "receta": "build_manhole",
        "componentes": [
            fila("losa_fondo", serde_json::json!(0.45), "m3"),
            fila("cuerpo", serde_json::json!(1.08), "m3"),
            fila("losa_superior", serde_json::json!(0.28), "m3"),
            fila("marco", serde_json::json!(1), "u"),
            fila("tapa", serde_json::json!(1), "u"),
            fila("anillos", serde_json::Value::Null, "u"),
        ],
    })
    .to_string()
}

/// Puts in the cache of `biblioteca` a piece for every manhole of `proyecto` the recipe bakes,
/// so `hornear` needs no Blender.
fn piezas_en_cache(proyecto: &Path, biblioteca: &Path) {
    use redes_core::bake;
    let receta = bake::LoadedRecipe::load(&receta_de_pozo()).unwrap();
    let p = redes_core::project_io::load(proyecto).unwrap();
    // One triangle is enough: the test looks at the model each object cites, not at its shape.
    let triangulo = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
        .map(|pos| redes_core::gltf::Vertice {
            pos,
            normal: [0.0, 0.0, 1.0],
            color: [0.6, 0.6, 0.6],
        })
        .to_vec();
    let pieza = redes_core::gltf::glb_desde_vertices(&std::collections::BTreeMap::from([(
        "modelo".to_string(),
        triangulo,
    )]))
    .unwrap();
    for n in p.nodes.iter().filter(|n| receta.recipe.applies_to(n)) {
        let clave = receta.key(&receta.recipe.params_for_node(&p, n).unwrap());
        let glb = bake::cached_glb(biblioteca, &clave);
        std::fs::create_dir_all(glb.parent().unwrap()).unwrap();
        std::fs::write(&glb, &pieza).unwrap();
        std::fs::write(
            bake::cached_breakdown(biblioteca, &clave),
            despiece_de_pozo(),
        )
        .unwrap();
    }
}

/// F18-10: reimporting keeps the baked piece of every object that stays (D64; since F25-06 a
/// piece is no longer given by hand with `biblioteca aplicar`); pinning an element by hand tells a
/// link code apart from an unknown one.
#[test]
fn reimportar_conserva_el_modelo_de_biblioteca() {
    let dir = scratch_dir("reimportar-modelo");
    let (pz1, pz2) = (
        pozo_completo("PZ-1", 758010.0),
        pozo_completo("PZ-2", 758040.0),
    );
    std::fs::write(dir.join("v1.json"), plan(&[&pz1, &pz2, &cl1(2498.4)])).unwrap();
    std::fs::write(dir.join("v2.json"), plan(&[&pz2])).unwrap();
    let p = |extra: &[&str]| {
        let args: Vec<&str> = ["-p", "p.redes"].iter().chain(extra).copied().collect();
        corre(&args, &dir)
    };
    let nuevo = [
        "proyecto",
        "nuevo",
        "--nombre",
        "R",
        "--crs",
        "EPSG:32717",
        "--salida",
        "p.redes",
    ];
    assert_eq!(corre(&nuevo, &dir).0, 0);
    assert_eq!(p(&["importar", "plan", "--archivo", "v1.json"]).0, 0);
    piezas_en_cache(&dir.join("p.redes"), &dir.join("piezas"));
    let receta = receta_de_pozo();
    let (c, v) = p(&[
        "biblioteca",
        "hornear",
        "--receta",
        receta.to_str().unwrap(),
        "--carpeta",
        "piezas",
        "--blender",
        "Z:/no-blender-here/blender.exe",
        "--sin-blend",
        "--sin-compartida",
    ]);
    assert_eq!(c, 0, "{v}");
    let horneada = modelo_guardado(&dir, "PZ-2").expect("PZ-2 has its baked piece");
    assert!(modelo_guardado(&dir, "PZ-1").is_some(), "PZ-1 too");

    let fijar = |codigo: &str| {
        p(&[
            "biblioteca",
            "fijar",
            "--elemento",
            "usuario/saneamiento-pozo/pozo@1.0",
            "--codigo",
            codigo,
        ])
    };
    let (c, v) = fijar("CL-1");
    assert_eq!(v["diagnostics"][0]["code"], "E_ARG_INVALID", "{v}");
    assert_ne!(c, 0);
    assert!(
        v["diagnostics"][0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("CL-1 es un tramo")),
        "{v}"
    );
    assert_eq!(
        fijar("NO-EXISTE").1["diagnostics"][0]["code"],
        "E_STATE_NOT_FOUND"
    );

    let (c, v) = p(&["importar", "reimportar", "--archivo", "v2.json"]);
    assert_eq!(c, 0, "{v}");
    assert_eq!(modelo_guardado(&dir, "PZ-2"), Some(horneada));
    assert_eq!(modelo_guardado(&dir, "PZ-1"), None, "what leaves, leaves");
    let _ = std::fs::remove_dir_all(&dir);
}
