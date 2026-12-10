use super::*;
use crate::base::{DeliveryFormat, Fingerprint, ImportedFile, ReglasValidacion, SourceCrs};
use crate::geom::P3;
use crate::sources::FuentesMemoria;

fn project() -> (Project, String, String) {
    let p = crate::demo::project().unwrap();
    let node = p.nodes.iter().find(|n| !n.deleted).unwrap().code.clone();
    let link = p.links.iter().find(|l| !l.deleted).unwrap().code.clone();
    (p, node, link)
}

fn observe(code: &str, text: &str) -> Comando {
    Comando::Observar {
        codigo: code.into(),
        texto: text.into(),
        ubicacion: None,
    }
}

/// Everything a refused command must leave as it was: the saved document, revision and journal
/// included.
fn snapshot(p: &Project) -> String {
    serde_json::to_string(p).unwrap()
}

/// Every review command with arguments the project refuses, and every command that reads files
/// applied without them.
fn invalid_commands(node: &str, link: &str) -> Vec<Comando> {
    let file = ImportedFile::at("plan.json");
    vec![
        observe(node, "   "),
        observe("NO-EXISTE", "texto"),
        Comando::CerrarObservacion {
            codigo: node.into(),
            id: 9,
            texto: None,
        },
        Comando::CerrarObservacion {
            codigo: "NO-EXISTE".into(),
            id: 1,
            texto: None,
        },
        Comando::AprobarObjeto {
            codigo: "NO-EXISTE".into(),
            cerrar_todas: None,
        },
        // The link carries an open remark in `with_open_remark`.
        Comando::AprobarObjeto {
            codigo: link.into(),
            cerrar_todas: Some("  ".into()),
        },
        Comando::ReabrirObjeto {
            codigo: link.into(),
        },
        Comando::ReabrirObjeto {
            codigo: "NO-EXISTE".into(),
        },
        Comando::AprobarProyecto,
        // An import applied without its sources reads nothing and changes nothing.
        import_plan(file.clone()),
        Comando::ImportarDxf {
            archivo: file.clone(),
            crs: SourceCrs::default(),
        },
        import_survey(file.clone()),
        Comando::ImportarCatalogo {
            archivo: file.clone(),
            red: "agua".into(),
            zona: None,
            tramos: Vec::new(),
        },
        import_photo(file.clone()),
        reimport(file),
        Comando::ElegirSuperficieReferencia {
            nombre: "NO-EXISTE".into(),
        },
        Comando::QuitarSuperficie {
            nombre: "NO-EXISTE".into(),
        },
        Comando::GuardarReglasValidacion {
            reglas: ReglasValidacion {
                profundidad_max_pozo_m: -1.0,
                ..ReglasValidacion::default()
            },
        },
        Comando::AsignarModelo {
            modelo: Some("pozo".into()),
            codigos: vec![node.into()],
            familia: None,
            subtipo: None,
            biblioteca: "biblioteca.json".into(),
        },
        Comando::AsignarPiezasHorneadas {
            receta: "pozo.receta.json".into(),
            biblioteca: "biblioteca.json".into(),
        },
    ]
}

fn with_open_remark() -> (Project, String, String) {
    let (mut p, node, link) = project();
    aplicar(&mut p, observe(&link, "revisar pendiente")).unwrap();
    (p, node, link)
}

#[test]
fn an_invalid_command_changes_neither_the_revision_nor_the_journal() {
    let (p, node, link) = with_open_remark();
    for comando in invalid_commands(&node, &link) {
        let mut q = p.clone();
        let err = aplicar(&mut q, comando.clone()).unwrap_err();
        assert_eq!(q.revision, p.revision, "{comando:?}: {err}");
        assert_eq!(q.journal, p.journal, "{comando:?}");
        assert_eq!(
            snapshot(&q),
            snapshot(&p),
            "{comando:?} touched the project"
        );
    }
}

