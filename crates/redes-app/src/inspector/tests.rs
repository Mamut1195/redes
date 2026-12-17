use super::*;
use rune::{Env, Runtime};

fn chain_on(code: &str) -> State {
    let mut st = State::open(api::demos::cadena().unwrap(), None, None);
    st.sel = Some(code.into());
    st.rebuild();
    st
}

/// The chain gone to the first failure that names CL-307, as a click in the findings does.
fn chain_at_the_finding_of_cl_307() -> State {
    let mut st = State::open(api::demos::cadena().unwrap(), None, None);
    st.validar();
    let i = st
        .validacion
        .informe
        .as_ref()
        .and_then(|r| {
            r.hallazgos.iter().position(|h| {
                h.objetos.first().map(String::as_str) == Some("CL-307")
                    && matches!(h.severidad, Severidad::Grave | Severidad::Aviso)
            })
        })
        .expect("CL-307 fails its cover");
    st.ir_a_hallazgo(i);
    st
}

fn card_alone(s: &State, _cx: &mut rune::Cx<State>) -> El {
    card(s)
}

fn laid_out(st: State) -> Runtime<State> {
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
    rt
}

fn keys_of(rt: &Runtime<State>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.key).collect()
}

fn shown(rt: &Runtime<State>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
        .unwrap_or_else(|| panic!("{key} in the card"))
}

const KEYS_PZ_302: &[&str] = &[
    "attr-altura_base",
    "attr-altura_caida",
    "attr-altura_deflector",
    "attr-altura_escalon",
    "attr-altura_resalto",
    "attr-altura_ventilacion",
    "attr-ancho_interior",
    "attr-angulo_caida",
    "attr-anio",
    "attr-area_infiltracion",
    "attr-cota_entrada",
    "attr-cota_rasante",
    "attr-cota_solera",
    "attr-cota_tapa",
    "attr-cota_terreno",
    "attr-diametro_arenero",
    "attr-diametro_caida",
    "attr-diametro_interior",
    "attr-diametro_tapa",
    "attr-diametro_tapon",
    "attr-diametro_ventilacion",
    "attr-espesor_pared",
    "attr-estado",
    "attr-etapa",
    "attr-fuente-cota_solera",
    "attr-junta_conexion",
    "attr-largo_interior",
    "attr-longitud_deflector",
    "attr-longitud_pantalla",
    "attr-longitud_resalto",
    "attr-material",
    "attr-material_escalones",
    "attr-material_filtrante",
    "attr-numero_entradas",
    "attr-numero_escalones",
    "attr-numero_salidas",
    "attr-pendiente_banqueta",
    "attr-profundidad",
    "attr-profundidad_arenero",
    "attr-profundidad_efectiva",
    "attr-relacion_canal",
    "attr-sin-dato",
    "attr-sistema_constructivo",
    "attr-tipo_cono",
    "attr-tipo_disipador",
    "attr-tipo_tapa",
    "attr-tipo_tapon",
    "attr-tipo_ventilacion",
    "attr-volumen_util",
    "btn-anadir-obs",
    "btn-aprobar",
    "btn-ficha",
    "btn-observar",
    "btn-reabrir",
    "ficha-archivo",
    "inspector-codigo",
    "obs-texto",
];

const KEYS_CL_307: &[&str] = &[
    "attr-anio",
    "attr-caudal_diseno",
    "attr-clase_presion",
    "attr-clase_tuberia",
    "attr-coef_hazen",
    "attr-cota_clave",
    "attr-cota_clave_fin",
    "attr-cota_terreno",
    "attr-diametro_exterior",
    "attr-diametro_interior",
    "attr-diametro_nominal",
    "attr-espesor_pared",
    "attr-estado",
    "attr-etapa",
    "attr-fuente-material",
    "attr-longitud",
    "attr-material",
    "attr-pendiente",
    "attr-profundidad",
    "attr-propietario",
    "attr-rigidez_anular",
    "attr-rugosidad_abs",
    "attr-rugosidad_n",
    "attr-sdr",
    "attr-seccion",
    "attr-sin-dato",
    "attr-tipo_junta",
    "attr-tipo_valvula",
    "attr-tirante",
    "attr-velocidad",
    "btn-anadir-obs",
    "btn-aprobar",
    "btn-ficha",
    "btn-observar",
    "btn-perfil",
    "btn-reabrir",
    "ficha-archivo",
    "inspector-codigo",
    "inspector-longitud-nota",
    "longitud-fuente-longitud_3d",
    "longitud-fuente-longitud_planta",
    "longitud-longitud_3d",
    "longitud-longitud_planta",
    "obs-texto",
    "tramo-cota_solera_fin",
    "tramo-cota_solera_inicio",
    "tramo-desde",
    "tramo-fuente-cota_solera_fin",
    "tramo-fuente-referencia_z",
    "tramo-hasta",
    "tramo-referencia_z",
    "tramo-vertices",
];

