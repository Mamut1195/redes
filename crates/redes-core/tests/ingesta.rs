//! Ingesta con archivos de verdad: lo que entra al producto (plan y DXF de Redes, D5). La
//! topografía tiene su propio archivo de pruebas (`topografia.rs`).
//!
//! Las fixtures viven en `tests/fixtures` y son pequeñas a propósito: lo que se comprueba es el
//! contrato (qué entra, qué se descarta y qué se dice), no el volumen.

mod comun;
use comun::scratch_dir;

use std::path::PathBuf;

fn fixture(nombre: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(nombre)
}

use redes_core::cantidades::LengthMeasure;
use redes_core::model::Project;

// ---------------------------------------------------------------------------------------------
// DXF (F12-09, D5): solo entra el DXF que exportó Redes. El de otra aplicación se rechaza con un
// código claro y sin tocar el proyecto; lo adapta la skill de ingesta.

/// Importa un DXF escrito en el momento y devuelve el error, comprobando que el proyecto queda
/// intacto (ni objetos, ni fuentes, ni revisión).
fn dxf_rechazado(nombre: &str, contenido: &str) -> String {
    let ruta = scratch_dir(nombre).join(format!("{nombre}.dxf"));
    std::fs::write(&ruta, contenido).unwrap();
    let mut p = Project::new("dxf", "EPSG:32717");
    let revision = p.revision;
    let err = redes_core::ingest::import_dxf(&mut p, &redes_core::sources::FuentesDisco, &ruta)
        .expect_err("debe rechazarse");
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(p.count(), 0, "{nombre}: no entra nada");
    assert!(p.fuentes.is_empty(), "{nombre}: no anota fuente");
    assert_eq!(p.revision, revision, "{nombre}: no toca la revisión");
    err.to_string()
}

/// Un DXF de CAD con pozos y un colector en capas con nombre, pero sin `REDES_INFO`.
const DXF_AJENO: &str = "0\nSECTION\n2\nENTITIES\n\
0\nPOINT\n8\nPOZOS\n10\n758010.0\n20\n9797010.0\n30\n2500.0\n\
0\nPOINT\n8\nPOZOS\n10\n758040.0\n20\n9797012.0\n30\n2498.5\n\
0\nLINE\n8\nALCANTARILLADO\n10\n758010.0\n20\n9797010.0\n30\n2500.0\n11\n758040.0\n21\n9797012.0\n31\n2498.5\n\
0\nENDSEC\n0\nEOF\n";

#[test]
fn un_dxf_de_otra_aplicacion_se_rechaza_con_e_fmt_not_redes() {
    let err = dxf_rechazado("ajeno", DXF_AJENO);
    assert!(err.starts_with("E_FMT_NOT_REDES:"), "{err}");
    assert!(err.contains("REDES_INFO"), "dice qué falta: {err}");
}

#[test]
fn un_dxf_vacio_o_ilegible_se_rechaza_con_e_fmt_parse() {
    assert!(dxf_rechazado("vacio", "").starts_with("E_FMT_PARSE:"));
    // Truncado: sin EOF no se sabe si está completo.
    let truncado = DXF_AJENO.replace("0\nEOF\n", "");
    assert!(dxf_rechazado("truncado", &truncado).starts_with("E_FMT_PARSE:"));
}

#[test]
fn una_capa_redes_info_sin_objetos_legibles_se_rechaza() {
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\nREDES_INFO\n10\n0\n20\n0\n30\n0\n1\nREDES|1|N|roto\n\
0\nENDSEC\n0\nEOF\n";
    assert!(dxf_rechazado("info-rota", dxf).starts_with("E_FMT_NOT_REDES:"));
}

#[test]
fn un_plan_de_la_skill_entra_completo() {
    let mut p = Project::new("plan", "EPSG:32717");
    let rep = redes_core::ingest::import_plan(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &fixture("plan.json"),
    )
    .expect("plan");
    assert_eq!(rep.nodos, 2);
    assert_eq!(rep.arcos, 1);
    assert!(rep.descartados.is_empty(), "{:?}", rep.descartados);
    assert!(p.nodes.iter().any(|n| n.code == "PZ-901"));
    let cl = tramo(&p, "CL-901");
    assert!((cl.path[0].z - 2498.4).abs() < 1e-9, "los vértices entran");
}

/// MAM-1176: the first import centres the local origin on what came in, so the render never
/// takes UTM magnitudes down to f32.
#[test]
fn a_plan_into_an_empty_project_centres_its_origin() {
    let mut p = Project::new("plan", "EPSG:32717");
    redes_core::ingest::import_plan(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &fixture("plan.json"),
    )
    .expect("plan");
    assert_eq!((p.origin.x, p.origin.y), (758_025.0, 9_797_011.0));
}

#[test]
fn a_second_import_keeps_the_origin_the_project_already_has() {
    let mut p = Project::new("plan", "EPSG:32717");
    p.origin = redes_core::geom::P2::new(758_000.0, 9_797_000.0);
    let manhole = redes_core::demo::project()
        .unwrap()
        .nodes
        .into_iter()
        .find(|n| n.family == "saneamiento.pozo")
        .unwrap();
    p.add_node(manhole).unwrap();
    redes_core::ingest::import_plan(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &fixture("plan.json"),
    )
    .expect("plan");
    assert_eq!((p.origin.x, p.origin.y), (758_000.0, 9_797_000.0));
}

// ---------------------------------------------------------------------------------------------
// SWMM y EPANET (F12-04, F12-05): los planes los escribió un agente con la skill
// `skills/redes-ingesta` (D5) a partir de los `.inp` de esta carpeta; `swmm.md` §6 y `epanet.md` §6
// explican cada línea. Son ejemplos y pruebas del contrato `redes.plan/1`.

fn importa_plan(nombre: &str) -> (Project, redes_core::ingest::ImportReport) {
    importa_plan_descartando(nombre, &[])
}

/// Importa un plan de fixture y exige que se descarten exactamente esos nodos, por no traer
/// ninguna cota (F12-03: antes entraban a cota 0).
fn importa_plan_descartando(
    nombre: &str,
    sin_cota: &[&str],
) -> (Project, redes_core::ingest::ImportReport) {
    let mut p = Project::new(nombre, "EPSG:32717");
    let rep = redes_core::ingest::import_plan(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &fixture(nombre),
    )
    .expect("plan");
    assert_eq!(
        rep.descartados.len(),
        sin_cota.len(),
        "{nombre}: {:?}",
        rep.descartados
    );
    for c in sin_cota {
        assert!(
            rep.descartados
                .iter()
                .any(|d| d.starts_with(&format!("nodo {c}:")) && d.contains("sin ninguna cota")),
            "{nombre}: {c} {:?}",
            rep.descartados
        );
        assert!(p.nodes.iter().all(|n| n.code != *c));
    }
    (p, rep)
}

fn nodo<'a>(p: &'a Project, codigo: &str) -> &'a redes_core::model::Node {
    p.nodes.iter().find(|n| n.code == codigo).expect(codigo)
}

fn tramo<'a>(p: &'a Project, codigo: &str) -> &'a redes_core::model::Link {
    p.links.iter().find(|l| l.code == codigo).expect(codigo)
}