#[test]
fn each_refusal_carries_the_code_of_its_cause() {
    let (mut p, node, link) = with_open_remark();
    let code = |p: &mut Project, c: Comando| aplicar(p, c).unwrap_err().code();
    assert_eq!(code(&mut p, observe(&node, " ")), ErrorCode::ArgMissing);
    assert_eq!(code(&mut p, observe("NO", "x")), ErrorCode::StateNotFound);
    assert_eq!(
        code(
            &mut p,
            Comando::ReabrirObjeto {
                codigo: link.clone()
            }
        ),
        ErrorCode::StateOpenRemarks
    );
    assert_eq!(
        code(&mut p, Comando::AprobarProyecto),
        ErrorCode::StatePending
    );
    assert_eq!(
        code(
            &mut p,
            Comando::QuitarSuperficie {
                nombre: "NO-EXISTE".into(),
            }
        ),
        ErrorCode::SurfaceMissing
    );
    assert_eq!(
        code(
            &mut p,
            Comando::GuardarReglasValidacion {
                reglas: ReglasValidacion {
                    longitud_tolerancia_m: f64::NAN,
                    ..ReglasValidacion::default()
                },
            }
        ),
        ErrorCode::ArgInvalid
    );
    let without_library = aplicar(
        &mut p,
        Comando::AsignarModelo {
            modelo: Some("pozo".into()),
            codigos: vec![node.clone()],
            familia: None,
            subtipo: None,
            biblioteca: "biblioteca.json".into(),
        },
    )
    .unwrap_err();
    assert_eq!(
        without_library.code(),
        ErrorCode::Internal,
        "a model without sources: {without_library}"
    );
    let e = aplicar(
        &mut p,
        Comando::AsignarPiezasHorneadas {
            receta: "x.receta.json".into(),
            biblioteca: "biblioteca.json".into(),
        },
    )
    .unwrap_err();
    assert_eq!(e.code(), ErrorCode::Internal, "{e}");
    let e = aplicar(&mut p, import_plan(ImportedFile::at("plan.json"))).unwrap_err();
    assert_eq!(
        e.code(),
        ErrorCode::Internal,
        "an import without sources: {e}"
    );
}

#[test]
fn a_valid_command_writes_one_entry_with_the_full_command() {
    let (mut p, node, _) = project();
    let rev = p.revision;
    let entries = p.journal.len();
    let comando = Comando::Observar {
        codigo: node.to_lowercase(),
        texto: "Tapa desplazada".into(),
        ubicacion: Some(P3::new(1.0, 2.0, 3.0)),
    };
    let efecto = aplicar(&mut p, comando).unwrap();
    assert_eq!(p.revision, rev + 1);
    assert_eq!(p.journal.len(), entries + 1);
    assert_eq!(
        p.journal.last().unwrap().command,
        Comando::Observar {
            codigo: node.clone(),
            texto: "Tapa desplazada".into(),
            ubicacion: Some(P3::new(1.0, 2.0, 3.0)),
        }
    );
    assert_eq!(
        serde_json::to_value(&efecto).unwrap(),
        serde_json::to_value(Efecto {
            revision: rev + 1,
            codigos: vec![node],
            observacion: Some(1),
            estado_objeto: Some(EstadoObjeto::Observado),
            ..Efecto::default()
        })
        .unwrap()
    );
}

#[test]
fn the_effect_names_the_object_the_remark_and_the_state() {
    let (mut p, node, link) = project();
    aplicar(&mut p, observe(&node, "a")).unwrap();
    aplicar(&mut p, observe(&node, "b")).unwrap();
    let closed = aplicar(
        &mut p,
        Comando::CerrarObservacion {
            codigo: node.clone(),
            id: 2,
            texto: Some("hecho".into()),
        },
    )
    .unwrap();
    assert_eq!(closed.observacion, Some(2));
    assert_eq!(closed.estado_objeto, Some(EstadoObjeto::Observado));
    let approved = aplicar(
        &mut p,
        Comando::AprobarObjeto {
            codigo: node.clone(),
            cerrar_todas: Some("todo".into()),
        },
    )
    .unwrap();
    assert_eq!(approved.cerradas, vec![1]);
    assert_eq!(approved.estado_objeto, Some(EstadoObjeto::Aprobado));
    let reopened = aplicar(
        &mut p,
        Comando::ReabrirObjeto {
            codigo: link.to_lowercase(),
        },
    )
    .unwrap();
    assert_eq!(reopened.codigos, vec![link]);
    assert_eq!(reopened.estado_objeto, Some(EstadoObjeto::Pendiente));
    assert_eq!(reopened.revision, p.revision);
    let json = serde_json::to_value(&approved).unwrap();
    assert_eq!(json["estado_objeto"], "aprobado");
    assert!(json.get("avisos").is_none() && json.get("observacion").is_none());
}

