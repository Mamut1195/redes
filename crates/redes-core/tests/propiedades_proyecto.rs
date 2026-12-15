//! Properties of the change channel and of save/open (docs/fabrica/determinismo.md), through
//! `redes_core::api` only:
//!
//! - `comando-fallido-intacto`: a command `aplicar` refuses leaves the project as it was (same
//!   serialization, same revision, no journal entry); one it accepts adds one journal entry, and
//!   the session's undo gives the project back exactly, redo the same result.
//! - `guardar-abrir-identidad`: saving to a `MemoryStorage` and opening again gives the same
//!   project, with `Dato` values with and without a source and UTM coordinates in absolute `f64`;
//!   a non-finite number never reaches the storage (the NaN bug, docs/15).
//!
//! Both run `asignar_elemento` too (F25-06, CA-17), by code, by family and refused, with the
//! official layer the repository ships.
//!
//! The number of cases is small so `check` stays fast; `PROPTEST_CASES` raises it (nightly). A
//! failing case is kept in `propiedades_proyecto.proptest-regressions`, beside this file and
//! versioned, so it is replayed first on every run.

mod comun;

use std::path::Path;
use std::sync::Arc;

use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::{Config, FileFailurePersistence};
use redes_core::api::biblioteca::LibraryRoots;
use redes_core::api::terreno::TerrainLook;
use redes_core::api::{
    Clock, Comando, Dato, Efecto, ErrorCode, FuentesDisco, History, MemoryStorage, P2, P3, Project,
    RedesError, ReglasValidacion, Sesion, abrir_de, aplicar, aplicar_con, aplicar_con_bibliotecas,
    demos, guardar_en,
};

/// 2026-12-07T13:45:09Z: the journal and the remarks get a time, always the same one.
const FIXED_CLOCK: Clock = Clock::Fixed(1_796_651_109);

/// The manhole of the official layer the repository ships (`biblioteca-oficial/`), for the
/// `asignar_elemento` cases (F25-06, CA-17).
const MANHOLE: &str = "oficial/pozos/pozo-inspeccion@1.0";
const MANHOLE_FAMILY: &str = "saneamiento.pozo";

fn official_layer() -> LibraryRoots {
    LibraryRoots {
        official: Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../biblioteca-oficial")),
        company: None,
        user: None,
    }
}

/// An `asignar_elemento` for `codigos` or for `familia`, as the CLI and the app send it.
fn assign_element(elemento: &str, codigos: Vec<String>, familia: Option<&str>) -> Comando {
    Comando::AsignarElemento {
        elemento: elemento.into(),
        codigos,
        familia: familia.map(String::from),
        subtipo: None,
        huella: None,
    }
}

/// [`aplicar`], with the official layer for an element (the channel the CLI and the app use).
fn apply(p: &mut Project, command: Comando) -> Result<Efecto, RedesError> {
    match command {
        Comando::AsignarElemento { .. } => {
            aplicar_con_bibliotecas(p, command, &FuentesDisco, &official_layer())
        }
        other => aplicar(p, other),
    }
}

fn apply_in_session(session: &mut Sesion, command: Comando) -> Result<Efecto, RedesError> {
    match command {
        Comando::AsignarElemento { .. } => {
            session.aplicar_con_bibliotecas(command, &FuentesDisco, &official_layer())
        }
        other => session.aplicar(other),
    }
}

fn config(default_cases: u32) -> Config {
    let cases = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(default_cases);
    Config {
        cases,
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource(
            "proptest-regressions",
        ))),
        ..Config::default()
    }
}

/// «La Esperanza», the demo `redes proyecto demo` writes, with a fixed clock.
fn demo() -> Project {
    let mut p = demos::project().expect("the demo builds");
    p.set_clock(FIXED_CLOCK);
    p
}

// ---------------------------------------------------------------------------------------------
// comando-fallido-intacto
// ---------------------------------------------------------------------------------------------

/// An object or a surface the command names: one the project has, or one it does not.
#[derive(Clone, Debug)]
enum Target {
    Existing(Index),
    Unknown(String),
}

impl Target {
    fn resolve(&self, names: &[String]) -> String {
        match self {
            Target::Existing(i) if !names.is_empty() => i.get(names).clone(),
            Target::Existing(_) => "SIN-NOMBRES".to_string(),
            Target::Unknown(name) => name.clone(),
        }
    }
}

/// A command before it is tied to a project: the generator draws these, valid and invalid.
#[derive(Clone, Debug)]
enum Op {
    Approve {
        target: Target,
        close_all: Option<String>,
    },
    Observe {
        target: Target,
        text: String,
        at: Option<(f64, f64, f64)>,
    },
    Close {
        target: Target,
        id: u32,
        text: Option<String>,
    },
    Reopen {
        target: Target,
    },
    ApproveProject,
    ChooseSurface {
        target: Target,
    },
    RemoveSurface {
        target: Target,
    },
    DefaultRules,
    TerrainLook {
        azimuth: f64,
        altitude: f64,
    },
    /// An import of a file the channel cannot read: `aplicar` has no sources.
    ImportMissing {
        op: &'static str,
    },
    /// `asignar_elemento` of the official manhole (F25-06, CA-17).
    AssignElement {
        request: ElementRequest,
    },
}