#[test]
fn un_swmm_en_cms_entra_con_saltos_y_secciones() {
    let (p, rep) = importa_plan("swmm_si_cms.plan.json");
    assert_eq!((rep.nodos, rep.arcos), (7, 4));
    // C1 llega 0,25 m por encima de la solera de J2: el salto en el pozo se conserva.
    let c1 = tramo(&p, "C1");
    assert_eq!(c1.ty, "colector_pluvial");
    assert_eq!(c1.d_mm, 600);
    assert!((c1.path.last().unwrap().z - 2510.05).abs() < 1e-6);
    assert!((nodo(&p, "J2").z_invert - 2509.8).abs() < 1e-6);
    assert_eq!(c1.path.len(), 3, "vértice intermedio de [VERTICES]");
    assert_eq!(tramo(&p, "C3").family, "saneamiento.canal");
    assert_eq!(tramo(&p, "C3").ty, "box_culvert");
    assert_eq!(nodo(&p, "ST1").family, "saneamiento.bombeo");
    assert_eq!(nodo(&p, "OF1").family, "saneamiento.descarga");
    assert_eq!(nodo(&p, "W1").ty, "alivio_lateral");
}

#[test]
fn un_swmm_en_cfs_entra_en_metros() {
    let (p, rep) = importa_plan("swmm_us_cfs.plan.json");
    assert_eq!((rep.nodos, rep.arcos), (8, 5));
    assert!((nodo(&p, "MH1").z_invert - 820.0 * 0.3048).abs() < 1e-6);
    let p1 = tramo(&p, "P-1");
    assert_eq!(p1.ty, "colector_sanitario");
    assert_eq!(p1.d_mm, 305, "1 ft");
    // OutOffset en modo ELEVATION: 816,25 ft, 0,75 ft sobre la solera de MH2.
    assert!((p1.path.last().unwrap().z - 816.25 * 0.3048).abs() < 1e-4);
    assert_eq!(tramo(&p, "FM-1").ty, "impulsion");
    let g5 = tramo(&p, "G-5");
    assert!(
        (g5.datos["altura_seccion"].valor - 0.6096).abs() < 1e-9,
        "el ovoide conserva su altura"
    );
    assert_eq!(
        g5.attrs.get("seccion").and_then(|v| v.as_str()),
        Some("ovoide")
    );
    assert_eq!(g5.dn(), None, "un ovoide sin DN no recibe uno");
    assert_eq!(p1.num("diametro_interior"), Some(304.8), "DI de SWMM");
    // La bomba (su cámara húmeda) une WW1 con la impulsión: la red sigue entera.
    let topo = redes_core::topology::Topology::build(&p);
    assert_eq!(topo.components.len(), 1, "{:?}", topo.components);
}

#[test]
fn un_epanet_en_lps_entra_sin_inventar_tanques() {
    // EPANET no da cota a la bomba ni a la captación: se descartan, no entran a cota 0.
    let (p, rep) = importa_plan_descartando("epanet_si_lps.plan.json", &["B1", "CAPT"]);
    assert_eq!((rep.nodos, rep.arcos), (9, 6));
    let tq = nodo(&p, "TQ1");
    assert_eq!(tq.num("cota_nivel_max"), Some(2533.2));
    assert_eq!(tq.num("volumen_util"), None, "EPANET no da volumen útil");
    assert_eq!(nodo(&p, "N2").family, "comun.accesorio");
    assert_eq!(nodo(&p, "PRV1").family, "agua.valvula");
    assert_eq!(nodo(&p, "PRV1").ty, "reduccion_presion");
    // EPANET no da soleras: los vértices van sin Z y el tramo queda sin cotas de dato.
    let t1 = tramo(&p, "T1");
    assert_eq!(t1.path.len(), 4);
    assert_eq!(t1.cotas_trazado(), None);
    // El nudo trae la cota del eje, no la solera (F12-15).
    let n2 = nodo(&p, "N2");
    assert_eq!(n2.cota_solera(), None);
    assert_eq!(n2.datos["cota_eje"].valor, 2512.5);
    // La válvula une N4 con N5 sin tramo inventado: la red no queda cortada.
    let topo = redes_core::topology::Topology::build(&p);
    let comp = |c: &str| {
        let id = nodo(&p, c).id;
        topo.components.iter().position(|k| k.contains(&id))
    };
    assert_eq!(comp("N4"), comp("N6"), "{:?}", topo.components);
    assert_eq!(comp("TQ1"), comp("N6"));
}

#[test]
fn un_epanet_en_gpm_entra_en_milimetros_y_metros() {
    let (p, rep) = importa_plan_descartando("epanet_us_gpm.plan.json", &["PU1"]);
    assert_eq!((rep.nodos, rep.arcos), (8, 5));
    assert_eq!(tramo(&p, "102").d_mm, 203, "8 in");
    assert!((nodo(&p, "J20").datos["cota_eje"].valor - 690.0 * 0.3048).abs() < 1e-6);
    assert_eq!(
        nodo(&p, "J20").cota_solera(),
        None,
        "el Elev de EPANET no es solera"
    );
    assert_eq!(
        nodo(&p, "TWR").num("diametro"),
        Some(12192.0),
        "40 ft en mm"
    );
    assert!(
        p.nodes.iter().all(|n| n.code != "LAKE"),
        "el RESERVOIR sin --reservorio se descarta en el script, no se convierte en terreno"
    );
}

// ---------------------------------------------------------------------------------------------
// No inventar datos (F12-03): lo que el plan no trae queda ausente, se avisa y se ve como `—`.

fn plan_en_memoria(
    nombre: &str,
    plan: serde_json::Value,
) -> (Project, redes_core::ingest::ImportReport) {
    // Several parallel tests build the same plan by name: each file is its own.
    let ruta = scratch_dir(nombre).join(format!("{nombre}.json"));
    std::fs::write(&ruta, plan.to_string()).unwrap();
    let mut p = Project::new(nombre, "EPSG:32717");
    let rep = redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &ruta)
        .expect("importa");
    let _ = std::fs::remove_file(&ruta);
    (p, rep)
}

fn plan_con(objetos: serde_json::Value, terreno: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "x", "crs": "EPSG:32717" },
        "terreno": terreno,
        "objetos": objetos
    })
}

#[test]
fn un_pozo_solo_con_solera_no_recibe_terreno_ni_tapa() {
    let (p, rep) = plan_en_memoria(
        "solo-solera",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota": 2498.5 }
            ]),
            serde_json::json!([]),
        ),
    );
    let n = nodo(&p, "P1");
    assert_eq!(n.cota_solera(), Some(2498.5));
    assert_eq!(n.cota_terreno(), None, "antes: terreno = solera");
    assert_eq!(n.cota_tapa(), None, "antes: tapa = terreno");
    assert_eq!(n.altura_dato(), None);
    assert!(n.sin_altura());
    assert!(
        rep.avisos
            .iter()
            .any(|a| a.contains("P1") && a.contains("cota_terreno")),
        "{:?}",
        rep.avisos
    );
    // Se dibuja un símbolo plano, no un pozo con profundidad.
    let malla = redes_core::view::pieza_para_exportar(&p, n);
    let alto = malla
        .tris
        .iter()
        .flat_map(|t| t.p.iter().map(|v| v[2]))
        .fold(0.0f32, f32::max);
    assert!(alto <= 0.051, "símbolo plano: {alto}");
}

#[test]
fn un_pozo_solo_con_terreno_no_recibe_solera() {
    let (p, rep) = plan_en_memoria(
        "solo-terreno",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota_terreno": 2500.0 }
            ]),
            serde_json::json!([]),
        ),
    );
    let n = nodo(&p, "P1");
    assert_eq!(n.cota_terreno(), Some(2500.0));
    assert_eq!(n.cota_solera(), None, "antes: solera = terreno − 1,5");
    assert_eq!(n.cota_tapa(), None);
    assert!(n.sin_altura());
    assert!(!rep.avisos.is_empty());
}