/// The keys the right-hand panel had for PZ-302 and for CL-307 before the card (F18-03, F18-05,
/// F20-09, F13-03), read from it on 09/12. «btn-perfil» opened the profile panel, which is now
/// always under the view (F18-18).
const PZ_302_BEFORE: &[&str] = KEYS_PZ_302;
const CL_307_BEFORE: &[&str] = KEYS_CL_307;

/// F18-17: nothing the panel showed is lost in the card.
#[test]
fn the_card_keeps_everything_the_panel_showed() {
    for (code, before, st) in [
        ("PZ-302", PZ_302_BEFORE, chain_on("PZ-302")),
        ("CL-307", CL_307_BEFORE, chain_at_the_finding_of_cl_307()),
    ] {
        let keys = keys_of(&laid_out(st));
        let lost: Vec<&&str> = before
            .iter()
            .filter(|k| **k != "btn-perfil" && !keys.iter().any(|have| have == *k))
            .collect();
        assert!(lost.is_empty(), "{code} lost {lost:?}");
    }
}

/// F18-17: the card of a node says what it is, its state and its geometry with the unit apart.
#[test]
fn the_card_of_a_manhole_is_the_prototype_s() {
    let rt = laid_out(chain_on("PZ-302"));
    assert_eq!(shown(&rt, "inspector-codigo"), "PZ-302");
    assert_eq!(shown(&rt, "inspector-familia"), "Pozo · Alcantarillado");
    assert!(rt.find("inspector-estado").is_some());
    assert!(rt.find("btn-aprobar").is_some() && rt.find("btn-observar").is_some());
    assert!(rt.find("inspector-hallazgo").is_none(), "no validation yet");
    assert!(rt.find("historial").is_some() && rt.find("procedencia-0").is_some());
    assert_eq!(split_unit("3029.890 m"), ("3029.890".into(), "m".into()));
    assert_eq!(split_unit("DN 250"), ("DN 250".into(), String::new()));
    assert_eq!(split_unit("—"), ("—".into(), String::new()));
}

/// F18-17: the finding about the object is on top of its card, with what was measured against
/// the threshold and its rule, and no longer over the view.
#[test]
fn the_finding_is_a_card_on_top_of_the_inspector() {
    let st = chain_at_the_finding_of_cl_307();
    let finding = st
        .validacion
        .chosen
        .and_then(|i| st.validacion.informe.as_ref()?.hallazgos.get(i).cloned())
        .expect("chosen");
    let rt = laid_out(st);
    let (_, card_y) = rt.find("inspector-hallazgo").expect("the finding's card");
    let (_, code_y) = rt.find("inspector-codigo").expect("the code");
    assert!(card_y < code_y, "on top");
    assert_eq!(shown(&rt, "inspector-hallazgo-mensaje"), finding.mensaje);
    assert_eq!(
        shown(&rt, "inspector-hallazgo-medido"),
        finding_figure(finding.medido, &finding.unidad)
    );
    assert_eq!(
        shown(&rt, "inspector-hallazgo-umbral"),
        finding_figure(finding.umbral, &finding.unidad)
    );
    assert_eq!(
        shown(&rt, "inspector-hallazgo-regla"),
        format!("regla {} · redes validar", finding.regla)
    );
}

/// F18-17: «Aprobar» and «Observar» of the card go to the journal, and its history says so.
#[test]
fn the_card_s_actions_go_to_the_journal_and_its_history() {
    let mut rt = laid_out(chain_on("PZ-302"));
    let journal = rt.state.project.journal.len();
    let (x, y) = rt.find("btn-aprobar").expect("Aprobar");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0);
    assert_eq!(rt.state.project.journal.len(), journal + 1);
    assert_eq!(
        rt.state.project.node_by_code("PZ-302").map(|n| n.estado),
        Some(EstadoObjeto::Aprobado)
    );
    let history: Vec<String> = rt
        .elements()
        .into_iter()
        .filter_map(|e| e.text)
        .filter(|t| t.starts_with("Aprobado ·"))
        .collect();
    assert!(!history.is_empty(), "the approval in the history");
}

