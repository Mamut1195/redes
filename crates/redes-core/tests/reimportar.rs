//! Reimportar una entrega sin perder la revisión (ING-10, F13-06, D9).
//!
//! Cada prueba escribe su plan en el momento: lo que se comprueba es qué pasa con el estado y las
//! observaciones de cada objeto cuando el diseño cambia, no la ingesta en sí.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::PathBuf;

use redes_core::base::{Comando, Observacion};
use redes_core::diff::Opciones;
use redes_core::model::{EstadoObjeto, EstadoProyecto, Project};
use redes_core::reimportar::{Formato, Informe, preparar};

/// `importar reimportar` through the change channel, as the CLI runs it (F15-14d).
fn reimportar(
    p: &mut Project,
    fuentes: &dyn redes_core::api::Fuentes,
    ruta: &std::path::Path,
    formato: Formato,
    opciones: &Opciones,
    aceptar_bajas: bool,
) -> Result<Informe, redes_core::api::RedesError> {
    let comando = Comando::Reimportar {
        archivo: redes_core::api::ImportedFile::at(ruta.to_string_lossy()),
        formato,
        aceptar_bajas,
        tolerancia_pos: opciones.tolerancia_pos,
        tolerancia_cota: opciones.tolerancia_cota,
        crs: Default::default(),
        sin_terrazas: false,
    };
    match redes_core::api::aplicar_con(p, comando, fuentes)?.informe {
        Some(redes_core::api::InformeImportacion::Reimportar(informe)) => Ok(*informe),
        other => panic!("a reimport reports itself: {other:?}"),
    }
}

/// Entrega base: tres pozos y dos colectores con soleras declaradas.
fn plan(cota_cl1: f64, con_pz3: bool, fuente_caudal: &str) -> String {
    let pz3 = if con_pz3 {
        r#",
    { "tipo": "nodo", "codigo": "PZ-3", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
      "e": 758070.0, "n": 9797014.0, "cota": 2497.2, "cota_terreno": 2499.5 },
    { "tipo": "arco", "codigo": "CL-2", "familia": "saneamiento.tuberia",
      "subtipo": "colector_sanitario", "desde": "PZ-2", "hasta": "PZ-3", "diametro_mm": 200,
      "cota_solera_inicio": 2497.9, "cota_solera_fin": 2497.2 }"#
    } else {
        r#",
    { "tipo": "nodo", "codigo": "PZ-4", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
      "e": 758070.0, "n": 9797030.0, "cota": 2497.0, "cota_terreno": 2499.4 }"#
    };
    format!(
        r#"{{
  "schema": "redes.plan/1",
  "proyecto": {{ "nombre": "Reimportar", "crs": "EPSG:32717", "fuente_app": "Civil 3D" }},
  "objetos": [
    {{ "tipo": "nodo", "codigo": "PZ-1", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
      "e": 758010.0, "n": 9797010.0, "cota": 2498.4, "cota_terreno": 2500.1,
      "datos": {{ "caudal": {{ "valor": 1.5, "unidad": "l/s", "fuente": "{fuente_caudal}" }} }} }},
    {{ "tipo": "nodo", "codigo": "PZ-2", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
      "e": 758040.0, "n": 9797012.0, "cota": 2497.9, "cota_terreno": 2499.8 }},
    {{ "tipo": "arco", "codigo": "CL-1", "familia": "saneamiento.tuberia",
      "subtipo": "colector_sanitario", "desde": "PZ-1", "hasta": "PZ-2", "diametro_mm": 200,
      "cota_solera_inicio": {cota_cl1}, "cota_solera_fin": 2497.9 }}{pz3}
  ]
}}"#
    )
}

fn escribir(nombre: &str, texto: &str) -> PathBuf {
    let ruta =
        scratch_dir(&format!("reimportar-{nombre}")).join(format!("reimportar-{nombre}.json"));
    std::fs::write(&ruta, texto).unwrap();
    ruta
}

/// Proyecto importado de la entrega base con revisión en marcha:
/// PZ-1 aprobado; PZ-2 observado (#1 abierta); CL-1 aprobado con una observación cerrada;
/// CL-2 aprobado; PZ-3 pendiente.
fn revisado(nombre: &str) -> Project {
    let ruta = escribir(nombre, &plan(2498.4, true, "SWMM"));
    let mut p = Project::new("Reimportar", "EPSG:32717");
    redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &ruta)
        .expect("plan base");
    let _ = std::fs::remove_file(&ruta);
    p.aprobar_objeto("PZ-1", None).unwrap();
    p.observar("PZ-2", "Tapa fuera de la calzada", None)
        .unwrap();
    p.observar("CL-1", "Revisar la pendiente", None).unwrap();
    p.aprobar_objeto("CL-1", Some("Corregido en origen"))
        .unwrap();
    p.aprobar_objeto("CL-2", None).unwrap();
    p
}

