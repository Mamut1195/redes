//! «Paridad CLI–app», ticket 08: `objeto lista` names each object's network (`agua`,
//! `saneamiento` or `comun`, D-1 (a)) and filters by it and by the start of the code; `proyecto
//! info` counts the objects of each layer and the grid nodes of the terrain; `perfil --colector`
//! draws the collector through a link or a node, as the app's profile strip. Runs the real binary
//! on copies of the versioned chain demo and reads the `redes.envelope/1`; the app compares the
//! same answers with its tree, its «Capas» list and its profile strip (`redes-app`,
//! `cli_reads_as_app.rs`). The fields these commands had before are fixed in `contrato.rs`.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Project, escena::NetworkLayer};
use serde_json::{Value as Json, json};

const CHAIN: &str = "cadena-completa.redes";
const SEWER_LINK: &str = "CL-303";
const MANHOLE: &str = "PZ-304";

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

/// `args`, which must come out `ok:true`.
fn answer(project: &Path, args: &[&str]) -> Json {
    let (exit, env) = redes(project, args);
    assert_eq!(exit, 0, "{args:?}: {env}");
    env
}

fn open(project: &Path) -> Project {
    api::abrir(project).unwrap()
}

/// `objeto lista` with `filters`: its items.
fn listed(project: &Path, filters: &[&str]) -> Vec<Json> {
    let mut args = vec!["objeto", "lista"];
    args.extend_from_slice(filters);
    let env = answer(project, &args);
    let items = env["data"]["items"].as_array().unwrap().clone();
    assert_eq!(env["data"]["total"], items.len(), "{args:?}: total");
    items
}

fn codes(items: &[Json]) -> Vec<String> {
    items
        .iter()
        .map(|i| i["codigo"].as_str().unwrap().to_string())
        .collect()
}

/// CA-18: each item names its network by its family's category, keeping every field it had; the
/// network and the start of the code filter, combined with family and state; `total` counts what
/// is left; an unknown network is `E_ARG_INVALID`, exit 2.
#[test]
fn ca18_each_item_names_its_network_and_the_list_filters_by_it_and_by_the_code() {
    let project = copy_the_chain("lista-ca18");
    answer(&project, &["objeto", "aprobar", "--codigo", "VL-101"]);
    let all = listed(&project, &[]);
    assert_eq!(all.len(), open(&project).count());
    for item in &all {
        let family = item["familia"].as_str().unwrap();
        assert_eq!(item["red"], NetworkLayer::of(family).key(), "{item}");
    }

    for network in NetworkLayer::ALL {
        let expected: Vec<&Json> = all.iter().filter(|i| i["red"] == network.key()).collect();
        assert!(!expected.is_empty(), "{}", network.key());
        let got = listed(&project, &["--red", network.key()]);
        assert_eq!(
            got.iter().collect::<Vec<_>>(),
            expected,
            "{}",
            network.key()
        );
    }

    let valves = codes(&listed(&project, &["--codigo-prefijo", "vl"]));
    let expected: Vec<String> = codes(&all)
        .into_iter()
        .filter(|c| c.to_lowercase().starts_with("vl"))
        .collect();
    assert!(expected.len() > 1);
    assert_eq!(valves, expected);
    assert_eq!(
        codes(&listed(&project, &["--codigo-prefijo", "Vl-1"])),
        codes(&listed(&project, &["--codigo-prefijo", "vL-1"]))
    );

    let combined = listed(
        &project,
        &[
            "--red",
            "agua",
            "--codigo-prefijo",
            "vl-1",
            "--familia",
            "agua.valvula",
            "--estado",
            "pendiente",
        ],
    );
    let expected: Vec<String> = all
        .iter()
        .filter(|i| {
            i["red"] == "agua"
                && i["familia"] == "agua.valvula"
                && i["estado"] == "pendiente"
                && i["codigo"].as_str().unwrap().starts_with("VL-1")
        })
        .map(|i| i["codigo"].as_str().unwrap().to_string())
        .collect();
    assert!(!expected.is_empty() && !expected.contains(&"VL-101".to_string()));
    assert_eq!(codes(&combined), expected);
    assert!(
        listed(
            &project,
            &["--red", "saneamiento", "--codigo-prefijo", "vl"]
        )
        .is_empty()
    );

    let (exit, env) = redes(&project, &["objeto", "lista", "--red", "otra"]);
    assert_eq!(exit, 2, "{env}");
    assert_eq!(env["error"]["code"], "E_ARG_INVALID");
    let hint = env["error"]["hint"].as_str().unwrap();
    for network in NetworkLayer::ALL {
        assert!(hint.contains(network.key()), "{hint}");
    }
}