/// F18-17b: what goes under the card's fold at 1280 × 800 scrolls into it: the body grew past the
/// card and was cut, so the observations and the history under the geometry were out of reach.
#[test]
fn what_is_under_the_card_s_fold_scrolls_into_it() {
    let mut rt = Runtime::new(
        chain_on("PZ-302"),
        crate::view,
        (1280.0, 800.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0);
    let (card, _) = rt.presented("inspector").expect("the card");
    let inside = |r: [f32; 4]| r[1] >= card[1] - 0.5 && r[1] + r[3] <= card[1] + card[3] + 0.5;
    let (history, _) = rt.presented("historial").expect("the history");
    assert!(!inside(history), "the history starts under the fold");
    rt.update(|_, tx| {
        tx.instant();
        tx.scroll_into_view("historial");
    });
    rt.frame(1.0);
    let (history, _) = rt.presented("historial").expect("the history");
    assert!(inside(history), "{history:?} inside the card {card:?}");
}

fn top_of(rt: &Runtime<State>, key: &str) -> f32 {
    rt.find(key)
        .unwrap_or_else(|| panic!("{key} in the card"))
        .1
}

/// F18-17b: the geometry goes right under «Aprobar» and «Observar», as in the prototype, and the
/// observations and the sheet after it: at 1280 × 800 the geometry of PZ-302 fell under the fold.
#[test]
fn the_geometry_comes_right_after_the_review_keys() {
    for (code, st) in [
        ("PZ-302", chain_on("PZ-302")),
        ("CL-307", chain_at_the_finding_of_cl_307()),
    ] {
        let rt = laid_out(st);
        let keys = top_of(&rt, "btn-observar");
        let geometry = top_of(&rt, GEOMETRY_KEY);
        assert!(keys < geometry, "{code}: the keys over the geometry");
        for after in ["obs-texto", "btn-ficha"] {
            assert!(
                geometry < top_of(&rt, after),
                "{code}: the geometry over {after}"
            );
        }
    }
}

/// F18-17c: latitude and longitude are rows of the geometry like the others: as tall, with the
/// degree sign apart as their unit.
#[test]
fn latitude_and_longitude_are_rows_like_the_others() {
    let rt = laid_out(chain_on("PZ-302"));
    for key in ["inspector-latitud", "inspector-longitud"] {
        let (rect, _) = rt.presented(key).unwrap_or_else(|| panic!("{key} drawn"));
        assert!((rect[3] - VALUE_ROW_H).abs() < 0.5, "{key}: {rect:?}");
    }
    let degrees = rt
        .elements()
        .into_iter()
        .filter(|e| e.text.as_deref() == Some("°"))
        .count();
    assert_eq!(degrees, 2, "the degree sign apart, as a unit");
}

const FLANGED_VALVE: &str = "oficial/valvulas/valvula-bridada@1.0";

fn repo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The versioned chain demo copied to a scratch folder with VL-111 pinned to the official flanged
/// valve by the real binary (as `redes-cli/tests/vista_de_cerca.rs`).
fn chain_with_vl111_pinned(name: &str) -> std::path::PathBuf {
    let dir = crate::scratch::scratch_dir(name);
    for entry in std::fs::read_dir(repo().join("demo")).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_file() && file.starts_with("cadena-completa.") {
            std::fs::copy(&path, dir.join(&file)).unwrap();
        }
    }
    let project = dir.join("cadena-completa.redes");
    let out = std::process::Command::new(crate::cli_equals_app::redes_binary())
        .arg("-p")
        .arg(&project)
        .args(["biblioteca", "fijar", "--elemento", FLANGED_VALVE])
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
    project
}

/// The versioned chain demo copied to `dir` with its baked pieces (`biblioteca.json` and
/// `biblioteca/`), without the lock file. Here because this file may reach the disk (`io_ports`);
/// `card_parity_tests.rs` uses it for CA-25 («Paridad CLI–app»).
pub(super) fn copy_the_chain_with_its_pieces(dir: &std::path::Path) {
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
}

