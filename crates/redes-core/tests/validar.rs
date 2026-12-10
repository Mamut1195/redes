//! `redes validar` (F13-01): cada regla con un caso que la dispara, uno que no y uno «no
//! evaluable» (falta un dato). Más el fixture de proyecto pequeño que usa también la CLI.
#![allow(clippy::too_many_arguments)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use redes_core::base::ReglasValidacion;
use redes_core::families::Value;
use redes_core::geom::{P2, P3};
use redes_core::model::{
    COTA_SOLERA, COTA_TAPA, COTA_TERRENO, DIAMETRO_NOMINAL, Dato, ElementId, EstadoObjeto, Link,
    Node, Project,
};
use redes_core::validar::{Informe, Severidad, validar};

// --- constructores ---------------------------------------------------------------------------

fn nodo(p: &mut Project, fam: &str, ty: &str, code: &str, x: f64, y: f64, sol: f64, ter: f64) {
    p.add_node(Node {
        id: ElementId::new(0, 0),
        family: fam.into(),
        ty: ty.into(),
        code: code.into(),
        pos: P2::new(x, y),
        z_terrain: ter,
        z_rim: ter,
        z_invert: sol,
        attrs: BTreeMap::new(),
        datos: BTreeMap::new(),
        modelo: None,
        elemento: None,
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        deleted: false,
        sin_dato: Vec::new(),
    })
    .unwrap();
}

fn pozo(p: &mut Project, code: &str, x: f64, y: f64, sol: f64, ter: f64) {
    nodo(p, "saneamiento.pozo", "inspeccion", code, x, y, sol, ter);
}

/// Tramo recto entre dos nodos con soleras `za`→`zb` y DN; DI y espesor declarados.
fn tramo(
    p: &mut Project,
    fam: &str,
    ty: &str,
    code: &str,
    de: &str,
    a: &str,
    za: f64,
    zb: f64,
    dn: u32,
) {
    let (na, nb) = (p.node_by_code(de).unwrap(), p.node_by_code(a).unwrap());
    let (from, to, pa, pb) = (na.id, nb.id, na.pos, nb.pos);
    p.add_link(Link {
        id: ElementId::new(0, 0),
        family: fam.into(),
        ty: ty.into(),
        code: code.into(),
        from,
        to,
        path: vec![P3::new(pa.x, pa.y, za), P3::new(pb.x, pb.y, zb)],
        d_mm: dn,
        attrs: BTreeMap::from([
            ("diametro_interior".to_string(), Value::Num(dn as f64)),
            ("espesor_pared".to_string(), Value::Num(0.01)),
        ]),
        datos: BTreeMap::new(),
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        deleted: false,
        cota_solera_inicio: Some(za),
        cota_solera_fin: Some(zb),
        sin_dato: Vec::new(),
        modelo: None,
        height_reference: Some(redes_core::model::DeclaredHeightReference::new(
            redes_core::model::HeightReference::Solera,
            "prueba",
        )),
    })
    .unwrap();
}

fn colector(p: &mut Project, code: &str, de: &str, a: &str, za: f64, zb: f64, dn: u32) {
    tramo(
        p,
        "saneamiento.tuberia",
        "colector_sanitario",
        code,
        de,
        a,
        za,
        zb,
        dn,
    );
}

fn link_mut<'a>(p: &'a mut Project, code: &str) -> &'a mut Link {
    p.links.iter_mut().find(|l| l.code == code).unwrap()
}
fn node_mut<'a>(p: &'a mut Project, code: &str) -> &'a mut Node {
    p.nodes.iter_mut().find(|n| n.code == code).unwrap()
}

/// Dos pozos a 50 m unidos por CL-1 con pendiente 1 %, terreno 2 m sobre la solera.
fn base() -> Project {
    let mut p = Project::new("validar", "EPSG:32717");
    pozo(&mut p, "PZ-1", 0.0, 0.0, 100.0, 102.0);
    pozo(&mut p, "PZ-2", 50.0, 0.0, 99.5, 101.8);
    colector(&mut p, "CL-1", "PZ-1", "PZ-2", 100.0, 99.5, 200);
    p
}

fn corre(p: &Project, regla: &str) -> Informe {
    validar(p, &ReglasValidacion::default(), Some(&[regla]))
}

/// (evaluados, incumplen, no_evaluables) de la única regla pedida.
fn cuenta(i: &Informe) -> (usize, usize, usize) {
    assert_eq!(i.resumen.len(), 1);
    let r = &i.resumen[0];
    (r.evaluados, r.incumplen, r.no_evaluables)
}

fn objetos(i: &Informe, sev: Severidad) -> Vec<Vec<String>> {
    i.hallazgos
        .iter()
        .filter(|h| h.severidad == sev)
        .map(|h| h.objetos.clone())
        .collect()
}

// --- contrapendiente -------------------------------------------------------------------------

#[test]
fn contrapendiente_dispara_cumple_y_no_evaluable() {
    let p = base();
    assert_eq!(cuenta(&corre(&p, "contrapendiente")), (1, 0, 0));

    let mut q = base();
    let l = link_mut(&mut q, "CL-1");
    l.cota_solera_fin = Some(100.2);
    l.path[1].z = 100.2;
    let i = corre(&q, "contrapendiente");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert_eq!(i.hallazgos[0].severidad, Severidad::Grave);
    assert!((i.hallazgos[0].medido.unwrap() - 0.2).abs() < 1e-9);

    let mut q = base();
    let l = link_mut(&mut q, "CL-1");
    l.cota_solera_inicio = None;
    l.cota_solera_fin = None;
    l.sin_dato.push(COTA_SOLERA.into());
    let i = corre(&q, "contrapendiente");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert_eq!(i.hallazgos[0].falta.as_deref(), Some("cota_solera"));
    assert!(i.hallazgos[0].medido.is_none(), "nunca un valor supuesto");
}

// --- pendiente -------------------------------------------------------------------------------