fn revision_de(p: &Project) -> Vec<(String, EstadoObjeto, Vec<Observacion>)> {
    let nodos = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| (n.code.clone(), n.estado, n.observaciones.clone()));
    let tramos = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .map(|l| (l.code.clone(), l.estado, l.observaciones.clone()));
    let mut v: Vec<_> = nodos.chain(tramos).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

fn estado(p: &Project, codigo: &str) -> EstadoObjeto {
    p.node_by_code(codigo)
        .map(|n| n.estado)
        .or_else(|| p.link_by_code(codigo).map(|l| l.estado))
        .unwrap()
}

#[test]
fn reimportar_la_misma_entrega_conserva_toda_la_revision() {
    let mut p = revisado("misma");
    let antes = revision_de(&p);
    let rev = p.revision;
    let ruta = escribir("misma-b", &plan(2498.4, true, "SWMM"));
    let inf = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(&ruta);

    assert_eq!(
        revision_de(&p),
        antes,
        "el 100 % de la revisión se conserva"
    );
    assert!(inf.altas.is_empty() && inf.bajas.is_empty() && inf.cambiados.is_empty());
    assert!(inf.reiniciados.is_empty());
    assert_eq!(inf.sin_cambios, 5);
    assert_eq!(inf.revision_conservada, 5);
    assert_eq!(inf.observaciones_conservadas, 2);
    assert_eq!(p.revision, rev + 1, "un único commit");
    assert!(
        matches!(
            &p.journal.last().unwrap().command,
            Comando::Reimportar { archivo, aceptar_bajas: false, .. }
                if archivo.path == ruta.file_name().unwrap().to_string_lossy()
        ),
        "{:?}",
        p.journal.last()
    );
    assert_eq!(p.count(), 5);
}

#[test]
fn cambiar_la_cota_de_un_tramo_aprobado_lo_devuelve_a_pendiente_con_sus_observaciones() {
    let mut p = revisado("cota");
    let obs_cl1 = p.observaciones_de("CL-1").unwrap().to_vec();
    assert_eq!(obs_cl1.len(), 1);
    let ruta = escribir("cota-b", &plan(2498.1, true, "SWMM"));
    let inf = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(&ruta);

    assert_eq!(estado(&p, "CL-1"), EstadoObjeto::Pendiente);
    assert_eq!(p.observaciones_de("CL-1").unwrap(), obs_cl1.as_slice());
    assert_eq!(inf.reiniciados, vec!["CL-1".to_string()]);
    let c = inf.cambiados.iter().find(|c| c.codigo == "CL-1").unwrap();
    assert_eq!(c.revision, "reiniciada");
    assert_eq!(
        (c.estado_antes, c.estado_despues),
        ("aprobado", "pendiente")
    );
    assert!(
        c.cambios.iter().any(|x| x.campo == "cota_solera_inicio"),
        "{:?}",
        c.cambios
    );
    // El resto conserva su estado.
    assert_eq!(estado(&p, "PZ-1"), EstadoObjeto::Aprobado);
    assert_eq!(estado(&p, "PZ-2"), EstadoObjeto::Observado);
    assert_eq!(estado(&p, "CL-2"), EstadoObjeto::Aprobado);
    assert!(
        matches!(
            p.journal.last().unwrap().command,
            Comando::Reimportar {
                aceptar_bajas: false,
                ..
            }
        ),
        "el journal guarda el pedido; lo reiniciado va en el informe"
    );
}

#[test]
fn un_observado_cuyo_diseno_cambia_sigue_observado() {
    let mut p = revisado("observado");
    p.reabrir_objeto("CL-1").unwrap();
    p.observar("CL-1", "Cota de llegada dudosa", None).unwrap();
    let ruta = escribir("observado-b", &plan(2498.1, true, "SWMM"));
    let inf = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(estado(&p, "CL-1"), EstadoObjeto::Observado);
    assert_eq!(p.observaciones_de("CL-1").unwrap().len(), 2);
    assert!(inf.reiniciados.is_empty());
    let c = inf.cambiados.iter().find(|c| c.codigo == "CL-1").unwrap();
    assert_eq!(c.revision, "conservada");
}