#[test]
fn con_solera_y_terreno_la_tapa_sigue_ausente_pero_el_pozo_tiene_altura() {
    let (p, _) = plan_en_memoria(
        "sin-tapa",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota": 2498.0, "cota_terreno": 2500.0 },
                { "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 760010.0, "n": 9796000.0, "cota": 2497.0, "cota_terreno": 2500.0, "cota_tapa": 2500.2 }
            ]),
            serde_json::json!([]),
        ),
    );
    let p1 = nodo(&p, "P1");
    assert_eq!(p1.cota_tapa(), None, "la tapa no se copia del terreno");
    assert!(!p1.sin_altura());
    assert_eq!(p1.altura_dato(), Some(2.0));
    assert_eq!(nodo(&p, "P2").cota_tapa(), Some(2500.2));
    let h = nodo(&p, "P2").altura_dato().unwrap();
    assert!((h - 3.2).abs() < 1e-9, "tapa − solera: {h}");
}

#[test]
fn un_nodo_sin_ninguna_cota_se_descarta_con_motivo() {
    let mut p = Project::new("sin-cota", "EPSG:32717");
    let ruta = scratch_dir("sin-cota").join("sin-cota.json");
    std::fs::write(
        &ruta,
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0 }
            ]),
            serde_json::json!([]),
        )
        .to_string(),
    )
    .unwrap();
    let rep = redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &ruta)
        .expect("importa");
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(rep.nodos, 0, "antes entraba a cota 0");
    assert!(
        rep.descartados
            .iter()
            .any(|d| d.contains("P1") && d.contains("sin ninguna cota")),
        "{:?}",
        rep.descartados
    );
}

#[test]
fn la_cota_de_terreno_del_tin_del_plan_entra_con_aviso() {
    let (p, rep) = plan_en_memoria(
        "tin",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760010.0, "n": 9796010.0, "cota": 2498.0 }
            ]),
            serde_json::json!([
                [760000.0, 9796000.0, 2500.0],
                [760100.0, 9796000.0, 2500.0],
                [760000.0, 9796100.0, 2500.0]
            ]),
        ),
    );
    assert!((nodo(&p, "P1").cota_terreno().unwrap() - 2500.0).abs() < 1e-6);
    assert!(
        rep.avisos.iter().any(|a| a.contains("TIN")),
        "{:?}",
        rep.avisos
    );
}

#[test]
fn un_tramo_sin_diametro_queda_sin_dn_y_se_dibuja_sin_dato() {
    let (p, rep) = plan_en_memoria(
        "sin-dn",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota": 2498.5, "cota_terreno": 2500.0 },
                { "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 760050.0, "n": 9796000.0, "cota": 2498.2, "cota_terreno": 2500.0 },
                { "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "desde": "P1", "hasta": "P2" },
                { "tipo": "arco", "codigo": "C2", "familia": "saneamiento.tuberia", "desde": "P2", "hasta": "P1", "diametro_mm": 315 }
            ]),
            serde_json::json!([]),
        ),
    );
    let c1 = tramo(&p, "C1");
    assert_eq!(c1.dn(), None, "antes: DN 200");
    assert_eq!(c1.d_mm, 0);
    assert!(c1.drawn_as_line());
    assert!(
        rep.avisos.iter().any(|a| a.contains("C1")),
        "{:?}",
        rep.avisos
    );
    assert_eq!(tramo(&p, "C2").dn(), Some(315));
    assert!(!tramo(&p, "C2").drawn_as_line());
    // Cantidades: el tramo sin DN va en su grupo «DN —», no en «DN 200».
    let filas = redes_core::cantidades::longitudes(&p);
    assert!(filas.iter().any(|f| f.clave.contains("DN —")), "{filas:?}");
    assert!(filas.iter().all(|f| !f.clave.contains("DN 200")));
}