#[test]
fn pendiente_fuera_de_rango_por_sistema() {
    assert_eq!(cuenta(&corre(&base(), "pendiente")), (1, 0, 0));

    let mut q = base();
    let l = link_mut(&mut q, "CL-1");
    l.cota_solera_fin = Some(99.9); // 0,2 % < 0,5 % sanitario
    let i = corre(&q, "pendiente");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert!((i.hallazgos[0].umbral.unwrap() - 0.005).abs() < 1e-12);
    // El mismo tramo como pluvial (mínimo 0,3 %) tampoco cumple; con 0,4 % sí.
    let l = link_mut(&mut q, "CL-1");
    l.ty = "colector_pluvial".into();
    l.cota_solera_fin = Some(99.8);
    assert_eq!(cuenta(&corre(&q, "pendiente")), (1, 0, 0));
    // Umbrales del usuario.
    let r = ReglasValidacion {
        pendiente_pluvial: redes_core::base::Rango {
            min: 0.01,
            max: 0.2,
        },
        ..Default::default()
    };
    assert_eq!(
        validar(&q, &r, Some(&["pendiente"])).resumen[0].incumplen,
        1
    );

    let mut q = base();
    let l = link_mut(&mut q, "CL-1");
    l.cota_solera_fin = None;
    l.sin_dato.push(COTA_SOLERA.into());
    assert_eq!(cuenta(&corre(&q, "pendiente")), (0, 0, 1));
}

// --- salto en pozo ---------------------------------------------------------------------------

#[test]
fn salto_de_solera_sin_pozo_de_caida() {
    // CL-1 llega a 99,5 y el pozo tiene la solera en 99,5: sin salto.
    assert_eq!(cuenta(&corre(&base(), "salto_pozo")), (1, 0, 0));

    let mut q = base();
    node_mut(&mut q, "PZ-2").z_invert = 98.5; // salto 1,0 m > 0,75
    let i = corre(&q, "salto_pozo");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert_eq!(i.hallazgos[0].objetos, vec!["PZ-2", "CL-1"]);
    // Con subtipo de caída deja de ser hallazgo.
    node_mut(&mut q, "PZ-2").ty = "caida_exterior".into();
    assert_eq!(corre(&q, "salto_pozo").resumen[0].incumplen, 0);

    let mut q = base();
    node_mut(&mut q, "PZ-2").sin_dato.push(COTA_SOLERA.into());
    let i = corre(&q, "salto_pozo");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert!(i.hallazgos[0].falta.as_deref().unwrap().contains("PZ-2"));
}

// --- recubrimiento ---------------------------------------------------------------------------

#[test]
fn recubrimiento_minimo_en_extremos() {
    // PZ-1: 102 − (100 + 0,20 + 0,01) = 1,79; PZ-2: 101,8 − 99,71 = 2,09.
    assert_eq!(cuenta(&corre(&base(), "recubrimiento")), (1, 0, 0));

    let mut q = base();
    node_mut(&mut q, "PZ-2").z_terrain = 100.5; // 100,5 − 99,71 = 0,79 < 1,0
    let i = corre(&q, "recubrimiento");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert!((i.hallazgos[0].medido.unwrap() - 0.79).abs() < 1e-9);
    assert_eq!(i.hallazgos[0].ubicacion, Some([50.0, 0.0]));

    // Sin espesor no se supone uno: no evaluable...
    let mut q = base();
    link_mut(&mut q, "CL-1").attrs.remove("espesor_pared");
    let i = corre(&q, "recubrimiento");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert!(
        i.hallazgos[0]
            .falta
            .as_deref()
            .unwrap()
            .contains("espesor_pared")
    );
    // ...salvo que, aun sin contarlo, ya no cumpla (cota segura).
    node_mut(&mut q, "PZ-2").z_terrain = 100.4; // ≤ 100,4 − 99,7 = 0,70
    let i = corre(&q, "recubrimiento");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert!(i.hallazgos[0].mensaje.contains("sin contar"));

    // Sin terreno en el nodo ni TIN: falta la rasante.
    let mut q = base();
    node_mut(&mut q, "PZ-1").sin_dato.push(COTA_TERRENO.into());
    let i = corre(&q, "recubrimiento");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert!(i.hallazgos[0].falta.as_deref().unwrap().contains("rasante"));
}

/// A reference TIN under CL-1 (y = 0) from x = 0 to x = 50: the ground follows the nodes at the
/// ends and drops to `middle` at x = 25.
fn valley(p: &mut Project, middle: f64) {
    use redes_core::terrain::{SurfacePoint, Terrain, TinInput, VerticalDatum};
    let points = [(0.0, 102.0), (25.0, middle), (50.0, 101.8)]
        .iter()
        .flat_map(|&(x, z)| {
            [
                SurfacePoint::new(x, -10.0, z),
                SurfacePoint::new(x, 10.0, z),
            ]
        })
        .collect();
    let input = TinInput {
        points,
        constraints: Vec::new(),
        boundary: None,
        holes: Vec::new(),
    };
    p.terrain = Some(Terrain::triangulate("valle", VerticalDatum::Egm2008, input).unwrap());
}

/// RD-I4: the cover is read along the link, not only at its ends: a pipe that surfaces halfway
/// is a finding at that chainage.
#[test]
fn recubrimiento_a_lo_largo_del_tramo_con_abscisa() {
    let mut q = base();
    valley(&mut q, 101.9);
    assert_eq!(cuenta(&corre(&q, "recubrimiento")), (1, 0, 0));

    // At x = 25 the invert is 99.75: 100.2 − (99.75 + 0.20 + 0.01) = 0.24 < 1.0.
    valley(&mut q, 100.2);
    let i = corre(&q, "recubrimiento");
    assert_eq!(cuenta(&i), (1, 1, 0));
    let h = &i.hallazgos[0];
    assert!((h.medido.unwrap() - 0.24).abs() < 1e-9, "{h:?}");
    assert_eq!(h.abscisa, Some(25.0));
    assert_eq!(h.ubicacion, Some([25.0, 0.0]));
    assert!(h.mensaje.contains("abscisa 25.00 m"), "{}", h.mensaje);

    // Off the TIN halfway there is no ground there: never a supposed one.
    let mut q = base();
    valley(&mut q, 101.9);
    link_mut(&mut q, "CL-1").path[1].x = 80.0;
    let i = corre(&q, "recubrimiento");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert!(i.hallazgos[0].falta.as_deref().unwrap().contains("rasante"));
}

