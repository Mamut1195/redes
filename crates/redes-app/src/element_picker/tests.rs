//! The «Elemento» picker (F25-06, CA-13, CA-16, D-1 (a)) over a valve line imported with the real
//! binary and the gate valve of docs/28 §5.5 in an official layer of the test's own folder. The
//! fixture is shared with `cli_equals_app` (CA-02).

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::biblioteca::LibraryRoots;
use redes_core::api::{self, Comando};
use rune::{Env, Runtime};
use serde_json::{Value, json};

use super::Offer;
use crate::scratch::scratch_dir;
use crate::{State, view};

pub(crate) const VALVE: &str = "valvulas/compuerta-bridada";
pub(crate) const VALVE_10: &str = "oficial/valvulas/compuerta-bridada@1.0";
pub(crate) const VALVE_11: &str = "oficial/valvulas/compuerta-bridada@1.1";
const VALVE_FAMILY: &str = "agua.valvula";

/// The binary with the three layers of one test under `dir`, which must succeed.
pub(crate) fn redes_in_layers(dir: &Path, args: &[&str]) -> Value {
    let out = Command::new(crate::cli_equals_app::redes_binary())
        .args(args)
        .current_dir(dir)
        .env("REDES_BIBLIOTECA_OFICIAL", dir.join("oficial"))
        .env("REDES_BIBLIOTECA", dir.join("empresa"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario"))
        .env_remove("APPDATA")
        .output()
        .unwrap();
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "not an envelope ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    assert!(out.status.success(), "redes {args:?}: {envelope}");
    envelope
}

/// The layers of a test folder as the app finds them: the official one only (the company's and
/// the user's folders do not exist, so they hold nothing, as for the binary).
pub(crate) fn official_layer_of(dir: &Path) -> LibraryRoots {
    LibraryRoots {
        official: Some(dir.join("oficial")),
        ..LibraryRoots::default()
    }
}

/// A closed box from `lo` to `hi` (Z up) as one mesh node with its `redes_parte`, in glTF's Y-up
/// frame as Blender exports it.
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

/// The gate valve of docs/28 §5.5 at `version`, taking `pn` among `pn_bar`.
fn valve(version: &str, pn_bar: &[u32]) -> Value {
    json!({
        "schema": "redes.biblioteca/1",
        "id": VALVE,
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
                        "pn": { "unidad": "bar", "valores": pn_bar } },
        "conexiones": [
            { "nombre": "entrada", "pos": [-0.105, 0, 0], "eje": [-1, 0, 0], "dn_mm": 150, "union": "brida" },
            { "nombre": "salida", "pos": [0.105, 0, 0], "eje": [1, 0, 0], "dn_mm": 150, "union": "brida" }
        ],
        "despiece": [{ "componente": "cuerpo", "descripcion": "cuerpo", "cantidad": 1, "unidad": "u",
                       "material": "fundicion_gg25", "fuente": "EN 558-1 serie 14" }],
        "triangulos": 12
    })
}

/// A chamber of another family, which the valve's picker must not offer.
fn chamber() -> Value {
    let mut chamber = valve("1.0", &[10]);
    chamber["id"] = json!("camaras/camara-valvulas");
    chamber["nombre"] = json!("Cámara de válvulas");
    chamber["familia_redes"] = json!("agua.camara");
    chamber["subtipo"] = Value::Null;
    chamber["conexiones"] = json!([]);
    chamber["parametros"] = json!({});
    chamber
}

/// Writes `manifest` and its model where its identity puts it in `layer` under `dir`.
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
    std::fs::write(
        folder.join("modelo.glb"),
        box_glb("cuerpo", [-0.105, -0.1, -0.1], [0.105, 0.1, 0.3]),
    )
    .unwrap();
}

