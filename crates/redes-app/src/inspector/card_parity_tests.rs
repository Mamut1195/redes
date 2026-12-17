//! «Paridad CLI–app», tickets 04 and 05: the card `redes objeto ver` publishes (`api::inspector::
//! object_card`) says, row by row, what the inspector shows under the same key. Each row's text
//! is compared with the text under its key in the accessibility tree `--tree` writes, on the same
//! project: the geometry of a node and of a link, the imported data, the weight, the flume's
//! function, the attributes and what the origin did not bring (04); the drawing notes, the
//! element, the breakdown, the library, the catalogue, the baked piece, the sheets, the
//! provenance, the history and the survey's density (05).

use super::*;
use rune::{Env, Runtime};
use serde_json::Value as Json;
use std::path::PathBuf;

fn repo() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The versioned chain as the app opens it, changed in memory first, with `code` selected.
fn chain_selecting(code: &str, change: impl FnOnce(&mut Project)) -> State {
    let path = repo().join("demo/cadena-completa.redes");
    let mut p = api::abrir(&path).unwrap();
    change(&mut p);
    let mut st = State::open(p, Some(path), None);
    st.sel = Some(code.to_string());
    st.rebuild();
    st
}

fn card_alone(s: &State, _cx: &mut rune::Cx<State>) -> El {
    card(s)
}

fn tree_of(st: State) -> Json {
    let mut rt = Runtime::new(
        st,
        card_alone,
        (1280.0, 6000.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0);
    rt.accessibility_json()
}

fn find<'a>(node: &'a Json, key: &str) -> Option<&'a Json> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

fn leaf_names(node: &Json, out: &mut Vec<String>) {
    let children = node["children"].as_array().map_or(&[][..], Vec::as_slice);
    if children.is_empty() {
        out.push(node["name"].as_str().unwrap_or_default().to_string());
    }
    for c in children {
        leaf_names(c, out);
    }
}

/// The text of a keyed element as the inspector wrote it (see `value_keys_tests`): a label is its
/// own name; a row is what follows its label, the number and its unit joined again.
fn written(node: &Json) -> String {
    let mut leaves = Vec::new();
    leaf_names(node, &mut leaves);
    match leaves.as_slice() {
        [only] => only.clone(),
        [_label, values @ ..] => values
            .iter()
            .filter(|v| !v.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" "),
        [] => String::new(),
    }
}

/// Every row of the card of the selected object is under its key in the inspector, with the
/// same text; returns the card's keys, for the caller to check what it expects among them.
fn assert_card_is_the_inspector(st: State) -> Vec<String> {
    let code = st.sel.clone().unwrap();
    let bib = st.bib.as_ref().map(|(_, b)| &**b);
    // What the app reads by itself: its sheets folder, and the «Densidad» layer's side while on.
    let ctx = api::inspector::CardContext {
        sheets_dir: crate::sheet_link::cached_dir().map(std::path::Path::to_path_buf),
        density_max_edge_m: st.sparse_mask.as_ref().map(|m| m.max_edge_m),
    };
    let card =
        api::inspector::object_card(&st.project, bib, &code, &ctx).expect("the object's card");
    let tree = tree_of(st);
    let mut keys = Vec::new();
    for r in card.sections.iter().flat_map(|s| &s.rows) {
        let shown = find(&tree, &r.key)
            .map(written)
            .unwrap_or_else(|| panic!("{code}: {} is not in the inspector", r.key));
        // The heading «Atributos (N de M declarados)» is painted in capitals.
        let same = if r.key == ATTRIBUTES_SUMMARY {
            shown == r.text.to_uppercase()
        } else {
            shown == r.text
        };
        assert!(
            same,
            "{code} {}: card {:?}, inspector {shown:?}",
            r.key, r.text
        );
        keys.push(r.key.clone());
    }
    keys
}

fn has(keys: &[String], key: &str) -> bool {
    keys.iter().any(|k| k == key)
}

