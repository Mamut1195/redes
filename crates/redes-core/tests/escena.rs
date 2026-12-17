//! Construcción de la escena del pintor (F14-04) y recorte por pantalla y selección (F14-07).
//!
//! El banco (`banco_escena`, ignorado) mide solo `build_opts`, sin ingesta, con cuatro cámaras:
//! la red sintética encuadrada entera, la misma red de cerca (tubos y pozos con malla, casi todo
//! fuera de pantalla) y la ciudad de demostración encuadrada y de cerca. Se corre en release:
//! `cargo test --release -p redes-core --test escena -- --ignored --nocapture`.
//!
//! Da el mínimo de varias pasadas en milisegundos y, en Windows, en millones de ciclos del hilo
//! (`QueryThreadCycleTime`): con otras compilaciones en la máquina el reloj de pared varía el
//! doble de una pasada a otra; los ciclos del hilo apenas. Con 20k tramos la escena se reparte entre
//! hilos y los ciclos son solo los del hilo principal: ahí vale el reloj de pared.
//!
//! Además, sin ignorar: la red de 20k tramos de cerca descarta casi todo antes de ordenar, y la
//! rejilla de selección elige lo mismo que el recorrido lineal mirando una fracción de la red.

mod comun;

use std::path::{Path, PathBuf};
use std::time::Instant;

use redes_core::model::Project;
use redes_core::pipe_layout::{NodeAnchors, drawn_axis_local};
use redes_core::seleccion::{RejillaSeleccion, elegir_lineal};
use redes_core::view::{Camera, Layers, Opciones, Scene, build_opts};

fn red_sintetica(tramos: usize) -> Project {
    comun::proyecto(tramos)
}

fn ciudad() -> Project {
    let ruta: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("demo")
        .join("ciudad-san-bartolo.redes");
    redes_core::project_io::load(&ruta).expect("abre la ciudad de demostración")
}

fn encuadre(p: &Project) -> Camera {
    let mut cam = Camera {
        viewport: [900.0, 600.0],
        z_scale: 2.0,
        ..Camera::default()
    };
    cam.fit(p);
    cam
}

/// Cámara cerca del primer nodo: las piezas se ven con malla y casi toda la red queda fuera.
fn de_cerca(p: &Project, distancia: f64) -> Camera {
    let mut cam = encuadre(p);
    let n = p.nodes.iter().find(|n| !n.deleted).expect("hay nodos");
    cam.target = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_rim];
    cam.distance = distancia;
    cam.azimuth = 35.0;
    cam
}

fn escena(p: &Project, cam: &Camera) -> Scene {
    build_opts(
        p,
        p.terrain.as_ref(),
        cam,
        Layers::default(),
        None,
        &Opciones::default(),
    )
}

#[cfg(windows)]
fn ciclos() -> u64 {
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn QueryThreadCycleTime(hilo: isize, ciclos: *mut u64) -> i32;
    }
    let mut c = 0u64;
    // SAFETY: pseudo-identificador del hilo actual y un puntero válido a un u64.
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
    c
}

#[cfg(not(windows))]
fn ciclos() -> u64 {
    0
}

/// Mínimo de `veces` construcciones: (ms, millones de ciclos del hilo, primitivas).
fn minimo(p: &Project, cam: &Camera, veces: usize) -> (f64, f64, usize) {
    let (mut ms, mut mc, mut prims) = (f64::INFINITY, f64::INFINITY, 0);
    for _ in 0..veces {
        let (t0, c0) = (Instant::now(), ciclos());
        let e = escena(p, cam);
        let c1 = ciclos();
        ms = ms.min(t0.elapsed().as_secs_f64() * 1000.0);
        mc = mc.min((c1 - c0) as f64 / 1e6);
        prims = e.prims.len();
        std::hint::black_box(&e);
    }
    (ms, mc, prims)
}

/// Cifras de la construcción de escena. Ignorada por defecto: se corre en release.
#[test]
#[ignore]
fn banco_escena() {
    let red = red_sintetica(20_000);
    let ciudad = ciudad();
    for (nombre, p, cam) in [
        ("red 20k encuadrada", &red, encuadre(&red)),
        ("red 20k de cerca", &red, de_cerca(&red, 60.0)),
        ("ciudad encuadrada", &ciudad, encuadre(&ciudad)),
        ("ciudad de cerca", &ciudad, de_cerca(&ciudad, 40.0)),
    ] {
        let (ms, mc, prims) = minimo(p, &cam, 15);
        println!("{nombre}: {ms:.2} ms, {mc:.1} Mciclos ({prims} primitivas)");
    }
}