/// A DN 150 line CA-1 → VL-111 → CA-2 whose valve asks for `@1.0` with its parameters and source.
fn valve_plan(dir: &Path) {
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "Válvula", "crs": "EPSG:32717", "fuente_app": "Civil 3D" },
        "objetos": [
            { "tipo": "nodo", "codigo": "CA-1", "familia": "agua.camara",
              "e": 759990.0, "n": 9796000.0, "cota": 2499.0 },
            { "tipo": "nodo", "codigo": "VL-111", "familia": VALVE_FAMILY, "subtipo": "compuerta",
              "e": 760000.0, "n": 9796000.0, "cota_eje": 2500.0,
              "attrs": { "diametro_nominal": 150 },
              "elemento": { "ref": VALVE_10, "parametros": { "dn_mm": 150, "pn": 10 },
                            "fuente": "Civil 3D, Pressure Network «Red alta», parte VC-150" } },
            { "tipo": "nodo", "codigo": "CA-2", "familia": "agua.camara",
              "e": 760010.0, "n": 9796000.0, "cota": 2499.0 },
            { "tipo": "arco", "codigo": "TB-1", "familia": "agua.tuberia", "desde": "CA-1",
              "hasta": "VL-111", "diametro_mm": 150, "referencia_z": "eje",
              "vertices": [[759990.0, 9796000.0, 2500.0], [760000.0, 9796000.0, 2500.0]] },
            { "tipo": "arco", "codigo": "TB-2", "familia": "agua.tuberia", "desde": "VL-111",
              "hasta": "CA-2", "diametro_mm": 150, "referencia_z": "eje",
              "vertices": [[760000.0, 9796000.0, 2500.0], [760010.0, 9796000.0, 2500.0]] }
        ],
    });
    std::fs::write(dir.join("plan.json"), plan.to_string()).unwrap();
}

/// A folder whose official layer has the valve at `@1.0` and `@1.1` (and, for the refusal, `@1.2`
/// that takes only PN 16), and `red.redes` imported with VL-111 pinned at `@1.0`.
pub(crate) fn pinned_at_10(name: &str) -> PathBuf {
    let dir = scratch_dir(name);
    publish(&dir, "oficial", &valve("1.0", &[10, 16]));
    publish(&dir, "oficial", &valve("1.1", &[10, 16]));
    publish(&dir, "oficial", &valve("1.2", &[16]));
    valve_plan(&dir);
    redes_in_layers(
        &dir,
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "Válvula",
            "--crs",
            "EPSG:32717",
            "--salida",
            "red.redes",
        ],
    );
    let env = redes_in_layers(
        &dir,
        &[
            "-p",
            "red.redes",
            "importar",
            "plan",
            "--archivo",
            "plan.json",
        ],
    );
    assert_eq!(env["data"]["elementos_fijados"], 1, "{env}");
    dir
}