/// The drawing notes of the card, in order.
fn drawing_notes_shown(rt: &Runtime<State>) -> Vec<String> {
    let mut notes: Vec<(usize, String)> = rt
        .elements()
        .into_iter()
        .filter_map(|e| {
            let i = e
                .key
                .as_deref()?
                .strip_prefix("dibujo-nota-")?
                .parse()
                .ok()?;
            Some((i, e.text?))
        })
        .collect();
    notes.sort();
    notes.into_iter().map(|(_, note)| note).collect()
}

fn notes_of(mut st: State, code: &str) -> Vec<String> {
    st.sel = Some(code.into());
    st.rebuild();
    drawing_notes_shown(&laid_out(st))
}

/// The notes of the fallback piece of `code`, as the card shows them.
fn fallback_notes(p: &Project, code: &str) -> Vec<String> {
    let n = p.node_by_code(code).unwrap();
    api::escena::fallback_drawing_notes(p, n)
        .into_iter()
        .map(|note| format!("dibujo: {note}"))
        .collect()
}

/// CA-04 (D149): VL-111 pinned on the chain says its mouths go on the axis of TB-111 and TB-112
/// and the discrepancy of its support in m, and none of the fallback notes; VL-110, without a
/// pinned element, keeps the notes of its fallback piece, here and on the unbaked chain.
#[test]
fn ca04_the_card_of_a_pinned_valve_says_how_it_sits_and_the_fallback_stays() {
    let path = chain_with_vl111_pinned("vista-cerca-ca04-app");
    let open = || State::open(api::abrir(&path).unwrap(), Some(path.clone()), None);
    let notes = notes_of(open(), "VL-111");
    assert!(
        !notes
            .iter()
            .any(|n| n.contains("centrado en el eje dibujado de los tramos conectados")),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("bocas en el eje dibujado de TB-111 y TB-112")),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("discrepancia del apoyo") && n.contains("0.500 m")),
        "{notes:?}"
    );
    let pinned = open();
    let today = fallback_notes(&pinned.project, "VL-110");
    assert_eq!(notes_of(pinned, "VL-110"), today);

    let unbaked = chain_on("VL-110");
    let today = fallback_notes(&unbaked.project, "VL-110");
    assert!(
        today
            .iter()
            .any(|n| n.contains("centrado en el eje dibujado de los tramos conectados")),
        "{today:?}"
    );
    assert_eq!(notes_of(unbaked, "VL-110"), today);
}

// Vista de cerca (VR-02): a click on what is drawn picks it, and «Acercar» on the card frames it
// as Foco and the search do.

/// The versioned chain demo, as the app opens it.
fn versioned_chain() -> State {
    let path = repo().join("demo/cadena-completa.redes");
    State::open(api::abrir(&path).unwrap(), Some(path), None)
}

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// CA-06's shot: `--scene validar --objeto VL-111 --distancia 2.5 --azimut 200 --elevacion 30`.
const NEAR_VL_111: &[&str] = &[
    "--scene",
    "validar",
    "--objeto",
    "VL-111",
    "--distancia",
    "2.5",
    "--azimut",
    "200",
    "--elevacion",
    "30",
];

/// The chain at CA-06's shot, before the window opens, as `--scene validar` puts it.
fn chain_near_vl_111() -> State {
    let mut st = versioned_chain();
    crate::validacion::escena(
        &mut st,
        &crate::validacion::Shot::from_args(&args(NEAR_VL_111)),
    );
    st
}

/// The app's window over `st`, as a `--script` plays it.
fn window_over(st: State) -> Runtime<State> {
    window_sized(st, crate::WINDOW_SIZE)
}

