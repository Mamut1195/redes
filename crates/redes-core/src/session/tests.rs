use super::*;
use crate::base::{ImportedFile, ReglasValidacion};
use crate::geom::P3;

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

/// Every review command with arguments the project refuses, and every command that does not go
/// through the channel yet.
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
        Comando::ImportarPlan {
            archivo: file.clone(),
        },
        Comando::ImportarDxf {
            archivo: file.clone(),
        },
        Comando::ImportarTopografia {
            archivo: file.clone(),
            superficie: None,
        },
        Comando::ImportarCatalogo {
            archivo: file.clone(),
            red: "agua".into(),
        },
        Comando::ImportarOrtofoto {
            archivo: file.clone(),
        },
        Comando::Reimportar {
            archivo: file,
            aceptar_bajas: false,
            tolerancia_pos: 0.01,
            tolerancia_cota: 0.01,
        },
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
        },
        Comando::AsignarPiezasHorneadas {
            receta: "pozo".into(),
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
    let not_yet = aplicar(
        &mut p,
        Comando::AsignarModelo {
            modelo: Some("pozo".into()),
            codigos: vec![node.clone()],
            familia: None,
            subtipo: None,
        },
    )
    .unwrap_err();
    assert_eq!(not_yet.code(), ErrorCode::FormatUnsupported);
    assert!(
        not_yet.message().contains("asignar_modelo") && not_yet.message().contains("F15-14e"),
        "{not_yet}"
    );
    for (comando, ticket) in [
        (
            Comando::ImportarOrtofoto {
                archivo: ImportedFile::at("x.png"),
            },
            "F15-14d",
        ),
        (
            Comando::AsignarPiezasHorneadas { receta: "x".into() },
            "F15-14e",
        ),
    ] {
        let e = aplicar(&mut p, comando).unwrap_err();
        assert!(e.message().contains(ticket), "{e}");
    }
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
        efecto,
        Efecto {
            revision: rev + 1,
            codigos: vec![node],
            observacion: Some(1),
            estado_objeto: Some(EstadoObjeto::Observado),
            ..Efecto::default()
        }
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
    let dir = std::env::temp_dir().join(format!("redes-sesion-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("journal.redes");
    crate::project_io::save(&p, &path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"redes.project/9\""));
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

#[test]
fn a_model_edit_made_outside_the_channel_still_undoes() {
    let (p, node, _) = project();
    let original = snapshot(&p);
    let mut s = Sesion::con_historial(Arc::new(p), History::default());
    let mut edited = s.proyecto().clone();
    edited.node_by_code_mut(&node).unwrap().modelo = Some("pozo".into());
    edited.commit(Comando::AsignarModelo {
        modelo: Some("pozo".into()),
        codigos: vec![node.clone()],
        familia: None,
        subtipo: None,
    });
    s.sustituir(edited);
    assert_eq!(
        s.proyecto().node_by_code(&node).unwrap().modelo.as_deref(),
        Some("pozo")
    );
    assert!(s.deshacer());
    assert_eq!(snapshot(s.proyecto()), original);
}