/// The ground of [`base`] along CL-1 (102.0 at x = 0 down to 101.8 at x = 50) with a gully
/// 0.3 m wide across it: its banks at x = 10.22 and 10.52 on that ground, its bed a breakline
/// at x = 10.37 from (y = −10, `bottom` − 0.4) to (y = 10, `bottom` + 0.4), so under CL-1 (y = 0)
/// it is at `bottom` halfway along that edge, between the 1 m samples of D38 (a).
fn narrow_gully(p: &mut Project, bottom: f64) {
    use redes_core::terrain::{SurfacePoint, Terrain, TinInput, VerticalDatum};
    let ground = |x: f64| 102.0 - 0.004 * x;
    let mut points: Vec<SurfacePoint> = [0.0, 10.22, 10.52, 50.0]
        .iter()
        .flat_map(|&x| [-10.0, 0.0, 10.0].map(|y| SurfacePoint::new(x, y, ground(x))))
        .collect();
    points.push(SurfacePoint::new(10.37, -10.0, bottom - 0.4));
    points.push(SurfacePoint::new(10.37, 10.0, bottom + 0.4));
    let input = TinInput {
        points,
        constraints: vec![[12, 13]],
        boundary: None,
        holes: Vec::new(),
    };
    p.terrain = Some(Terrain::triangulate("quebrada", VerticalDatum::Egm2008, input).unwrap());
}

/// RD-I4b: the TIN and the invert are linear inside each triangle, so the least cover of a run
/// is at a vertex or where the run crosses an edge of the TIN. A gully narrower than the 1 m
/// step is read at its exact chainage.
#[test]
fn a_gully_narrower_than_the_step_is_read_at_its_exact_chainage() {
    let mut q = base();
    narrow_gully(&mut q, 100.6);
    let i = corre(&q, "recubrimiento");
    assert_eq!(cuenta(&i), (1, 1, 0), "{:#?}", i.hallazgos);
    let h = &i.hallazgos[0];
    // Invert at x = 10.37: 100 − 0.01 × 10.37 = 99.8963; cover 100.6 − (99.8963 + 0.21).
    let cover = 100.6 - (100.0 - 0.01 * 10.37 + 0.21);
    assert!((h.medido.unwrap() - cover).abs() < 1e-9, "{h:?}");
    assert!((h.abscisa.unwrap() - 10.37).abs() < 1e-9, "{h:?}");
    let [x, y] = h.ubicacion.unwrap();
    assert!((x - 10.37).abs() < 1e-9 && y.abs() < 1e-9, "{h:?}");
    assert!(h.mensaje.contains("abscisa 10.37 m"), "{}", h.mensaje);

    // A shallow gully keeps the cover: the crossings read it and nothing is found.
    narrow_gully(&mut q, 101.5);
    assert_eq!(cuenta(&corre(&q, "recubrimiento")), (1, 0, 0));
}

// --- tapa y objetos frente a la superficie de referencia (F18-07) -----------------------------

/// A flat reference TIN at `z` over the rectangle `lo`–`hi` in plan.
fn flat_ground(p: &mut Project, z: f64, lo: [f64; 2], hi: [f64; 2]) {
    use redes_core::terrain::{SurfacePoint, Terrain, TinInput, VerticalDatum};
    let points = [
        [lo[0], lo[1]],
        [hi[0], lo[1]],
        [hi[0], hi[1]],
        [lo[0], hi[1]],
    ]
    .iter()
    .map(|c| SurfacePoint::new(c[0], c[1], z))
    .collect();
    let input = TinInput {
        points,
        constraints: Vec::new(),
        boundary: None,
        holes: Vec::new(),
    };
    p.terrain = Some(Terrain::triangulate("levantamiento", VerticalDatum::Egm2008, input).unwrap());
}

fn with_ground_tolerance(m: f64) -> ReglasValidacion {
    ReglasValidacion {
        tapa_terreno_tolerancia_m: Some(m),
        ..Default::default()
    }
}

/// PZ-1 declares its cover at 102.0 and PZ-2 at 101.8; the TIN is flat at 102.0 from x = −10 to
/// x = 60, so PZ-2 stands 0.2 m under it.
fn on_flat_ground() -> Project {
    let mut p = base();
    flat_ground(&mut p, 102.0, [-10.0, -10.0], [60.0, 10.0]);
    p
}

/// PZ-2 as a plan that declares its cover and not its ground: the cover is compared.
fn cover_only(p: &mut Project, cover: f64) {
    let n = node_mut(p, "PZ-2");
    n.z_rim = cover;
    n.sin_dato.push(COTA_TERRENO.into());
}