fn window_sized(st: State, size: (f32, f32)) -> Runtime<State> {
    let mut rt = Runtime::new(
        st,
        crate::view,
        size,
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.on_key = crate::app_spec().on_key;
    rt.frame(0.0);
    rt.frame(1.0);
    rt
}

/// Where a local point is drawn in the window: raised by the camera's exaggeration, projected
/// and moved by the canvas's corner.
fn in_window(rt: &Runtime<State>, q: [f64; 3]) -> (f32, f32) {
    let cam = &rt.state.cam;
    let zr = cam.target[2];
    let raised = [q[0], q[1], (q[2] - zr) * cam.z_scale + zr];
    let at = cam
        .project(raised)
        .expect("the point is in front of the camera");
    let canvas = rt.state.canvas_rect;
    (canvas[0] + at[0], canvas[1] + at[1])
}

/// The point of the drawn axis of `link` that stands `metres` (in plan) from node `node`.
fn on_the_pipe_from(p: &Project, link: &str, node: &str, metres: f64) -> [f64; 3] {
    let l = p.link_by_code(link).expect("the link exists");
    let n = p.node_by_code(node).expect("the node exists");
    let mut axis = api::escena::drawn_axis_local(p, l, &Default::default());
    if l.from != n.id {
        axis.reverse();
    }
    let centre = [n.pos.x - p.origin.x, n.pos.y - p.origin.y];
    let plan = |q: [f64; 3]| (q[0] - centre[0]).hypot(q[1] - centre[1]);
    for w in axis.windows(2) {
        for i in 0..=1000 {
            let t = f64::from(i) / 1000.0;
            let q = [0, 1, 2].map(|k| w[0][k] + (w[1][k] - w[0][k]) * t);
            if plan(q) >= metres {
                return q;
            }
        }
    }
    panic!("{link} does not reach {metres} m from {node}")
}

/// A script's click: down and up at the same point, then a frame.
fn click_at(rt: &mut Runtime<State>, (x, y): (f32, f32)) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

/// A script's click on the element with `key`, which must be on screen.
fn click_key(rt: &mut Runtime<State>, key: &str) {
    rt.frame(1.0);
    let at = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    click_at(rt, at);
}

fn inspector_code(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("inspector-codigo"))
        .and_then(|e| e.text)
}

/// CA-06: at 2.5 m from VL-111, a click on the drawn run of TB-112, 1 m from the valve, picks
/// TB-112 (it gave «Nada seleccionado»: TB-112 ends 120 m behind the camera).
fn tb_112_clicked_near_vl_111() -> Runtime<State> {
    let mut rt = window_over(chain_near_vl_111());
    let point = on_the_pipe_from(&rt.state.project, "TB-112", "VL-111", 1.0);
    let at = in_window(&rt, point);
    click_at(&mut rt, at);
    rt
}

#[test]
fn ca06_a_click_on_tb112_near_vl111_picks_it() {
    let rt = tb_112_clicked_near_vl_111();
    assert_eq!(rt.state.sel.as_deref(), Some("TB-112"));
    assert_eq!(inspector_code(&rt).as_deref(), Some("TB-112"));
}

/// The camera as the status bar tells it (azimuth, elevation, distance) and its target.
fn camera_of(s: &State) -> (f32, f32, f64, [f64; 3]) {
    (s.cam.azimuth, s.cam.elevation, s.cam.distance, s.cam.target)
}

/// CA-11: «Acercar» after the click of CA-06 leaves the camera as `--seleccion TB-112` and as
/// choosing TB-112 in the search do, and marks it focused as Foco does.
#[test]
fn ca11_acercar_frames_the_clicked_pipe_as_the_selection_option_and_the_search() {
    let mut rt = tb_112_clicked_near_vl_111();
    let before = camera_of(&rt.state);
    click_key(&mut rt, "btn-acercar");
    let zoomed = camera_of(&rt.state);
    assert_ne!(zoomed, before, "Acercar moves the camera");
    let link = rt.state.project.link_by_code("TB-112").map(|l| l.id);
    assert_eq!(rt.state.opts.foco, link, "focused as Foco does");

    let mut by_option = window_over(chain_near_vl_111());
    crate::snapshot_scenes::select_requested(
        &mut by_option.state,
        &args(&["--seleccion", "TB-112"]),
    )
    .unwrap();
    assert_eq!(camera_of(&by_option.state), zoomed, "as --seleccion TB-112");

    let mut by_search = window_over(chain_near_vl_111());
    by_search.state.choose_search_result("TB-112");
    assert_eq!(camera_of(&by_search.state), zoomed, "as the search");
}

/// CA-11: without a selection the card has no «Acercar»; with one, it has it.
#[test]
fn ca11_without_a_selection_the_card_has_no_acercar() {
    let mut st = versioned_chain();
    st.sel = None;
    st.rebuild();
    let rt = laid_out(st);
    assert!(rt.find("btn-acercar").is_none(), "{:?}", keys_of(&rt));
    for code in ["VL-111", "TB-112"] {
        let mut st = versioned_chain();
        st.sel = Some(code.into());
        st.rebuild();
        assert!(laid_out(st).find("btn-acercar").is_some(), "{code}");
    }
}

