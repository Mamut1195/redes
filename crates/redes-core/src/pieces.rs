//! What each piece is at its connections (F20-12): how many ports it has and whether the pipes
//! may turn inside it. It is the same data the Blender recipes declare (`tools/blender/*.receta.json`,
//! D16): a recipe that places a piece by `puertos` gives its port count per subtype and whether it
//! is straight (`recto`); one that takes `conexiones` draws an anchor for a pipe at any azimuth, so
//! the pipes may meet it at any angle. A test keeps this table equal to the recipes. A piece that
//! no recipe describes is not here: whether a turn there is covered stays open (A4 in docs/22).

use crate::catalogue::FittingType;
use crate::model::Node;

/// The family of the fittings a pipe passes through.
pub const FITTING_FAMILY: &str = "comun.accesorio";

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

/// Valves mounted on the main through a saddle or a tee: their ports take the main's DN.
const VALVES_ON_A_MAIN: &[&str] = &["aire", "purga"];

/// Structures whose recipe takes `conexiones`: `(family, subtype)`.
const ANY_TURN: &[(&str, &str)] = &[
    ("agua.bocatoma", "barraje_fijo"),
    ("agua.camara", "carga"),
    ("agua.camara", "quiebre"),
    ("agua.filtro", "rapido_gravedad"),
    ("agua.floculador", "pantallas_horizontales"),
    ("agua.mezcla", "resalto_hidraulico"),
    ("agua.sedimentador", "convencional"),
    ("agua.desinfeccion", "hipoclorito_sodio"),
    ("agua.tanque", "apoyado_cilindrico"),
    ("agua.tanque", "contacto"),
    ("comun.aforador", "parshall"),
    ("comun.desarenador", "dos_naves"),
    ("comun.desarenador", "longitudinal"),
    ("comun.lecho_secado", "arena_grava"),
    ("comun.reja", "gruesos_manual"),
    ("comun.reja", "gruesos_mecanica"),
    ("saneamiento.descarga", "emisario_muro"),
    ("saneamiento.laguna", "aerobia"),
    ("saneamiento.laguna", "anaerobia"),
    ("saneamiento.laguna", "facultativa"),
    ("saneamiento.laguna", "lodos"),
    ("saneamiento.laguna", "maduracion"),
    ("saneamiento.pozo", "inspeccion"),
    ("saneamiento.reactor", "uasb"),
    ("saneamiento.sedimentador", "secundario"),
];

/// The piece a family and subtype are, if a recipe describes it.
pub fn piece_of(family: &str, subtype: &str) -> Option<Piece> {
    match family {
        FITTING_FAMILY => {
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
        "agua.valvula" if STRAIGHT_VALVES.contains(&subtype) => Some(Piece::Ports {
            count: 2,
            straight: true,
            fitting: None,
        }),
        "agua.hidrante" if subtype == "columna" => Some(Piece::Ports {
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
    node.family == "agua.valvula" && VALVES_ON_A_MAIN.contains(&node.ty.as_str())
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
    .map(|f| (FITTING_FAMILY.to_string(), f.key().to_string()));
    let valves = STRAIGHT_VALVES
        .iter()
        .map(|s| ("agua.valvula".to_string(), s.to_string()));
    let structures = ANY_TURN.iter().map(|(f, s)| (f.to_string(), s.to_string()));
    fittings
        .into_iter()
        .chain(valves)
        .chain(std::iter::once((
            "agua.hidrante".to_string(),
            "columna".to_string(),
        )))
        .chain(structures)
        .collect()
}