#[test]
fn las_bajas_con_revision_no_se_pierden_en_silencio() {
    let mut p = revisado("bajas");
    let rev = p.revision;
    let ruta = escribir("bajas-b", &plan(2498.4, false, "SWMM"));

    // Sin aceptar: error y el proyecto intacto.
    let err = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        false,
    )
    .unwrap_err();
    assert!(
        err.to_string().starts_with("E_STATE_BAJAS_CON_REVISION:"),
        "{err}"
    );
    assert!(err.to_string().contains("CL-2"), "{err}");
    assert!(
        !err.to_string().contains("PZ-3"),
        "PZ-3 estaba pendiente y sin observaciones: {err}"
    );
    assert_eq!(p.revision, rev);
    assert!(p.link_by_code("CL-2").is_some());

    // El informe en seco las trae completas.
    let prep = preparar(
        &p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        &redes_core::ingest::SourceCrs::default(),
        false,
    )
    .unwrap();
    let bajas: Vec<&str> = prep
        .informe
        .bajas
        .iter()
        .map(|b| b.codigo.as_str())
        .collect();
    assert_eq!(bajas, vec!["PZ-3", "CL-2"]);
    let cl2 = &prep.informe.bajas[1];
    assert_eq!(cl2.estado, "aprobado");
    assert!(cl2.con_revision() && !prep.informe.bajas[0].con_revision());

    // Aceptadas: entran las altas pendientes y salen las bajas.
    let inf = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        true,
    )
    .unwrap();
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(inf.altas.len(), 1);
    assert_eq!(inf.altas[0].codigo, "PZ-4");
    assert_eq!(estado(&p, "PZ-4"), EstadoObjeto::Pendiente);
    assert!(p.link_by_code("CL-2").is_none() && p.node_by_code("PZ-3").is_none());
    assert_eq!(estado(&p, "PZ-1"), EstadoObjeto::Aprobado);
    assert!(
        matches!(
            p.journal.last().unwrap().command,
            Comando::Reimportar {
                aceptar_bajas: true,
                ..
            }
        ),
        "the journal says the removals with a review were accepted"
    );
}

#[test]
fn un_cambio_solo_de_procedencia_no_reinicia_la_aprobacion() {
    let mut p = revisado("fuente");
    let ruta = escribir("fuente-b", &plan(2498.4, true, "SWMM v2"));
    let inf = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(&ruta);
    assert_eq!(estado(&p, "PZ-1"), EstadoObjeto::Aprobado);
    let c = inf.cambiados.iter().find(|c| c.codigo == "PZ-1").unwrap();
    assert!(c.solo_procedencia, "{:?}", c.cambios);
    assert!(inf.reiniciados.is_empty());
    assert!(!inf.cambia_el_diseno());
}

#[test]
fn un_proyecto_aprobado_vuelve_a_revision_si_cambia_el_diseno() {
    let mut p = revisado("proyecto");
    p.estado = EstadoProyecto::Aprobado;
    let misma = escribir("proyecto-a", &plan(2498.4, true, "SWMM"));
    reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &misma,
        Formato::Plan,
        &Opciones::default(),
        false,
    )
    .unwrap();
    assert_eq!(
        p.estado,
        EstadoProyecto::Aprobado,
        "sin cambios sigue aprobado"
    );
    let otra = escribir("proyecto-b", &plan(2498.1, true, "SWMM"));
    let inf = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &otra,
        Formato::Plan,
        &Opciones::default(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(&misma);
    let _ = std::fs::remove_file(&otra);
    assert_eq!(p.estado, EstadoProyecto::EnRevision);
    assert_eq!(
        (inf.estado_proyecto_antes, inf.estado_proyecto_despues),
        ("aprobado", "en_revision")
    );
}

#[test]
fn la_vuelta_del_dxf_conserva_la_revision() {
    let mut p = revisado("dxf");
    let antes = revision_de(&p);
    let dxf = scratch_dir("reimportar").join("reimportar.dxf");
    redes_core::export::export_dxf(&p, &dxf).expect("dxf");
    let inf = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &dxf,
        Formato::por_extension(&dxf),
        &Opciones::default(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(&dxf);
    assert_eq!(inf.formato, "dxf");
    assert!(inf.reiniciados.is_empty(), "{:?}", inf.cambiados);
    assert_eq!(revision_de(&p), antes);
}

#[test]
fn una_entrega_ilegible_no_toca_el_proyecto() {
    let mut p = revisado("ilegible");
    let antes = revision_de(&p);
    let rev = p.revision;
    let ruta = escribir("ilegible-b", "{ no es json");
    let err = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        true,
    )
    .unwrap_err();
    let _ = std::fs::remove_file(&ruta);
    assert!(err.to_string().starts_with("E_FMT_PARSE"), "{err}");
    assert_eq!(p.revision, rev);
    assert_eq!(revision_de(&p), antes);
}

const LIBRARY: &str = "biblioteca.json";