/// Time to build the selection grid of the 20k-link network (VR-02, CA-12): the minimum of
/// several builds, framed and close, with how many candidates it holds and the worst cell a click
/// of the test mesh looks at. Ignored by default: it runs in release,
/// `cargo test --release -p redes-core --test escena -- --ignored --nocapture banco_rejilla`.
#[test]
#[ignore]
fn banco_rejilla_seleccion() {
    let red = red_sintetica(20_000);
    // B3 of Vista de cerca's review: the same network with 20 vertices a link, each run a
    // candidate of its own.
    let quebrada = with_vertices(red_sintetica(20_000), 20);
    for (nombre, red, cam) in [
        ("rejilla 20k encuadrada", &red, encuadre(&red)),
        ("rejilla 20k de cerca", &red, de_cerca(&red, 60.0)),
        (
            "rejilla 20k encuadrada, 20 vértices",
            &quebrada,
            encuadre(&quebrada),
        ),
        (
            "rejilla 20k de cerca, 20 vértices",
            &quebrada,
            de_cerca(&quebrada, 60.0),
        ),
    ] {
        let mut ms = f64::INFINITY;
        let mut rejilla = RejillaSeleccion::nueva(red, &cam);
        for _ in 0..15 {
            let t0 = Instant::now();
            rejilla = std::hint::black_box(RejillaSeleccion::nueva(red, &cam));
            ms = ms.min(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let mut peor = 0;
        for y in (3..600).step_by(41) {
            for x in (5..900).step_by(53) {
                peor = peor.max(rejilla.examinados([x as f32, y as f32]));
            }
        }
        println!(
            "{nombre}: {ms:.2} ms ({} candidatos, peor celda {peor})",
            rejilla.len()
        );
    }
}

/// `p` with every link drawn through `vertices` vertices, zigzagging half a metre off its chord in
/// plan: the drawn run is as many segments, each a candidate of the selection grid.
fn with_vertices(mut p: Project, vertices: usize) -> Project {
    for l in p.links.iter_mut().filter(|l| l.path.len() >= 2) {
        let (a, b) = (l.path[0], *l.path.last().expect("two vertices"));
        let length = a.p2().dist(b.p2()).max(1e-9);
        let normal = [-(b.y - a.y) / length, (b.x - a.x) / length];
        l.path = (0..vertices)
            .map(|i| {
                let mut q = a.lerp(b, i as f64 / (vertices - 1) as f64);
                if i > 0 && i + 1 < vertices {
                    let side = if i % 2 == 0 { 0.5 } else { -0.5 };
                    q.x += normal[0] * side;
                    q.y += normal[1] * side;
                }
                q
            })
            .collect();
    }
    p
}

/// De cerca, casi toda la red de 20k tramos cae fuera de pantalla: no se tesela ni se ordena.
#[test]
fn de_cerca_lo_que_no_se_ve_no_se_ordena() {
    let red = red_sintetica(20_000);
    let lejos = escena(&red, &encuadre(&red));
    let cerca = escena(&red, &de_cerca(&red, 60.0));
    assert_eq!(lejos.descartadas, 0, "encuadrada, todo se ve");
    assert!(
        cerca.descartadas > 15_000,
        "de cerca solo se descartan {} objetos",
        cerca.descartadas
    );
    assert!(cerca.prims.len() < lejos.prims.len() / 10);
}

/// La rejilla de selección (F14-07) con 20k tramos encuadrados: elige lo mismo que el recorrido
/// lineal y un clic mira una fracción pequeña de la red.
#[test]
fn la_rejilla_elige_como_el_recorrido_lineal_mirando_poco() {
    let red = red_sintetica(20_000);
    let cam = encuadre(&red);
    let rejilla = RejillaSeleccion::nueva(&red, &cam);
    let total = rejilla.len();
    assert!(total > 40_000, "{total} objetos");
    let (mut peor, mut aciertos) = (0, 0);
    for y in (3..600).step_by(41) {
        for x in (5..900).step_by(53) {
            let at = [x as f32, y as f32];
            peor = peor.max(rejilla.examinados(at));
            let lineal = elegir_lineal(&red, &cam, at);
            aciertos += lineal.is_some() as usize;
            assert_eq!(
                rejilla.elegir(at).map(str::to_string),
                lineal,
                "clic en {at:?}"
            );
        }
    }
    assert!(aciertos > 20, "pocos clics sobre la red: {aciertos}");
    // Encuadrada, 40k objetos caben en 900×600 y las filas lejanas se apiñan: una celda junta
    // miles. De cerca, cada clic mira solo lo que está a su alcance.
    assert!(
        peor * 10 < total,
        "un clic mira {peor} de {total} objetos: la rejilla no reparte"
    );
    let cerca = de_cerca(&red, 60.0);
    let rejilla = RejillaSeleccion::nueva(&red, &cerca);
    let mut peor = 0;
    for y in (3..600).step_by(41) {
        for x in (5..900).step_by(53) {
            let at = [x as f32, y as f32];
            peor = peor.max(rejilla.examinados(at));
            assert_eq!(
                rejilla.elegir(at).map(str::to_string),
                elegir_lineal(&red, &cerca, at),
                "de cerca, clic en {at:?}"
            );
        }
    }
    assert!(peor < 50, "de cerca un clic mira {peor} objetos");
}

/// CA-12 with links of 20 vertices (B3 of Vista de cerca's review): framed and close, every click
/// of the test mesh picks what the linear walk picks without leaving anything out, and close up
/// the grid measures only the links that can reach the view (the rest is left out before their
/// drawn axis is made).
#[test]
fn ca12_with_20_vertices_a_link_the_grid_picks_as_the_whole_walk_and_measures_what_it_sees() {
    let red = with_vertices(red_sintetica(2_000), 20);
    let links = red.links.iter().filter(|l| !l.deleted).count();
    // Close over the middle of the network, looking down: most links lie in front of the camera
    // but off the sides of the view.
    let mut en_medio = encuadre(&red);
    let middle = &red.nodes[5 * 200 + 100];
    en_medio.target = [
        middle.pos.x - red.origin.x,
        middle.pos.y - red.origin.y,
        middle.z_rim,
    ];
    en_medio.distance = 60.0;
    en_medio.elevation = 85.0;
    for (name, cam) in [
        ("encuadrada", encuadre(&red)),
        ("de cerca", de_cerca(&red, 60.0)),
        ("de cerca en medio", en_medio),
    ] {
        let rejilla = RejillaSeleccion::nueva(&red, &cam);
        let mut aciertos = 0;
        for y in (3..600).step_by(41) {
            for x in (5..900).step_by(53) {
                let at = [x as f32, y as f32];
                let lineal = elegir_lineal(&red, &cam, at);
                aciertos += lineal.is_some() as usize;
                assert_eq!(
                    rejilla.elegir(at).map(str::to_string),
                    lineal,
                    "{name}, clic en {at:?}"
                );
            }
        }
        assert!(aciertos > 0, "{name}: ningún clic sobre la red");
        let delante = red
            .links
            .iter()
            .filter(|l| {
                let q = l.path[0];
                cam.depth(exaggerated(
                    &cam,
                    [q.x - red.origin.x, q.y - red.origin.y, q.z],
                )) > 0.0
            })
            .count();
        if name == "de cerca en medio" {
            assert!(
                delante * 3 > links,
                "{name}: buena parte de la red delante ({delante})"
            );
        }
        if name == "encuadrada" {
            assert_eq!(rejilla.tramos_medidos(), links, "encuadrada, todo se ve");
        } else {
            assert!(
                rejilla.tramos_medidos() * 10 < links,
                "de cerca se miden {} de {links} tramos",
                rejilla.tramos_medidos()
            );
        }
    }
}

// Vista de cerca (VR-02): a click is measured against the run the painter draws, segment by
// segment, cut at the near plane and with the camera's vertical exaggeration.

fn chain() -> Project {
    redes_core::demo_cadena::cadena().expect("the chain demo builds")
}

/// The chain reduced to one link and its two nodes: nothing else can be picked.
fn only(mut p: Project, code: &str) -> Project {
    let link = p.link_by_code(code).expect("the link exists").clone();
    for n in p.nodes.iter_mut() {
        n.deleted = n.id != link.from && n.id != link.to;
    }
    for l in p.links.iter_mut() {
        l.deleted = l.code != code;
    }
    p
}

/// The local axis the painter draws for `code`, without baked anchors.
fn drawn(p: &Project, code: &str) -> Vec<[f64; 3]> {
    let l = p.link_by_code(code).expect("the link exists");
    drawn_axis_local(p, l, &NodeAnchors::default())
}

/// A local point raised by the camera's vertical exaggeration, as the painter raises it.
fn exaggerated(cam: &Camera, q: [f64; 3]) -> [f64; 3] {
    let zr = cam.target[2];
    [q[0], q[1], (q[2] - zr) * cam.z_scale + zr]
}

fn on_screen(cam: &Camera, q: [f64; 3]) -> [f32; 2] {
    cam.project(exaggerated(cam, q))
        .expect("the point is in front of the camera")
}

/// The point at `share` of a polyline's length.
fn along(axis: &[[f64; 3]], share: f64) -> [f64; 3] {
    let length = |a: [f64; 3], b: [f64; 3]| {
        ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
    };
    let total: f64 = axis.windows(2).map(|w| length(w[0], w[1])).sum();
    let mut left = total * share;
    for w in axis.windows(2) {
        let s = length(w[0], w[1]);
        if left <= s && s > 0.0 {
            let t = left / s;
            return [0, 1, 2].map(|k| w[0][k] + (w[1][k] - w[0][k]) * t);
        }
        left -= s;
    }
    *axis.last().expect("an axis has vertices")
}

fn distance_px(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    redes_core::seleccion::distancia_a_segmento(p, a, b)
}

/// What a click at `at` picks, the same with the grid and with the linear reference.
fn picks(p: &Project, cam: &Camera, at: [f32; 2]) -> Option<String> {
    let linear = elegir_lineal(p, cam, at);
    assert_eq!(
        RejillaSeleccion::nueva(p, cam)
            .elegir(at)
            .map(str::to_string),
        linear,
        "the grid and the linear reference disagree at {at:?}"
    );
    linear
}

fn framing(p: &Project, z_scale: f64) -> Camera {
    let mut cam = Camera {
        viewport: [900.0, 600.0],
        z_scale,
        ..Camera::default()
    };
    cam.fit(p);
    cam
}

/// A camera at `distance` from `target`, looking from the horizontal direction `from` (local plan
/// vector from the target to the eye) and `elevation` degrees above the horizon.
fn looking_at(target: [f64; 3], from: [f64; 2], distance: f64, elevation: f32) -> Camera {
    Camera {
        target,
        azimuth: from[1].atan2(from[0]).to_degrees() as f32,
        elevation,
        distance,
        viewport: [900.0, 600.0],
        z_scale: 2.0,
        ..Camera::default()
    }
}

/// The chain with its longest link straightened from its first to its last vertex, and that
/// link's code: a test link of its own.
fn longest_straight(mut p: Project) -> (Project, String) {
    let l = p
        .links
        .iter_mut()
        .filter(|l| !l.deleted)
        .max_by(|a, b| a.length_2d().total_cmp(&b.length_2d()))
        .expect("the chain has links");
    l.path = vec![l.path[0], *l.path.last().unwrap()];
    let code = l.code.clone();
    (p, code)
}

/// CA-07: a link bent into an L whose corner stands far from its chord is picked with a click on
/// the drawn corner.
#[test]
fn ca07_an_l_shaped_link_is_picked_on_its_drawn_corner() {
    let (mut p, code) = longest_straight(chain());
    let l = p.links.iter_mut().find(|l| l.code == code).unwrap();
    let (a, b) = (l.path[0], l.path[1]);
    let half = 0.5 * a.p2().dist(b.p2());
    let (ux, uy) = ((b.x - a.x) / (2.0 * half), (b.y - a.y) / (2.0 * half));
    let mut corner = a.lerp(b, 0.5);
    corner.x -= uy * half;
    corner.y += ux * half;
    l.path = vec![a, corner, b];
    let p = only(p, &code);
    let axis = drawn(&p, &code);
    let cam = looking_at(along(&axis, 0.5), [ux, uy], 4.0 * half, 60.0);
    let click = on_screen(&cam, axis[1]);
    let chord = (
        on_screen(&cam, axis[0]),
        on_screen(&cam, *axis.last().unwrap()),
    );
    assert!(
        distance_px(click, chord.0, chord.1) > 3.0 * redes_core::seleccion::ALCANCE_TRAMO,
        "the corner stands far from the chord"
    );
    assert_eq!(picks(&p, &cam, click).as_deref(), Some(code.as_str()));
}

/// CA-07: in the chain, a click on the vertex of TB-101 farthest from its chord picks TB-101.
#[test]
fn ca07_a_click_on_a_vertex_of_tb101_far_from_its_chord_picks_it() {
    const CODE: &str = "TB-101";
    let p = chain();
    let axis = drawn(&p, CODE);
    let (a, b) = (axis[0], *axis.last().unwrap());
    // Off the chord in space, as drawn with an exaggeration of 2 around the vertex's height.
    let off_chord = |q: &[f64; 3]| {
        let lift = |r: [f64; 3]| [r[0], r[1], (r[2] - q[2]) * 2.0 + q[2]];
        let (a, b) = (lift(a), lift(b));
        let ab = [0, 1, 2].map(|k| b[k] - a[k]);
        let aq = [0, 1, 2].map(|k| q[k] - a[k]);
        let t =
            (0..3).map(|k| aq[k] * ab[k]).sum::<f64>() / (0..3).map(|k| ab[k] * ab[k]).sum::<f64>();
        (0..3)
            .map(|k| (aq[k] - ab[k] * t.clamp(0.0, 1.0)).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let vertex = *axis
        .iter()
        .max_by(|q, r| off_chord(q).total_cmp(&off_chord(r)))
        .unwrap();
    // From the side, close enough for that vertex to stand about 40 pt off the chord.
    let focal = 300.0 / 22.5f64.to_radians().tan();
    let side = [-(b[1] - a[1]), b[0] - a[0]];
    let cam = looking_at(vertex, side, focal * off_chord(&vertex) / 40.0, 5.0);
    let click = on_screen(&cam, vertex);
    let chord = cam
        .project_segment(exaggerated(&cam, a), exaggerated(&cam, b))
        .expect("the chord crosses the view");
    let away = distance_px(click, chord.0, chord.1);
    assert!(
        away > redes_core::seleccion::ALCANCE_TRAMO,
        "a vertex of {CODE} stands {away} pt from its chord"
    );
    assert_eq!(picks(&p, &cam, click).as_deref(), Some(CODE));
}

/// CA-07: a link one of whose ends is behind the camera is still picked on what is drawn in
/// front of it.
#[test]
fn ca07_a_link_with_an_end_behind_the_camera_is_picked() {
    let (p, code) = longest_straight(chain());
    let p = only(p, &code);
    let axis = drawn(&p, &code);
    let (a, b) = (axis[0], *axis.last().unwrap());
    let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let cam = looking_at(
        along(&axis, 0.5),
        [a[0] - b[0], a[1] - b[1]],
        length * 0.3,
        15.0,
    );
    assert!(
        cam.project(exaggerated(&cam, a)).is_none(),
        "the start of {code} is behind the camera"
    );
    let click = on_screen(&cam, along(&axis, 0.75));
    assert_eq!(picks(&p, &cam, click).as_deref(), Some(code.as_str()));
}

/// CA-08: a DN 110 link seen from 200 m is picked within 10 pt of its drawn run and not at 20 pt.
#[test]
fn ca08_a_dn110_link_seen_from_200_m_is_picked_within_10_pt_only() {
    let (mut p, code) = longest_straight(chain());
    let l = p.links.iter_mut().find(|l| l.code == code).unwrap();
    l.d_mm = 110;
    let p = only(p, &code);
    let axis = drawn(&p, &code);
    let (a, b) = (axis[0], *axis.last().unwrap());
    let mid = along(&axis, 0.5);
    let cam = looking_at(mid, [-(b[1] - a[1]), b[0] - a[0]], 200.0, 30.0);
    let (sa, sb, sm) = (on_screen(&cam, a), on_screen(&cam, b), on_screen(&cam, mid));
    let run = [sb[0] - sa[0], sb[1] - sa[1]];
    let len = (run[0] * run[0] + run[1] * run[1]).sqrt();
    let normal = [-run[1] / len, run[0] / len];
    let off = |pt: f32| [sm[0] + normal[0] * pt, sm[1] + normal[1] * pt];
    assert_eq!(picks(&p, &cam, off(10.0)).as_deref(), Some(code.as_str()));
    assert_eq!(picks(&p, &cam, off(-10.0)).as_deref(), Some(code.as_str()));
    assert_eq!(picks(&p, &cam, off(20.0)), None);
    assert_eq!(picks(&p, &cam, off(-20.0)), None);
}

/// CA-08, up close: the reach is measured from the edge of the drawn pipe, its radius on screen
/// plus 14 pt (VR-02, answer to the doubts of ticket 05): a click on the body of a near pipe,
/// or 10 pt off its edge, picks it; 20 pt off its edge, not.
#[test]
fn ca08_up_close_the_reach_starts_at_the_edge_of_the_drawn_pipe() {
    let (mut p, code) = longest_straight(chain());
    let l = p.links.iter_mut().find(|l| l.code == code).unwrap();
    l.d_mm = 400;
    let p = only(p, &code);
    let radius_m = p.link_by_code(&code).unwrap().diametro_exterior_m() * 0.5;
    let axis = drawn(&p, &code);
    let (a, b) = (axis[0], *axis.last().unwrap());
    let mid = along(&axis, 0.5);
    let cam = looking_at(mid, [-(b[1] - a[1]), b[0] - a[0]], 3.0, 10.0);
    let focal = 300.0 / 22.5f64.to_radians().tan();
    let radius_px = (radius_m * focal / cam.depth(exaggerated(&cam, mid))) as f32;
    assert!(
        radius_px > redes_core::seleccion::ALCANCE_TRAMO,
        "the pipe is drawn {radius_px} pt thick each side"
    );
    let towards = |share: f64| on_screen(&cam, along(&axis, share));
    let (sa, sb, sm) = (towards(0.49), towards(0.51), on_screen(&cam, mid));
    let run = [sb[0] - sa[0], sb[1] - sa[1]];
    let len = run[0].hypot(run[1]);
    let normal = [-run[1] / len, run[0] / len];
    let off = |pt: f32| [sm[0] + normal[0] * pt, sm[1] + normal[1] * pt];
    for side in [1.0, -1.0] {
        assert_eq!(
            picks(&p, &cam, off(side * (radius_px + 10.0))).as_deref(),
            Some(code.as_str()),
            "10 pt off the edge"
        );
        assert_eq!(picks(&p, &cam, off(side * (radius_px + 20.0))), None);
    }
}

/// The camera of the app's `--scene iso`: centred on the network's nodes and paths, 1.25 times
/// its plan diagonal away, with the app's vertical exaggeration.
fn iso(p: &Project) -> Camera {
    let points = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| [n.pos.x, n.pos.y, n.z_rim])
        .chain(
            p.links
                .iter()
                .filter(|l| !l.deleted)
                .flat_map(|l| l.path.iter().map(|q| [q.x, q.y, q.z])),
        );
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for q in points {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let diagonal = (hi[0] - lo[0]).hypot(hi[1] - lo[1]).max(60.0);
    Camera {
        target: [
            (lo[0] + hi[0]) * 0.5 - p.origin.x,
            (lo[1] + hi[1]) * 0.5 - p.origin.y,
            (lo[2] + hi[2]) * 0.5,
        ],
        distance: (diagonal * 1.25).max(120.0),
        azimuth: -55.0,
        elevation: 32.0,
        viewport: [1280.0, 800.0],
        z_scale: if p.entorno.is_some() { 2.6 } else { 2.0 },
        ..Camera::default()
    }
}

/// CA-09: in the iso view of the chain a click on the middle of CL-403's drawn run picks CL-403,
/// not its manhole; a click on the manhole's drawn mark picks PZ-403; a click on nothing picks
/// nothing.
#[test]
fn ca09_in_iso_the_middle_of_cl403_picks_the_link_and_its_mark_picks_pz403() {
    let p = chain();
    let cam = iso(&p);
    let middle = on_screen(&cam, along(&drawn(&p, "CL-403"), 0.5));
    assert_eq!(picks(&p, &cam, middle).as_deref(), Some("CL-403"));
    let pz = p.node_by_code("PZ-403").expect("PZ-403 exists");
    let mark = on_screen(
        &cam,
        [pz.pos.x - p.origin.x, pz.pos.y - p.origin.y, pz.z_rim],
    );
    assert_eq!(picks(&p, &cam, mark).as_deref(), Some("PZ-403"));
    assert_eq!(picks(&p, &cam, [2.0, 2.0]), None);
}

/// CA-09: close to PZ-403, a click on the body of its drawn piece, well past 18 pt from its rim,
/// still picks it: the node is what is drawn of it, not a point at its rim.
#[test]
fn ca09_a_click_on_the_drawn_body_of_a_near_manhole_picks_it() {
    let p = chain();
    let pz = p.node_by_code("PZ-403").expect("PZ-403 exists");
    let (x, y) = (pz.pos.x - p.origin.x, pz.pos.y - p.origin.y);
    let cam = looking_at([x, y, pz.z_rim], [1.0, 0.0], 6.0, 20.0);
    let radius = pz.drawing_diameter_m() * 0.5;
    let body = [x, y + radius * 0.6, (pz.z_rim + pz.z_invert) * 0.5];
    let (click, rim) = (on_screen(&cam, body), on_screen(&cam, [x, y, pz.z_rim]));
    assert!(
        (click[0] - rim[0]).hypot(click[1] - rim[1]) > 2.0 * redes_core::seleccion::ALCANCE_NODO,
        "the click stands far from the rim"
    );
    assert_eq!(picks(&p, &cam, click).as_deref(), Some("PZ-403"));
}

/// CA-10: with an exaggeration of 5, a click on the drawn run of the link with the largest drop
/// picks it, where its true height would be far from the click.
#[test]
fn ca10_with_exaggeration_5_a_click_on_the_drawn_run_of_a_sloped_link_picks_it() {
    let p = chain();
    let drop = |code: &str| {
        let axis = drawn(&p, code);
        (axis[0][2] - axis.last().unwrap()[2]).abs()
    };
    let code = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .max_by(|a, b| drop(&a.code).total_cmp(&drop(&b.code)))
        .unwrap()
        .code
        .clone();
    let p = only(p, &code);
    let mut cam = framing(&p, 5.0);
    cam.elevation = 8.0;
    let point = along(&drawn(&p, &code), 0.1);
    let click = on_screen(&cam, point);
    let real = cam.project(point).unwrap();
    assert!(
        (click[0] - real[0]).hypot(click[1] - real[1]) > 2.0 * redes_core::seleccion::ALCANCE_TRAMO,
        "the exaggeration moves {code} on screen"
    );
    assert_eq!(picks(&p, &cam, click).as_deref(), Some(code.as_str()));
}

/// FIA: with the camera inside a pipe the grid still picks as the linear reference, without
/// panicking; a link wholly behind the camera is no candidate.
#[test]
fn a_camera_inside_a_pipe_does_not_panic_and_a_run_behind_it_is_no_candidate() {
    let (p, code) = longest_straight(chain());
    let p = only(p, &code);
    let axis = drawn(&p, &code);
    let (a, b) = (axis[0], *axis.last().unwrap());
    let ahead = [b[0] - a[0], b[1] - a[1]];

    // Level and on the axis: the eye stands in the pipe, 5 m back from the target.
    let inside = looking_at(along(&axis, 0.6), [-ahead[0], -ahead[1]], 5.0, 0.0);
    let grid = RejillaSeleccion::nueva(&p, &inside);
    for y in (0..600).step_by(25) {
        for x in (0..900).step_by(25) {
            let at = [x as f32, y as f32];
            assert_eq!(
                grid.elegir(at).map(str::to_string),
                elegir_lineal(&p, &inside, at)
            );
        }
    }

    let past_the_end = [b[0] + ahead[0] * 2.0, b[1] + ahead[1] * 2.0, b[2]];
    let behind = looking_at(past_the_end, [-ahead[0], -ahead[1]], 20.0, 10.0);
    assert!(behind.project(exaggerated(&behind, b)).is_none());
    assert!(RejillaSeleccion::nueva(&p, &behind).is_empty());
    assert_eq!(elegir_lineal(&p, &behind, [450.0, 300.0]), None);
}