#[test]
fn a_cover_half_a_metre_under_the_tin_is_a_finding() {
    let mut p = on_flat_ground();
    cover_only(&mut p, 101.5);
    let i = validar(&p, &with_ground_tolerance(0.10), Some(&["tapa_terreno"]));
    assert_eq!(cuenta(&i), (2, 1, 0), "{:#?}", i.hallazgos);
    let h = &i.hallazgos[0];
    assert_eq!(h.severidad, Severidad::Aviso);
    assert_eq!(h.objetos, ["PZ-2"]);
    assert!((h.medido.unwrap() + 0.5).abs() < 1e-9, "{h:?}");
    assert_eq!(h.umbral, Some(0.10));
    assert_eq!(h.unidad, "m");
    assert_eq!(h.ubicacion, Some([50.0, 0.0]));
    assert!(h.mensaje.contains("tapa 101.50 m"), "{}", h.mensaje);
    assert!(h.mensaje.contains("0.50 m bajo"), "{}", h.mensaje);
    assert!(h.mensaje.contains("«levantamiento»"), "{}", h.mensaje);
    assert_eq!(
        h.threshold_source,
        redes_core::validar::UNDECLARED_PROJECT_THRESHOLD
    );

    // Within the user's tolerance it holds; the tolerance is the user's, not Redes'.
    let i = validar(&p, &with_ground_tolerance(0.50), Some(&["tapa_terreno"]));
    assert_eq!(cuenta(&i), (2, 0, 0), "{:#?}", i.hallazgos);
    // A cover above the ground is off too.
    node_mut(&mut p, "PZ-2").z_rim = 102.3;
    let i = validar(&p, &with_ground_tolerance(0.10), Some(&["tapa_terreno"]));
    assert!(
        i.hallazgos[0].mensaje.contains("0.30 m sobre"),
        "{:?}",
        i.hallazgos
    );
    // Nothing is corrected: the declared cover stays.
    assert_eq!(p.node_by_code("PZ-2").unwrap().z_rim, 102.3);
}

/// The declared ground goes first: a cover above it by design (a tank's roof) is not a finding.
#[test]
fn the_declared_ground_goes_before_the_cover_and_without_both_it_is_not_evaluable() {
    let mut p = on_flat_ground();
    node_mut(&mut p, "PZ-1").z_rim = 108.0;
    let i = validar(&p, &with_ground_tolerance(0.10), Some(&["tapa_terreno"]));
    assert_eq!(cuenta(&i), (2, 1, 0), "{:#?}", i.hallazgos);
    assert_eq!(i.hallazgos[0].objetos, ["PZ-2"]);
    assert!(
        i.hallazgos[0].mensaje.contains("terreno 101.80"),
        "{:?}",
        i.hallazgos
    );

    let pz2 = node_mut(&mut p, "PZ-2");
    pz2.sin_dato.push(COTA_TAPA.into());
    pz2.sin_dato.push(COTA_TERRENO.into());
    let i = validar(&p, &with_ground_tolerance(0.10), Some(&["tapa_terreno"]));
    assert_eq!(cuenta(&i), (1, 0, 1));
    assert_eq!(
        i.hallazgos[0].falta.as_deref(),
        Some("cota_tapa y cota_terreno")
    );
    assert!(i.hallazgos[0].medido.is_none(), "never a supposed height");
}

/// Without a reference surface, or without the user's tolerance, the rule says so once for the
/// whole project and measures nothing: no tolerance is made up (D62).
#[test]
fn without_terrain_or_tolerance_the_ground_rules_say_so_once() {
    let rules = with_ground_tolerance(0.10);
    for rule in ["tapa_terreno", "fuera_terreno"] {
        let i = validar(&base(), &rules, Some(&[rule]));
        assert_eq!(cuenta(&i), (0, 0, 1), "{rule}");
        let h = &i.hallazgos[0];
        assert_eq!(h.severidad, Severidad::NoEvaluable);
        assert!(h.objetos.is_empty());
        assert_eq!(
            h.falta.as_deref(),
            Some(redes_core::validar::NO_REFERENCE_SURFACE)
        );
    }

    let i = corre(&on_flat_ground(), "tapa_terreno");
    assert_eq!(cuenta(&i), (0, 0, 1));
    let h = &i.hallazgos[0];
    assert!(h.objetos.is_empty());
    assert!(
        h.falta
            .as_deref()
            .unwrap()
            .contains(redes_core::validar::GROUND_TOLERANCE)
    );
    assert_eq!(h.threshold_source, redes_core::validar::NO_GROUND_TOLERANCE);
    assert_eq!(
        ReglasValidacion::default().tapa_terreno_tolerancia_m,
        None,
        "no reference value"
    );
    // The other rule needs no threshold: on the TIN everything holds.
    assert_eq!(
        cuenta(&corre(&on_flat_ground(), "fuera_terreno")),
        (3, 0, 0)
    );
}

#[test]
fn an_object_off_the_tin_is_a_finding() {
    let mut p = base();
    // The TIN ends at x = 30: PZ-2 (x = 50) and the last 20 m of CL-1 have no ground under them.
    flat_ground(&mut p, 102.0, [-10.0, -10.0], [30.0, 10.0]);
    let i = validar(&p, &with_ground_tolerance(0.10), Some(&["fuera_terreno"]));
    assert_eq!(cuenta(&i), (3, 2, 0), "{:#?}", i.hallazgos);
    let node = i.hallazgos.iter().find(|h| h.objetos == ["PZ-2"]).unwrap();
    assert_eq!(node.severidad, Severidad::Aviso);
    assert_eq!(node.ubicacion, Some([50.0, 0.0]));
    assert!(node.medido.is_none(), "nothing to measure against");
    let link = i.hallazgos.iter().find(|h| h.objetos == ["CL-1"]).unwrap();
    assert_eq!(link.abscisa, Some(31.0));
    assert_eq!(link.ubicacion, Some([31.0, 0.0]));
    assert!(link.mensaje.contains("20 de 51 puntos"), "{}", link.mensaje);
    assert_eq!(link.threshold_source, redes_core::validar::GEOMETRIC_RULE);

    // The node off the TIN is not judged by its cover: there is no ground there.
    let i = validar(&p, &with_ground_tolerance(0.10), Some(&["tapa_terreno"]));
    assert_eq!(cuenta(&i), (1, 0, 1));
    assert!(
        i.hallazgos[0]
            .falta
            .as_deref()
            .unwrap()
            .contains("fuera_terreno")
    );
}

// --- salida sobre la llegada (RD-I6) ---------------------------------------------------------

