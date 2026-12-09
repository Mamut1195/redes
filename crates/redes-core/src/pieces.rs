//! What each piece is at its connections (F20-12): how many ports it has and whether the pipes
//! may turn inside it. It is the same data the Blender recipes declare (`tools/blender/*.receta.json`,
//! D16): a recipe that places a piece by `puertos` gives its port count per subtype and whether it
//! is straight (`recto`); one that takes `conexiones` draws an anchor for a pipe at any azimuth, so
//! the pipes may meet it at any angle. A test keeps this table equal to the recipes. A piece that
//! no recipe describes is not here: whether a turn there is covered stays open (A4 in docs/22).

use crate::catalogue::FittingType;
use crate::family_key::Family;
use crate::model::Node;

/// How a piece meets its pipes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// A fitting, valve or hydrant with a fixed number of ports. A straight one (a valve, a union,
    /// a reducer) does not turn: a turn at it is taken by the pipes' joints or their bending.
    Ports {
        count: usize,
        straight: bool,
        fitting: Option<FittingType>,
    },
    /// A structure whose pipes reach its wall at any azimuth (manhole, chamber, plant unit): the
    /// turn happens inside it, by design.
    AnyTurn,
}

/// In-line valves whose recipe (`build_valve`, `build_air_valve`, `build_purge_valve`) draws a
/// straight body with two ports.
const STRAIGHT_VALVES: &[&str] = &["compuerta", "mariposa", "retencion", "aire", "purga"];

/// Flanged in-line fittings whose recipe (`build_dismantling_joint`, `build_flange_adapter`) draws
/// a straight body with two ports; the catalogue's fitting kinds do not list them (RD-M9, D81).
pub const FLANGED_IN_LINE: &[&str] = &["junta_desmontaje", "adaptador_brida_espiga"];

/// Valves mounted on the main through a saddle or a tee: their ports take the main's DN.
const VALVES_ON_A_MAIN: &[&str] = &["aire", "purga"];

/// Structures whose recipe takes `conexiones`: `(family, subtype)`.
const ANY_TURN: &[(Family, &str)] = &[
    (Family::Intake, "barraje_fijo"),
    (Family::ConductionChamber, "carga"),
    (Family::ConductionChamber, "quiebre"),
    (Family::Filter, "rapido_gravedad"),
    (Family::Flocculator, "pantallas_horizontales"),
    (Family::RapidMix, "resalto_hidraulico"),
    (Family::WaterSettler, "convencional"),
    (Family::Disinfection, "hipoclorito_sodio"),
    (Family::WaterTank, "apoyado_cilindrico"),
    (Family::WaterTank, "contacto"),
    (Family::FlowGauge, "parshall"),
    (Family::GritChamber, "dos_naves"),
    (Family::GritChamber, "longitudinal"),
    (Family::DryingBed, "arena_grava"),
    (Family::Screen, "gruesos_manual"),
    (Family::Screen, "gruesos_mecanica"),
    (Family::Outfall, "emisario_muro"),
    (Family::Lagoon, "aerobia"),
    (Family::Lagoon, "anaerobia"),
    (Family::Lagoon, "facultativa"),
    (Family::Lagoon, "lodos"),
    (Family::Lagoon, "maduracion"),
    (Family::Manhole, "inspeccion"),
    (Family::Reactor, "uasb"),
    (Family::SewageSettler, "secundario"),
    (Family::SewageSettler, "septico"),
    (Family::SewageSettler, "septico_con_filtro"),
    (Family::SewageSettler, "imhoff"),
    (Family::TricklingFilter, "tasa_baja"),
    (Family::TricklingFilter, "tasa_intermedia"),
    (Family::TricklingFilter, "tasa_alta"),
    (Family::TricklingFilter, "super_alta"),
    (Family::TricklingFilter, "rugoso"),
    (Family::TricklingFilter, "dos_etapas"),
];

/// The piece a family and subtype are, if a recipe describes it.
pub fn piece_of(family: &str, subtype: &str) -> Option<Piece> {
    let family = Family::of(family)?;
    match family {
        Family::Fitting if FLANGED_IN_LINE.contains(&subtype) => Some(Piece::Ports {
            count: 2,
            straight: true,
            fitting: None,
        }),
        Family::Fitting => {
            let fitting = FittingType::parse(subtype)?;
            Some(Piece::Ports {
                count: fitting.port_count(),
                straight: matches!(
                    fitting,
                    FittingType::Union | FittingType::Reduccion | FittingType::Adaptador
                ),
                fitting: Some(fitting),
            })
        }
        Family::Valve if STRAIGHT_VALVES.contains(&subtype) => Some(Piece::Ports {
            count: 2,
            straight: true,
            fitting: None,
        }),
        Family::Hydrant if subtype == "columna" => Some(Piece::Ports {
            count: 1,
            straight: false,
            fitting: None,
        }),
        _ if ANY_TURN.contains(&(family, subtype)) => Some(Piece::AnyTurn),
        _ => None,
    }
}

/// A piece mounted on a main through a saddle or a tee (`build_air_valve`, `build_purge_valve`:
/// their ports take the main's DN): its own DN is its outlet's, not the line's.
pub fn sits_on_a_main(node: &Node) -> bool {
    Family::Valve.is(&node.family) && VALVES_ON_A_MAIN.contains(&node.ty.as_str())
}

/// [`piece_of`] for a node.
pub fn piece(node: &Node) -> Option<Piece> {
    piece_of(&node.family, &node.ty)
}

/// Every `(family, subtype)` the table describes, for the test against the recipes.
pub fn described() -> Vec<(String, String)> {
    let fittings = [
        FittingType::Codo,
        FittingType::Tee,
        FittingType::Yee,
        FittingType::Cruz,
        FittingType::Reduccion,
        FittingType::Union,
        FittingType::Tapon,
        FittingType::Adaptador,
    ]
    .map(|f| (Family::Fitting.key().to_string(), f.key().to_string()));
    let flanged = FLANGED_IN_LINE
        .iter()
        .map(|s| (Family::Fitting.key().to_string(), s.to_string()));
    let valves = STRAIGHT_VALVES
        .iter()
        .map(|s| (Family::Valve.key().to_string(), s.to_string()));
    let structures = ANY_TURN
        .iter()
        .map(|(f, s)| (f.key().to_string(), s.to_string()));
    fittings
        .into_iter()
        .chain(flanged)
        .chain(valves)
        .chain(std::iter::once((
            Family::Hydrant.key().to_string(),
            "columna".to_string(),
        )))
        .chain(structures)
        .collect()
}