#[test]
fn approving_the_project_goes_through_the_channel() {
    let (mut p, _, _) = project();
    let codes: Vec<String> = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.code.clone())
        .chain(
            p.links
                .iter()
                .filter(|l| !l.deleted)
                .map(|l| l.code.clone()),
        )
        .collect();
    for codigo in codes {
        aplicar(
            &mut p,
            Comando::AprobarObjeto {
                codigo,
                cerrar_todas: Some("revisado".into()),
            },
        )
        .unwrap();
    }
    let efecto = aplicar(&mut p, Comando::AprobarProyecto).unwrap();
    assert_eq!(efecto.estado_proyecto, Some(EstadoProyecto::Aprobado));
    assert_eq!(p.estado, EstadoProyecto::Aprobado);
    assert_eq!(efecto.revision, p.revision);
}

#[test]
fn the_saved_journal_reads_back_as_commands() {
    let (mut p, node, link) = project();
    let applied = vec![
        Comando::Observar {
            codigo: node.clone(),
            texto: "Falta escalera".into(),
            ubicacion: Some(P3::new(758010.0, 9797010.0, 2499.5)),
        },
        Comando::CerrarObservacion {
            codigo: node.clone(),
            id: 1,
            texto: Some("Corregido en Civil 3D".into()),
        },
        Comando::AprobarObjeto {
            codigo: link,
            cerrar_todas: None,
        },
    ];
    for c in &applied {
        aplicar(&mut p, c.clone()).unwrap();
    }
    let dir = crate::scratch::scratch_dir("sesion");
    let path = dir.join("journal.redes");
    crate::project_io::save(&p, &path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"redes.project/10\""));
    assert!(text.contains("\"op\": \"cerrar_observacion\""), "{text}");
    let back = crate::project_io::load(&path).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let read: Vec<Comando> = back.journal.iter().map(|e| e.command.clone()).collect();
    assert_eq!(read[read.len() - applied.len()..], applied[..]);
}

#[test]
fn a_session_with_history_undoes_and_redoes_what_it_applied() {
    let (p, node, _) = project();
    let original = snapshot(&p);
    let mut s = Sesion::con_historial(Arc::new(p), History::default());
    assert!(!s.deshacer() && !s.rehacer(), "nothing to undo yet");
    s.aplicar(observe(&node, "a")).unwrap();
    let observed = snapshot(s.proyecto());
    assert_eq!(s.historial().unwrap().undo_steps(), 1);
    assert!(s.deshacer());
    assert_eq!(snapshot(s.proyecto()), original);
    assert!(!s.deshacer());
    assert!(s.rehacer());
    assert_eq!(snapshot(s.proyecto()), observed);
    assert!(!s.rehacer());
}

#[test]
fn a_refused_command_leaves_the_session_project_and_history_as_they_were() {
    let (p, node, _) = project();
    let mut s = Sesion::con_historial(Arc::new(p), History::default());
    s.aplicar(observe(&node, "a")).unwrap();
    let shared = s.compartido();
    let before = snapshot(s.proyecto());
    let err = s.aplicar(observe(&node, "")).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ArgMissing);
    assert!(
        Arc::ptr_eq(&shared, &s.compartido()),
        "the views keep the same project"
    );
    assert_eq!(snapshot(s.proyecto()), before);
    assert_eq!(s.historial().unwrap().undo_steps(), 1);
    assert!(s.deshacer());
    assert!(s.proyecto().observaciones_de(&node).unwrap().is_empty());
}

#[test]
fn a_short_session_changes_its_own_project_in_place_and_never_a_shared_copy() {
    let (p, node, _) = project();
    let mut s = Sesion::nueva(p);
    assert!(s.historial().is_none());
    let own = Arc::as_ptr(&s.compartido());
    s.aplicar(observe(&node, "a")).unwrap();
    assert_eq!(Arc::as_ptr(&s.compartido()), own, "no copy when unshared");
    let held = s.compartido();
    s.aplicar(observe(&node, "b")).unwrap();
    assert_eq!(held.observaciones_de(&node).unwrap().len(), 1);
    assert!(
        !s.deshacer() && !s.rehacer(),
        "no history in a short session"
    );
    let p = s.en_proyecto();
    assert_eq!(p.observaciones_de(&node).unwrap().len(), 2);
}