/// CA-01, CA-02: TB-112, its ends, DN, heights, lengths, height reference and fields.
#[test]
fn the_card_of_a_pipe_is_its_inspector() {
    let keys = assert_card_is_the_inspector(chain_selecting("TB-112", |_| {}));
    for key in [
        "inspector-desde",
        "inspector-hasta",
        "inspector-dn",
        "inspector-cota-inicial",
        "inspector-cota-final",
        "longitud-longitud_planta",
        "inspector-longitud-nota",
        "tramo-referencia_z",
        "tramo-vertices",
        ATTRIBUTES_SUMMARY,
    ] {
        assert!(has(&keys, key), "{key} in {keys:?}");
    }
}

/// CA-02: a pipe without its DN nor the reference of its heights: `—` and why it is a line.
#[test]
fn the_card_of_a_pipe_with_missing_data_is_its_inspector() {
    let keys = assert_card_is_the_inspector(chain_selecting("TB-112", |p| {
        let pipe = p.links.iter_mut().find(|l| l.code == "TB-112").unwrap();
        pipe.sin_dato.push("diametro_nominal".into());
        pipe.height_reference = None;
    }));
    assert!(has(&keys, "inspector-dibujo"), "{keys:?}");
    assert!(has(&keys, "procedencia-sin-dato"), "{keys:?}");
}

/// CA-03: a manhole's coordinates, latitude and longitude, elevations, measures and diameter;
/// and VL-111, drawn with its baked piece.
#[test]
fn the_card_of_a_node_is_its_inspector() {
    for code in ["PZ-201", "VL-111"] {
        let keys = assert_card_is_the_inspector(chain_selecting(code, |_| {}));
        for key in [
            "inspector-este",
            "inspector-latitud",
            "inspector-longitud",
            "inspector-cota-solera",
            "inspector-medida-altura",
            "inspector-medida-caja_pieza",
            "inspector-diametro-interior",
        ] {
            assert!(has(&keys, key), "{code}: {key} in {keys:?}");
        }
    }
}

/// CA-08: a flume with imported data, a weight from its declared density, no declared function
/// and a rim the origin did not bring.
#[test]
fn the_card_of_a_flume_with_data_is_its_inspector() {
    let keys = assert_card_is_the_inspector(chain_selecting("AF-001", |p| {
        let flume = p.node_by_code_mut("AF-001").unwrap();
        flume.attrs.remove("funcion");
        flume.sin_dato.push("cota_tapa".into());
        for (key, valor, unidad) in [
            ("volumen_m3", 12.5, "m3"),
            ("densidad", 2.4, "t/m3"),
            ("caudal_diseno", 12.0, "L/s"),
        ] {
            flume.datos.insert(
                key.into(),
                api::Dato {
                    valor,
                    unidad: unidad.into(),
                    fuente: "SWMM (red.inp)".into(),
                },
            );
        }
    }));
    for key in [
        "aforador-funcion",
        "dato-caudal_diseno",
        "inspector-peso",
        "procedencia-sin-dato",
    ] {
        assert!(has(&keys, key), "{key} in {keys:?}");
    }
}

/// The chain saved to a scratch folder with VL-111 pinned to the official flanged valve by the
/// real binary (as `redes-cli/tests/vista_de_cerca.rs`), opened with `code` selected.
fn pinned_chain_selecting(name: &str, code: &str) -> State {
    let dir = crate::scratch::scratch_dir(name);
    let project = dir.join("cadena-completa.redes");
    let chain = api::abrir(&repo().join("demo/cadena-completa.redes")).unwrap();
    api::guardar(&chain, &project).unwrap();
    let out = std::process::Command::new(crate::cli_equals_app::redes_binary())
        .arg("-p")
        .arg(&project)
        .args(["biblioteca", "fijar", "--elemento"])
        .arg("oficial/valvulas/valvula-bridada@1.0")
        .args(["--codigo", "VL-111"])
        .current_dir(&dir)
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
        .env_remove("APPDATA")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let mut st = State::open(api::abrir(&project).unwrap(), Some(project), None);
    st.sel = Some(code.to_string());
    st.rebuild();
    st
}