/// CL-1 arrives at PZ-2 at 99.5 and CL-2 leaves it at `outlet`.
fn with_outlet(outlet: f64) -> Project {
    let mut p = base();
    pozo(&mut p, "PZ-3", 100.0, 0.0, 99.0, 101.5);
    colector(&mut p, "CL-2", "PZ-2", "PZ-3", outlet, 99.0, 200);
    p
}

#[test]
fn salida_por_encima_de_la_llegada() {
    assert_eq!(
        cuenta(&corre(&with_outlet(99.5), "salida_sobre_llegada")),
        (1, 0, 0)
    );
    assert_eq!(
        cuenta(&corre(&with_outlet(99.4), "salida_sobre_llegada")),
        (1, 0, 0)
    );

    let i = corre(&with_outlet(99.6), "salida_sobre_llegada");
    assert_eq!(cuenta(&i), (1, 1, 0));
    let h = &i.hallazgos[0];
    assert_eq!(h.severidad, Severidad::Grave);
    assert_eq!(h.objetos, vec!["PZ-2", "CL-2", "CL-1"]);
    assert!((h.medido.unwrap() - 0.1).abs() < 1e-9);
    assert_eq!(h.ubicacion, Some([50.0, 0.0]));
    assert!(h.mensaje.contains("solera de salida"), "{}", h.mensaje);

    // Without the outlet's invert: not evaluable, never a supposed height.
    let mut q = with_outlet(99.6);
    let l = link_mut(&mut q, "CL-2");
    l.cota_solera_inicio = None;
    l.cota_solera_fin = None;
    l.sin_dato.push(COTA_SOLERA.into());
    let i = corre(&q, "salida_sobre_llegada");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert!(i.hallazgos[0].medido.is_none());
    assert!(i.hallazgos[0].falta.as_deref().unwrap().contains("CL-2"));

    // Without the inlet's invert, the same.
    let mut q = with_outlet(99.6);
    let l = link_mut(&mut q, "CL-1");
    l.cota_solera_inicio = None;
    l.cota_solera_fin = None;
    l.sin_dato.push(COTA_SOLERA.into());
    let i = corre(&q, "salida_sobre_llegada");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert!(i.hallazgos[0].falta.as_deref().unwrap().contains("CL-1"));
}

/// Crowns are compared with crowns; a crown against an invert is never converted (D27).
#[test]
fn salida_sobre_llegada_por_la_clave_declarada() {
    use redes_core::model::{DeclaredHeightReference, HeightReference};
    let crown = |p: &mut Project, code: &str| {
        let l = link_mut(p, code);
        l.height_reference = Some(DeclaredHeightReference::new(
            HeightReference::Clave,
            "prueba",
        ));
        l.cota_solera_inicio = None;
        l.cota_solera_fin = None;
    };
    let mut q = with_outlet(99.6);
    crown(&mut q, "CL-2");
    let i = corre(&q, "salida_sobre_llegada");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert!(
        i.hallazgos[0].falta.as_deref().unwrap().contains("D27"),
        "{:?}",
        i.hallazgos[0]
    );

    crown(&mut q, "CL-1");
    let i = corre(&q, "salida_sobre_llegada");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert!(i.hallazgos[0].mensaje.contains("clave de salida"));
    let mut q = with_outlet(99.5);
    crown(&mut q, "CL-1");
    crown(&mut q, "CL-2");
    assert_eq!(cuenta(&corre(&q, "salida_sobre_llegada")), (1, 0, 0));
}

// --- profundidad -----------------------------------------------------------------------------

#[test]
fn profundidad_maxima_del_pozo() {
    assert_eq!(cuenta(&corre(&base(), "profundidad_pozo")), (2, 0, 0));

    let mut q = base();
    let n = node_mut(&mut q, "PZ-1");
    n.z_rim = 106.0; // 6 m > 5 m
    let i = corre(&q, "profundidad_pozo");
    assert_eq!(cuenta(&i), (2, 1, 0));
    assert_eq!(i.hallazgos[0].objetos, vec!["PZ-1"]);

    let mut q = base();
    let n = node_mut(&mut q, "PZ-1");
    n.sin_dato.push(COTA_TAPA.into());
    n.sin_dato.push(COTA_TERRENO.into());
    let i = corre(&q, "profundidad_pozo");
    assert_eq!(cuenta(&i), (1, 0, 1));
}

// --- separación agua / alcantarillado --------------------------------------------------------

/// Agua que cruza CL-1 en x = 25 (solera del colector 99,75; clave exterior 99,96).
fn con_agua(solera_agua: f64, x: f64) -> Project {
    let mut p = base();
    nodo(
        &mut p,
        "agua.hidrante",
        "columna",
        "HI-1",
        x,
        -20.0,
        solera_agua,
        102.0,
    );
    nodo(
        &mut p,
        "agua.hidrante",
        "columna",
        "HI-2",
        x,
        20.0,
        solera_agua,
        102.0,
    );
    tramo(
        &mut p,
        "agua.tuberia",
        "distribucion_primaria",
        "TB-1",
        "HI-1",
        "HI-2",
        solera_agua,
        solera_agua,
        100,
    );
    p
}