/// The nodes an element is asked for, and requests the channel refuses.
#[derive(Clone, Debug)]
enum ElementRequest {
    /// Any object: a manhole takes it, a link or a node of another family refuses it.
    ByCode(Target),
    /// Every node of a family: the manholes take it, the valves refuse it.
    ByFamily(&'static str),
    /// Codes and a family at once.
    CodeAndFamily(Target),
    /// A reference with no version, or a version no layer has.
    Reference(&'static str),
}

impl ElementRequest {
    fn command(&self, code: impl Fn(&Target) -> String) -> Comando {
        match self {
            ElementRequest::ByCode(target) => assign_element(MANHOLE, vec![code(target)], None),
            ElementRequest::ByFamily(family) => assign_element(MANHOLE, Vec::new(), Some(family)),
            ElementRequest::CodeAndFamily(target) => {
                assign_element(MANHOLE, vec![code(target)], Some(MANHOLE_FAMILY))
            }
            ElementRequest::Reference(reference) => {
                assign_element(reference, Vec::new(), Some(MANHOLE_FAMILY))
            }
        }
    }
}

fn element_request() -> impl Strategy<Value = ElementRequest> {
    prop_oneof![
        3 => target().prop_map(ElementRequest::ByCode),
        2 => prop_oneof![Just(MANHOLE_FAMILY), Just("agua.valvula"), Just("no.existe")]
            .prop_map(ElementRequest::ByFamily),
        1 => target().prop_map(ElementRequest::CodeAndFamily),
        1 => prop_oneof![
            Just("oficial/pozos/pozo-inspeccion"),
            Just("oficial/pozos/pozo-inspeccion@9.9"),
        ]
        .prop_map(ElementRequest::Reference),
    ]
}

fn live_codes(p: &Project) -> Vec<String> {
    p.nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.code.clone())
        .chain(
            p.links
                .iter()
                .filter(|l| !l.deleted)
                .map(|l| l.code.clone()),
        )
        .collect()
}

fn surface_names(p: &Project) -> Vec<String> {
    p.surfaces().map(|(t, _)| t.name.clone()).collect()
}

impl Op {
    fn command(&self, p: &Project) -> Comando {
        let code = |t: &Target| t.resolve(&live_codes(p));
        let surface = |t: &Target| t.resolve(&surface_names(p));
        match self {
            Op::Approve { target, close_all } => Comando::AprobarObjeto {
                codigo: code(target),
                cerrar_todas: close_all.clone(),
            },
            Op::Observe { target, text, at } => Comando::Observar {
                codigo: code(target),
                texto: text.clone(),
                ubicacion: at.map(|(x, y, z)| P3::new(x, y, z)),
            },
            Op::Close { target, id, text } => Comando::CerrarObservacion {
                codigo: code(target),
                id: *id,
                texto: text.clone(),
            },
            Op::Reopen { target } => Comando::ReabrirObjeto {
                codigo: code(target),
            },
            Op::ApproveProject => Comando::AprobarProyecto,
            Op::ChooseSurface { target } => Comando::ElegirSuperficieReferencia {
                nombre: surface(target),
            },
            Op::RemoveSurface { target } => Comando::QuitarSuperficie {
                nombre: surface(target),
            },
            Op::DefaultRules => Comando::GuardarReglasValidacion {
                reglas: ReglasValidacion::default(),
            },
            Op::TerrainLook { azimuth, altitude } => Comando::AspectoTerreno {
                aspecto: TerrainLook {
                    light_azimuth_deg: *azimuth,
                    light_altitude_deg: *altitude,
                    ..TerrainLook::default()
                },
            },
            Op::ImportMissing { op } => serde_json::from_value(serde_json::json!({
                "op": op,
                "archivo": { "ruta": "no-existe.entrega" },
            }))
            .expect("an import command with only its file reads"),
            Op::AssignElement { request } => request.command(code),
        }
    }
}

fn target() -> impl Strategy<Value = Target> {
    prop_oneof![
        4 => any::<Index>().prop_map(Target::Existing),
        1 => "NO-EXISTE-[0-9]{1,3}".prop_map(Target::Unknown),
    ]
}

/// Remark texts: empty and blank ones are refused, the others accepted (formula-like included).
fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        Just("   ".to_string()),
        "[A-Za-záéíóúñ ]{1,24}",
        "=[A-Z]{1,4}\\([0-9]\\)",
    ]
}