/// CA-11: an object with nothing to frame gives today's notice and leaves the camera.
#[test]
fn ca11_an_object_with_nothing_to_frame_says_so() {
    let mut p = api::abrir(&repo().join("demo/cadena-completa.redes")).unwrap();
    let n = p.nodes.iter_mut().find(|n| n.code == "VL-111").unwrap();
    n.pos.x = f64::NAN;
    n.pos.y = f64::NAN;
    n.z_rim = f64::NAN;
    n.z_invert = f64::NAN;
    let mut st = State::open(p, None, None);
    st.sel = Some("VL-111".into());
    st.rebuild();
    let mut rt = laid_out(st);
    let before = camera_of(&rt.state);
    click_key(&mut rt, "btn-acercar");
    assert_eq!(
        rt.state.aviso.as_deref(),
        Some("VL-111: no hay nada que encuadrar")
    );
    let after = camera_of(&rt.state);
    assert_eq!(format!("{after:?}"), format!("{before:?}"));
}

/// UX: the card's keys are pressed with the pointer, none takes Tab's focus; the keyboard reaches
/// what «Acercar» does with `F`, the key of Foco: the same camera from the click of CA-06.
#[test]
fn the_focus_key_does_what_acercar_does() {
    let mut by_button = tb_112_clicked_near_vl_111();
    click_key(&mut by_button, "btn-acercar");
    let mut by_key = tb_112_clicked_near_vl_111();
    by_key.key(rune::KeyEvent {
        key: rune::Key::Text(crate::keyboard::FOCUS_KEY.into()),
        mods: rune::Mods::default(),
    });
    by_key.frame(1.0 / 60.0);
    assert_eq!(camera_of(&by_key.state), camera_of(&by_button.state));
    assert_eq!(by_key.state.opts.foco, by_button.state.opts.foco);
}

/// CA-09 (app): in `--scene iso`, a click on the middle of CL-403's drawn run picks CL-403; one
/// on PZ-403's mark picks PZ-403; one on nothing deselects; and what the filter hides is not
/// picked.
#[test]
fn ca09_in_iso_the_app_picks_cl403_on_its_run_and_pz403_on_its_mark() {
    // B2 of the review: in the launch's 1280 × 800 window the 40 m of CL-403 are 7 pt from 3.3 km
    // and its middle falls on the far diamond of TF-001, a symbol, not its drawn piece: the run
    // under the click wins.
    let iso = || {
        let mut st = versioned_chain();
        crate::camara_iso(&mut st);
        window_sized(st, crate::WINDOW_SIZE)
    };
    let mut rt = iso();
    let p = rt.state.project.clone();
    let middle = {
        let l = p.link_by_code("CL-403").unwrap();
        let axis = api::escena::drawn_axis_local(&p, l, &Default::default());
        let length = |a: [f64; 3], b: [f64; 3]| (b[0] - a[0]).hypot(b[1] - a[1]);
        let total: f64 = axis.windows(2).map(|w| length(w[0], w[1])).sum();
        let mut left = total * 0.5;
        let mut at = axis[0];
        for w in axis.windows(2) {
            let s = length(w[0], w[1]);
            if left <= s {
                at = [0, 1, 2].map(|k| w[0][k] + (w[1][k] - w[0][k]) * left / s);
                break;
            }
            left -= s;
        }
        at
    };
    let on_run = in_window(&rt, middle);
    let tf = p.node_by_code("TF-001").unwrap();
    let tf_mark = in_window(
        &rt,
        [tf.pos.x - p.origin.x, tf.pos.y - p.origin.y, tf.z_rim],
    );
    assert!(
        // A far node is a diamond 3.6 pt from its centre.
        (tf_mark.0 - on_run.0).hypot(tf_mark.1 - on_run.1) < 6.0,
        "the case of the review: the middle of CL-403 lies by TF-001's far diamond"
    );
    click_at(&mut rt, on_run);
    assert_eq!(rt.state.sel.as_deref(), Some("CL-403"));
    assert_eq!(inspector_code(&rt).as_deref(), Some("CL-403"));

    let pz = p.node_by_code("PZ-403").unwrap();
    let mark = in_window(
        &rt,
        [pz.pos.x - p.origin.x, pz.pos.y - p.origin.y, pz.z_rim],
    );
    click_at(&mut rt, mark);
    assert_eq!(rt.state.sel.as_deref(), Some("PZ-403"));

    // A point of the clear part of the view that nothing drawn reaches.
    let grid = api::escena::RejillaSeleccion::nueva(&rt.state.project, &rt.state.cam);
    let clear = crate::view_room::clear_area(rt.state.viewport);
    let canvas = rt.state.canvas_rect;
    let empty = (0..20)
        .flat_map(|i| (0..20).map(move |j| (i, j)))
        .map(|(i, j)| {
            [
                clear[0] + 20.0 + (clear[2] - 40.0) * i as f32 / 19.0,
                clear[1] + 20.0 + (clear[3] - 40.0) * j as f32 / 19.0,
            ]
        })
        .find(|at| grid.elegir(*at).is_none())
        .expect("the iso view has room without objects");
    click_at(&mut rt, (canvas[0] + empty[0], canvas[1] + empty[1]));
    assert_eq!(rt.state.sel, None, "a click on nothing deselects");

    let mut filtered = iso();
    filtered.state.layers.filter.family = Some(Family::Manhole);
    filtered.state.rebuild();
    filtered.frame(1.0 / 60.0);
    click_at(&mut filtered, on_run);
    assert_ne!(
        filtered.state.sel.as_deref(),
        Some("CL-403"),
        "the filter hides it"
    );
}