#[test]
fn separacion_agua_alcantarillado() {
    // Agua 0,5 m por encima: fondo exterior 100,49 − clave 99,96 = 0,53 ≥ 0,30.
    assert_eq!(
        cuenta(&corre(&con_agua(100.5, 25.0), "separacion")),
        (1, 0, 0)
    );
    // Lejos en planta: cumple aunque esté por debajo.
    assert_eq!(
        cuenta(&corre(&con_agua(98.0, 60.0), "separacion")),
        (1, 0, 0)
    );

    // Agua 0,2 m por encima: aviso.
    let i = corre(&con_agua(100.17, 25.0), "separacion");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert_eq!(i.hallazgos[0].severidad, Severidad::Aviso);
    assert_eq!(i.hallazgos[0].objetos, vec!["TB-1", "CL-1"]);
    assert_eq!(i.hallazgos[0].ubicacion, Some([25.0, 0.0]));
    // Agua por debajo del colector: grave.
    let i = corre(&con_agua(99.0, 25.0), "separacion");
    assert_eq!(i.hallazgos[0].severidad, Severidad::Grave);
    // Paralela a 2 m (dentro de los 3 m) y por debajo: también.
    let mut p = base();
    nodo(
        &mut p,
        "agua.hidrante",
        "columna",
        "HI-1",
        0.0,
        2.0,
        99.0,
        102.0,
    );
    nodo(
        &mut p,
        "agua.hidrante",
        "columna",
        "HI-2",
        50.0,
        2.0,
        99.0,
        102.0,
    );
    tramo(
        &mut p,
        "agua.tuberia",
        "distribucion_primaria",
        "TB-1",
        "HI-1",
        "HI-2",
        99.0,
        99.0,
        100,
    );
    let i = corre(&p, "separacion");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert!(
        i.hallazgos[0]
            .mensaje
            .contains("a 2.00 m de CL-1 entre ejes en planta"),
        "{}",
        i.hallazgos[0].mensaje
    );

    // Sin espesor del agua y holgura suficiente sin él: no evaluable.
    let mut p = con_agua(100.5, 25.0);
    link_mut(&mut p, "TB-1").attrs.remove("espesor_pared");
    let i = corre(&p, "separacion");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert!(
        i.hallazgos[0]
            .falta
            .as_deref()
            .unwrap()
            .contains("espesor_pared del agua")
    );
}

/// RD-M2, D71: the wall comes from the outside and inside diameters, both in mm like the DN.
/// Before, the outside one was read in m, and 120 mm made a wall of 60 m.
#[test]
fn the_wall_from_the_outside_diameter_reads_it_in_mm() {
    let mut p = con_agua(100.5, 25.0);
    let water = link_mut(&mut p, "TB-1");
    water.attrs.remove("espesor_pared");
    water
        .attrs
        .insert("diametro_exterior".to_string(), Value::Num(120.0));
    // Fondo exterior 100,5 − 0,01 = 100,49 − clave 99,96 = 0,53 ≥ 0,30.
    assert_eq!(cuenta(&corre(&p, "separacion")), (1, 0, 0));
}

/// La rejilla no compara todos los pares: dos redes lejanas no generan pares.
#[test]
fn separacion_solo_mira_los_cercanos() {
    let mut p = base();
    for k in 0..50 {
        let y = 1000.0 + k as f64 * 40.0;
        nodo(
            &mut p,
            "agua.hidrante",
            "columna",
            &format!("HI-{k}a"),
            0.0,
            y,
            100.0,
            102.0,
        );
        nodo(
            &mut p,
            "agua.hidrante",
            "columna",
            &format!("HI-{k}b"),
            50.0,
            y,
            100.0,
            102.0,
        );
        tramo(
            &mut p,
            "agua.tuberia",
            "ramal",
            &format!("TB-{k}"),
            &format!("HI-{k}a"),
            &format!("HI-{k}b"),
            100.0,
            100.0,
            100,
        );
    }
    let i = corre(&p, "separacion");
    assert_eq!(cuenta(&i), (0, 0, 0), "ningún par cercano");
}

// --- DN aguas abajo --------------------------------------------------------------------------

fn cadena_dn(dn1: u32, dn2: u32) -> Project {
    let mut p = base();
    pozo(&mut p, "PZ-3", 100.0, 0.0, 99.0, 101.5);
    link_mut(&mut p, "CL-1").d_mm = dn1;
    colector(&mut p, "CL-2", "PZ-2", "PZ-3", 99.5, 99.0, dn2);
    p
}

#[test]
fn dn_que_disminuye_aguas_abajo() {
    assert_eq!(
        cuenta(&corre(&cadena_dn(200, 250), "dn_aguas_abajo")),
        (1, 0, 0)
    );
    let i = corre(&cadena_dn(300, 250), "dn_aguas_abajo");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert_eq!(i.hallazgos[0].objetos, vec!["CL-2", "CL-1", "PZ-2"]);

    let mut p = cadena_dn(200, 250);
    let l = link_mut(&mut p, "CL-1");
    l.d_mm = 0;
    l.sin_dato.push(DIAMETRO_NOMINAL.into());
    assert_eq!(cuenta(&corre(&p, "dn_aguas_abajo")), (0, 0, 1));
}

// --- huérfanos y aislados --------------------------------------------------------------------

/// Reglas estructurales: no dependen de cotas ni diámetros, así que nunca son «no evaluables».
#[test]
fn tramos_huerfanos_y_nodos_aislados() {
    let p = base();
    assert_eq!(cuenta(&corre(&p, "tramo_huerfano")), (1, 0, 0));
    assert_eq!(cuenta(&corre(&p, "nodo_aislado")), (2, 0, 0));

    let mut q = base();
    pozo(&mut q, "PZ-9", 300.0, 0.0, 100.0, 102.0);
    let i = corre(&q, "nodo_aislado");
    assert_eq!(cuenta(&i), (3, 1, 0));
    assert_eq!(i.hallazgos[0].objetos, vec!["PZ-9"]);
    // Sin datos de cota sigue siendo evaluable.
    node_mut(&mut q, "PZ-9").sin_dato.push(COTA_SOLERA.into());
    assert_eq!(cuenta(&corre(&q, "nodo_aislado")).2, 0);

    let mut q = base();
    node_mut(&mut q, "PZ-2").deleted = true; // queda el tramo colgando (archivo editado a mano)
    let i = corre(&q, "tramo_huerfano");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert_eq!(i.hallazgos[0].severidad, Severidad::Grave);
    assert!(i.hallazgos[0].mensaje.contains("fin"));
}

// --- longitud --------------------------------------------------------------------------------