/// CA-04, CA-05, CA-09: VL-111 pinned says how it sits and the discrepancy of its support, its
/// element, its breakdown and its history as the inspector; VL-110 keeps its fallback notes.
#[test]
fn the_card_of_a_pinned_valve_is_its_inspector() {
    let keys = assert_card_is_the_inspector(pinned_chain_selecting("tarjeta-vl111", "VL-111"));
    for key in [
        "dibujo-nota-0",
        "dibujo-nota-1",
        "elemento-referencia",
        "elemento-fuente",
        "ficha-archivo",
        "procedencia-0",
    ] {
        assert!(has(&keys, key), "{key} in {keys:?}");
    }
    assert!(
        keys.iter()
            .any(|k| k.starts_with("historial-") && k != HISTORY_NONE),
        "the pinning is in its history: {keys:?}"
    );
    assert!(keys.iter().any(|k| k.starts_with("despiece-")), "{keys:?}");

    let keys = assert_card_is_the_inspector(pinned_chain_selecting("tarjeta-vl110", "VL-110"));
    assert!(has(&keys, "elemento-ninguno"), "{keys:?}");
    assert!(has(&keys, HISTORY_NONE), "{keys:?}");

    // Drawn with its fallback piece, its baked piece taken away.
    let keys = assert_card_is_the_inspector(chain_selecting("VL-110", |p| {
        p.node_by_code_mut("VL-110").unwrap().modelo = None;
    }));
    assert!(has(&keys, "dibujo-nota-0"), "{keys:?}");
}

/// CA-05: a node whose element is not in the project says so with what was asked.
#[test]
fn the_card_of_an_element_not_found_is_its_inspector() {
    let keys = assert_card_is_the_inspector(chain_selecting("VL-110", |p| {
        p.node_by_code_mut("VL-110").unwrap().elemento = Some(api::biblioteca::NodeElement {
            asked: "oficial/valvulas/no-existe@1.0".into(),
            pinned: None,
            parameters: Default::default(),
            source: "Civil 3D, parte VL-110".into(),
            missing: None,
        });
    }));
    assert!(has(&keys, "elemento-no-encontrado"), "{keys:?}");
}

/// CA-06, CA-07: a fitting drawn from the catalogue (its library, catalogue, baked piece and
/// breakdown with its weight), and one the catalogue does not cover, with why.
#[test]
fn the_card_of_a_fitting_and_its_catalogue_is_its_inspector() {
    let keys = assert_card_is_the_inspector(chain_selecting("AX-001", |_| {}));
    for key in [
        "pieza-biblioteca",
        "catalogo-titulo",
        "catalogo-nivel",
        "pieza-valor-0",
        "pieza-fuente",
    ] {
        assert!(has(&keys, key), "{key} in {keys:?}");
    }
    let keys = assert_card_is_the_inspector(chain_selecting("AX-001", |p| {
        p.node_by_code_mut("AX-001")
            .unwrap()
            .attrs
            .remove("material");
    }));
    assert!(
        has(&keys, "catalogo-nivel") && !has(&keys, "catalogo-titulo"),
        "{keys:?}"
    );
}

/// CA-10: with the «Densidad» layer on, the survey's density at a node with the side in force.
#[test]
fn the_card_with_the_density_layer_on_is_its_inspector() {
    let mut st = chain_selecting("PZ-201", |_| {});
    st.terrain_look.density.shown = true;
    st.terrain_look.density.max_edge_m = 10.0;
    st.refresh_sparse_mask();
    let keys = assert_card_is_the_inspector(st);
    assert!(has(&keys, "inspector-densidad"), "{keys:?}");
}