/// The demo with a second surface, «proyectada», beside its reference.
fn two_surfaces() -> (Project, String) {
    let (mut p, _, _) = project();
    let reference = p.terrain.as_ref().unwrap().name.clone();
    let mut proposed = p.terrain.clone().unwrap();
    proposed.name = "proyectada".into();
    proposed.points.truncate(proposed.points.len() / 2);
    p.other_surfaces.push(proposed);
    (p, reference)
}

fn surface_layout(p: &Project) -> Vec<(String, bool, usize)> {
    p.surfaces()
        .map(|(t, reference)| (t.name.clone(), reference, t.points.len()))
        .collect()
}

#[test]
fn choosing_the_reference_surface_and_undoing_gives_it_back() {
    let (p, reference) = two_surfaces();
    let before = (snapshot(&p), surface_layout(&p));
    let mut s = Sesion::con_historial(Arc::new(p), History::default());
    let efecto = s
        .aplicar(Comando::ElegirSuperficieReferencia {
            nombre: "proyectada".into(),
        })
        .unwrap();
    assert_eq!(s.proyecto().reference_surface_name(), Some("proyectada"));
    assert_eq!(efecto.revision, s.proyecto().revision);
    assert_eq!(
        s.proyecto().journal.last().unwrap().command,
        Comando::ElegirSuperficieReferencia {
            nombre: "proyectada".into()
        }
    );
    let chosen = (snapshot(s.proyecto()), surface_layout(s.proyecto()));
    assert!(s.deshacer());
    assert_eq!(
        s.proyecto().reference_surface_name(),
        Some(reference.as_str())
    );
    assert_eq!(
        (snapshot(s.proyecto()), surface_layout(s.proyecto())),
        before
    );
    assert!(s.rehacer());
    assert_eq!(
        (snapshot(s.proyecto()), surface_layout(s.proyecto())),
        chosen
    );
}

#[test]
fn a_removed_surface_comes_back_whole_on_undo() {
    let (p, reference) = two_surfaces();
    let before = (snapshot(&p), surface_layout(&p));
    let mut s = Sesion::con_historial(Arc::new(p), History::default());
    s.aplicar(Comando::QuitarSuperficie {
        nombre: reference.clone(),
    })
    .unwrap();
    assert_eq!(
        s.proyecto().reference_surface_name(),
        Some("proyectada"),
        "the one left becomes the reference"
    );
    assert!(
        s.historial().unwrap().estimated_bytes() > 0,
        "the step keeps the removed points"
    );
    let removed = (snapshot(s.proyecto()), surface_layout(s.proyecto()));
    assert!(s.deshacer());
    assert_eq!(
        (snapshot(s.proyecto()), surface_layout(s.proyecto())),
        before
    );
    assert!(s.rehacer());
    assert_eq!(
        (snapshot(s.proyecto()), surface_layout(s.proyecto())),
        removed
    );
}

#[test]
fn the_terrain_look_and_the_rules_are_commands_that_undo() {
    let (p, _, _) = project();
    let original = snapshot(&p);
    let mut s = Sesion::con_historial(Arc::new(p), History::default());
    let asked = crate::base::TerrainLook {
        light_altitude_deg: 200.0,
        ramp: crate::base::Ramp::Greys,
        ..Default::default()
    };
    s.aplicar(Comando::AspectoTerreno { aspecto: asked })
        .unwrap();
    let kept = s.proyecto().terrain_look.unwrap();
    assert_eq!(
        kept,
        asked.sanitised(),
        "the look is kept within its ranges"
    );
    assert_eq!(
        s.proyecto().journal.last().unwrap().command,
        Comando::AspectoTerreno { aspecto: kept },
        "the journal keeps what the project kept"
    );
    let reglas = ReglasValidacion {
        profundidad_max_pozo_m: 4.5,
        ..ReglasValidacion::default()
    };
    s.aplicar(Comando::GuardarReglasValidacion {
        reglas: reglas.clone(),
    })
    .unwrap();
    assert_eq!(s.proyecto().reglas_validacion, Some(reglas));
    assert!(s.deshacer());
    assert_eq!(s.proyecto().reglas_validacion, None);
    assert_eq!(s.proyecto().terrain_look, Some(kept));
    assert!(s.deshacer());
    assert_eq!(snapshot(s.proyecto()), original);
    assert!(s.rehacer() && s.rehacer());
    assert_eq!(s.proyecto().terrain_look, Some(kept));
    assert!(s.proyecto().reglas_validacion.is_some());
}

