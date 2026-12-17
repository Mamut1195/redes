//! Feature test of `paridad-cli-app` (docs/02 §12.1, the demo `demos/paridad-cli-app.tape`): on a
//! copy of the versioned chain with VL-111 pinned to the official flanged valve, the readings the
//! app's inspector, tree, terrain tab, profile strip and rescue window give are asked of the CLI
//! in the demo's order: the water valves of the tree (CA-18), the card of TB-112 with its ends
//! (CA-01), the card of VL-111 with its element and the support's discrepancy (CA-04, CA-05), the
//! terrain's look read and the contours turned on (CA-15, CA-16), the journal of VL-111 (CA-12,
//! CA-13), the profile of the collector through PZ-304 (CA-20) and a rescue left by a window
//! (CA-21; the demo writes it as `scripts/demo.ps1` writes the rescue of an app demo, the test with
//! the facade). Each command's own tests hold the details; this one is the net that warns when another
//! feature breaks the walk.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Comando, Project};
use serde_json::Value as Json;

const CHAIN: &str = "cadena-completa.redes";
const FLANGED_VALVE: &str = "oficial/valvulas/valvula-bridada@1.0";
const PIPE: &str = "TB-112";
const VALVE: &str = "VL-111";
const MANHOLE: &str = "PZ-304";
const OBSERVED: &str = "PZ-201";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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

/// The versioned chain with what it cites, copied to a scratch folder without a lock file.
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

/// `redes -p project args…` with the repo's official layer only, as the demo runs it; the
/// envelope must come out `ok:true` with exit 0.
fn redes(project: &Path, args: &[&str]) -> Json {
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(project)
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_RECETAS")
        .env_remove("APPDATA")
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope: Json = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("{args:?}: not an envelope ({e}): {stdout:?}"));
    assert_eq!(out.status.code(), Some(0), "{args:?}: {envelope}");
    assert_eq!(envelope["ok"], true, "{args:?}: {envelope}");
    envelope
}

fn open(project: &Path) -> Project {
    api::abrir(project).unwrap()
}

fn rows<'a>(card: &'a Json, section: &str) -> Vec<&'a Json> {
    card["secciones"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["clave"] == section)
        .and_then(|s| s["filas"].as_array())
        .map(|f| f.iter().collect())
        .unwrap_or_default()
}