/// `revisado` with the baked piece of the manhole recipe on its three manholes, as
/// `asignar_piezas_horneadas` leaves it (D64; `asignar_modelo` left with F25-06), and a baked
/// piece on CL-1, as `biblioteca hornear` leaves it. Also gives the piece of each manhole.
fn con_modelos(nombre: &str) -> (Project, BTreeMap<&'static str, String>) {
    use redes_core::families::Value;
    let mut p = revisado(nombre);
    // The data the recipe needs, only while it bakes: the delivery does not bring them, and a
    // reimport would see them go as a design change.
    let as_delivered: Vec<_> = p
        .nodes
        .iter()
        .map(|n| (n.attrs.clone(), n.sin_dato.clone()))
        .collect();
    for codigo in ["PZ-1", "PZ-2", "PZ-3"] {
        let n = p.node_by_code_mut(codigo).unwrap();
        n.attrs.insert("diametro_interior".into(), Value::Num(1.2));
        n.attrs.insert("espesor_pared".into(), Value::Num(0.15));
        n.attrs
            .insert("material".into(), Value::Text("hormigon".into()));
        n.sin_dato.clear();
    }
    let receta = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/blender/build_manhole.receta.json");
    let hornear = Comando::AsignarPiezasHorneadas {
        receta: receta.to_string_lossy().into_owned(),
        biblioteca: LIBRARY.into(),
    };
    let efecto =
        redes_core::api::aplicar_con(&mut p, hornear, &redes_core::sources::FuentesDisco).unwrap();
    assert_eq!(efecto.aplicados, Some(3), "the three manholes bake");
    for (n, (attrs, sin_dato)) in p.nodes.iter_mut().zip(as_delivered) {
        n.attrs = attrs;
        n.sin_dato = sin_dato;
    }
    let piezas = ["PZ-1", "PZ-2", "PZ-3"]
        .into_iter()
        .map(|c| (c, modelo(&p, c).expect("each manhole has its baked piece")))
        .collect();
    p.links
        .iter_mut()
        .find(|l| l.code == "CL-1")
        .unwrap()
        .modelo = Some("tubo-horneado".into());
    (p, piezas)
}

fn modelo(p: &Project, codigo: &str) -> Option<String> {
    p.node_by_code(codigo)
        .map(|n| n.modelo.clone())
        .or_else(|| p.link_by_code(codigo).map(|l| l.modelo.clone()))
        .unwrap()
}

#[test]
fn reimportar_conserva_el_modelo_de_biblioteca_de_lo_que_sigue() {
    let (mut p, piezas) = con_modelos("modelo");
    let ruta = escribir("modelo-b", &plan(2498.1, false, "SWMM"));
    let inf = reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        true,
    )
    .unwrap();
    let _ = std::fs::remove_file(&ruta);

    for codigo in ["PZ-1", "PZ-2"] {
        assert_eq!(
            modelo(&p, codigo).as_ref(),
            Some(&piezas[codigo]),
            "{codigo}"
        );
    }
    assert_eq!(
        modelo(&p, "CL-1").as_deref(),
        Some("tubo-horneado"),
        "a link whose design changed keeps its piece"
    );
    assert!(p.node_by_code("PZ-3").is_none(), "what leaves, leaves");
    assert_eq!(modelo(&p, "PZ-4"), None, "a new object has no model");
    assert!(
        inf.cambiados.iter().all(|c| c.codigo == "CL-1"),
        "the model is not a design change: {:?}",
        inf.cambiados
    );
}

#[test]
fn un_objeto_que_vuelve_de_otra_familia_pierde_el_modelo() {
    let (mut p, piezas) = con_modelos("modelo-familia");
    let otra = plan(2498.4, true, "SWMM").replacen(
        r#""codigo": "PZ-2", "familia": "saneamiento.pozo", "subtipo": "inspeccion""#,
        r#""codigo": "PZ-2", "familia": "agua.valvula", "subtipo": "reduccion_presion""#,
        1,
    );
    let ruta = escribir("modelo-familia-b", &otra);
    reimportar(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &ruta,
        Formato::Plan,
        &Opciones::default(),
        true,
    )
    .unwrap();
    let _ = std::fs::remove_file(&ruta);

    assert_eq!(modelo(&p, "PZ-2"), None);
    assert!(
        p.node_by_code("PZ-2")
            .unwrap()
            .datos
            .values()
            .all(|d| !d.fuente.starts_with("modelo:"))
    );
    assert_eq!(modelo(&p, "PZ-1").as_ref(), Some(&piezas["PZ-1"]));
    assert_eq!(modelo(&p, "CL-1").as_deref(), Some("tubo-horneado"));
}
