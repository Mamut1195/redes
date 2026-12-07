//! `redes aplicar --comandos lote.json` with the real binary (F15-14f, D58): a batch is all or
//! nothing, it leaves the same project as its commands one by one, and its imports read their
//! files from the batch's folder.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "not an envelope ({e}): {}",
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

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-aplicar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temporary folder");
    d
}

/// A demo project rewritten with extra blank space: any save rewrites it, so «byte-identical»
/// proves nothing was saved.
fn padded_demo(dir: &Path) -> (PathBuf, String) {
    let path = dir.join("p.redes");
    let (code, _) = run(&["proyecto", "demo", "--salida", "p.redes"], dir);
    assert_eq!(code, 0);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let node = saved["nodes"][0]["code"].as_str().unwrap().to_string();
    std::fs::write(
        &path,
        format!("{}\n\n\n", serde_json::to_string(&saved).unwrap()),
    )
    .unwrap();
    (path, node)
}

fn write_batch(path: &Path, commands: Value) {
    let batch = json!({ "schema": "redes.comandos/1", "comandos": commands });
    std::fs::write(path, serde_json::to_string_pretty(&batch).unwrap()).unwrap();
}

fn saved(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn a_batch_with_one_invalid_command_writes_nothing() {
    let d = tempdir("invalid");
    let (path, node) = padded_demo(&d);
    let before = std::fs::read(&path).unwrap();
    let observe = json!({ "op": "observar", "codigo": node, "texto": "Tapa" });
    for (commands, exit, code, index, op) in [
        (
            json!([observe, { "op": "observar", "codigo": "NO-EXISTE", "texto": "x" }]),
            4,
            "E_STATE_NOT_FOUND",
            1,
            json!("observar"),
        ),
        (
            json!([observe, { "op": "borrar_objeto", "codigo": node }]),
            7,
            "E_FMT_UNSUPPORTED",
            1,
            Value::Null,
        ),
        (
            json!([{ "op": "cerrar_observacion", "codigo": node }, observe]),
            2,
            "E_ARG_MISSING",
            0,
            json!("cerrar_observacion"),
        ),
    ] {
        write_batch(&d.join("lote.json"), commands.clone());
        let (status, j) = run(&["-p", "p.redes", "aplicar", "--comandos", "lote.json"], &d);
        assert_eq!(j["error"]["code"], code, "{commands}: {j}");
        assert_eq!(status, exit, "{j}");
        assert_eq!(j["data"]["indice"], index, "{j}");
        assert_eq!(j["data"]["op"], op, "{j}");
        assert!(
            j["error"]["message"]
                .as_str()
                .unwrap()
                .contains(&format!("comandos[{index}]")),
            "{j}"
        );
        assert!(
            j["error"]["hint"]
                .as_str()
                .unwrap()
                .contains("redes esquema"),
            "{j}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), before, "{commands} wrote");
    }
}

#[test]
fn a_batch_that_is_not_redes_comandos_1_is_refused() {
    let d = tempdir("format");
    let (path, _) = padded_demo(&d);
    let before = std::fs::read(&path).unwrap();
    std::fs::write(
        d.join("lote.json"),
        r#"{"schema": "redes.plan/1", "comandos": []}"#,
    )
    .unwrap();
    let (status, j) = run(&["-p", "p.redes", "aplicar", "--comandos", "lote.json"], &d);
    assert_eq!(
        (status, &j["error"]["code"]),
        (7, &json!("E_FMT_UNSUPPORTED"))
    );
    assert_eq!(j["data"]["indice"], Value::Null, "{j}");
    let (_, j) = run(
        &["-p", "p.redes", "aplicar", "--comandos", "falta.json"],
        &d,
    );
    assert_eq!(j["error"]["code"], "E_IO_NOT_FOUND", "{j}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn a_dry_run_batch_tells_its_effects_and_writes_nothing() {
    let d = tempdir("dry");
    let (path, node) = padded_demo(&d);
    let before = std::fs::read(&path).unwrap();
    let revision = saved(&path)["revision"].as_u64().unwrap();
    write_batch(
        &d.join("lote.json"),
        json!([
            { "op": "observar", "codigo": node, "texto": "Tapa" },
            { "op": "cerrar_observacion", "codigo": node, "id": 1 },
        ]),
    );
    let (status, j) = run(
        &[
            "--dry-run",
            "-p",
            "p.redes",
            "aplicar",
            "--comandos",
            "lote.json",
        ],
        &d,
    );
    assert_eq!(status, 0, "{j}");
    assert_eq!(j["data"]["dry_run"], true);
    assert_eq!(j["data"]["guardado"], false);
    assert_eq!(j["data"]["revision"], revision + 2, "{j}");
    assert_eq!(j["project"]["revision"], revision, "{j}");
    let effects = j["data"]["efectos"].as_array().unwrap();
    assert_eq!(effects.len(), 2);
    assert_eq!(effects[0]["op"], "observar");
    assert_eq!(effects[0]["observacion"], 1);
    assert_eq!(effects[1]["indice"], 1);
    assert_eq!(effects[1]["estado_objeto"], "pendiente", "{j}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

const PLAN: &str = r#"{ "schema": "redes.plan/1", "proyecto": { "nombre": "L", "crs": "EPSG:32717" },
  "objetos": [
    { "tipo": "nodo", "codigo": "PZ-1", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
      "e": 758010.0, "n": 9797010.0, "cota": 2498.4, "cota_terreno": 2500.1 },
    { "tipo": "nodo", "codigo": "PZ-2", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
      "e": 758040.0, "n": 9797012.0, "cota": 2497.9, "cota_terreno": 2499.8 },
    { "tipo": "arco", "codigo": "CL-1", "familia": "saneamiento.tuberia",
      "subtipo": "colector_sanitario", "desde": "PZ-1", "hasta": "PZ-2", "diametro_mm": 200,
      "cota_solera_inicio": 2498.4, "cota_solera_fin": 2497.9 } ] }"#;

/// The fields that hold the clock: the only thing two runs of the same commands may differ in.
const CLOCK: &[&str] = &["cuando", "fecha_utc", "cerrada_utc", "importado_en"];

fn strip_clock(v: &mut Value) {
    match v {
        Value::Object(fields) => {
            fields.retain(|k, _| !CLOCK.contains(&k.as_str()));
            fields.values_mut().for_each(strip_clock);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_clock),
        _ => {}
    }
}

fn without_clock(path: &Path) -> Value {
    let mut p = saved(path);
    strip_clock(&mut p);
    p
}

#[test]
fn a_batch_leaves_the_same_project_as_its_commands_one_by_one() {
    let d = tempdir("same");
    let delivery = d.join("entrega");
    std::fs::create_dir_all(&delivery).unwrap();
    std::fs::write(delivery.join("plan.json"), PLAN).unwrap();
    let (code, _) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "L",
            "--crs",
            "EPSG:32717",
            "--salida",
            "a.redes",
        ],
        &d,
    );
    assert_eq!(code, 0);
    std::fs::copy(d.join("a.redes"), d.join("b.redes")).unwrap();

    // The batch is run from another folder: its import still reads `entrega/plan.json`.
    write_batch(
        &delivery.join("lote.json"),
        json!([
            { "op": "importar_plan", "archivo": { "ruta": "plan.json" } },
            { "op": "observar", "codigo": "PZ-1", "texto": "Tapa desplazada" },
            { "op": "cerrar_observacion", "codigo": "PZ-1", "id": 1, "texto": "Corregida" },
            { "op": "aprobar_objeto", "codigo": "PZ-1" },
            { "op": "aprobar_objeto", "codigo": "CL-1" },
        ]),
    );
    let (code, j) = run(
        &[
            "-p",
            "a.redes",
            "aplicar",
            "--comandos",
            "entrega/lote.json",
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["comandos"], 5);
    assert_eq!(j["data"]["efectos"][0]["importacion"]["nodos"], 2, "{j}");
    assert_eq!(j["data"]["guardado"], true);

    for args in [
        vec!["importar", "plan", "--archivo", "plan.json"],
        vec![
            "objeto",
            "observar",
            "--codigo",
            "PZ-1",
            "--texto",
            "Tapa desplazada",
        ],
        vec![
            "objeto",
            "cerrar-observacion",
            "--codigo",
            "PZ-1",
            "--id",
            "1",
            "--texto",
            "Corregida",
        ],
        vec!["objeto", "aprobar", "--codigo", "PZ-1"],
        vec!["objeto", "aprobar", "--codigo", "CL-1"],
    ] {
        let mut all = vec!["-p", "../b.redes"];
        all.extend(args);
        let (code, j) = run(&all, &delivery);
        assert_eq!(code, 0, "{all:?}: {j}");
    }

    let batch = without_clock(&d.join("a.redes"));
    let one_by_one = without_clock(&d.join("b.redes"));
    assert_eq!(batch["journal"], one_by_one["journal"]);
    assert_eq!(batch, one_by_one);
    let journal = batch["journal"].as_array().unwrap();
    let last: Vec<&Value> = journal.iter().rev().take(5).collect();
    assert_eq!(last[4]["comando"]["op"], "importar_plan", "{journal:?}");
    assert_eq!(last[4]["comando"]["archivo"]["ruta"], "plan.json");
    assert!(last[4]["comando"]["archivo"]["huella"]["blake3"].is_string());
}

#[test]
fn the_schema_publishes_every_op_with_its_fields() {
    let d = tempdir("schema");
    let (_, j) = run(&["esquema"], &d);
    let batch = &j["data"]["comandos_lote"];
    assert_eq!(batch["schema"], "redes.comandos/1");
    let ops = batch["ops"].as_array().unwrap();
    assert_eq!(ops.len(), 17, "{batch}");
    let observe = ops.iter().find(|o| o["op"] == "observar").unwrap();
    let fields: Vec<(&str, bool)> = observe["campos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["nombre"].as_str().unwrap(),
                f["requerido"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        fields,
        [("codigo", true), ("texto", true), ("ubicacion", false)]
    );
    let entrada = j["data"]["formatos"]["entrada"].to_string();
    assert!(entrada.contains("redes.comandos/1"), "{entrada}");
}