fn text_of(card: &Json, key: &str) -> String {
    card["secciones"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["filas"].as_array().unwrap())
        .find(|r| r["clave"] == key)
        .unwrap_or_else(|| panic!("no row {key}: {card}"))["texto"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn feature_paridad_cli_app_the_cli_reads_what_the_window_shows() {
    let project = copy_the_chain("feature-paridad-cli-app");
    redes(
        &project,
        &[
            "biblioteca",
            "fijar",
            "--elemento",
            FLANGED_VALVE,
            "--codigo",
            VALVE,
        ],
    );
    let p = open(&project);
    let pinned_bytes = std::fs::read(&project).unwrap();

    // CA-18: the water valves, as the tree's water layer and the search «vl» find them.
    let list = redes(
        &project,
        &["objeto", "lista", "--red", "agua", "--codigo-prefijo", "vl"],
    );
    let items = list["data"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("the listed objects: {list}"));
    assert!(!items.is_empty(), "{list}");
    for item in items {
        assert_eq!(item["red"], "agua", "{item}");
        assert!(
            item["codigo"].as_str().unwrap().starts_with("VL-"),
            "{item}"
        );
    }
    assert_eq!(list["data"]["total"], items.len(), "{list}");
    assert!(items.iter().any(|i| i["codigo"] == VALVE), "{list}");

    // CA-01: TB-112 with the manholes or valves it joins.
    let link = p.link_by_code(PIPE).unwrap();
    let pipe = &redes(&project, &["objeto", "ver", "--codigo", PIPE])["data"];
    assert_eq!(pipe["tipo"], "tramo");
    assert_eq!(pipe["desde"], p.node(link.from).unwrap().code.as_str());
    assert_eq!(pipe["hasta"], p.node(link.to).unwrap().code.as_str());
    assert_eq!(
        text_of(pipe, "inspector-desde"),
        pipe["desde"].as_str().unwrap()
    );

    // CA-04, CA-05: VL-111's element and its drawing notes with the support's discrepancy.
    let valve = &redes(&project, &["objeto", "ver", "--codigo", VALVE])["data"];
    assert_eq!(valve["elemento"]["encontrado"], true, "{valve}");
    assert!(
        valve["elemento"]["referencia"]
            .as_str()
            .unwrap()
            .contains("valvula-bridada"),
        "{valve}"
    );
    let notes = rows(valve, "dibujo");
    assert!(
        notes.iter().any(|r| r["texto"]
            .as_str()
            .unwrap()
            .contains("bocas en el eje dibujado de TB-111 y TB-112")),
        "{valve}"
    );
    let discrepancy = notes
        .iter()
        .find(|r| {
            r["texto"]
                .as_str()
                .unwrap()
                .contains("discrepancia del apoyo")
        })
        .unwrap_or_else(|| panic!("the support's discrepancy: {valve}"));
    assert!(discrepancy["valor"].is_number(), "{discrepancy}");
    assert_eq!(discrepancy["unidad"], "m");
    assert_eq!(
        std::fs::read(&project).unwrap(),
        pinned_bytes,
        "reading wrote nothing"
    );

    // CA-15, CA-16: the look in force, then the contours on with one `aspecto_terreno`.
    let look = redes(&project, &["terreno", "aspecto"]);
    assert_eq!(
        look["data"]["aspecto"]["curvas"]["visibles"], false,
        "{look}"
    );
    assert_eq!(std::fs::read(&project).unwrap(), pinned_bytes);
    let on = redes(&project, &["terreno", "aspecto", "--curvas", "si"]);
    assert_eq!(on["data"]["cambiado"], true, "{on}");
    assert_eq!(on["data"]["aspecto"]["curvas"]["visibles"], true, "{on}");
    let p = open(&project);
    let last = p.journal.last().unwrap();
    assert_eq!(
        serde_json::to_value(&last.command).unwrap()["op"],
        "aspecto_terreno"
    );

    // CA-12, CA-13: the journal of VL-111, the inspector's «Historial», newest first.
    let history = &redes(&project, &["proyecto", "historial", "--codigo", VALVE])["data"];
    let entries = history["entradas"].as_array().unwrap();
    let inspector: Vec<u64> = api::inspector::object_history(&p, VALVE, usize::MAX)
        .into_iter()
        .map(|e| e.revision)
        .collect();
    let listed: Vec<u64> = entries
        .iter()
        .map(|e| e["revision"].as_u64().unwrap())
        .collect();
    assert_eq!(listed, inspector, "{history}");
    assert_eq!(entries[0]["op"], "asignar_elemento", "{history}");
    assert!(entries[0]["comando"]["huella"].is_string(), "{history}");

    // CA-20: the collector through PZ-304, the run the profile strip draws.
    let profile = redes(&project, &["perfil", "--colector", MANHOLE]);
    let drawn: Vec<&str> = profile["data"]["perfil"]["tramos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["codigo"].as_str().unwrap())
        .collect();
    assert_eq!(drawn, api::perfil::collector_through(&p, MANHOLE).unwrap());

    // CA-21: a window closed with an observation not saved; the rescue is shown, not touched.
    let on_disk = p.revision;
    let mut window = open(&project);
    api::aplicar(
        &mut window,
        Comando::Observar {
            codigo: OBSERVED.into(),
            texto: "Tapa rota".into(),
            ubicacion: None,
        },
    )
    .unwrap();
    api::escribir_rescate(&window, &project, on_disk).unwrap();
    let rescue_path = api::ruta_de_rescate(&project);
    let (redes_bytes, rescue_bytes) = (
        std::fs::read(&project).unwrap(),
        std::fs::read(&rescue_path).unwrap(),
    );
    let rescue = &redes(&project, &["proyecto", "rescate"])["data"];
    assert_eq!(rescue["existe"], true, "{rescue}");
    assert_eq!(rescue["recuperable"], true, "{rescue}");
    assert_eq!(rescue["revision_base"], on_disk, "{rescue}");
    assert!(
        rescue["diferencias"]["modificados"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["codigo"] == OBSERVED),
        "{rescue}"
    );
    assert_eq!(std::fs::read(&project).unwrap(), redes_bytes);
    assert_eq!(std::fs::read(&rescue_path).unwrap(), rescue_bytes);
}