// ---------------------------------------------------------------------------------------------
// Imports through the channel (F15-14d): the files come from memory, never from the disk.

const PLAN: &str = include_str!("../../tests/fixtures/plan.json");
const SURVEY: &str = include_str!("../../tests/fixtures/topografia_quebrada.topografia.json");
const PVC: &str =
    include_str!("../../../../demo/catalogos/pvc-plastigama-presion-ec.catalogo.json");

fn import_plan(archivo: ImportedFile) -> Comando {
    Comando::ImportarPlan {
        archivo,
        crs: SourceCrs::default(),
        sin_terrazas: false,
    }
}

fn import_survey(archivo: ImportedFile) -> Comando {
    Comando::ImportarTopografia {
        archivo,
        superficie: None,
        agregar: false,
        sin_terrazas: false,
        crs: SourceCrs::default(),
        nube: Default::default(),
        calidad: Default::default(),
    }
}

fn import_photo(archivo: ImportedFile) -> Comando {
    Comando::ImportarOrtofoto {
        archivo,
        world: None,
        crs: SourceCrs {
            crs: Some("EPSG:32717".into()),
            ..SourceCrs::default()
        },
        nota: None,
    }
}

fn reimport(archivo: ImportedFile) -> Comando {
    Comando::Reimportar {
        archivo,
        formato: DeliveryFormat::Plan,
        aceptar_bajas: false,
        tolerancia_pos: 0.01,
        tolerancia_cota: 0.01,
        crs: SourceCrs::default(),
        sin_terrazas: false,
    }
}