/// B3 of the review (REN, D153): the selection grid is built once per camera at the first click;
/// a click, which changes only the selection, keeps it for the next one, and it is built again
/// only after the camera moves.
#[test]
fn b3_a_click_keeps_the_selection_grid_and_a_moved_camera_builds_it_again() {
    let mut rt = window_over(chain_near_vl_111());
    let point = on_the_pipe_from(&rt.state.project, "TB-112", "VL-111", 1.0);
    let at = in_window(&rt, point);
    click_at(&mut rt, at);
    assert_eq!(rt.state.sel.as_deref(), Some("TB-112"));
    let built = rt.state.rejilla.as_ref().map(|g| g.built_for.clone());
    assert!(built.is_some(), "the click keeps the grid");

    // The kept grid is swapped for one of a network with nothing: a click that used a grid built
    // again would still pick TB-112.
    let mut nothing = (*rt.state.project).clone();
    nothing.nodes.iter_mut().for_each(|n| n.deleted = true);
    nothing.links.iter_mut().for_each(|l| l.deleted = true);
    let empty = api::escena::RejillaSeleccion::nueva(&nothing, &rt.state.cam);
    rt.state.rejilla.as_mut().unwrap().grid = empty;
    click_at(&mut rt, at);
    assert_eq!(rt.state.sel, None, "the second click used the kept grid");
    assert_eq!(
        rt.state.rejilla.as_ref().map(|g| g.built_for.clone()),
        built
    );

    rt.state.cam.orbit(0.001, 0.0);
    rt.state.rebuild();
    let at = in_window(&rt, point);
    click_at(&mut rt, at);
    assert_eq!(
        rt.state.sel.as_deref(),
        Some("TB-112"),
        "a moved camera builds the grid again"
    );
    let grid = rt.state.rejilla.as_ref().expect("built at the click");
    assert_eq!(grid.built_for, crate::GridKey::of(&rt.state));
}
/// CA-14 (app): the versioned chain opens in the app without Blender: its library reads, every
/// link draws its baked segment and every node with a piece has it; nothing is told missing.
#[test]
fn ca14_the_app_opens_the_versioned_chain_with_every_baked_piece() {
    let mut st = versioned_chain();
    st.rebuild();
    assert!(st.bib.is_some(), "the chain's library reads");
    assert_eq!(st.aviso_modelos, None);
    let pipes = st.tuberias();
    let p = st.project.clone();
    let without: Vec<&str> = p
        .links
        .iter()
        .filter(|l| !l.deleted && !pipes.by_link.contains_key(&l.id))
        .map(|l| l.code.as_str())
        .collect();
    assert!(
        without.is_empty(),
        "links drawn without their baked segment: {without:?}"
    );
    let (folder, library) = st.bib.clone().unwrap();
    let placed = crate::modelos::instancias(&p, &folder, &library, &mut st.modelos);
    let with_piece = p
        .nodes
        .iter()
        .filter(|n| !n.deleted && n.modelo.is_some())
        .count();
    assert!(with_piece > 0);
    assert_eq!(placed.len(), with_piece, "every node with a piece draws it");
}