fn angle() -> impl Strategy<Value = f64> {
    prop_oneof![
        8 => -720.0..720.0f64,
        1 => Just(f64::NAN),
        1 => Just(f64::INFINITY),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    let location = (-1.0e7..1.0e7f64, -1.0e7..1.0e7f64, -500.0..5000.0f64);
    prop_oneof![
        3 => (target(), prop::option::of(text()))
            .prop_map(|(target, close_all)| Op::Approve { target, close_all }),
        4 => (target(), text(), prop::option::of(location))
            .prop_map(|(target, text, at)| Op::Observe { target, text, at }),
        2 => (target(), 0u32..4, prop::option::of(text()))
            .prop_map(|(target, id, text)| Op::Close { target, id, text }),
        2 => target().prop_map(|target| Op::Reopen { target }),
        1 => Just(Op::ApproveProject),
        1 => target().prop_map(|target| Op::ChooseSurface { target }),
        1 => target().prop_map(|target| Op::RemoveSurface { target }),
        1 => Just(Op::DefaultRules),
        1 => (angle(), angle())
            .prop_map(|(azimuth, altitude)| Op::TerrainLook { azimuth, altitude }),
        1 => prop_oneof![
            Just("importar_plan"),
            Just("importar_dxf"),
            Just("importar_topografia"),
        ]
        .prop_map(|op| Op::ImportMissing { op }),
        2 => element_request().prop_map(|request| Op::AssignElement { request }),
    ]
}

/// What a command may change, as the file would hold it, plus the surfaces' points, which the
/// project's JSON leaves to their own files.
#[derive(Debug, PartialEq)]
struct State {
    json: String,
    revision: u64,
    journal: usize,
    surfaces: Vec<(String, usize, bool)>,
}

impl State {
    fn of(p: &Project) -> State {
        State {
            json: serde_json::to_string(p).expect("the project serializes"),
            revision: p.revision,
            journal: p.journal.len(),
            surfaces: p
                .surfaces()
                .map(|(t, reference)| (t.name.clone(), t.points.len(), reference))
                .collect(),
        }
    }
}

/// Fails with the first place the two texts part, not with both whole projects.
fn same_text(got: &str, expected: &str, what: &str) -> Result<(), TestCaseError> {
    if got == expected {
        return Ok(());
    }
    let at = got
        .bytes()
        .zip(expected.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(got.len().min(expected.len()));
    let around = |s: &str| {
        let mut from = at.saturating_sub(80).min(s.len());
        while !s.is_char_boundary(from) {
            from -= 1;
        }
        let mut to = (at + 80).min(s.len());
        while !s.is_char_boundary(to) {
            to += 1;
        }
        s[from..to].to_string()
    };
    Err(TestCaseError::fail(format!(
        "{what}: they part at byte {at}\n got: …{}…\nwant: …{}…",
        around(got),
        around(expected)
    )))
}

fn same_state(got: &State, expected: &State, what: &str) -> Result<(), TestCaseError> {
    same_text(&got.json, &expected.json, what)?;
    prop_assert_eq!(got.revision, expected.revision, "{}: revision", what);
    prop_assert_eq!(got.journal, expected.journal, "{}: journal entries", what);
    prop_assert_eq!(&got.surfaces, &expected.surfaces, "{}: surfaces", what);
    Ok(())
}

proptest! {
    #![proptest_config(config(48))]

    #[test]
    fn comando_fallido_intacto(ops in prop::collection::vec(op(), 1..8)) {
        let mut session = Sesion::con_historial(Arc::new(demo()), History::default());
        for op in ops {
            let command = op.command(session.proyecto());
            let before = State::of(session.proyecto());

            let mut bare = session.proyecto().clone();
            let bare_result = apply(&mut bare, command.clone());
            let steps = session.historial().map_or(0, History::undo_steps);
            let session_result = apply_in_session(&mut session, command.clone());
            prop_assert_eq!(
                bare_result.is_ok(),
                session_result.is_ok(),
                "the session and the bare channel disagree on {:?}",
                command
            );

            if bare_result.is_err() {
                same_state(&State::of(&bare), &before, &format!("refused {command:?}"))?;
                same_state(
                    &State::of(session.proyecto()),
                    &before,
                    &format!("refused {command:?} in the session"),
                )?;
                continue;
            }

            let after = State::of(&bare);
            if after.revision == before.revision
                && matches!(command, Comando::AsignarElemento { .. })
            {
                // CA-11: the element the nodes already had changes nothing and leaves no step.
                same_state(&after, &before, &format!("unchanged {command:?}"))?;
                same_state(&State::of(session.proyecto()), &before, &format!("session {command:?}"))?;
                prop_assert_eq!(session.historial().map_or(0, History::undo_steps), steps);
                continue;
            }
            prop_assert_eq!(after.revision, before.revision + 1, "{:?}", command);
            prop_assert_eq!(after.journal, before.journal + 1, "{:?}", command);
            same_state(&State::of(session.proyecto()), &after, &format!("session {command:?}"))?;

            prop_assert!(session.deshacer(), "nothing to undo after {:?}", command);
            same_state(&State::of(session.proyecto()), &before, &format!("undo of {command:?}"))?;
            prop_assert!(session.rehacer(), "nothing to redo after {:?}", command);
            same_state(&State::of(session.proyecto()), &after, &format!("redo of {command:?}"))?;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// guardar-abrir-identidad
// ---------------------------------------------------------------------------------------------

/// A decimal with `decimals` places drawn as an integer: the values a delivery brings (a CSV,
/// a plan, a DXF), which `serde_json` reads back to the same `f64`. Full 17-digit `f64` values
/// are out: without the `float_roundtrip` feature `serde_json` may read them one ulp off.
fn decimal(min: f64, max: f64, decimals: i32) -> impl Strategy<Value = f64> {
    let scale = 10f64.powi(decimals);
    ((min * scale) as i64..=(max * scale) as i64).prop_map(move |v| v as f64 / scale)
}

/// A UTM easting and northing (zone 17S scale), absolute, to the tenth of a millimetre.
fn utm() -> impl Strategy<Value = (f64, f64)> {
    (
        decimal(166_000.0, 834_000.0, 4),
        decimal(0.0, 10_000_000.0, 4),
    )
}

/// A number from another application: its value, its unit and its source, which may be empty.
fn dato() -> impl Strategy<Value = (String, Dato)> {
    let value = prop_oneof![
        6 => decimal(-1.0e9, 1.0e9, 6),
        1 => Just(0.0),
        1 => Just(-0.0),
    ];
    let source = prop_oneof![Just(String::new()), "[A-Za-z0-9 ._áéíóú-]{1,16}"];
    ("[a-z_]{1,12}", value, "[a-zA-Z0-9/%³² ·]{0,8}", source).prop_map(
        |(key, valor, unidad, fuente)| {
            (
                key,
                Dato {
                    valor,
                    unidad,
                    fuente,
                },
            )
        },
    )
}

/// Edits drawn on the demo: moved origin, node and vertex, and new data on a node and a link.
#[derive(Clone, Debug)]
struct Edit {
    origin: (f64, f64),
    node: Index,
    node_at: (f64, f64),
    invert: f64,
    link: Index,
    vertex: (f64, f64, f64),
    node_data: Vec<(String, Dato)>,
    link_data: Vec<(String, Dato)>,
    /// An `asignar_elemento` before the edits, taken or refused (F25-06, CA-17).
    element: Option<ElementRequest>,
}

fn edit() -> impl Strategy<Value = Edit> {
    (
        utm(),
        any::<Index>(),
        utm(),
        decimal(-100.0, 6000.0, 4),
        any::<Index>(),
        (utm(), decimal(-100.0, 6000.0, 4)),
        prop::collection::vec(dato(), 0..4),
        prop::collection::vec(dato(), 0..4),
        prop::option::of(element_request()),
    )
        .prop_map(
            |(
                origin,
                node,
                node_at,
                invert,
                link,
                ((ve, vn), vz),
                node_data,
                link_data,
                element,
            )| {
                Edit {
                    origin,
                    node,
                    node_at,
                    invert,
                    link,
                    vertex: (ve, vn, vz),
                    node_data,
                    link_data,
                    element,
                }
            },
        )
}

impl Edit {
    fn apply(&self, p: &mut Project) {
        if let Some(request) = &self.element {
            let command = request.command(|t| t.resolve(&live_codes(p)));
            // A refused request leaves the project as it was (`comando-fallido-intacto`).
            let _taken_or_refused = apply(p, command);
        }
        p.origin = P2::new(self.origin.0, self.origin.1);
        let n = self.node.index(p.nodes.len());
        let node = &mut p.nodes[n];
        node.pos = P2::new(self.node_at.0, self.node_at.1);
        node.z_invert = self.invert;
        node.datos.extend(self.node_data.iter().cloned());
        let l = self.link.index(p.links.len());
        let link = &mut p.links[l];
        if let Some(v) = link.path.first_mut() {
            *v = P3::new(self.vertex.0, self.vertex.1, self.vertex.2);
        }
        link.datos.extend(self.link_data.iter().cloned());
    }
}

/// Every file the storage holds, by its fingerprint.
fn files(storage: &MemoryStorage) -> Vec<(String, usize, String)> {
    storage
        .paths()
        .into_iter()
        .map(|path| {
            let bytes = storage.get(&path).unwrap_or_default();
            (
                path.display().to_string(),
                bytes.len(),
                blake3::hash(&bytes).to_hex().to_string(),
            )
        })
        .collect()
}

/// The surfaces' points bit for bit, by count and fingerprint: they live in their own files,
/// not in the project's JSON.
fn surface_points(p: &Project) -> Vec<(String, usize, String)> {
    p.surfaces()
        .map(|(t, _)| {
            let mut hasher = blake3::Hasher::new();
            for q in &t.points {
                for v in [q.e, q.n, q.z] {
                    hasher.update(&v.to_bits().to_le_bytes());
                }
            }
            (
                t.name.clone(),
                t.points.len(),
                hasher.finalize().to_hex().to_string(),
            )
        })
        .collect()
}

/// `saved` as it opens: a surface read from disk cites the terrain file it came from
/// (`Terrain::stored`), which the save has just written; every citation names a saved file.
fn citing_as_opened(
    saved: &Project,
    opened: &Project,
    files: &[(String, usize, String)],
) -> Result<Project, TestCaseError> {
    let mut expected = saved.clone();
    prop_assert_eq!(expected.terrain.is_some(), opened.terrain.is_some());
    prop_assert_eq!(expected.other_surfaces.len(), opened.other_surfaces.len());
    let pairs = expected
        .terrain
        .iter_mut()
        .zip(opened.terrain.iter())
        .chain(
            expected
                .other_surfaces
                .iter_mut()
                .zip(&opened.other_surfaces),
        );
    for (mine, theirs) in pairs {
        let citation = theirs.stored.clone();
        let Some(cited) = &citation else {
            return Err(TestCaseError::fail(format!(
                "the opened surface {} cites no terrain file",
                theirs.name
            )));
        };
        prop_assert!(
            files.iter().any(|(path, _, _)| path.ends_with(&cited.file)),
            "{} cites {}, which was not saved: {:?}",
            theirs.name,
            cited.file,
            files
        );
        mine.stored = citation;
    }
    Ok(expected)
}

proptest! {
    #![proptest_config(config(24))]

    // Needs serde_json's `float_roundtrip` (D145): without it PZ-002's `pos.y` 9796099.399922915
    // opened as 9796099.399922917.
    #[test]
    fn guardar_abrir_identidad(edit in edit()) {
        let mut p = demo();
        edit.apply(&mut p);
        let path = Path::new("proyecto.redes");
        let storage = MemoryStorage::new();

        guardar_en(&storage, &p, path).expect("a finite project saves");
        let saved = files(&storage);
        let opened = abrir_de(&storage, path).expect("what was saved opens");

        let expected = citing_as_opened(&p, &opened, &saved)?;
        same_text(
            &serde_json::to_string(&opened).expect("serializes"),
            &serde_json::to_string(&expected).expect("serializes"),
            "the opened project",
        )?;
        prop_assert_eq!(opened.revision, p.revision);
        prop_assert_eq!(surface_points(&opened), surface_points(&p));

        guardar_en(&storage, &opened, path).expect("the opened project saves again");
        prop_assert_eq!(files(&storage), saved, "saving what was opened changed the files");
    }

    #[test]
    fn un_no_finito_no_llega_al_guardado(
        value in prop_oneof![Just(f64::NAN), Just(f64::INFINITY), Just(f64::NEG_INFINITY)],
        place in 0u8..4,
        at in any::<Index>(),
    ) {
        let mut p = demo();
        let n = at.index(p.nodes.len());
        let l = at.index(p.links.len());
        match place {
            0 => {
                p.nodes[n].datos.insert(
                    "caudal".to_string(),
                    Dato { valor: value, unidad: "l/s".to_string(), fuente: "SWMM".to_string() },
                );
            }
            1 => p.nodes[n].pos.x = value,
            2 => p.nodes[n].z_invert = value,
            _ => {
                if let Some(v) = p.links[l].path.last_mut() {
                    v.z = value;
                }
            }
        }
        let storage = MemoryStorage::new();
        let refused = guardar_en(&storage, &p, Path::new("proyecto.redes"));
        let Err(e) = refused else {
            return Err(TestCaseError::fail(format!("{value} at place {place} was saved")));
        };
        prop_assert_eq!(e.code(), ErrorCode::NonFiniteValue);
        prop_assert!(storage.paths().is_empty(), "a refused save wrote {:?}", storage.paths());
    }
}

/// Audit DAT-03 and `fabrica-configurar-r0-DAT-01`: the save also refuses a non-finite number in
/// what the live objects do not show, a deleted object or a remark's location, which serde would
/// write as `null` and the `.redes` would no longer open.
#[test]
fn a_non_finite_number_in_a_deleted_object_or_a_remark_is_not_saved() {
    let refused = |p: &Project, what: &str| {
        let storage = MemoryStorage::new();
        let Err(e) = guardar_en(&storage, p, Path::new("proyecto.redes")) else {
            panic!("{what}: a NaN was saved");
        };
        assert_eq!(e.code(), ErrorCode::NonFiniteValue, "{what}: {e}");
        assert!(
            storage.paths().is_empty(),
            "{what}: wrote {:?}",
            storage.paths()
        );
    };

    let mut p = demo();
    p.nodes[0].deleted = true;
    p.nodes[0].z_rim = f64::NAN;
    refused(&p, "deleted node");

    let mut p = demo();
    p.links[0].deleted = true;
    if let Some(v) = p.links[0].path.last_mut() {
        v.z = f64::INFINITY;
    }
    refused(&p, "deleted link");

    let mut p = demo();
    let codigo = p.nodes[0].code.clone();
    aplicar(
        &mut p,
        Comando::Observar {
            codigo,
            texto: "revisar".to_string(),
            ubicacion: Some(P3::new(f64::NAN, 9_796_000.0, 2_500.0)),
        },
    )
    .expect("the remark is taken");
    refused(&p, "remark location");
}

/// Audit DAT-08: a `.redes` whose live link ends at a node that is not there, or is deleted, does
/// not open: it is a damaged file, as a repeated id is, and nothing downstream has to guess.
#[test]
fn a_live_link_without_its_end_node_does_not_open() {
    use redes_core::api::Storage;
    let p = demo();
    let path = Path::new("proyecto.redes");
    let storage = MemoryStorage::new();
    guardar_en(&storage, &p, path).expect("the demo saves");
    let saved: serde_json::Value =
        serde_json::from_str(&storage.read_to_string(path).unwrap()).unwrap();
    let end = p.links[0].to;
    let end_at = p
        .nodes
        .iter()
        .position(|n| n.id == end)
        .expect("the end node");

    let mut missing = saved.clone();
    missing["links"][0]["to"]["slot"] = serde_json::json!(999_999);
    let mut deleted = saved;
    deleted["nodes"][end_at]["deleted"] = serde_json::json!(true);

    for (what, damaged) in [("missing", missing), ("deleted", deleted)] {
        storage.write(path, damaged.to_string().as_bytes()).unwrap();
        let Err(e) = abrir_de(&storage, path) else {
            panic!("{what} end node: the project opened");
        };
        assert_eq!(
            e.code().as_str(),
            "E_STATE_TRAMO_SIN_EXTREMO",
            "{what}: {e}"
        );
        assert!(
            e.to_string().contains(&p.links[0].code),
            "{what}: names the link: {e}"
        );
    }
}

/// Audit DAT-06: a terrain file with the right header and a cut body (a partial copy) is written
/// again by the next save, instead of being taken as good for its header and failing on opening.
#[test]
fn a_save_rewrites_a_terrain_file_with_a_cut_body() {
    use redes_core::api::Storage;
    let p = demo();
    let path = Path::new("proyecto.redes");
    let storage = MemoryStorage::new();
    guardar_en(&storage, &p, path).expect("the demo saves");
    let terrain = storage
        .paths()
        .into_iter()
        .find(|q| q.to_string_lossy().ends_with(".redes-terreno"))
        .expect("the demo has a terrain file");
    let whole = storage.read(&terrain).unwrap();
    storage
        .write(&terrain, &whole[..whole.len() - 100])
        .unwrap();

    guardar_en(&storage, &p, path).expect("the project saves again");
    assert_eq!(
        storage.read(&terrain).unwrap().len(),
        whole.len(),
        "the cut terrain file was left as it was"
    );
    abrir_de(&storage, path).expect("what was saved opens");
}

/// A 4×4 PNG of one colour and its world file, in `storage` as `entrega/<name>.png` and `.pgw`.
fn photo_in(storage: &MemoryStorage, name: &str, colour: [u8; 4]) -> Comando {
    photo_at(storage, Path::new("entrega"), name, colour)
}

/// [`photo_in`] in `folder` of any storage.
fn photo_at(
    storage: &dyn redes_core::api::Storage,
    folder: &Path,
    name: &str,
    colour: [u8; 4],
) -> Comando {
    use redes_core::api::ImportedFile;
    use redes_core::api::importar::SourceCrs;
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba(colour))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let folder = folder.display();
    let image = format!("{folder}/{name}.png");
    storage.write(Path::new(&image), &png).unwrap();
    storage
        .write(
            Path::new(&format!("{folder}/{name}.pgw")),
            b"1\n0\n0\n-1\n500000.5\n9800000.5\n",
        )
        .unwrap();
    Comando::ImportarOrtofoto {
        archivo: ImportedFile::at(image),
        world: None,
        crs: SourceCrs {
            crs: Some("EPSG:32717".to_string()),
            ..SourceCrs::default()
        },
        nota: None,
    }
}

/// Audit DAT-02: undoing a photo import that was already saved brings back the old photo, whose
/// file that save removed; the next save writes it again from the file the project still holds
/// open, so the `.redes` never cites a file that is not there.
#[test]
fn undoing_a_saved_photo_import_saves_the_old_photo_again() {
    let storage = MemoryStorage::new();
    let path = Path::new("obra/p.redes");
    let mut first = Project::new("orto", "EPSG:32717");
    first.set_clock(FIXED_CLOCK);
    aplicar_con(
        &mut first,
        photo_in(&storage, "a", [10, 20, 30, 255]),
        &storage,
    )
    .expect("photo A imports");
    guardar_en(&storage, &first, path).expect("saved with photo A");
    let opened = abrir_de(&storage, path).expect("opens with photo A");
    let photo_a = opened.ortofoto.as_ref().unwrap().data.blake3.clone();

    let mut session = Sesion::con_historial(Arc::new(opened), History::default());
    session
        .aplicar_con(photo_in(&storage, "b", [200, 100, 50, 255]), &storage)
        .expect("photo B imports");
    guardar_en(&storage, session.proyecto(), path).expect("saved with photo B");
    assert!(session.deshacer(), "the import of B undoes");
    assert_eq!(
        session.proyecto().ortofoto.as_ref().unwrap().data.blake3,
        photo_a
    );

    guardar_en(&storage, session.proyecto(), path).expect("saved with photo A again");
    let reopened = abrir_de(&storage, path).expect("opens");
    let photo = reopened.ortofoto.as_ref().unwrap();
    assert_eq!(photo.data.blake3, photo_a);
    assert_eq!(
        photo.problem, None,
        "the .redes cites a photo file that is not there"
    );
}

/// Audit SEG-01: the photo's hash comes from the `.redes`, a file that may come from anyone. One
/// that is not 64 hex digits (a multi-byte character where the name is cut, or a path) neither
/// panics nor names a file: the project opens without the photo and says why.
#[test]
fn a_photo_hash_that_is_not_hex_opens_without_the_photo() {
    use redes_core::api::Storage;
    let storage = MemoryStorage::new();
    let path = Path::new("obra/p.redes");
    let mut p = Project::new("orto", "EPSG:32717");
    p.set_clock(FIXED_CLOCK);
    aplicar_con(&mut p, photo_in(&storage, "a", [10, 20, 30, 255]), &storage)
        .expect("the photo imports");
    guardar_en(&storage, &p, path).expect("saved with the photo");
    let saved: serde_json::Value =
        serde_json::from_str(&storage.read_to_string(path).unwrap()).unwrap();

    for hash in [
        format!("a{}", "é".repeat(20)),
        format!("../../fuera/{}", "0".repeat(52)),
    ] {
        let mut damaged = saved.clone();
        damaged["ortofoto"]["datos"]["blake3"] = serde_json::json!(hash);
        storage.write(path, damaged.to_string().as_bytes()).unwrap();
        let opened = abrir_de(&storage, path).expect("the project opens without the photo");
        let photo = opened.ortofoto.as_ref().expect("the photo stays cited");
        assert!(photo.store.is_none(), "{hash}: a photo was opened");
        assert!(
            photo
                .problem
                .as_deref()
                .is_some_and(|m| m.contains("hash de la ortofoto ilegible")),
            "{hash}: {:?}",
            photo.problem
        );
    }
}

/// Revision of SEG-01 (DAT-12): a project whose photo hash is unreadable, opened without the photo,
/// still saves, into its folder and into another one, citing the photo as it was; and no photo
/// file beside it is removed, since which one is cited cannot be told. Multi-byte hashes too.
#[test]
fn a_photo_hash_that_is_not_hex_still_saves_and_loses_nothing() {
    use redes_core::api::Storage;
    let storage = MemoryStorage::new();
    let path = Path::new("obra/p.redes");
    let mut p = Project::new("orto", "EPSG:32717");
    p.set_clock(FIXED_CLOCK);
    aplicar_con(&mut p, photo_in(&storage, "a", [10, 20, 30, 255]), &storage)
        .expect("the photo imports");
    guardar_en(&storage, &p, path).expect("saved with the photo");
    let photo_files = |folder: &str| -> Vec<std::path::PathBuf> {
        storage
            .paths()
            .into_iter()
            .filter(|q| q.starts_with(folder) && q.to_string_lossy().ends_with(".redes-ortofoto"))
            .collect()
    };
    let beside = photo_files("obra");
    assert_eq!(beside.len(), 1);
    let saved: serde_json::Value =
        serde_json::from_str(&storage.read_to_string(path).unwrap()).unwrap();

    for hash in [
        format!("a{}", "é".repeat(20)),
        "é".repeat(40),
        format!("../../fuera/{}", "0".repeat(52)),
    ] {
        let mut damaged = saved.clone();
        damaged["ortofoto"]["datos"]["blake3"] = serde_json::json!(hash);
        storage.write(path, damaged.to_string().as_bytes()).unwrap();
        let opened = abrir_de(&storage, path).expect("opens without the photo");
        guardar_en(&storage, &opened, path).expect("saves into its folder");
        let again: serde_json::Value =
            serde_json::from_str(&storage.read_to_string(path).unwrap()).unwrap();
        assert_eq!(
            again["ortofoto"]["datos"], damaged["ortofoto"]["datos"],
            "{hash}: the photo is cited as it was"
        );
        assert_eq!(
            photo_files("obra"),
            beside,
            "{hash}: a photo file was removed"
        );
        guardar_en(&storage, &opened, Path::new("otra/p.redes")).expect("saves elsewhere");
        abrir_de(&storage, path).expect("reopens");
    }
}

/// Revision of SEG-02 (SEG-08): the terrain file the `.redes` names stays beside it. A name with
/// a drive (`C:x.redes-terreno`, relative to that drive's current folder on Windows) is refused
/// even when a sound terrain file is there to read.
#[test]
fn a_terrain_file_name_with_a_drive_does_not_open() {
    use redes_core::api::Storage;
    let storage = MemoryStorage::new();
    let path = Path::new("obra/p.redes");
    guardar_en(&storage, &demo(), path).expect("the demo saves");
    let mut saved: serde_json::Value =
        serde_json::from_str(&storage.read_to_string(path).unwrap()).unwrap();
    let file = saved["terrain"]["datos"]["archivo"]
        .as_str()
        .expect("the demo has a terrain file")
        .to_string();
    let bytes = storage.read(&path.with_file_name(&file)).unwrap();
    let outside = "C:x.redes-terreno";
    storage
        .write(&path.with_file_name(outside), &bytes)
        .unwrap();
    saved["terrain"]["datos"]["archivo"] = serde_json::json!(outside);
    storage.write(path, saved.to_string().as_bytes()).unwrap();
    let Err(e) = abrir_de(&storage, path) else {
        panic!("the terrain was read from {outside}");
    };
    assert_eq!(e.code(), ErrorCode::TinInvalid, "{e}");
}

/// Audit DAT-02 on the disk: the old photo's file, whose name the save of B removed, is still
/// read through the handle the project holds, on Windows too.
#[test]
fn undoing_a_saved_photo_import_on_disk_saves_the_old_photo_again() {
    use redes_core::api::{DiskStorage, FuentesDisco};
    let dir = comun::scratch_dir("orto-deshacer");
    let path = dir.join("obra").join("p.redes");
    let delivery = dir.join("entrega");
    let mut first = Project::new("orto", "EPSG:32717");
    first.set_clock(FIXED_CLOCK);
    aplicar_con(
        &mut first,
        photo_at(&DiskStorage, &delivery, "a", [10, 20, 30, 255]),
        &FuentesDisco,
    )
    .expect("photo A imports");
    guardar_en(&DiskStorage, &first, &path).expect("saved with photo A");
    let opened = abrir_de(&DiskStorage, &path).expect("opens with photo A");
    let photo_a = opened.ortofoto.as_ref().unwrap().data.blake3.clone();

    let mut session = Sesion::con_historial(Arc::new(opened), History::default());
    session
        .aplicar_con(
            photo_at(&DiskStorage, &delivery, "b", [200, 100, 50, 255]),
            &FuentesDisco,
        )
        .expect("photo B imports");
    guardar_en(&DiskStorage, session.proyecto(), &path).expect("saved with photo B");
    assert!(session.deshacer(), "the import of B undoes");

    guardar_en(&DiskStorage, session.proyecto(), &path).expect("saved with photo A again");
    drop(session);
    let reopened = abrir_de(&DiskStorage, &path).expect("opens");
    let photo = reopened.ortofoto.as_ref().unwrap();
    assert_eq!(photo.data.blake3, photo_a);
    assert_eq!(photo.problem, None, "photo A is not there");
    assert!(photo.store.is_some());
}

/// Audit DAT-09: a `.redes` whose photo size is not its file's opens without the photo and says
/// why, like an unreadable hash; and it still saves: the save does not copy the file onto itself
/// and then refuse every save because the copy is not the size cited.
#[test]
fn a_photo_of_another_size_than_cited_opens_without_it_and_still_saves() {
    use redes_core::api::Storage;
    let storage = MemoryStorage::new();
    let path = Path::new("obra/p.redes");
    let mut p = Project::new("orto", "EPSG:32717");
    p.set_clock(FIXED_CLOCK);
    aplicar_con(&mut p, photo_in(&storage, "a", [10, 20, 30, 255]), &storage)
        .expect("the photo imports");
    guardar_en(&storage, &p, path).expect("saved with the photo");
    let mut damaged: serde_json::Value =
        serde_json::from_str(&storage.read_to_string(path).unwrap()).unwrap();
    let bytes = damaged["ortofoto"]["datos"]["bytes"].as_u64().unwrap();
    damaged["ortofoto"]["datos"]["bytes"] = serde_json::json!(bytes + 1);
    storage.write(path, damaged.to_string().as_bytes()).unwrap();

    let opened = abrir_de(&storage, path).expect("the project opens without the photo");
    let photo = opened.ortofoto.as_ref().expect("the photo stays cited");
    assert!(photo.store.is_none(), "a photo of another size was opened");
    assert!(
        photo
            .problem
            .as_deref()
            .is_some_and(|m| m.contains(&format!("{bytes} bytes"))),
        "{:?}",
        photo.problem
    );
    guardar_en(&storage, &opened, path).expect("the project still saves");
    let again = abrir_de(&storage, path).expect("and opens again");
    guardar_en(&storage, &again, path).expect("and saves again");
}

/// Paths a hostile `.redes` or `biblioteca.json` could write to leave the project's folder: a
/// drive, an absolute path, a UNC share (on Windows, opening one hands over the user's NTLM hash)
/// and a climb with `..`.
const PATHS_THAT_LEAVE: [&str; 5] = [
    "C:/Windows/win.ini",
    "/etc/biblioteca.json",
    "\\\\servidor\\recurso\\biblioteca.json",
    "//servidor/recurso/biblioteca.json",
    "../fuera/biblioteca.json",
];

/// A pinned element as the `.redes` writes it, with the model at `model`.
fn pinned_with_model(model: &str) -> serde_json::Value {
    serde_json::json!({
        "nombre": "valvula",
        "nivel": 0,
        "licencia": "MIT",
        "autor": "prueba",
        "modelo": model,
        "ficha": { "material": "acero", "unidad_conteo": "u", "se_cuenta": true },
        "arbol": []
    })
}

/// Audit SEG-02: a `.redes` whose library manifest or pinned model is named by a path that leaves
/// its folder does not open: nothing is read from wherever the file says.
#[test]
fn a_project_path_that_leaves_its_folder_does_not_open() {
    use redes_core::api::Storage;
    let p = demo();
    let path = Path::new("obra/proyecto.redes");
    let storage = MemoryStorage::new();
    guardar_en(&storage, &p, path).expect("the demo saves");
    let saved: serde_json::Value =
        serde_json::from_str(&storage.read_to_string(path).unwrap()).unwrap();

    let mut inside = saved.clone();
    inside["biblioteca"] = serde_json::json!("modelos/biblioteca.json");
    inside["elementos"] = serde_json::json!({
        "oficial/valvulas/v@1.0": pinned_with_model("biblioteca/elementos/0123/modelo.glb")
    });
    storage.write(path, inside.to_string().as_bytes()).unwrap();
    abrir_de(&storage, path).expect("paths inside the folder open");

    for outside in PATHS_THAT_LEAVE {
        let mut library = saved.clone();
        library["biblioteca"] = serde_json::json!(outside);
        let mut model = saved.clone();
        model["elementos"] =
            serde_json::json!({ "oficial/valvulas/v@1.0": pinned_with_model(outside) });
        for (what, damaged) in [("biblioteca", library), ("modelo", model)] {
            storage.write(path, damaged.to_string().as_bytes()).unwrap();
            let Err(e) = abrir_de(&storage, path) else {
                panic!("{what} = {outside}: the project opened");
            };
            assert_eq!(
                e.code().as_str(),
                "E_PROJ_RUTA_FUERA",
                "{what} = {outside}: {e}"
            );
            assert!(e.to_string().contains(what), "{what}: names the field: {e}");
        }
    }
}

/// A project library manifest with one piece, `pozo`, whose file is `archivo`.
fn manifest_with_piece(archivo: &str) -> String {
    serde_json::json!({
        "schema": "redes.biblioteca.proyecto/1",
        "piezas": [{
            "id": "pozo",
            "familia": "saneamiento.pozo",
            "subtipo": "inspeccion",
            "archivo": archivo,
            "escala": 1.0,
            "triangulos": 12,
            "dimensiones_m": [1.0, 1.0, 1.0],
            "bytes": 100
        }]
    })
    .to_string()
}

/// Audit SEG-02: a `biblioteca.json` whose piece file leaves the manifest's folder is refused
/// when read, so no view nor export reads it.
#[test]
fn a_library_piece_path_that_leaves_its_folder_is_refused() {
    use redes_core::api::biblioteca::Biblioteca;
    Biblioteca::from_text(&manifest_with_piece("biblioteca/pozo.glb"))
        .expect("a piece inside the folder is read");
    for outside in PATHS_THAT_LEAVE {
        let Err(e) = Biblioteca::from_text(&manifest_with_piece(outside)) else {
            panic!("archivo = {outside}: the manifest was read");
        };
        assert_eq!(e.code().as_str(), "E_PROJ_RUTA_FUERA", "{outside}: {e}");
    }
}

/// Audit SEG-02: the channel does not record a library the project would refuse to open with.
#[test]
fn assigning_a_model_from_a_library_outside_the_folder_is_refused() {
    use redes_core::api::FuentesMemoria;
    let p = demo();
    let code = p
        .nodes
        .iter()
        .find(|n| !n.deleted && n.family == "saneamiento.pozo")
        .expect("the demo has a manhole")
        .code
        .clone();
    let assign = |biblioteca: &str| Comando::AsignarModelo {
        modelo: Some("pozo".into()),
        codigos: vec![code.clone()],
        familia: None,
        subtipo: None,
        biblioteca: biblioteca.into(),
    };
    let inside = FuentesMemoria::new().con("biblioteca.json", manifest_with_piece("pozo.glb"));
    let mut q = p.clone();
    aplicar_con(&mut q, assign("biblioteca.json"), &inside).expect("a library inside is used");

    for outside in PATHS_THAT_LEAVE {
        let fuentes = FuentesMemoria::new().con(outside, manifest_with_piece("pozo.glb"));
        let mut q = p.clone();
        let Err(e) = aplicar_con(&mut q, assign(outside), &fuentes) else {
            panic!("biblioteca = {outside}: the model was assigned");
        };
        assert_eq!(e.code().as_str(), "E_PROJ_RUTA_FUERA", "{outside}: {e}");
        assert_eq!(q.biblioteca, p.biblioteca, "{outside}: the project changed");
    }
}

/// The copy folder of the pinned element of these tests, and its fingerprint.
const PINNED_FINGERPRINT: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const PINNED_FOLDER: &str = "biblioteca/elementos/0123456789abcdef";

/// The demo saved at `path` with one pinned element whose tree cites `files` (path, bytes as the
/// `.redes` declares them); the copies themselves are written by the caller.
fn with_pinned_files(storage: &MemoryStorage, path: &Path, files: &[(&str, &[u8])]) {
    use redes_core::api::Storage;
    guardar_en(storage, &demo(), path).expect("the demo saves");
    let mut saved: serde_json::Value =
        serde_json::from_str(&storage.read_to_string(path).unwrap()).unwrap();
    let archivos: Vec<serde_json::Value> = files
        .iter()
        .map(|(ruta, bytes)| {
            serde_json::json!({
                "ruta": ruta,
                "bytes": bytes.len(),
                "blake3": blake3::hash(bytes).to_hex().to_string(),
            })
        })
        .collect();
    let mut pinned = pinned_with_model(&format!("{PINNED_FOLDER}/modelo.glb"));
    pinned["arbol"] = serde_json::json!([{
        "referencia": "oficial/valvulas/v@1.0",
        "nivel": 0,
        "huella": PINNED_FINGERPRINT,
        "archivos": archivos,
    }]);
    saved["elementos"] = serde_json::json!({ "oficial/valvulas/v@1.0": pinned });
    storage.write(path, saved.to_string().as_bytes()).unwrap();
}

/// Audit SEG-04: a pinned file's path outside its element's copy folder does not open, so a save
/// into another folder never writes where the `.redes` says.
#[test]
fn a_pinned_copy_path_outside_its_copy_folder_does_not_open() {
    let storage = MemoryStorage::new();
    let path = Path::new("obra/proyecto.redes");
    let manifest = format!("{PINNED_FOLDER}/elemento.json");
    with_pinned_files(&storage, path, &[(&manifest, b"{}")]);
    abrir_de(&storage, path).expect("a copy inside its folder opens");

    let other_folder = "biblioteca/elementos/ffffffffffffffff/elemento.json".to_string();
    let climbing = format!("{PINNED_FOLDER}/../../../../fuera.json");
    let outside: Vec<String> = PATHS_THAT_LEAVE
        .iter()
        .map(|s| s.to_string())
        .chain([other_folder, climbing])
        .collect();
    for ruta in &outside {
        with_pinned_files(&storage, path, &[(ruta, b"{}")]);
        let Err(e) = abrir_de(&storage, path) else {
            panic!("ruta = {ruta}: the project opened");
        };
        assert_eq!(e.code().as_str(), "E_PROJ_RUTA_FUERA", "{ruta}: {e}");
    }
}

/// Audit DAT-05: a pinned element's copy beside the project with its size but other bytes is
/// damaged: the project opens without drawing it as the pinned one and says which copy and where
/// (a copy changed by git's `core.autocrlf` must not lock the project out); and a save into another
/// folder does not copy a file changed after opening.
#[test]
fn a_pinned_copy_with_other_bytes_opens_drawn_with_its_fallback() {
    use redes_core::api::Storage;
    use redes_core::api::biblioteca::{damaged_copies, element_pieces};
    let storage = MemoryStorage::new();
    let path = Path::new("obra/proyecto.redes");
    let model = format!("{PINNED_FOLDER}/modelo.glb");
    let good: &[u8] = b"glTF modelo fijado";
    let same_size: &[u8] = b"glTF modelo CAMBIA";
    assert_eq!(good.len(), same_size.len());
    with_pinned_files(&storage, path, &[(&model, good)]);
    let copy = Path::new("obra").join(&model);

    storage.write(&copy, same_size).unwrap();
    let damaged = abrir_de(&storage, path).expect("a damaged copy does not lock the project out");
    let warnings = damaged_copies(&damaged);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains(&model) && warnings[0].contains("obra"),
        "says which copy and where: {}",
        warnings[0]
    );
    assert!(
        element_pieces(&damaged, Path::new("obra")).is_empty(),
        "the damaged copy is not drawn as the pinned element"
    );

    storage.write(&copy, good).unwrap();
    let sound = abrir_de(&storage, path).expect("the right copy opens");
    assert!(damaged_copies(&sound).is_empty());
    assert_eq!(element_pieces(&sound, Path::new("obra")).len(), 1);
    storage.write(&copy, same_size).unwrap();
    let elsewhere = Path::new("otra/proyecto.redes");
    let Err(e) = guardar_en(&storage, &sound, elsewhere) else {
        panic!("a copy changed after opening was saved elsewhere");
    };
    assert_eq!(e.code().as_str(), "E_PROJ_COPIA_DANADA", "{e}");
    assert!(
        !storage.exists(&Path::new("otra").join(&model)),
        "the changed copy was written"
    );
    // Revision of DAT-10 (UX-13): importing the plan again keeps the pinned element, so the hint
    // is the one that mends the copy.
    for said in [warnings[0].to_string(), e.to_string()] {
        assert!(
            said.contains("restaure la copia") && said.contains("proyecto nuevo"),
            "{said}"
        );
        assert!(!said.contains("vuelva a importar el plan"), "{said}");
    }
}

/// Revision of DAT-05 (DAT-11): a project that opened with a damaged copy saves into its own
/// folder and into another one; the damaged bytes stay where they were and never travel as the
/// pinned copy, the sound copies do, and the project reopens on both sides; there the copy is
/// missing, which warns as well and does not stop a save into a third folder (DAT-14).
#[test]
fn a_project_opened_with_a_damaged_copy_saves_without_spreading_it() {
    use redes_core::api::Storage;
    use redes_core::api::biblioteca::{damaged_copies, element_pieces};
    let storage = MemoryStorage::new();
    let path = Path::new("obra/proyecto.redes");
    let model = format!("{PINNED_FOLDER}/modelo.glb");
    let manifest = format!("{PINNED_FOLDER}/elemento.json");
    let good: &[u8] = b"glTF modelo fijado";
    let damaged: &[u8] = b"glTF modelo CAMBIA";
    with_pinned_files(&storage, path, &[(&model, good), (&manifest, b"{}")]);
    storage
        .write(&Path::new("obra").join(&model), damaged)
        .unwrap();
    storage
        .write(&Path::new("obra").join(&manifest), b"{}")
        .unwrap();
    let opened = abrir_de(&storage, path).expect("opens with the damaged copy");

    guardar_en(&storage, &opened, path).expect("saves into its own folder");
    assert_eq!(
        storage.read(&Path::new("obra").join(&model)).unwrap(),
        damaged,
        "the copy is left as it was"
    );
    let again = abrir_de(&storage, path).expect("reopens");
    assert_eq!(damaged_copies(&again).len(), 1, "still says it is damaged");

    let elsewhere = Path::new("otra/proyecto.redes");
    guardar_en(&storage, &opened, elsewhere).expect("saves into another folder");
    assert!(
        !storage.exists(&Path::new("otra").join(&model)),
        "the damaged copy travelled as the pinned one"
    );
    assert!(
        storage.exists(&Path::new("otra").join(&manifest)),
        "the sound copy travels"
    );
    abrir_de(&storage, elsewhere).expect("reopens from the other folder");

    // Revision of DAT-11 (DAT-14): in the other folder the copy is missing, not changed; the
    // project still opens, warns and draws the fallback, and saves into a third folder.
    let moved = abrir_de(&storage, elsewhere).expect("reopens from the other folder");
    let warnings = damaged_copies(&moved);
    assert_eq!(
        warnings.len(),
        1,
        "the missing copy is not warned: {warnings:?}"
    );
    assert!(
        warnings[0].contains(&model) && warnings[0].contains("otra"),
        "says which copy and where: {}",
        warnings[0]
    );
    assert!(
        element_pieces(&moved, Path::new("otra")).is_empty(),
        "a missing copy is drawn as the pinned element"
    );
    let third = Path::new("tercera/proyecto.redes");
    guardar_en(&storage, &moved, third).expect("saves into a third folder");
    assert!(!storage.exists(&Path::new("tercera").join(&model)));
    assert!(storage.exists(&Path::new("tercera").join(&manifest)));
    let last = abrir_de(&storage, third).expect("reopens from the third folder");
    assert_eq!(
        damaged_copies(&last).len(),
        1,
        "still says the copy is missing"
    );
}