fn png_bytes() -> Vec<u8> {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([90, 120, 60, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

/// The DXF Redes writes of the fixture plan, built in memory: two tests call this at once, and a
/// shared file on the disk was replaced under the other's read (F18-02b).
fn dxf_bytes() -> Vec<u8> {
    let mut p = Project::new("dxf", "EPSG:32717");
    let plan = FuentesMemoria::new().con("plan.json", PLAN);
    aplicar_con(&mut p, import_plan(ImportedFile::at("plan.json")), &plan).unwrap();
    let (text, _) = crate::export::dxf_text(&p, &Default::default(), &Default::default());
    text.into_bytes()
}

/// Every kind of import: the project it goes into, its command, and the file it reads.
fn every_import() -> Vec<(Project, Comando, &'static str, Vec<u8>)> {
    let empty = || Project::new("memoria", "EPSG:32717");
    let with_plan = || {
        let mut p = empty();
        let plan = FuentesMemoria::new().con("base/plan.json", PLAN);
        aplicar_con(
            &mut p,
            import_plan(ImportedFile::at("base/plan.json")),
            &plan,
        )
        .unwrap();
        p
    };
    vec![
        (
            empty(),
            import_plan(ImportedFile::at("e/plan.json")),
            "e/plan.json",
            PLAN.into(),
        ),
        (
            empty(),
            Comando::ImportarDxf {
                archivo: ImportedFile::at("e/red.dxf"),
                crs: SourceCrs::default(),
            },
            "e/red.dxf",
            dxf_bytes(),
        ),
        (
            empty(),
            import_survey(ImportedFile::at("e/t.json")),
            "e/t.json",
            SURVEY.into(),
        ),
        (
            crate::demo::project().unwrap(),
            Comando::ImportarCatalogo {
                archivo: ImportedFile::at("e/pvc.json"),
                red: "agua".into(),
                zona: None,
                tramos: Vec::new(),
            },
            "e/pvc.json",
            PVC.into(),
        ),
        (
            empty(),
            import_photo(ImportedFile::at("e/foto.png")),
            "e/foto.png",
            png_bytes(),
        ),
        (
            with_plan(),
            reimport(ImportedFile::at("e/plan2.json")),
            "e/plan2.json",
            PLAN.into(),
        ),
    ]
}

/// The orthophoto's world file sits beside it in memory too.
fn sources_with(path: &str, bytes: Vec<u8>) -> FuentesMemoria {
    FuentesMemoria::new()
        .con(path, bytes)
        .con("e/foto.pgw", "1\n0\n0\n-1\n500000.5\n9800000.5\n")
}

#[test]
fn every_import_reads_from_memory_and_journals_the_fingerprint_of_its_bytes() {
    for (mut p, comando, path, bytes) in every_import() {
        let op = comando.op();
        let fuentes = sources_with(path, bytes.clone());
        let rev = p.revision;
        let entries = p.journal.len();
        let efecto =
            aplicar_con(&mut p, comando.clone(), &fuentes).unwrap_or_else(|e| panic!("{op}: {e}"));
        assert_eq!(p.revision, rev + 1, "{op}: one revision");
        assert_eq!(p.journal.len(), entries + 1, "{op}: one entry");
        assert_eq!(efecto.revision, p.revision, "{op}");
        let mut expected = comando;
        let file = expected.imported_file_mut().unwrap();
        file.fingerprint = Some(Fingerprint::of(&bytes));
        file.path = path.trim_start_matches("e/").into();
        let cited = file.clone();
        assert_eq!(p.journal.last().unwrap().command, expected, "{op}");
        assert_eq!(
            efecto.archivo,
            Some(cited),
            "{op}: the file name, not its folder (D86)"
        );
        assert!(
            efecto.informe.is_some() && efecto.importacion.is_some(),
            "{op}"
        );
    }
}

/// The journal keeps the names of the photo and of its world file, not the folders they were
/// read from (D86).
#[test]
fn the_journal_keeps_the_world_files_name_without_its_folder() {
    let mut p = Project::new("memoria", "EPSG:32717");
    let fuentes = FuentesMemoria::new()
        .con("C:\\entregas\\foto.png", png_bytes())
        .con(
            "C:\\georref\\foto.pgw",
            "1\n0\n0\n-1\n500000.5\n9800000.5\n",
        );
    let mut comando = import_photo(ImportedFile::at("C:\\entregas\\foto.png"));
    if let Comando::ImportarOrtofoto { world, .. } = &mut comando {
        *world = Some("C:\\georref\\foto.pgw".into());
    }
    aplicar_con(&mut p, comando, &fuentes).unwrap();
    let Comando::ImportarOrtofoto { archivo, world, .. } = &p.journal.last().unwrap().command
    else {
        panic!("not the photo's entry");
    };
    assert_eq!(archivo.path, "foto.png");
    assert_eq!(world.as_deref(), Some("foto.pgw"));
}

#[test]
fn the_effect_counts_what_came_in() {
    let mut p = Project::new("memoria", "EPSG:32717");
    let fuentes = FuentesMemoria::new().con("plan.json", PLAN);
    let efecto = aplicar_con(&mut p, import_plan(ImportedFile::at("plan.json")), &fuentes).unwrap();
    let counted = efecto.importacion.unwrap();
    assert_eq!(counted.nodos, p.nodes.iter().filter(|n| !n.deleted).count());
    assert_eq!(counted.arcos, p.links.iter().filter(|l| !l.deleted).count());
    assert!(counted.nodos > 0 && counted.arcos > 0);
    let again = aplicar_con(&mut p, reimport(ImportedFile::at("plan.json")), &fuentes).unwrap();
    let counted = again.importacion.clone().unwrap();
    assert_eq!(
        (counted.altas, counted.bajas, counted.reiniciados),
        (0, 0, 0)
    );
    assert!(counted.nodos > 0);
    let json = serde_json::to_value(&again).unwrap();
    assert!(
        json.get("informe").is_none(),
        "the report stays out of the effect's JSON"
    );
    assert_eq!(json["archivo"]["huella"]["bytes"], PLAN.len());
}

#[test]
fn a_failed_import_leaves_the_project_as_it_was() {
    for (p, comando, path, _) in every_import() {
        let op = comando.op();
        for broken in [b"{".to_vec(), b"no es una entrega".to_vec(), Vec::new()] {
            let mut q = p.clone();
            let fuentes = sources_with(path, broken);
            let err = aplicar_con(&mut q, comando.clone(), &fuentes);
            assert!(err.is_err(), "{op} took a broken file");
            assert_eq!(snapshot(&q), snapshot(&p), "{op} touched the project");
            assert_eq!(q.revision, p.revision, "{op}");
        }
        let mut q = p.clone();
        let missing = aplicar_con(&mut q, comando.clone(), &FuentesMemoria::new()).unwrap_err();
        assert_eq!(missing.code(), ErrorCode::IoNotFound, "{op}: {missing}");
        assert_eq!(snapshot(&q), snapshot(&p), "{op} touched the project");
    }
}

#[test]
fn a_plan_naming_a_catalogue_reads_it_from_the_same_sources() {
    let mut plan: serde_json::Value = serde_json::from_str(PLAN).unwrap();
    let link = plan["objetos"]
        .as_array()
        .unwrap()
        .iter()
        .position(|o| o["tipo"] == "arco")
        .unwrap();
    plan["objetos"][link]["catalogo"] = "pvc.json".into();
    let text = plan.to_string();
    let without = FuentesMemoria::new().con("e/plan.json", text.clone());
    let mut p = Project::new("memoria", "EPSG:32717");
    let err = aplicar_con(
        &mut p,
        import_plan(ImportedFile::at("e/plan.json")),
        &without,
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::IoNotFound, "{err}");
    assert!(p.journal.is_empty() && p.is_empty());
    // With the catalogue beside the plan in memory it is read: whatever the catalogue says of
    // that link, the file is no longer missing.
    let with = without.con("e/pvc.json", PVC);
    let read = aplicar_con(&mut p, import_plan(ImportedFile::at("e/plan.json")), &with);
    assert!(
        read.as_ref()
            .err()
            .is_none_or(|e| e.code() != ErrorCode::IoNotFound),
        "{read:?}"
    );
}

#[test]
fn an_import_in_a_session_with_history_is_undone_like_any_command() {
    let mut s = Sesion::con_historial(
        Arc::new(Project::new("memoria", "EPSG:32717")),
        History::default(),
    );
    let fuentes = FuentesMemoria::new().con("plan.json", PLAN);
    s.aplicar_con(import_plan(ImportedFile::at("plan.json")), &fuentes)
        .unwrap();
    assert!(s.proyecto().count() > 0);
    assert!(s.deshacer());
    assert_eq!(s.proyecto().count(), 0);
    assert!(s.rehacer());
    assert!(s.proyecto().count() > 0);
}

#[test]
fn a_catalogue_goes_to_a_zone_or_to_some_links_never_both() {
    let mut p = crate::demo::project().unwrap();
    let before = snapshot(&p);
    let fuentes = FuentesMemoria::new().con("pvc.json", PVC);
    let both = Comando::ImportarCatalogo {
        archivo: ImportedFile::at("pvc.json"),
        red: "agua".into(),
        zona: Some("Norte".into()),
        tramos: vec!["T-1".into()],
    };
    let err = aplicar_con(&mut p, both, &fuentes).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ArgInvalid, "{err}");
    let unknown = Comando::ImportarCatalogo {
        archivo: ImportedFile::at("pvc.json"),
        red: "riego".into(),
        zona: None,
        tramos: Vec::new(),
    };
    let err = aplicar_con(&mut p, unknown, &fuentes).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ArgInvalid, "{err}");
    assert_eq!(snapshot(&p), before);
}

#[test]
fn a_reimport_with_a_negative_or_missing_tolerance_is_refused() {
    let mut p = Project::new("memoria", "EPSG:32717");
    let plan = FuentesMemoria::new().con("plan.json", PLAN);
    aplicar_con(&mut p, import_plan(ImportedFile::at("plan.json")), &plan).unwrap();
    let before = snapshot(&p);
    for (pos, cota) in [(-0.01, 0.01), (0.01, f64::NAN)] {
        let comando = Comando::Reimportar {
            archivo: ImportedFile::at("plan.json"),
            formato: DeliveryFormat::Plan,
            aceptar_bajas: false,
            tolerancia_pos: pos,
            tolerancia_cota: cota,
            crs: SourceCrs::default(),
            sin_terrazas: false,
        };
        let err = aplicar_con(&mut p, comando, &plan).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ArgInvalid, "{err}");
    }
    assert_eq!(snapshot(&p), before);
}