#[test]
fn un_tramo_entre_pozos_sin_solera_no_tiene_cotas_de_dato() {
    let (p, _) = plan_en_memoria(
        "tramo-sin-cota",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota_terreno": 2500.0 },
                { "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 760050.0, "n": 9796000.0, "cota_terreno": 2499.0 },
                { "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "desde": "P1", "hasta": "P2", "diametro_mm": 200 }
            ]),
            serde_json::json!([]),
        ),
    );
    let c1 = tramo(&p, "C1");
    assert_eq!(c1.cotas_trazado(), None);
    assert!(c1.drawn_as_line());
    let filas = redes_core::cantidades::longitudes(&p);
    assert!(
        filas
            .iter()
            .all(|f| matches!(f.medida, Some(LengthMeasure::GridPlan { .. }))),
        "{filas:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Coordinate system (F12-13, F21-10): the plan declares its CRS and is reprojected to the
// project's with a published datum shift, never a guessed one.

fn plan_crs(crs: Option<&str>, e: f64, n: f64) -> serde_json::Value {
    let mut proyecto = serde_json::json!({ "nombre": "crs" });
    if let Some(c) = crs {
        proyecto["crs"] = serde_json::json!(c);
    }
    serde_json::json!({
        "schema": "redes.plan/1",
        "proyecto": proyecto,
        "terreno": [[e, n, 2500.0], [e + 100.0, n, 2500.0], [e, n + 100.0, 2500.0]],
        "objetos": [
            { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": e + 1.0, "n": n + 1.0, "cota": 2498.0 }
        ]
    })
}

/// Importa el plan en `p`; si falla, comprueba que no tocó nada.
fn importa_en(
    p: &mut Project,
    nombre: &str,
    plan: serde_json::Value,
) -> Result<(), redes_core::error::RedesError> {
    // Tests run in parallel and several build the same base project: each file is its own.
    let ruta = scratch_dir(&format!("crs-{nombre}")).join(format!("crs-{nombre}.json"));
    std::fs::write(&ruta, plan.to_string()).unwrap();
    let (antes, revision, crs) = (p.count(), p.revision, p.crs.clone());
    let r =
        redes_core::ingest::import_plan(p, &redes_core::sources::FuentesDisco, &ruta).map(|_| ());
    let _ = std::fs::remove_file(&ruta);
    if r.is_err() {
        assert_eq!(
            (p.count(), p.revision, p.crs.clone()),
            (antes, revision, crs),
            "{nombre}: un error no toca el proyecto"
        );
    }
    r
}

fn proyecto_17s_con_objetos() -> Project {
    let mut p = Project::new("17s", "EPSG:32717");
    importa_en(
        &mut p,
        "base17",
        plan_crs(Some("EPSG:32717"), 760_000.0, 9_796_000.0),
    )
    .expect("base");
    p
}

#[test]
fn un_plan_en_18s_entra_en_un_proyecto_vacio_y_lo_fija() {
    let mut p = Project::new("vacio", "EPSG:32717");
    importa_en(
        &mut p,
        "18s",
        plan_crs(Some("EPSG:32718"), 280_000.0, 8_660_000.0),
    )
    .expect("18S");
    assert_eq!(p.crs, "EPSG:32718");
    assert_eq!(
        p.node_by_code("P1").unwrap().pos.x,
        280_001.0,
        "adopted, not moved"
    );
}

/// F17-12: the northern hemisphere (326NN) is UTM WGS 84 too; before only 327NN entered.
#[test]
fn un_plan_en_18n_entra_en_un_proyecto_vacio_y_lo_fija() {
    let mut p = Project::new("vacio", "EPSG:32717");
    importa_en(
        &mut p,
        "18n",
        plan_crs(Some("EPSG:32618"), 600_000.0, 480_000.0),
    )
    .expect("18N");
    assert_eq!(p.crs, "EPSG:32618");
}

/// F21-10: a plan in PSAD56 / UTM 17S enters a WGS 84 / UTM 17S project through the IGM Ecuador
/// parameters it names (EPSG:3990); the value is PROJ 9.8.1's for the same transformation.
fn plan_psad56(transformation: Option<&str>) -> serde_json::Value {
    let mut plan = plan_crs(Some("EPSG:24877"), 721_999.0, 9_679_999.0);
    plan["objetos"][0]["codigo"] = serde_json::json!("P2");
    plan["terreno"] = serde_json::json!([]);
    if let Some(t) = transformation {
        plan["proyecto"]["transformacion"] = serde_json::json!(t);
    }
    plan
}

#[test]
fn un_plan_en_psad56_se_reproyecta_con_la_transformacion_que_nombra() {
    let mut p = proyecto_17s_con_objetos();
    importa_en(&mut p, "psad56", plan_psad56(Some("EPSG:3990"))).expect("psad56");
    assert_eq!(p.crs, "EPSG:32717", "the project keeps its CRS");
    let at = p.node_by_code("P2").unwrap().pos;
    assert!(
        (at.x - 721_748.580_2).abs() < 0.001 && (at.y - 9_679_634.982_0).abs() < 0.001,
        "{at:?}"
    );
    assert_eq!(
        p.node_by_code("P2").unwrap().z_invert,
        2498.0,
        "heights untouched"
    );
    let fuente = p.fuentes.last().unwrap();
    assert_eq!(fuente.crs.as_deref(), Some("EPSG:24877"));
    let record = fuente.reprojection.as_deref().unwrap();
    assert!(
        record.contains("EPSG:3990") && record.contains("IGM Ecuador") && record.contains("5 m"),
        "{record}"
    );
}

/// RD-T9: a `towgs84` the user declares comes with no published accuracy, and `fuentes` says so.
#[test]
fn a_declared_towgs84_says_its_accuracy_is_not_published() {
    let mut p = proyecto_17s_con_objetos();
    let mut plan = plan_crs(
        Some("+proj=utm +zone=17 +south +ellps=intl +towgs84=-278,171,-367 +units=m"),
        721_999.0,
        9_679_999.0,
    );
    plan["objetos"][0]["codigo"] = serde_json::json!("P2");
    plan["terreno"] = serde_json::json!([]);
    importa_en(&mut p, "towgs84", plan).expect("towgs84");
    let record = p.fuentes.last().unwrap().reprojection.as_deref().unwrap();
    assert!(
        record.contains("TOWGS84 declarado") && record.contains("exactitud no publicada"),
        "{record}"
    );
}

#[test]
fn un_plan_en_psad56_sin_transformacion_se_detiene_y_pregunta() {
    let mut p = proyecto_17s_con_objetos();
    let err = importa_en(&mut p, "psad56-sin", plan_psad56(None)).unwrap_err();
    assert!(
        err.to_string().starts_with("E_CRS:") && err.to_string().contains("EPSG:3990"),
        "{err}"
    );
}

#[test]
fn un_plan_en_grados_declarados_cae_donde_el_mismo_en_utm() {
    let mut in_degrees = proyecto_17s_con_objetos();
    let mut plan = plan_crs(Some("EPSG:4326"), -78.5, -0.2);
    plan["terreno"] = serde_json::json!([]);
    plan["objetos"][0]["codigo"] = serde_json::json!("P2");
    plan["objetos"][0]["e"] = serde_json::json!(-78.5);
    plan["objetos"][0]["n"] = serde_json::json!(-0.2);
    importa_en(&mut in_degrees, "grados-4326", plan).expect("degrees");
    let at = in_degrees.node_by_code("P2").unwrap().pos;
    assert!(
        (at.x - 778_274.630_7).abs() < 0.001 && (at.y - 9_977_872.787_8).abs() < 0.001,
        "{at:?}"
    );
}

#[test]
fn un_plan_sin_crs_usa_el_de_la_orden_y_uno_distinto_de_la_orden_da_e_crs() {
    let ruta = scratch_dir("crs-orden").join("crs-orden.json");
    std::fs::write(&ruta, plan_crs(None, 760_000.0, 9_796_000.0).to_string()).unwrap();
    let given = redes_core::ingest::SourceCrs {
        crs: Some("EPSG:32717".into()),
        ..Default::default()
    };
    let mut p = Project::new("orden", "EPSG:32717");
    redes_core::ingest::import_plan_from(&mut p, &redes_core::sources::FuentesDisco, &ruta, &given)
        .expect("--crs");
    std::fs::write(
        &ruta,
        plan_crs(Some("EPSG:32718"), 760_000.0, 9_796_000.0).to_string(),
    )
    .unwrap();
    let mut q = Project::new("orden", "EPSG:32717");
    let err = redes_core::ingest::import_plan_from(
        &mut q,
        &redes_core::sources::FuentesDisco,
        &ruta,
        &given,
    )
    .unwrap_err();
    let _ = std::fs::remove_file(&ruta);
    assert!(
        err.to_string().starts_with("E_CRS:")
            && err.to_string().contains("la orden pide «EPSG:32717»"),
        "{err}"
    );
}

#[test]
fn un_plan_sin_crs_o_con_crs_fuera_de_la_tabla_da_e_crs() {
    for (nombre, crs) in [
        ("sin", None),
        ("vacio", Some("")),
        ("ups-norte", Some("EPSG:32661")),
        ("web-mercator", Some("EPSG:3857")),
        ("wgs84-en-metros", Some("EPSG:4326")),
        ("basura", Some("UTM17")),
    ] {
        let mut p = Project::new(nombre, "EPSG:32717");
        let err =
            importa_en(&mut p, nombre, plan_crs(crs, 760_000.0, 9_796_000.0)).expect_err(nombre);
        assert!(err.to_string().starts_with("E_CRS:"), "{nombre}: {err}");
    }
}

#[test]
fn un_plan_en_grados_da_e_crs_legible() {
    let mut p = Project::new("grados", "EPSG:32717");
    let err = importa_en(&mut p, "grados", plan_crs(Some("EPSG:32717"), -78.5, -0.2)).unwrap_err();
    assert!(err.to_string().starts_with("E_CRS:"), "{err}");
    assert!(err.to_string().contains("lon/lat"), "dice por qué: {err}");
}

// ---------------------------------------------------------------------------------------------
// Contrato del plan sólido (F12-15).

/// Importa un plan que debe fallar y comprueba que el proyecto queda intacto.
fn plan_rechazado(nombre: &str, plan: serde_json::Value) -> String {
    let ruta = scratch_dir(nombre).join(format!("{nombre}.json"));
    std::fs::write(&ruta, plan.to_string()).unwrap();
    let mut p = Project::new(nombre, "EPSG:32717");
    let err = redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &ruta)
        .expect_err("debe rechazarse");
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(p.count(), 0, "{nombre}: no entra nada");
    assert!(p.fuentes.is_empty());
    err.to_string()
}

fn dos_pozos() -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({ "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota": 2500.0, "cota_terreno": 2502.0 }),
        serde_json::json!({ "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 760100.0, "n": 9796000.0, "cota": 2499.0, "cota_terreno": 2501.0 }),
    ]
}

fn con_arco(arco: serde_json::Value) -> serde_json::Value {
    let mut o = dos_pozos();
    o.push(arco);
    plan_con(serde_json::Value::Array(o), serde_json::json!([]))
}

#[test]
fn un_campo_desconocido_se_rechaza_con_su_nombre_y_el_valido() {
    let err = plan_rechazado(
        "campo-desconocido",
        con_arco(serde_json::json!({
            "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia",
            "desde": "P1", "hasta": "P2", "diametro_mm": 300,
            "trazado": [[760000.0, 9796000.0, 2500.0], [760100.0, 9796000.0, 2499.0]],
            "cota_solera_inicial": 2500.0
        })),
    );
    assert!(err.starts_with("E_FMT_CAMPO:"), "{err}");
    assert!(err.contains("arco C1"), "dice el objeto: {err}");
    assert!(
        err.contains("«trazado» (¿quiso decir «vertices»?)"),
        "{err}"
    );
    assert!(
        err.contains("«cota_solera_inicial» (¿quiso decir «cota_solera_inicio»?)"),
        "{err}"
    );
    // También en `proyecto` y dentro de un dato.
    let mut plan = plan_con(serde_json::Value::Array(dos_pozos()), serde_json::json!([]));
    plan["proyecto"]["unidades"] = serde_json::json!("si");
    plan["objetos"][0]["datos"] =
        serde_json::json!({ "caudal": { "valor": 1.0, "unidades": "L/s" } });
    let err = plan_rechazado("campo-proyecto", plan);
    assert!(err.contains("proyecto: «unidades»"), "{err}");
    assert!(
        err.contains("datos.caudal: «unidades» (¿quiso decir «unidad»?)"),
        "{err}"
    );
}

#[test]
fn un_diametro_en_otra_unidad_se_avisa_y_no_se_corrige() {
    let mut o = dos_pozos();
    o[0]["diametro"] = serde_json::json!(1200.0);
    o.push(serde_json::json!({
        "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia",
        "desde": "P1", "hasta": "P2", "diametro_mm": 6, "diametro_interior_mm": 0.3
    }));
    let (p, rep) = plan_en_memoria(
        "unidades",
        plan_con(serde_json::Value::Array(o), serde_json::json!([])),
    );
    let aviso = |que: &str| rep.avisos.iter().any(|a| a.contains(que));
    assert!(aviso("nodo P1: diametro = 1200 m"), "{:?}", rep.avisos);
    assert!(aviso("arco C1: diametro_mm = 6 mm"), "{:?}", rep.avisos);
    assert!(
        aviso("arco C1: diametro_interior_mm = 0.3 mm"),
        "{:?}",
        rep.avisos
    );
    assert_eq!(
        nodo(&p, "P1").num("diametro_interior"),
        Some(1200.0),
        "tal cual"
    );
    assert_eq!(tramo(&p, "C1").dn(), Some(6), "tal cual");
}

#[test]
fn el_di_y_la_seccion_entran_y_sin_dn_no_se_inventa_uno() {
    let mut o = dos_pozos();
    o.push(serde_json::json!({
        "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia",
        "desde": "P1", "hasta": "P2", "diametro_mm": 300, "diametro_interior_mm": 285.0
    }));
    o.push(serde_json::json!({
        "tipo": "arco", "codigo": "C2", "familia": "saneamiento.tuberia",
        "desde": "P1", "hasta": "P2", "seccion": "ovoide", "alto_m": 1.2, "ancho_m": 0.8
    }));
    o.push(serde_json::json!({
        "tipo": "arco", "codigo": "C3", "familia": "saneamiento.tuberia",
        "desde": "P1", "hasta": "P2", "seccion": "cuadrada"
    }));
    o.push(serde_json::json!({
        "tipo": "arco", "codigo": "C4", "familia": "agua.tuberia",
        "desde": "P1", "hasta": "P2", "seccion": "circular"
    }));
    let (p, rep) = plan_en_memoria(
        "seccion",
        plan_con(serde_json::Value::Array(o), serde_json::json!([])),
    );
    let c1 = tramo(&p, "C1");
    assert_eq!(c1.dn(), Some(300));
    assert_eq!(c1.num("diametro_interior"), Some(285.0));
    let c2 = tramo(&p, "C2");
    assert_eq!(c2.dn(), None, "un ovoide sin DN no recibe uno");
    assert_eq!(
        c2.attrs.get("seccion").and_then(|v| v.as_str()),
        Some("ovoide")
    );
    assert_eq!(c2.datos["altura_seccion"].valor, 1.2);
    assert_eq!(c2.datos["altura_seccion"].unidad, "m");
    assert_eq!(c2.datos["ancho_seccion"].valor, 0.8);
    let motivo = |c: &str| {
        rep.descartados
            .iter()
            .find(|d| d.starts_with(&format!("arco {c}:")))
            .cloned()
            .unwrap_or_default()
    };
    assert!(
        motivo("C3").contains("ovoide"),
        "lista los válidos: {:?}",
        rep.descartados
    );
    assert!(motivo("C4").contains("seccion"), "{:?}", rep.descartados);
}

#[test]
fn los_vertices_sin_z_se_interpolan_entre_soleras_y_se_marcan() {
    let mut o = dos_pozos();
    o.push(serde_json::json!({
        "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia",
        "desde": "P1", "hasta": "P2", "diametro_mm": 300,
        "cota_solera_inicio": 2500.0, "cota_solera_fin": 2499.0,
        "vertices": [[760000.0, 9796000.0], [760075.0, 9796000.0], [760100.0, 9796000.0]]
    }));
    o.push(serde_json::json!({
        "tipo": "arco", "codigo": "C2", "familia": "saneamiento.tuberia",
        "desde": "P1", "hasta": "P2", "diametro_mm": 300,
        "vertices": [[760000.0, 9796000.0], [760050.0, 9796010.0], [760100.0, 9796000.0]]
    }));
    o[0].as_object_mut().unwrap().remove("cota");
    o.push(serde_json::json!({
        "tipo": "arco", "codigo": "C3", "familia": "saneamiento.tuberia",
        "desde": "P1", "hasta": "P2",
        "vertices": [[760000.0, 9796000.0, 1.0], [760100.0, 9796000.0]]
    }));
    let (p, rep) = plan_en_memoria(
        "sin-z",
        plan_con(serde_json::Value::Array(o), serde_json::json!([])),
    );
    let c1 = tramo(&p, "C1");
    assert!(
        (c1.path[1].z - 2499.25).abs() < 1e-9,
        "por longitud: {:?}",
        c1.path
    );
    assert_eq!(
        c1.cotas_trazado(),
        Some((2500.0, 2499.0)),
        "los extremos son dato"
    );
    assert!(c1.falta(redes_core::model::COTA_VERTICES));
    assert!(!c1.drawn_as_line());
    assert!(
        rep.avisos
            .iter()
            .any(|a| a.contains("C1") && a.contains("interpolada"))
    );
    // Sin solera en un extremo (P1 no la trae): cotas ausentes, línea gris.
    let c2 = tramo(&p, "C2");
    assert_eq!(c2.path.len(), 3);
    assert_eq!(c2.cotas_trazado(), None);
    assert!(c2.drawn_as_line());
    // Mezclar [E,N,Z] y [E,N] es un error del objeto.
    assert!(
        rep.descartados.iter().any(|d| d.starts_with("arco C3:")),
        "{:?}",
        rep.descartados
    );
}

#[test]
fn un_dispositivo_de_enlace_une_sus_nodos_sin_tramo() {
    let o = serde_json::json!([
        { "tipo": "nodo", "codigo": "N1", "familia": "comun.accesorio", "subtipo": "union", "e": 760000.0, "n": 9796000.0, "cota_eje": 2500.0 },
        { "tipo": "nodo", "codigo": "N2", "familia": "comun.accesorio", "subtipo": "union", "e": 760005.0, "n": 9796000.0, "cota_eje": 2499.0 },
        { "tipo": "nodo", "codigo": "V1", "familia": "agua.valvula", "subtipo": "reduccion_presion", "e": 760000.0, "n": 9796000.0, "cota_eje": 2500.0, "desde": "N1", "hasta": "N2" },
        { "tipo": "nodo", "codigo": "V2", "familia": "agua.valvula", "subtipo": "reduccion_presion", "e": 760000.0, "n": 9796000.0, "cota_eje": 2500.0, "desde": "NADA", "hasta": "V2" }
    ]);
    let (p, rep) = plan_en_memoria("enlace", plan_con(o, serde_json::json!([])));
    assert_eq!(p.links.len(), 0, "no se inventan tramos");
    assert_eq!(p.enlaces.len(), 1, "V2 no une nada");
    let topo = redes_core::topology::Topology::build(&p);
    let (n1, n2) = (nodo(&p, "N1").id, nodo(&p, "N2").id);
    assert!(
        topo.components
            .iter()
            .any(|c| c.contains(&n1) && c.contains(&n2)),
        "{:?}",
        topo.components
    );
    assert!(
        rep.avisos
            .iter()
            .any(|a| a.contains("V2") && a.contains("NADA"))
    );
    assert!(
        rep.avisos
            .iter()
            .any(|a| a.contains("V2") && a.contains("propio nodo"))
    );
}

/// Un tramo sin soleras sale por el DXF y vuelve sin soleras: las Z de dibujo del trazado no se
/// convierten en dato a la vuelta. Uno con soleras vuelve con ellas.
#[test]
fn un_tramo_sin_soleras_vuelve_del_dxf_sin_soleras() {
    let (p, _) = plan_en_memoria(
        "vuelta-soleras",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota_terreno": 2500.0 },
                { "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 760050.0, "n": 9796000.0, "cota_terreno": 2499.0 },
                { "tipo": "nodo", "codigo": "P3", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796050.0, "cota": 2497.0, "cota_terreno": 2500.0 },
                { "tipo": "nodo", "codigo": "P4", "familia": "saneamiento.pozo", "e": 760050.0, "n": 9796050.0, "cota": 2496.5, "cota_terreno": 2499.0 },
                { "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "desde": "P1", "hasta": "P2", "diametro_mm": 200 },
                { "tipo": "arco", "codigo": "C2", "familia": "saneamiento.tuberia", "desde": "P3", "hasta": "P4", "diametro_mm": 200 }
            ]),
            serde_json::json!([]),
        ),
    );
    assert_eq!(tramo(&p, "C1").cotas_trazado(), None);
    let ruta = scratch_dir("vuelta-sol").join("vuelta-sol.dxf");
    redes_core::export::export_dxf(&p, &ruta).unwrap();
    let mut d = Project::new("vuelta", "EPSG:32717");
    redes_core::ingest::import_dxf(&mut d, &redes_core::sources::FuentesDisco, &ruta).unwrap();
    let _ = std::fs::remove_file(&ruta);
    let c1 = tramo(&d, "C1");
    assert_eq!(c1.cotas_trazado(), None, "antes volvía con las Z de dibujo");
    assert!(c1.drawn_as_line());
    assert_eq!(tramo(&d, "C2").cotas_trazado(), Some((2497.0, 2496.5)));
}