#[test]
fn longitud_declarada_contra_medida() {
    let mut p = base();
    link_mut(&mut p, "CL-1")
        .attrs
        .insert("longitud".into(), Value::Num(50.2));
    assert_eq!(cuenta(&corre(&p, "longitud")), (1, 0, 0));
    link_mut(&mut p, "CL-1")
        .attrs
        .insert("longitud".into(), Value::Num(53.0));
    let i = corre(&p, "longitud");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert!((i.hallazgos[0].medido.unwrap() - 50.0025).abs() < 1e-3);
    // Sin longitud declarada no hay con qué comparar.
    assert_eq!(cuenta(&corre(&base(), "longitud")), (0, 0, 1));
}

/// RD-M5b, D30: the 3D length only counts when the heights are data. A link 10 m down over 50 m
/// in plan measures 50.99 m in 3D; without heights as data its Z is a drawing one, so the
/// declared 50.99 m is set against the plan length, and the finding says why.
#[test]
fn a_link_without_heights_as_data_is_measured_in_plan_only() {
    let steep = |heights_are_data: bool| {
        let mut p = base();
        let l = link_mut(&mut p, "CL-1");
        let top = l.path[0].z;
        let last = l.path.len() - 1;
        l.path[last].z = top - 10.0;
        l.cota_solera_inicio = None;
        l.cota_solera_fin = None;
        if !heights_are_data {
            l.sin_dato.push(COTA_SOLERA.into());
        }
        l.attrs.insert("longitud".into(), Value::Num(50.99));
        corre(&p, "longitud")
    };
    assert_eq!(cuenta(&steep(true)), (1, 0, 0));
    let i = steep(false);
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert!((i.hallazgos[0].medido.unwrap() - 50.0).abs() < 1e-3);
    assert!(
        i.hallazgos[0]
            .mensaje
            .contains("en planta de cuadrícula (CRS del proyecto); sin 3D: el tramo no trae cotas"),
        "{}",
        i.hallazgos[0].mensaje
    );
}

fn declare_source_length(p: &mut Project, valor: f64, unidad: &str) {
    link_mut(p, "CL-1").datos.insert(
        "longitud_origen".into(),
        Dato {
            valor,
            unidad: unidad.into(),
            fuente: "SWMM (cedros.inp)".into(),
        },
    );
}

#[test]
fn the_length_the_ingestion_skill_writes_is_evaluated() {
    let mut p = base();
    declare_source_length(&mut p, 50.2, "m");
    assert_eq!(cuenta(&corre(&p, "longitud")), (1, 0, 0));
    declare_source_length(&mut p, 53.0, "m");
    let i = corre(&p, "longitud");
    assert_eq!(cuenta(&i), (1, 1, 0));
    assert!(i.hallazgos[0].mensaje.contains("declarada 53.00 m"));
}

#[test]
fn the_source_length_wins_over_the_attribute() {
    let mut p = base();
    link_mut(&mut p, "CL-1")
        .attrs
        .insert("longitud".into(), Value::Num(50.2));
    declare_source_length(&mut p, 53.0, "m");
    assert_eq!(cuenta(&corre(&p, "longitud")), (1, 1, 0));
}

#[test]
fn a_declared_length_in_another_unit_is_not_converted() {
    let mut p = base();
    declare_source_length(&mut p, 164.0, "ft");
    let i = corre(&p, "longitud");
    assert_eq!(cuenta(&i), (0, 0, 1));
    assert_eq!(
        i.hallazgos[0].falta.as_deref(),
        Some("longitud declarada en m")
    );
}

// --- conjunto --------------------------------------------------------------------------------

#[test]
fn una_red_correcta_no_tiene_incumplimientos() {
    let mut p = con_agua(100.5, 25.0);
    for l in p.links.iter_mut() {
        let largo = l.length_2d();
        l.attrs.insert("longitud".into(), Value::Num(largo));
    }
    // A hydrant's port is compared with its pipe by DN (F20-12): a complete network declares it.
    let dn = f64::from(p.link_by_code("TB-1").unwrap().d_mm);
    for code in ["HI-1", "HI-2"] {
        p.node_by_code_mut(code)
            .unwrap()
            .attrs
            .insert("diametro_nominal".into(), Value::Num(dn));
    }
    // The position and ground tolerances have no reference value: a complete project declares
    // them (F20-12, F18-07), and has a reference surface under every object.
    flat_ground(&mut p, 102.0, [-10.0, -30.0], [60.0, 30.0]);
    let rules = ReglasValidacion {
        tolerancia_posicion_m: Some(0.01),
        tapa_terreno_tolerancia_m: Some(0.25),
        codo_angulo_tolerancia_grados: Some(1.0),
        ..Default::default()
    };
    let i = validar(&p, &rules, None);
    assert_eq!(i.resumen.len(), redes_core::validar::REGLAS.len());
    assert_eq!(i.incumplen(), 0, "{:#?}", i.hallazgos);
    assert_eq!(i.no_evaluables(), 0, "{:#?}", i.hallazgos);
}