pub(crate) fn runtime(st: State) -> Runtime<State> {
    let spec = crate::app_spec();
    let mut rt = Runtime::new(
        st,
        view,
        (1280.0, 1400.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.on_key = spec.on_key;
    rt.frame(0.0);
    rt
}

/// Presses what `key` names in the window, after bringing it into the inspector's view.
pub(crate) fn press(rt: &mut Runtime<State>, key: &str) {
    rt.frame(1.0);
    rt.frame(1.0 / 60.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} mounted"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

/// The window over `dir/red.redes` with `code` selected and the layers `roots`.
pub(crate) fn window_over(dir: &Path, code: &str, roots: LibraryRoots) -> Runtime<State> {
    let path = dir.join("red.redes");
    let mut st = State::open(api::abrir(&path).unwrap(), Some(path), None);
    st.element_picker.roots = roots;
    st.sel = Some(code.to_string());
    st.rebuild();
    runtime(st)
}

fn pinned(st: &State, code: &str) -> Option<String> {
    st.project
        .node_by_code(code)
        .and_then(|n| n.elemento.as_ref())
        .and_then(|e| e.pinned.clone())
}

/// D-1 (a): opening the project reads no layer; the picker reads them the first time it opens,
/// and only that time.
#[test]
fn ca_16_d1a_the_layers_are_read_when_the_picker_first_opens_not_with_the_project() {
    let dir = pinned_at_10("elemento-perezoso");
    let mut rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    assert!(
        !rt.state.element_picker.has_read(),
        "opening read the layers"
    );
    assert!(
        rt.find("elemento-version-oficial/valvulas/compuerta-bridada@1.1")
            .is_none()
    );

    press(&mut rt, "elemento-elegir");
    assert!(rt.state.element_picker.has_read());
    assert!(rt.state.element_picker.first_read.is_some());
    press(&mut rt, "elemento-elegir");
    assert!(!rt.state.element_picker.is_open());
    press(&mut rt, "elemento-elegir");
    assert!(rt.state.element_picker.is_open());
    assert_eq!(rt.state.element_picker.reads, 1, "read once");
    let _ = std::fs::remove_dir_all(&dir);
}

/// CA-16 with layers: the elements of the node's family only, each with its versions from its
/// layer, the pinned one marked.
#[test]
fn ca_16_with_layers_lists_the_family_with_its_versions_and_marks_the_current() {
    let dir = pinned_at_10("elemento-lista");
    publish(&dir, "oficial", &chamber());
    let mut rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    press(&mut rt, "elemento-elegir");

    let Offer::Elements(offered) = rt.state.element_picker.offer(VALVE_FAMILY) else {
        panic!("{:?}", rt.state.element_picker.offer(VALVE_FAMILY));
    };
    assert_eq!(
        offered.len(),
        1,
        "only the valve, not the chamber: {offered:?}"
    );
    assert_eq!(offered[0].id, VALVE);
    let references: Vec<&str> = offered[0]
        .versions
        .iter()
        .map(|v| v.reference.as_str())
        .collect();
    assert_eq!(
        references,
        [VALVE_10, VALVE_11, "oficial/valvulas/compuerta-bridada@1.2"]
    );
    assert!(rt.find("elemento-opcion-camaras/camara-valvulas").is_none());
    assert!(rt.find(&format!("elemento-opcion-{VALVE}")).is_some());
    assert!(rt.find(&format!("elemento-version-{VALVE_11}")).is_some());
    let current = pinned(&rt.state, "VL-111");
    let labels: Vec<(String, bool)> = offered[0]
        .versions
        .iter()
        .map(|v| super::version_label(v, current.as_deref()))
        .collect();
    assert_eq!(
        labels,
        [
            ("1.0 · oficial (actual)".to_string(), true),
            ("1.1 · oficial".to_string(), false),
            ("1.2 · oficial".to_string(), false),
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// CA-16 without layers: «No hay bibliotecas encendidas» with where they are set, and nothing read.
#[test]
fn ca_16_without_layers_says_none_is_on_and_where_they_are_set() {
    let dir = pinned_at_10("elemento-sin-capas");
    let mut rt = window_over(&dir, "VL-111", LibraryRoots::default());
    press(&mut rt, "elemento-elegir");
    assert!(rt.find("elemento-sin-capas").is_some());
    assert_eq!(rt.state.element_picker.offer(VALVE_FAMILY), Offer::NoLayers);
    assert!(!rt.state.element_picker.has_read());
    let _ = std::fs::remove_dir_all(&dir);
}

/// CA-16 without layers, as a real launch finds it: the official layer beside the program and the
/// user's under %APPDATA% are on but their folders hold nothing.
#[test]
fn ca_16_layers_whose_folders_hold_nothing_are_no_library_on() {
    let dir = pinned_at_10("elemento-capas-vacias");
    let roots = LibraryRoots {
        official: Some(dir.join("no-hay-oficial")),
        user: Some(dir.join("no-hay-usuario")),
        ..LibraryRoots::default()
    };
    let mut rt = window_over(&dir, "VL-111", roots);
    press(&mut rt, "elemento-elegir");
    assert!(rt.state.element_picker.has_read());
    assert_eq!(rt.state.element_picker.offer(VALVE_FAMILY), Offer::NoLayers);
    assert!(rt.find("elemento-sin-capas").is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// FIA: a layer that cannot be read is the error state with its reason, not a panic nor a mute
/// empty list.
#[test]
fn ca_16_fia_an_unreadable_layer_shows_why() {
    let dir = pinned_at_10("elemento-ilegible");
    std::fs::write(dir.join("no-es-carpeta"), b"x").unwrap();
    let roots = LibraryRoots {
        user: Some(dir.join("no-es-carpeta")),
        ..official_layer_of(&dir)
    };
    let mut rt = window_over(&dir, "VL-111", roots);
    press(&mut rt, "elemento-elegir");
    let Offer::Unreadable(why) = rt.state.element_picker.offer(VALVE_FAMILY) else {
        panic!("{:?}", rt.state.element_picker.offer(VALVE_FAMILY));
    };
    assert!(!why.is_empty());
    assert!(rt.find("elemento-capas-ilegibles").is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The third state (puerta 2, duda 5): layers on, none with an element of the node's family.
#[test]
fn ca_16_no_element_of_the_family_says_so() {
    let dir = pinned_at_10("elemento-sin-familia");
    let mut rt = window_over(&dir, "CA-1", official_layer_of(&dir));
    press(&mut rt, "elemento-elegir");
    assert_eq!(
        rt.state.element_picker.offer("agua.camara"),
        Offer::NoneOfFamily
    );
    assert!(rt.find("elemento-sin-familia").is_some());
    assert_eq!(
        super::none_of_family("agua.camara"),
        "Ninguna biblioteca encendida trae elementos de agua.camara"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// CA-16 refused: `@1.2` does not take the node's PN 10; the status bar says why and the project
/// and the history do not change.
#[test]
fn ca_16_a_refused_choice_says_why_in_the_status_bar_and_changes_nothing() {
    let dir = pinned_at_10("elemento-rechazo");
    let mut rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    let before = serde_json::to_string(&*rt.state.project).unwrap();
    press(&mut rt, "elemento-elegir");
    press(
        &mut rt,
        "elemento-version-oficial/valvulas/compuerta-bridada@1.2",
    );
    let notice = rt.state.aviso.clone().unwrap_or_default();
    assert!(
        notice.starts_with("No se fijó oficial/valvulas/compuerta-bridada@1.2 en VL-111: "),
        "{notice}"
    );
    assert!(notice.contains("pn"), "{notice}");
    assert_eq!(
        rt.state.element_picker.refusal.as_deref(),
        Some(notice.as_str()),
        "the picker keeps the whole reason"
    );
    rt.frame(1.0 / 60.0);
    assert!(rt.find("elemento-rechazo").is_some());
    assert_eq!(serde_json::to_string(&*rt.state.project).unwrap(), before);
    assert!(!rt.state.dirty);
    rt.state.deshacer();
    assert_eq!(rt.state.aviso.as_deref(), Some("Nada que deshacer"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Revisar, observación 2: the refusal belongs to the node it was for; the window over another
/// node with that refusal pending does not show it, the one over its node does.
#[test]
fn obs2_a_refusal_is_shown_only_under_the_node_it_was_for() {
    let dir = pinned_at_10("elemento-rechazo-otro-nodo");
    let mut rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    press(&mut rt, "elemento-elegir");
    press(
        &mut rt,
        "elemento-version-oficial/valvulas/compuerta-bridada@1.2",
    );
    rt.frame(1.0 / 60.0);
    assert!(rt.find("elemento-rechazo").is_some());
    let refused = (
        rt.state.element_picker.refusal.clone(),
        rt.state.element_picker.refused_on.clone(),
    );
    for (code, shown) in [("CA-1", false), ("VL-111", true)] {
        let mut other = window_over(&dir, code, official_layer_of(&dir));
        (
            other.state.element_picker.refusal,
            other.state.element_picker.refused_on,
        ) = refused.clone();
        press(&mut other, "elemento-elegir");
        assert!(other.state.element_picker.is_open());
        assert_eq!(other.find("elemento-rechazo").is_some(), shown, "{code}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Revisar, observación 2: an element whose plan gives no source says «fuente: —», never an
/// empty «fuente:».
#[test]
fn obs2_an_element_without_source_says_a_dash() {
    assert_eq!(
        crate::inspector::element_source_line("  "),
        format!("fuente: {}", api::SIN_DATO)
    );
    assert_eq!(
        crate::inspector::element_source_line("Civil 3D, parte VL-111"),
        "fuente: Civil 3D, parte VL-111"
    );
    let dir = pinned_at_10("elemento-fuente");
    let rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    assert!(rt.find("elemento-fuente").is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Choosing the version a node already has changes nothing and leaves no step (CA-11).
#[test]
fn choosing_the_pinned_version_again_changes_nothing() {
    let dir = pinned_at_10("elemento-igual");
    let mut rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    let revision = rt.state.project.revision;
    press(&mut rt, "elemento-elegir");
    press(&mut rt, &format!("elemento-version-{VALVE_10}"));
    assert_eq!(rt.state.project.revision, revision);
    assert!(!rt.state.dirty);
    assert_eq!(
        rt.state.aviso.as_deref(),
        Some(format!("VL-111 ya tiene {VALVE_10}").as_str())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// CA-13 (app): the project of CA-01 copied to another folder and opened without any layer draws
/// VL-111 with the copy of `@1.1` that travels with it.
#[test]
fn ca_13_the_project_copied_elsewhere_draws_its_pinned_copy_without_layers() {
    let dir = pinned_at_10("elemento-copia-origen");
    redes_in_layers(
        &dir,
        &[
            "-p",
            "red.redes",
            "biblioteca",
            "fijar",
            "--elemento",
            VALVE_11,
            "--codigo",
            "VL-111",
        ],
    );
    let elsewhere = scratch_dir("elemento-copia-destino");
    copy_tree(&dir.join("biblioteca"), &elsewhere.join("biblioteca"));
    std::fs::copy(dir.join("red.redes"), elsewhere.join("red.redes")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let mut rt = window_over(&elsewhere, "VL-111", LibraryRoots::default());
    assert_eq!(pinned(&rt.state, "VL-111").as_deref(), Some(VALVE_11));
    let n = rt.state.project.node_by_code("VL-111").unwrap().clone();
    let (folder, bib) = rt.state.bib.clone().expect("the pinned pieces are drawn");
    let piece_id = api::biblioteca::drawn_piece_id(&rt.state.project, &n).unwrap();
    let piece = bib.piezas.iter().find(|x| x.id == piece_id).unwrap();
    assert!(piece_id.ends_with(VALVE_11), "{piece_id}");
    assert!(
        rt.state.modelos.malla(&folder, piece).is_some(),
        "the copy beside the project is read"
    );
    let _ = std::fs::remove_dir_all(&elsewhere);
}

fn copy_tree(from: &Path, to: &Path) {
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

/// Choosing pins the element and says so in the status bar, with a journal entry of its own.
#[test]
fn choosing_a_version_pins_it_and_says_so() {
    let dir = pinned_at_10("elemento-historial");
    let mut rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    press(&mut rt, "elemento-elegir");
    press(&mut rt, &format!("elemento-version-{VALVE_11}"));
    assert!(matches!(
        rt.state.project.journal.last().unwrap().command,
        Comando::AsignarElemento { .. }
    ));
    assert_eq!(
        rt.state.aviso.as_deref(),
        Some(format!("Elemento {VALVE_11} fijado en VL-111").as_str())
    );
    assert_eq!(pinned(&rt.state, "VL-111").as_deref(), Some(VALVE_11));
    assert!(rt.state.dirty);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whether the window draws VL-111 with the model of the element it has pinned.
fn draws_its_element(st: &mut State) -> bool {
    let n = st.project.node_by_code("VL-111").unwrap().clone();
    let Some(id) = api::biblioteca::drawn_piece_id(&st.project, &n) else {
        return false;
    };
    let Some((folder, bib)) = st.bib.clone() else {
        return false;
    };
    let Some(piece) = bib.piezas.iter().find(|x| x.id == id) else {
        return false;
    };
    st.modelos.malla(&folder, piece).is_some()
}

/// Hallazgo DAT-01 (CA-02, CA-12): choosing `@1.1`, saving, `Ctrl Z` and saving again leaves a
/// `.redes` on `@1.0` that opens, without any layer, drawing VL-111 with the copy of `@1.0`; `Ctrl Y`
/// and saving leaves one on `@1.1` drawn with its copy.
#[test]
fn dat_01_saving_between_choosing_and_undoing_keeps_the_copy_the_undone_project_cites() {
    let dir = pinned_at_10("elemento-guardar-deshacer");
    let path = dir.join("red.redes");
    let mut rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    press(&mut rt, "elemento-elegir");
    press(&mut rt, &format!("elemento-version-{VALVE_11}"));
    rt.state.save();
    rt.state.finish_saving();

    rt.state.deshacer();
    rt.state.save();
    rt.state.finish_saving();
    assert!(!rt.state.dirty, "{:?}", rt.state.aviso);
    let undone = api::abrir(&path).unwrap();
    assert_eq!(api::biblioteca::damaged_copies(&undone), Vec::<&str>::new());
    let mut reopened = window_over(&dir, "VL-111", LibraryRoots::default());
    assert_eq!(pinned(&reopened.state, "VL-111").as_deref(), Some(VALVE_10));
    assert!(
        draws_its_element(&mut reopened.state),
        "drawn with the copy of @1.0"
    );

    rt.state.rehacer();
    rt.state.save();
    rt.state.finish_saving();
    let mut reopened = window_over(&dir, "VL-111", LibraryRoots::default());
    assert_eq!(pinned(&reopened.state, "VL-111").as_deref(), Some(VALVE_11));
    assert!(
        draws_its_element(&mut reopened.state),
        "drawn with the copy of @1.1"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pieces follow the element: undo and redo draw the one the node has, and the new one is
/// drawn from its copy once the save writes it beside the project.
#[test]
fn the_view_draws_the_element_the_node_has_after_undo_redo_and_save() {
    let dir = pinned_at_10("elemento-dibujo");
    let mut rt = window_over(&dir, "VL-111", official_layer_of(&dir));
    assert!(draws_its_element(&mut rt.state), "@1.0 from its copy");
    press(&mut rt, "elemento-elegir");
    press(&mut rt, &format!("elemento-version-{VALVE_11}"));
    assert!(
        !draws_its_element(&mut rt.state),
        "@1.1 has no copy until it is saved"
    );
    rt.state.deshacer();
    assert!(draws_its_element(&mut rt.state), "undo draws @1.0 again");
    rt.state.rehacer();
    rt.state.save();
    rt.state.finish_saving();
    assert!(draws_its_element(&mut rt.state), "the saved copy of @1.1");
    let _ = std::fs::remove_dir_all(&dir);
}