/// Una caída (solera del tramo ≠ solera del pozo) y una bomba con desde/hasta vuelven iguales por
/// el DXF de Redes (campos 7 y 8 de `REDES|1|L` y líneas `REDES|1|E`).
#[test]
fn la_caida_y_los_enlaces_vuelven_del_dxf() {
    let (p, _) = plan_en_memoria(
        "vuelta-caida",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota": 2500.0, "cota_terreno": 2503.0 },
                { "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 760050.0, "n": 9796000.0, "cota": 2499.0, "cota_terreno": 2502.0 },
                { "tipo": "nodo", "codigo": "P3", "familia": "saneamiento.pozo", "e": 760050.0, "n": 9796050.0, "cota": 2498.0, "cota_terreno": 2502.0 },
                { "tipo": "nodo", "codigo": "B1", "familia": "saneamiento.bombeo", "e": 760050.0, "n": 9796001.0, "cota": 2498.5, "cota_terreno": 2502.0, "desde": "P2", "hasta": "P3" },
                { "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "desde": "P1", "hasta": "P2", "diametro_mm": 300,
                  "cota_solera_inicio": 2500.0, "cota_solera_fin": 2499.6 }
            ]),
            serde_json::json!([]),
        ),
    );
    assert_eq!(p.enlaces.len(), 1);
    let ruta = scratch_dir("vuelta-caida").join("vuelta-caida.dxf");
    redes_core::export::export_dxf(&p, &ruta).unwrap();
    let mut d = Project::new("vuelta", "EPSG:32717");
    redes_core::ingest::import_dxf(&mut d, &redes_core::sources::FuentesDisco, &ruta).unwrap();
    let _ = std::fs::remove_file(&ruta);
    let (a, b) = (tramo(&p, "C1"), tramo(&d, "C1"));
    assert_eq!(b.cota_solera_inicio, a.cota_solera_inicio);
    assert_eq!(b.cota_solera_fin, Some(2499.6), "la caída no se pierde");
    assert_eq!(b.cotas_trazado(), a.cotas_trazado());
    let code = |pr: &Project, id| pr.node(id).unwrap().code.clone();
    let enlaces = |pr: &Project| {
        pr.enlaces
            .iter()
            .map(|e| {
                (
                    code(pr, e.dispositivo),
                    e.desde.map(|x| code(pr, x)),
                    e.hasta.map(|x| code(pr, x)),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(enlaces(&d), enlaces(&p));
    let topo = redes_core::topology::Topology::build(&d);
    assert_eq!(topo.components.len(), 1, "{:?}", topo.components);
}

#[test]
fn la_cota_del_eje_ubica_el_nudo_sin_ser_solera() {
    let o = serde_json::json!([
        { "tipo": "nodo", "codigo": "J1", "familia": "comun.accesorio", "subtipo": "tee", "e": 760000.0, "n": 9796000.0, "cota_eje": 2512.5 }
    ]);
    let mut plan = plan_con(o, serde_json::json!([]));
    plan["proyecto"]["fuente_app"] = serde_json::json!("EPANET 2.2");
    plan["proyecto"]["fuente_archivo"] = serde_json::json!("red.inp");
    let (p, rep) = plan_en_memoria("eje", plan);
    let j1 = nodo(&p, "J1");
    assert_eq!(j1.cota_solera(), None);
    assert_eq!(j1.cota_terreno(), None);
    assert!(j1.sin_altura());
    assert_eq!(j1.z_invert, 2512.5, "solo de dibujo");
    let eje = &j1.datos["cota_eje"];
    assert_eq!((eje.valor, eje.unidad.as_str()), (2512.5, "m"));
    assert_eq!(eje.fuente, "EPANET 2.2 (red.inp)");
    assert!(rep.descartados.is_empty());
}

// ---------------------------------------------------------------------------------------------
// D11: nodos y tramos vivos comparten un único espacio de códigos.

/// Un plan cuyo tramo repite el código de un nodo no deja un proyecto que no abre: el tramo se
/// descarta con `E_STATE_DUPLICATE_NAME` y el informe lo dice (sin pánico).
#[test]
fn un_tramo_con_el_codigo_de_un_nodo_se_descarta_y_el_proyecto_abre() {
    let plan = r#"{"schema":"redes.plan/1","proyecto":{"nombre":"Choque","crs":"EPSG:32717"},"objetos":[
        {"tipo":"nodo","codigo":"PZ-1","familia":"saneamiento.pozo","subtipo":"inspeccion","e":758000,"n":9797000,"cota":2500,"cota_terreno":2502},
        {"tipo":"nodo","codigo":"PZ-2","familia":"saneamiento.pozo","subtipo":"inspeccion","e":758030,"n":9797000,"cota":2499,"cota_terreno":2501},
        {"tipo":"arco","codigo":"PZ-1","familia":"saneamiento.tuberia","subtipo":"colector_sanitario","desde":"PZ-1","hasta":"PZ-2","diametro_mm":200}
    ]}"#;
    let dir = scratch_dir("d11-plan");
    let (ruta, guardado) = (dir.join("plan.json"), dir.join("plan.redes"));
    std::fs::write(&ruta, plan).unwrap();
    let mut p = Project::new("choque", "EPSG:32717");
    let rep = redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &ruta)
        .expect("importa");
    let _ = std::fs::remove_file(&ruta);
    assert_eq!((rep.nodos, rep.arcos), (2, 0), "{:?}", rep.descartados);
    assert!(
        rep.descartados
            .iter()
            .any(|d| d.starts_with("arco PZ-1") && d.contains("E_STATE_DUPLICATE_NAME")),
        "{:?}",
        rep.descartados
    );
    redes_core::project_io::save(&p, &guardado).expect("guarda");
    let abierto = redes_core::project_io::load(&guardado);
    let _ = std::fs::remove_file(&guardado);
    abierto.expect("el proyecto importado siempre abre");
}