#[test]
fn las_reglas_se_guardan_y_un_redes_viejo_abre_sin_ellas() {
    let mut p = base();
    let texto = serde_json::to_string(&p).unwrap();
    assert!(!texto.contains("reglas_validacion"));
    let mut v: serde_json::Value = serde_json::from_str(&texto).unwrap();
    v.as_object_mut().unwrap().remove("reglas_validacion");
    let viejo: Project = serde_json::from_value(v).unwrap();
    assert!(viejo.reglas_validacion.is_none());

    p.reglas_validacion = Some(ReglasValidacion {
        profundidad_max_pozo_m: 1.5,
        ..Default::default()
    });
    let vuelta: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(vuelta.reglas_validacion, p.reglas_validacion);
    // Un archivo de reglas parcial completa el resto con los de referencia.
    let parcial: ReglasValidacion =
        serde_json::from_str(r#"{"profundidad_max_pozo_m": 3.0}"#).unwrap();
    assert_eq!(parcial.separacion_horizontal_min_m, 3.0);
    assert!(parcial.comprobar().is_ok());
    let malo = ReglasValidacion {
        salto_max_sin_caida_m: -1.0,
        ..Default::default()
    };
    assert!(malo.comprobar().is_err());
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/validar.plan.json")
}

/// El fixture pequeño dispara una vez cada regla de cotas y deja ver los no evaluables.
#[test]
fn el_fixture_de_validacion_da_los_hallazgos_esperados() {
    let mut p = Project::new("fixture", "EPSG:32717");
    redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &fixture())
        .expect("importa");
    let i = validar(&p, &ReglasValidacion::default(), None);
    let por_regla = |r: &str| {
        i.resumen
            .iter()
            .find(|x| x.regla == r)
            .map(|x| (x.incumplen, x.no_evaluables))
            .unwrap()
    };
    assert_eq!(por_regla("contrapendiente"), (1, 0));
    assert_eq!(por_regla("pendiente"), (1, 0));
    assert_eq!(por_regla("salto_pozo"), (2, 0));
    assert_eq!(por_regla("recubrimiento"), (0, 1));
    assert_eq!(por_regla("profundidad_pozo"), (1, 0));
    assert_eq!(por_regla("separacion"), (1, 0));
    assert_eq!(por_regla("dn_aguas_abajo"), (1, 0));
    assert_eq!(por_regla("tramo_huerfano"), (0, 0));
    assert_eq!(por_regla("nodo_aislado"), (1, 0));
    assert_eq!(por_regla("longitud"), (1, 1));
    assert_eq!(
        objetos(&i, Severidad::Grave),
        vec![vec!["CL-2".to_string()]]
    );
    // Las ubicaciones son coordenadas del proyecto (UTM).
    assert!(i.hallazgos.iter().all(|h| {
        h.ubicacion
            .is_none_or(|u| u[0] >= 758_000.0 && u[1] >= 9_796_000.0)
    }));
}

// --- ángulo del codo (RD-I7d) ----------------------------------------------------------------

/// A bend CO-1 declaring `angulo` between two water pipes that turn the flow 60° in plan.
fn bend_between_pipes_turning_60(declared_deg: f64) -> Project {
    let mut p = Project::new("codo", "EPSG:32717");
    let far = (
        20.0 * 60f64.to_radians().cos(),
        20.0 * 60f64.to_radians().sin(),
    );
    nodo(
        &mut p,
        "agua.hidrante",
        "columna",
        "HI-1",
        -20.0,
        0.0,
        100.0,
        101.0,
    );
    nodo(
        &mut p,
        "comun.accesorio",
        "codo",
        "CO-1",
        0.0,
        0.0,
        100.0,
        101.0,
    );
    nodo(
        &mut p,
        "agua.hidrante",
        "columna",
        "HI-2",
        far.0,
        far.1,
        100.0,
        101.0,
    );
    for (code, a, b) in [("TB-1", "HI-1", "CO-1"), ("TB-2", "CO-1", "HI-2")] {
        tramo(
            &mut p,
            "agua.tuberia",
            "distribucion_primaria",
            code,
            a,
            b,
            100.0,
            100.0,
            100,
        );
    }
    node_mut(&mut p, "CO-1")
        .attrs
        .insert("angulo".into(), Value::Num(declared_deg));
    p
}

fn with_bend_tolerance(deg: f64) -> ReglasValidacion {
    ReglasValidacion {
        codo_angulo_tolerancia_grados: Some(deg),
        ..Default::default()
    }
}

#[test]
fn a_45_degree_bend_between_pipes_turning_60_is_a_discrepancy_with_both_angles() {
    let p = bend_between_pipes_turning_60(45.0);
    let i = validar(&p, &with_bend_tolerance(2.0), Some(&["angulo_codo"]));
    assert_eq!(cuenta(&i), (1, 1, 0), "{:#?}", i.hallazgos);
    let h = &i.hallazgos[0];
    assert_eq!(h.severidad, Severidad::Aviso);
    assert_eq!(h.objetos, ["CO-1"]);
    assert!((h.medido.unwrap() + 15.0).abs() < 1e-6, "{h:?}");
    assert_eq!(h.umbral, Some(2.0));
    assert!(
        h.mensaje.contains("45.0°") && h.mensaje.contains("60.0°"),
        "{}",
        h.mensaje
    );

    let i = validar(&p, &with_bend_tolerance(15.0), Some(&["angulo_codo"]));
    assert_eq!(
        cuenta(&i),
        (1, 0, 0),
        "within the tolerance: {:#?}",
        i.hallazgos
    );
    let agreeing = bend_between_pipes_turning_60(60.0);
    let i = validar(&agreeing, &with_bend_tolerance(0.5), Some(&["angulo_codo"]));
    assert_eq!(cuenta(&i), (1, 0, 0), "{:#?}", i.hallazgos);
}

#[test]
fn the_bend_angle_rule_needs_the_users_tolerance_and_two_pipes() {
    let p = bend_between_pipes_turning_60(45.0);
    let i = corre(&p, "angulo_codo");
    assert_eq!(cuenta(&i), (0, 0, 1), "{:#?}", i.hallazgos);
    assert!(
        i.hallazgos[0]
            .falta
            .as_deref()
            .unwrap()
            .contains("codo_angulo_tolerancia_grados")
    );

    let mut one_pipe = p.clone();
    one_pipe.links.retain(|l| l.code != "TB-2");
    let i = validar(&one_pipe, &with_bend_tolerance(2.0), Some(&["angulo_codo"]));
    assert_eq!(cuenta(&i), (0, 0, 1), "{:#?}", i.hallazgos);

    let mut undeclared = p;
    node_mut(&mut undeclared, "CO-1").attrs.remove("angulo");
    let i = validar(
        &undeclared,
        &with_bend_tolerance(2.0),
        Some(&["angulo_codo"]),
    );
    assert_eq!(
        cuenta(&i),
        (0, 0, 0),
        "nothing declared, nothing to compare"
    );
}