/// CA-13 (ticket 06): `redes proyecto historial --codigo VL-111 --limite 6` lists the entries the
/// inspector's «Historial» shows, in its order, on the same project saved to disk: VL-111 with
/// eight review changes, more than the inspector's six, and TB-112 observed in between.
#[test]
fn the_object_history_of_the_cli_is_the_inspector_s() {
    let dir = crate::scratch::scratch_dir("historial-vl111");
    let project = dir.join("cadena-completa.redes");
    let mut chain = api::abrir(&repo().join("demo/cadena-completa.redes")).unwrap();
    for i in 0..8 {
        let code = if i == 4 { "TB-112" } else { "VL-111" };
        api::aplicar(
            &mut chain,
            api::Comando::Observar {
                codigo: code.into(),
                texto: format!("revisar {i}"),
                ubicacion: None,
            },
        )
        .unwrap();
    }
    api::aplicar(
        &mut chain,
        api::Comando::CerrarObservacion {
            codigo: "VL-111".into(),
            id: 1,
            texto: None,
        },
    )
    .unwrap();
    api::guardar(&chain, &project).unwrap();

    let out = std::process::Command::new(crate::cli_equals_app::redes_binary())
        .arg("-p")
        .arg(&project)
        .args([
            "proyecto",
            "historial",
            "--codigo",
            "VL-111",
            "--limite",
            "6",
        ])
        .current_dir(&dir)
        .output()
        .unwrap();
    let env: Json = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(env["ok"], true, "{env}");
    assert_eq!(env["data"]["truncado"], true, "{env}");
    let listed: Vec<(String, String)> = env["data"]["entradas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                format!("{HISTORY_ENTRY}-{}", e["revision"]),
                e["op"].as_str().unwrap().to_string(),
            )
        })
        .collect();

    let mut st = State::open(api::abrir(&project).unwrap(), Some(project), None);
    st.sel = Some("VL-111".into());
    st.rebuild();
    let tree = tree_of(st);
    let column = find(&tree, "historial").expect("the inspector's history");
    let shown: Vec<(String, String)> = column["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["key"].as_str().unwrap().to_string(), written(e)))
        .collect();
    assert_eq!(shown.len(), api::inspector::HISTORY_ROWS, "{shown:?}");
    let label = |op: &str| match op {
        "observar" => "Observado",
        "cerrar_observacion" => "Observación cerrada",
        other => panic!("{other} is not in this history"),
    };
    let expected: Vec<(String, String)> = listed
        .iter()
        .map(|(key, op)| (key.clone(), label(op).to_string()))
        .collect();
    assert_eq!(shown, expected);
}

/// CA-25: the keys the inspector's card had in `main` keep their texts. The keys and texts are
/// those of the `--tree` of `main` (8c2d4fbc) on the chain with VL-111 pinned, for VL-111 and
/// TB-112 (`ca25_claves_de_main.json`); the change may add keys, never move or reword one. The
/// history heading of VL-111 carries the date of its pinning, which differs on every run: only its
/// presence is compared. The pixels are compared by the approval captures (`out/paridad-cli-app/`).
#[test]
fn ca25_the_keys_of_main_keep_their_texts() {
    let fixture: Json = serde_json::from_str(include_str!("ca25_claves_de_main.json")).unwrap();
    for (code, keys) in fixture["objetos"].as_object().unwrap() {
        let tree = tree_of(captured_chain_selecting(
            &format!("tarjeta-ca25-{code}"),
            code,
        ));
        let mut lost = Vec::new();
        for (key, text) in keys.as_object().unwrap() {
            match find(&tree, key) {
                None => lost.push(format!("{key}: gone")),
                Some(_) if key == "historial" => {}
                Some(node) if written(node) != text.as_str().unwrap() => {
                    lost.push(format!("{key}: {text} → {:?}", written(node)))
                }
                Some(_) => {}
            }
        }
        assert!(lost.is_empty(), "{code}: {lost:#?}");
    }
}

/// The chain as `out/paridad-cli-app/capturas.ps1` captured it: the versioned files with their
/// baked pieces (`biblioteca.json`, `biblioteca/`) copied to a scratch folder and VL-111 pinned by
/// the real binary, opened with `code` selected.
fn captured_chain_selecting(name: &str, code: &str) -> State {
    fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let target = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy_tree(&path, &target);
            } else {
                std::fs::copy(&path, &target).unwrap();
            }
        }
    }
    let dir = crate::scratch::scratch_dir(name);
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
    let project = dir.join("cadena-completa.redes");
    let out = std::process::Command::new(crate::cli_equals_app::redes_binary())
        .arg("-p")
        .arg(&project)
        .args(["biblioteca", "fijar", "--elemento"])
        .arg("oficial/valvulas/valvula-bridada@1.0")
        .args(["--codigo", "VL-111"])
        .current_dir(&dir)
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
        .env_remove("APPDATA")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let mut st = State::open(api::abrir(&project).unwrap(), Some(project), None);
    st.sel = Some(code.to_string());
    st.rebuild();
    st
}