/// Retired keys have no alias: the object is discarded with the usual unknown-subtype reason
/// instead of being silently translated to its replacement (docs/20 §4.2).
#[test]
fn a_retired_key_is_discarded_not_translated() {
    let plan = r#"{
  "schema": "redes.plan/1",
  "proyecto": { "nombre": "retirada", "crs": "EPSG:32717" },
  "terreno": [],
  "objetos": [
    { "tipo": "nodo", "codigo": "CP-1", "familia": "agua.captacion", "subtipo": "toma_rio",
      "e": 758000.0, "n": 9797000.0, "cota_eje": 2500.0 }
  ]
}"#;
    let ruta = scratch_dir("retirada").join("retirada.json");
    std::fs::write(&ruta, plan).unwrap();
    let mut p = Project::new("retirada", "EPSG:32717");
    let rep = redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &ruta)
        .expect("the plan itself is valid");
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(rep.nodos, 0, "{:?}", rep.descartados);
    assert!(
        p.nodes.is_empty(),
        "nothing enters under the replacement key"
    );
    assert_eq!(
        rep.descartados,
        ["nodo CP-1: E_ARG_INVALID: subtipo 'toma_rio' no existe en agua.captacion"]
    );
}

// ---------------------------------------------------------------------------------------------
// Export in another CRS and its way back (F21-10).