/// CA-19: `capas` counts the objects of each layer as the app's «Capas» list does, and
/// `terreno.nodos_malla` the grid nodes of the terrain («de ellos, nodos de malla»), `null` for
/// a terrain without a grid.
#[test]
fn ca19_the_info_counts_the_layers_and_the_grid_nodes() {
    let project = copy_the_chain("info-ca19");
    let p = open(&project);
    let data = &answer(&project, &["proyecto", "info"])["data"];
    let counts = NetworkLayer::counts(&p);
    let expected: serde_json::Map<String, Json> = NetworkLayer::ALL
        .iter()
        .map(|n| (n.key().to_string(), json!(counts[*n as usize])))
        .collect();
    assert_eq!(data["capas"], Json::Object(expected), "{data}");
    assert_eq!(counts.iter().sum::<usize>(), p.count());
    let terrain = p.terrain.as_ref().expect("the chain lies on its crop");
    let grid = api::inspector::terrain_counts(terrain).grid_nodes;
    assert!(grid.is_some_and(|n| n > 0));
    assert_eq!(data["terreno"]["nodos_malla"], json!(grid), "{data}");
    assert_eq!(data["terreno"]["puntos"], terrain.points.len());

    let dir = scratch_dir("info-ca19-demo");
    let demo = dir.join("demo.redes");
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(["proyecto", "demo", "--salida"])
        .arg(&demo)
        .output()
        .unwrap();
    assert!(out.status.success());
    let p = open(&demo);
    let terrain = p.terrain.as_ref().expect("the demo has a terrain");
    assert_eq!(api::inspector::terrain_counts(terrain).grid_nodes, None);
    let data = &answer(&demo, &["proyecto", "info"])["data"];
    assert!(data["terreno"].is_object(), "{data}");
    assert_eq!(data["terreno"]["nodos_malla"], Json::Null, "{data}");
}

/// CA-20: `perfil --colector` with a link and with a manhole gives the envelope of `perfil
/// --tramos` with the run of the collector through it; an unknown code is `E_STATE_NOT_FOUND`,
/// exit 4; with `--tramos` or `--desde` it is `ok:false`, exit 2, with the hint to choose one.
#[test]
fn ca20_the_profile_of_the_collector_through_a_link_or_a_manhole() {
    let project = copy_the_chain("perfil-ca20");
    let p = open(&project);
    for code in [SEWER_LINK, MANHOLE] {
        let run = api::perfil::collector_through(&p, code).unwrap();
        assert!(run.len() > 1, "{code}: {run:?}");
        let by_collector = answer(&project, &["perfil", "--colector", code]);
        let by_links = answer(&project, &["perfil", "--tramos", &run.join(",")]);
        assert_eq!(by_collector["command"], "perfil");
        assert_eq!(by_collector["data"], by_links["data"], "{code}");
        let drawn: Vec<&str> = by_collector["data"]["perfil"]["tramos"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["codigo"].as_str().unwrap())
            .collect();
        assert_eq!(drawn, run, "{code}");
    }
    let manhole = p.node_by_code(MANHOLE).unwrap();
    let first = p.tramos_de(manhole.id).next().unwrap();
    assert_eq!(
        api::perfil::collector_through(&p, MANHOLE).unwrap(),
        api::perfil::colector_de(&p, &first.code).unwrap()
    );

    let (exit, env) = redes(&project, &["perfil", "--colector", "XX-999"]);
    assert_eq!(exit, 4, "{env}");
    assert_eq!(env["error"]["code"], "E_STATE_NOT_FOUND");

    for both in [
        vec!["perfil", "--colector", SEWER_LINK, "--tramos", SEWER_LINK],
        vec![
            "perfil",
            "--colector",
            SEWER_LINK,
            "--desde",
            MANHOLE,
            "--hasta",
            "PZ-306",
        ],
    ] {
        let (exit, env) = redes(&project, &both);
        assert_eq!(exit, 2, "{both:?}: {env}");
        assert_eq!(env["ok"], false);
        assert_eq!(env["error"]["code"], "E_ARG_INVALID", "{env}");
        let hint = env["error"]["hint"].as_str().unwrap();
        assert!(
            hint.contains("--colector") && hint.contains("una"),
            "{hint}"
        );
    }
}

/// Revisar, ronda 1, observación 1: `--colector` takes a link or a node, so a code that is neither
/// is not called a link.
#[test]
fn an_unknown_collector_code_is_not_called_a_link() {
    let project = copy_the_chain("perfil-desconocido");
    let (exit, env) = redes(&project, &["perfil", "--colector", "ZZ-1"]);
    assert_eq!(exit, 4, "{env}");
    assert_eq!(env["error"]["code"], "E_STATE_NOT_FOUND");
    let message = env["error"]["message"].as_str().unwrap();
    assert!(!message.contains("el tramo"), "{message}");
    assert!(
        message.contains("'ZZ-1'") && message.contains("no es un tramo ni un nodo"),
        "{message}"
    );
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

const READ_ONLY: [&[&str]; 3] = [
    &[
        "objeto",
        "lista",
        "--red",
        "saneamiento",
        "--codigo-prefijo",
        "pz",
    ],
    &["proyecto", "info"],
    &["perfil", "--colector", MANHOLE],
];

/// CA-27: the three commands leave the `.redes` byte for byte, with its revision and journal, and
/// in a folder where the lock cannot be taken they answer `ok:true` with `W_SIN_CERROJO`.
#[test]
fn ca27_the_list_the_info_and_the_collector_profile_leave_the_project_as_it_was() {
    let project = copy_the_chain("lista-ca27");
    let before = std::fs::read(&project).unwrap();
    for args in READ_ONLY {
        answer(&project, args);
        assert_eq!(std::fs::read(&project).unwrap(), before, "{args:?} wrote");
    }
    let locked = ReadOnlyFolder::new(project.parent().unwrap());
    let answers: Vec<(i32, Json)> = READ_ONLY.iter().map(|a| redes(&project, a)).collect();
    drop(locked);
    for ((exit, env), args) in answers.iter().zip(READ_ONLY) {
        assert_eq!(*exit, 0, "{args:?}: {env}");
        let warned = env["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_SIN_CERROJO");
        assert!(warned, "{args:?}: {env}");
    }
    assert_eq!(std::fs::read(&project).unwrap(), before);
}