fn red_17s() -> Project {
    plan_en_memoria(
        "crs-salida",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 722000.0, "n": 9680000.0, "cota": 2500.0, "cota_terreno": 2503.0 },
                { "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 722050.0, "n": 9680000.0, "cota": 2499.0, "cota_terreno": 2502.0 },
                { "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "desde": "P1", "hasta": "P2", "diametro_mm": 300 }
            ]),
            serde_json::json!([]),
        ),
    )
    .0
}

#[test]
fn el_dxf_en_psad56_vuelve_al_mismo_sitio_y_declara_su_crs() {
    let p = red_17s();
    let to = redes_core::crs::export_reprojection(&p.crs, "EPSG:24877", Some("EPSG:3990"), true)
        .unwrap();
    let ruta = scratch_dir("crs-psad").join("crs-psad.dxf");
    let req = redes_core::export::DxfExport {
        to: Some(&to),
        ..Default::default()
    };
    redes_core::export::export_dxf_as(&p, &ruta, &req).unwrap();
    let texto = std::fs::read_to_string(&ruta).unwrap();
    assert!(texto.contains("REDES|1|CRS|EPSG:24877"));
    let given = redes_core::ingest::SourceCrs {
        transformation: Some("EPSG:3990".into()),
        ..Default::default()
    };
    let (mut d, _) = plan_en_memoria(
        "crs-destino",
        plan_con(
            serde_json::json!([
                { "tipo": "nodo", "codigo": "P9", "familia": "saneamiento.pozo", "e": 722100.0, "n": 9680000.0, "cota": 2498.0 }
            ]),
            serde_json::json!([]),
        ),
    );
    let rep = redes_core::ingest::import_dxf_from(
        &mut d,
        &redes_core::sources::FuentesDisco,
        &ruta,
        &given,
    )
    .unwrap();
    let _ = std::fs::remove_file(&ruta);
    assert!(rep.reproyeccion.unwrap().contains("EPSG:3990"));
    let (a, b) = (
        p.node_by_code("P1").unwrap().pos,
        d.node_by_code("P1").unwrap().pos,
    );
    assert!(
        (a.x - b.x).abs() < 0.001 && (a.y - b.y).abs() < 0.001,
        "{a:?} {b:?}"
    );
    let geographic = redes_core::crs::export_reprojection(&p.crs, "EPSG:4326", None, true);
    assert!(
        geographic.unwrap_err().to_string().contains("geográfico"),
        "a DXF stays in metres"
    );
}

#[test]
fn un_dxf_sin_crs_pide_crs_y_entra_con_la_orden() {
    let p = red_17s();
    let ruta = scratch_dir("crs-sin").join("crs-sin.dxf");
    redes_core::export::export_dxf(&p, &ruta).unwrap();
    let sin: String = std::fs::read_to_string(&ruta)
        .unwrap()
        .replace("REDES|1|CRS|EPSG:32717", "REDES|1|NOTA|sin crs");
    std::fs::write(&ruta, sin).unwrap();
    let mut d = Project::new("vuelta", "EPSG:32717");
    let err = redes_core::ingest::import_dxf(&mut d, &redes_core::sources::FuentesDisco, &ruta)
        .unwrap_err();
    assert!(err.to_string().starts_with("E_CRS:"), "{err}");
    let given = redes_core::ingest::SourceCrs {
        crs: Some("EPSG:32717".into()),
        ..Default::default()
    };
    redes_core::ingest::import_dxf_from(&mut d, &redes_core::sources::FuentesDisco, &ruta, &given)
        .expect("--crs");
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(d.count(), p.count());
}

#[test]
fn el_geojson_en_grados_lleva_lon_lat_y_longitudes_en_metros() {
    let p = red_17s();
    let to = redes_core::crs::export_reprojection(&p.crs, "EPSG:4326", None, false).unwrap();
    let ruta = scratch_dir("crs").join("crs.geojson");
    let req = redes_core::export::GeojsonExport {
        to: Some(&to),
        ..Default::default()
    };
    redes_core::export::export_geojson_as(&p, &ruta, &req).unwrap();
    let fc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(fc["crs"]["properties"]["name"], "EPSG:4326");
    let punto = &fc["features"][0]["geometry"]["coordinates"];
    let (lon, lat) = (punto[0].as_f64().unwrap(), punto[1].as_f64().unwrap());
    assert!(
        (-80.0..-78.0).contains(&lon) && (-3.0..-2.0).contains(&lat),
        "{punto}"
    );
    let tramo = fc["features"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["properties"]["codigo"] == "C1")
        .unwrap();
    assert!((tramo["properties"]["longitud_planta_m"].as_f64().unwrap() - 50.0).abs() < 1e-9);
}

// ---------------------------------------------------------------------------------------------
// Cota de implantación (F23-01, D96 a): cuatro claves de `datos` de un nodo, leídas tal cual.

/// A sedimentation tank on its platform and a pipe that leaves it; `extra_node` and `extra_link`
/// are more `datos` of each.
fn implantation_plan(extra_node: &str, extra_link: &str) -> String {
    format!(
        r#"{{
  "schema": "redes.plan/1",
  "proyecto": {{ "nombre": "Implantación", "crs": "EPSG:32717", "fuente_app": "Civil 3D" }},
  "objetos": [
    {{ "tipo": "nodo", "codigo": "SD-001", "familia": "agua.sedimentador", "e": 757062.0,
      "n": 9779030.0, "cota": 3021.40, "cota_terreno": 3024.10, "cota_tapa": 3024.40,
      "datos": {{
        "cota_implantacion": {{ "valor": 3024.10, "unidad": "m", "fuente": "Civil 3D (planta-ptap.dwg, plataforma P-2)" }},
        "talud_corte": {{ "valor": 1.0, "unidad": "H/V", "fuente": "Civil 3D (planta-ptap.dwg, grading)" }}{extra_node}
      }} }},
    {{ "tipo": "nodo", "codigo": "PZ-1", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
      "e": 757090.0, "n": 9779030.0, "cota": 3020.0, "cota_terreno": 3022.0 }},
    {{ "tipo": "arco", "codigo": "CL-1", "familia": "saneamiento.tuberia",
      "subtipo": "colector_sanitario", "desde": "SD-001", "hasta": "PZ-1", "diametro_mm": 200,
      "cota_solera_inicio": 3021.40, "cota_solera_fin": 3020.0,
      "datos": {{ "caudal": {{ "valor": 2.0, "unidad": "l/s", "fuente": "memoria" }}{extra_link} }} }}
  ]
}}"#
    )
}

type Imported = (Project, redes_core::ingest::ImportReport);

fn import_implantation(text: &str) -> Result<Imported, redes_core::api::RedesError> {
    let mut p = Project::new("Implantación", "EPSG:32717");
    let rep = redes_core::ingest::import_plan_text(
        &mut p,
        &redes_core::sources::FuentesMemoria::new(),
        text,
        std::path::Path::new("implantacion.json"),
        &redes_core::ingest::SourceCrs::default(),
    )?;
    Ok((p, rep))
}

#[test]
fn the_implantation_level_is_kept_with_its_source_and_survives_the_dxf_round_trip() {
    let (p, _) = import_implantation(&implantation_plan("", "")).expect("the plan imports");
    let sd = p.node_by_code("SD-001").unwrap();
    let level = &sd.datos["cota_implantacion"];
    assert_eq!((level.valor, level.unidad.as_str()), (3024.10, "m"));
    assert_eq!(level.fuente, "Civil 3D (planta-ptap.dwg, plataforma P-2)");
    assert_eq!(sd.datos["talud_corte"].unidad, "H/V");
    let rows = redes_core::api::inspector::imported_data(&sd.datos);
    let row = rows.iter().find(|r| r.key == "cota_implantacion").unwrap();
    assert_eq!(row.value_text(), "3024.100 m");
    assert_eq!(
        row.source.as_deref(),
        Some("Civil 3D (planta-ptap.dwg, plataforma P-2)")
    );

    let (dxf, _) = redes_core::export::dxf_text(
        &p,
        &redes_core::export::ExportScope::default(),
        &redes_core::export::DxfExtras::default(),
    );
    let mut back = Project::new("Implantación", "EPSG:32717");
    redes_core::ingest::import_dxf_text(
        &mut back,
        &dxf,
        std::path::Path::new("implantacion.dxf"),
        &redes_core::ingest::SourceCrs::default(),
    )
    .expect("the DXF comes back");
    assert_eq!(back.node_by_code("SD-001").unwrap().datos, sd.datos);
    let diff = redes_core::diff::comparar(&p, &back, &redes_core::diff::Opciones::default())
        .expect("the same CRS");
    assert_eq!(diff.cambios_de_diseno(), 0, "{diff:?}");
}

/// D145: an integer attribute such as `etapa` comes back from the DXF as an integer; read as
/// `3.0` it dropped out of the IFC stages, which only take an integer or a text.
#[test]
fn an_integer_attribute_survives_the_dxf_round_trip_as_an_integer() {
    use redes_core::families::Value;
    let plan = implantation_plan("", "").replace(
        r#""cota_tapa": 3024.40,"#,
        r#""cota_tapa": 3024.40, "attrs": { "etapa": 3, "factor": 2.5 },"#,
    );
    let (p, _) = import_implantation(&plan).expect("the plan imports");
    let sd = p.node_by_code("SD-001").unwrap();
    assert_eq!(sd.attrs["etapa"], Value::Int(3));

    let (dxf, _) = redes_core::export::dxf_text(
        &p,
        &redes_core::export::ExportScope::default(),
        &redes_core::export::DxfExtras::default(),
    );
    let mut back = Project::new("Implantación", "EPSG:32717");
    redes_core::ingest::import_dxf_text(
        &mut back,
        &dxf,
        std::path::Path::new("implantacion.dxf"),
        &redes_core::ingest::SourceCrs::default(),
    )
    .expect("the DXF comes back");
    let returned = &back.node_by_code("SD-001").unwrap().attrs;
    assert_eq!(returned["etapa"], Value::Int(3));
    assert_eq!(returned["factor"], Value::Num(2.5));
}

#[test]
fn an_implantation_key_in_feet_or_a_zero_slope_is_refused_naming_object_and_key() {
    let feet = implantation_plan("", "").replace(
        r#""valor": 3024.10, "unidad": "m""#,
        r#""valor": 3024.10, "unidad": "ft""#,
    );
    let zero_slope = implantation_plan(
        r#", "talud_relleno": { "valor": 0.0, "unidad": "H/V", "fuente": "x" }"#,
        "",
    );
    let negative_margin = implantation_plan(
        r#", "margen_implantacion": { "valor": -1.0, "unidad": "m", "fuente": "x" }"#,
        "",
    );
    for (plan, key) in [
        (feet, "datos.cota_implantacion"),
        (zero_slope, "datos.talud_relleno"),
        (negative_margin, "datos.margen_implantacion"),
    ] {
        let err = import_implantation(&plan).map(|_| ()).expect_err("refused");
        assert_eq!(err.code(), redes_core::api::ErrorCode::FormatField, "{err}");
        let text = err.to_string();
        assert!(text.contains("nodo SD-001") && text.contains(key), "{text}");
    }
}

#[test]
fn implantation_keys_on_a_link_are_dropped_with_a_warning() {
    let extra = r#", "cota_implantacion": { "valor": 3021.0, "unidad": "m", "fuente": "x" }"#;
    let (p, rep) = import_implantation(&implantation_plan("", extra)).expect("the plan imports");
    let link = p.link_by_code("CL-1").unwrap();
    assert!(!link.datos.contains_key("cota_implantacion"));
    assert!(link.datos.contains_key("caudal"));
    assert!(
        rep.avisos
            .iter()
            .any(|a| a.contains("tramo CL-1") && a.contains("datos.cota_implantacion")),
        "{:?}",
        rep.avisos
    );
}

/// Audit DAT-03: a non-finite number in an own DXF (`factor=inf`, a vertex `NaN`) never enters the
/// project, where a later deletion would carry it, out of sight, to the save.
#[test]
fn a_non_finite_number_in_an_own_dxf_does_not_enter_the_project() {
    use redes_core::families::Value;
    let plan = implantation_plan("", "").replace(
        r#""cota_tapa": 3024.40,"#,
        r#""cota_tapa": 3024.40, "attrs": { "factor": 2.5 },"#,
    );
    let (p, _) = import_implantation(&plan).expect("the plan imports");
    let (dxf, _) = redes_core::export::dxf_text(
        &p,
        &redes_core::export::ExportScope::default(),
        &redes_core::export::DxfExtras::default(),
    );
    assert!(
        dxf.contains("factor=2.5"),
        "the attribute travels as clave=valor"
    );
    let hostile = dxf.replace("factor=2.5", "factor=inf");
    let mut back = Project::new("Implantación", "EPSG:32717");
    redes_core::ingest::import_dxf_text(
        &mut back,
        &hostile,
        std::path::Path::new("implantacion.dxf"),
        &redes_core::ingest::SourceCrs::default(),
    )
    .expect("the DXF comes back");
    let returned = &back.node_by_code("SD-001").unwrap().attrs;
    assert_eq!(
        returned["factor"],
        Value::Text("inf".to_string()),
        "read as the text it is"
    );
    let storage = redes_core::api::MemoryStorage::new();
    redes_core::api::guardar_en(&storage, &back, std::path::Path::new("p.redes"))
        .expect("nothing non-finite came in: the project saves");
}
