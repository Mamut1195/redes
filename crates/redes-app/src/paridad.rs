//! Guardia PARIDAD («Paridad CLI–app», ticket 10; CA-22, CA-23, CA-24): every key the window can
//! press or show, and every key the window answers to, has its way in the CLI. A row of
//! [`PARIDAD`] names it: the `op` its press applies, the command of `redes esquema` that does or
//! reads the same (with the card row of `objeto ver` under the same key, or a JSON pointer into
//! the envelope), why it is only how the window looks, or the decision that leaves it out.
//!
//! The checks are plain functions over what the tests collect (`tests.rs`): the keys of the
//! accessibility tree of the reference states, `ribbon::actions()`, the ribbon's drops and the
//! keys `keyboard::on_key` answers to; `redes esquema` run once; and the envelopes the commands
//! give on the same project.

use redes_core::api;
use serde_json::Value as Json;

#[cfg(test)]
mod tests;

/// Which keys of the window a row speaks for.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Keys {
    Exact(&'static str),
    /// Every key that starts with this (the longest prefix wins, an exact key over any prefix).
    Prefix(&'static str),
    /// A key that is the code of an object of the project: the tree and the search list them.
    ObjectCode,
}

/// The way a key has in the CLI.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Route {
    /// The press applies this `op` of `COMMAND_SPECS`; its command is in [`OP_COMMANDS`].
    Op(&'static str),
    /// A command of `redes esquema` (its `nombre`) and what of its envelope the key shows.
    Command(&'static str, Shows),
    /// Only how the window looks or what it keeps for itself; the text says why.
    Presentation(&'static str),
    /// Left out by a decision: a D-number of docs/22 or a section (`docs/25 §2.2`) of docs/25.
    Decided(&'static str),
}

/// What of a command's envelope a key shows.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Shows {
    /// The command does what the press does; the key shows no datum.
    Action,
    /// The row of `objeto ver` with this same `clave`: its `texto` is the text under the key.
    CardRow,
    /// As [`Shows::CardRow`], painted in capitals (the heading «Atributos (N de M declarados)»).
    CardRowInCapitals,
    /// The value at this RFC 6901 pointer of the envelope is the text under the key; `{n}` is
    /// what follows the row's prefix in the key.
    Pointer(&'static str),
    /// The value at the pointer written into the form: `{}` is the value.
    Written(&'static str, &'static str),
    /// «fuente: …» under a value: the `fuente` of the card row whose key is this one without
    /// its `fuente-` (`attr-fuente-material` → `attr-material`).
    CardSource,
    /// The key at the pointer said in the window's words, which the CLI gives too.
    Named(&'static str, Naming),
}

/// How the window says a key the CLI gives.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Naming {
    /// A vertical datum: its `nombre` in `datums_verticales` of `redes esquema`.
    Datum,
    /// A family: its `etiqueta` in `familias` of `redes esquema`, then « · » and the name of the
    /// network the card's `red` names.
    FamilyAndNetwork,
    /// A subtype: its `etiqueta` among the `subtipos` of the card's family in `redes esquema`.
    Subtype,
    /// A review state: the key with its first letter in capitals (`pendiente` → `Pendiente`).
    Capitalised,
}

impl Shows {
    pub(crate) fn is_datum(self) -> bool {
        !matches!(self, Shows::Action)
    }
}

pub(crate) struct Row {
    pub(crate) keys: Keys,
    pub(crate) route: Route,
}

const fn exact(key: &'static str, route: Route) -> Row {
    Row {
        keys: Keys::Exact(key),
        route,
    }
}

const fn prefix(key: &'static str, route: Route) -> Row {
    Row {
        keys: Keys::Prefix(key),
        route,
    }
}

const fn shown(why: &'static str) -> Route {
    Route::Presentation(why)
}

const fn card() -> Route {
    Route::Command(OBJECT_CARD, Shows::CardRow)
}

const fn info(pointer: &'static str) -> Route {
    Route::Command(PROJECT_INFO, Shows::Pointer(pointer))
}

const fn does(command: &'static str) -> Route {
    Route::Command(command, Shows::Action)
}

pub(crate) const OBJECT_CARD: &str = "objeto ver";
pub(crate) const PROJECT_INFO: &str = "proyecto info";

/// The keys `keyboard::on_key` answers to are named `tecla-<chord>` in [`PARIDAD`].
pub(crate) const SHORTCUT: &str = "tecla-";

/// Every `op` of `COMMAND_SPECS` and the command of `redes esquema` that applies it by itself
/// (CA-23: none is only for a batch).
pub(crate) const OP_COMMANDS: &[(&str, &str)] = &[
    ("aprobar_objeto", "objeto aprobar"),
    ("observar", "objeto observar"),
    ("cerrar_observacion", "objeto cerrar-observacion"),
    ("reabrir_objeto", "objeto reabrir"),
    ("aprobar_proyecto", "proyecto aprobar"),
    ("importar_plan", "importar plan"),
    ("importar_dxf", "importar dxf"),
    ("importar_topografia", "importar topografia"),
    ("importar_catalogo", "importar catalogo"),
    ("importar_ortofoto", "importar ortofoto"),
    ("reimportar", "importar reimportar"),
    ("elegir_superficie_referencia", "superficie referencia"),
    ("quitar_superficie", "superficie quitar"),
    ("guardar_reglas_validacion", "validar"),
    ("asignar_elemento", "biblioteca fijar"),
    ("asignar_piezas_horneadas", "biblioteca hornear"),
    ("aspecto_terreno", "terreno aspecto"),
];

/// Why a key is only how the window looks: the reasons repeat, so they are named once.
const CONTAINER: &str = "contenedor: agrupa otras claves y no muestra un dato propio";
const CAMERA: &str = "cámara: desde dónde se mira (docs/04, «Vista»); no cambia el proyecto";
const DRAWING_MODE: &str =
    "modo de dibujo de la ventana (corte, rayos X, explosión); no cambia el proyecto";
const VIEW_LAYER: &str =
    "capa de vista: muestra u oculta en la ventana; no cambia el proyecto (D74)";
const SELECTION: &str =
    "selección y encuadre de la ventana; los datos del objeto los da `objeto ver`";
const DROP: &str = "«⌄» de un grupo de la cinta y su panel: despliega los ajustes del grupo";
const TERRAIN_LOOK: Route = Route::Op("aspecto_terreno");
const LIST: Route = Route::Command("objeto lista", Shows::Action);

/// The table: one row for each key, or family of keys, of the window.
pub(crate) const PARIDAD: &[Row] = &[
    // The window's frame and its containers.
    exact("kit-root", shown(CONTAINER)),
    exact("marco", shown(CONTAINER)),
    exact("barra-lateral", shown(CONTAINER)),
    exact("cabecera", shown(CONTAINER)),
    exact("cinta", shown(CONTAINER)),
    exact("cinta-panel", shown(CONTAINER)),
    prefix("grupo-", shown("rótulo de un grupo de la cinta")),
    prefix(
        "pestana-",
        shown("pestaña de la cinta: qué grupo de botones se ve"),
    ),
    exact("viewport", shown(CONTAINER)),
    exact("rows", shown(CONTAINER)),
    exact(
        "vista-3d",
        shown("la vista 3D: dibujo de la red (`redes vista` da su SVG)"),
    ),
    exact(
        "plano3d",
        shown("la vista 3D: dibujo de la red (`redes vista` da su SVG)"),
    ),
    exact("barra-vidrio", shown(CONTAINER)),
    exact(
        "barra-aviso",
        shown("avisos de la ventana; la CLI da los suyos en `diagnostics`"),
    ),
    exact(
        "barra-revision",
        shown("barra de estado: cámara, avisos y «revisión al día» (auditoría, fila 60)"),
    ),
    exact("inspector", shown(CONTAINER)),
    exact("inspector-cuerpo", shown(CONTAINER)),
    exact(
        "inspector-geometria",
        shown("encabezado de la sección «Geometría» del inspector"),
    ),
    exact("header", shown("cabecera del desplegable de la cinta")),
    exact("title", shown("título del desplegable de la cinta")),
    exact("close", shown("cierra el desplegable de la cinta")),
    exact("body", shown(CONTAINER)),
    // Each «⌄» of the ribbon (`ribbon::DROPS`): it drops its group's settings, whose keys follow.
    exact("cinta-hallazgos", shown(DROP)),
    exact("cinta-hallazgos-panel-trigger", shown(DROP)),
    exact("cinta-hallazgos-panel-content", shown(DROP)),
    exact("cinta-rendimiento", shown(DROP)),
    exact("cinta-rendimiento-panel-trigger", shown(DROP)),
    exact("cinta-rendimiento-panel-content", shown(DROP)),
    exact("cinta-superficies", shown(DROP)),
    exact("cinta-superficies-panel-trigger", shown(DROP)),
    exact("cinta-superficies-panel-content", shown(DROP)),
    exact("cinta-luz", shown(DROP)),
    exact("cinta-luz-panel-trigger", shown(DROP)),
    exact("cinta-luz-panel-content", shown(DROP)),
    exact("cinta-rampa", shown(DROP)),
    exact("cinta-rampa-panel-trigger", shown(DROP)),
    exact("cinta-rampa-panel-content", shown(DROP)),
    exact("cinta-ortofoto", shown(DROP)),
    exact("cinta-ortofoto-panel-trigger", shown(DROP)),
    exact("cinta-ortofoto-panel-content", shown(DROP)),
    exact("cinta-curvas", shown(DROP)),
    exact("cinta-curvas-panel-trigger", shown(DROP)),
    exact("cinta-curvas-panel-content", shown(DROP)),
    exact("cinta-densidad", shown(DROP)),
    exact("cinta-densidad-panel-trigger", shown(DROP)),
    exact("cinta-densidad-panel-content", shown(DROP)),
    exact("cinta-suavizado", shown(DROP)),
    exact("cinta-suavizado-panel-trigger", shown(DROP)),
    exact("cinta-suavizado-panel-content", shown(DROP)),
    exact("cinta-obras", shown(DROP)),
    exact("cinta-obras-panel-trigger", shown(DROP)),
    exact("cinta-obras-panel-content", shown(DROP)),
    // The sidebar: the project, the search, the review card, the layers and the tree.
    exact(
        "estado-proyecto",
        shown(
            "rótulo del estado; el dato es `estado` de `proyecto info`, que el inspector muestra bajo proyecto-estado",
        ),
    ),
    exact("nombre-proyecto", info("/data/nombre")),
    exact("buscar-trigger", shown(CONTAINER)),
    exact("buscar-abrir", LIST),
    // The search open (Ctrl K): its field and what it lists are those of `objeto lista`.
    exact("buscar-content", shown(CONTAINER)),
    exact("buscar-scroll-area", shown(CONTAINER)),
    exact("results", shown(CONTAINER)),
    exact("list", shown(CONTAINER)),
    exact("search", LIST),
    exact("value", LIST),
    exact("input", LIST),
    prefix("buscar-option-", LIST),
    exact(
        "revision",
        shown(
            "tarjeta Revisión: avance de `revision_objetos` de `proyecto info` (auditoría, fila 56)",
        ),
    ),
    exact("revision-barra", shown("barra de avance de la revisión")),
    prefix("revision-", LIST),
    exact("capa-agua", shown(VIEW_LAYER)),
    exact("capa-alcantarillado", shown(VIEW_LAYER)),
    exact("capa-comunes", shown(VIEW_LAYER)),
    exact("capa-terreno", shown(VIEW_LAYER)),
    exact("capa-agua-cuenta", info("/data/capas/agua")),
    exact(
        "capa-alcantarillado-cuenta",
        info("/data/capas/saneamiento"),
    ),
    exact("capa-comunes-cuenta", info("/data/capas/comun")),
    exact(
        "capa-terreno-cuenta",
        Route::Command(
            PROJECT_INFO,
            Shows::Written("/data/terreno/puntos", "{} pts"),
        ),
    ),
    exact(
        "red-cuenta",
        Route::Command(PROJECT_INFO, Shows::Written("/data/objetos", "{} objetos")),
    ),
    exact("red-sitio", shown(CONTAINER)),
    exact("red-arbol", shown(CONTAINER)),
    prefix("red-capa-", LIST),
    prefix("familia-", LIST),
    Row {
        keys: Keys::ObjectCode,
        route: shown(SELECTION),
    },
    // The header: where the selection is, and its two buttons.
    exact(
        "ruta",
        shown("ruta red › familia › código de la selección (auditoría, fila 59)"),
    ),
    exact(
        "ruta-codigo",
        shown("ruta red › familia › código de la selección (auditoría, fila 59)"),
    ),
    exact("cab-validar", does("validar")),
    exact(
        "cab-validacion",
        shown("recuento de la última validación de la ventana; `validar` da `resumen`"),
    ),
    exact("cab-exportar-dxf", does("exportar dxf")),
    // The ribbon's «Revisión».
    exact("cinta-aprobar", Route::Op("aprobar_objeto")),
    exact("cinta-observar", Route::Op("observar")),
    exact("cinta-reabrir", Route::Op("reabrir_objeto")),
    exact("btn-aprobar-proyecto", Route::Op("aprobar_proyecto")),
    exact("btn-validar", does("validar")),
    exact(
        "validacion-cuenta",
        shown("recuento de la última validación de la ventana; `validar` da `resumen`"),
    ),
    exact("hallazgos", shown(CONTAINER)),
    prefix(
        "hallazgo-",
        shown(
            "hallazgo de la última validación de la ventana: cada uno es una fila de `data.hallazgos` de `validar`; ir a él es cámara y selección (auditoría, filas 9 y 10)",
        ),
    ),
    prefix("filtro-", LIST),
    // The ribbon's «Vista» and the glass bar.
    exact("btn-planta", shown(CAMERA)),
    exact("btn-iso", shown(CAMERA)),
    exact("btn-vista-perfil", shown(CAMERA)),
    exact("btn-encuadrar", shown(CAMERA)),
    exact("btn-foco", shown(CAMERA)),
    prefix(
        "vidrio-btn-",
        shown("barra de vidrio: repite los botones de Vista (cámara y modos de dibujo)"),
    ),
    exact("btn-corte", shown(DRAWING_MODE)),
    exact("btn-corte-girar", shown(DRAWING_MODE)),
    exact(
        "btn-exageracion",
        shown("exageración vertical de la vista; `perfil --exageracion` es la del perfil"),
    ),
    exact("btn-rayos-x", shown(DRAWING_MODE)),
    exact("btn-explosion", shown(DRAWING_MODE)),
    exact("btn-salir", shown(DRAWING_MODE)),
    exact("btn-nodos", shown(VIEW_LAYER)),
    exact("btn-edificios", shown(VIEW_LAYER)),
    exact(
        "cinta-halo",
        shown("halo de la selección: preferencia de la app, nunca en el `.redes` (D152)"),
    ),
    exact("btn-tema-oscuro", shown("tema de la ventana")),
    exact("btn-tema-claro", shown("tema de la ventana")),
    exact(
        "rendimiento-gpu",
        shown("rendimiento: adaptador y detalle; no cambia datos (docs/04)"),
    ),
    exact(
        "leyenda-rampa",
        shown("leyenda de la rampa por cota de la vista"),
    ),
    exact(
        "leyenda-ortofoto",
        shown("leyenda de la ortofoto: `ortofoto` de `proyecto info` (auditoría, fila 39)"),
    ),
    exact(
        "leyenda-densidad",
        shown("leyenda de la densidad: `densidad` de `terreno aspecto` (cli_equals_app, CA-16)"),
    ),
    exact("leyenda-suavizado", shown("leyenda de la vista suavizada")),
    exact(
        "luz-seleccion",
        shown("luz cálida del halo de la selección (D152)"),
    ),
    exact("anillo-seleccion", shown("anillo de la selección")),
    prefix(
        crate::side_pipe_mark::KEY_PREFIX,
        shown(
            "marca del aviso `cambio_direccion` de `validar`: el tubo que entra de costado en una válvula, en ámbar (D154)",
        ),
    ),
    // The ribbon's «Terreno»: how the terrain is drawn, one `aspecto_terreno` each.
    exact("btn-sombreado", TERRAIN_LOOK),
    prefix("luz-", TERRAIN_LOOK),
    prefix("rampa-", TERRAIN_LOOK),
    prefix("curvas-", TERRAIN_LOOK),
    prefix("densidad-", TERRAIN_LOOK),
    prefix("suavizado-", TERRAIN_LOOK),
    exact("suavizado-nota", shown("nota de la vista suavizada")),
    prefix("ortofoto-", TERRAIN_LOOK),
    prefix(
        "obras-",
        shown("obras visibles: alcance, estilo y margen de la vista; no se guardan (docs/04)"),
    ),
    exact("superficies", shown(CONTAINER)),
    prefix(
        "superficie-ver-",
        shown("superficie visible u oculta: solo la vista (docs/04)"),
    ),
    prefix(
        "superficie-referencia-",
        Route::Op("elegir_superficie_referencia"),
    ),
    // The ribbon's «Proyecto».
    exact(
        "btn-guardar",
        shown(
            "la CLI no tiene cambios sin guardar: cada orden que cambia guarda una vez (regla canal-unico-de-cambios)",
        ),
    ),
    exact("btn-deshacer", Route::Decided("docs/25 §2.2")),
    exact("btn-rehacer", Route::Decided("docs/25 §2.2")),
    exact("btn-reimportar", Route::Op("reimportar")),
    exact("btn-acta-html", does("acta")),
    exact("btn-acta-csv", does("acta")),
    exact("btn-exportar-dxf", does("exportar dxf")),
    exact("btn-exportar-geojson", does("exportar geojson")),
    exact("btn-exportar-gltf", does("exportar gltf")),
    exact("btn-exportar-cantidades", does("cantidades")),
    exact("btn-exportar-planta", does("exportar planta")),
    exact("btn-exportar-perfiles", does("exportar perfiles")),
    // The keyboard.
    exact("tecla-ctrl+k", LIST),
    exact(
        "tecla-ctrl+s",
        shown(
            "guarda como «Guardar»: la CLI guarda en cada orden que cambia (regla canal-unico-de-cambios)",
        ),
    ),
    exact("tecla-ctrl+z", Route::Decided("docs/25 §2.2")),
    exact("tecla-ctrl+y", Route::Decided("docs/25 §2.2")),
    exact("tecla-f", shown(CAMERA)),
    exact(
        "tecla-h",
        shown("halo de la selección: preferencia de la app, nunca en el `.redes` (D152)"),
    ),
    exact("tecla-left", shown(CAMERA)),
    exact("tecla-right", shown(CAMERA)),
    exact("tecla-up", shown(CAMERA)),
    exact("tecla-down", shown(CAMERA)),
    // The inspector with nothing selected: the project.
    exact("proyecto-nombre", info("/data/nombre")),
    exact("proyecto-crs", info("/data/crs")),
    exact(
        "proyecto-datum-red",
        Route::Command(
            PROJECT_INFO,
            Shows::Named("/data/datum_vertical_red", Naming::Datum),
        ),
    ),
    exact(
        "proyecto-datum-terreno",
        Route::Command(
            PROJECT_INFO,
            Shows::Named("/data/terreno/datum_vertical", Naming::Datum),
        ),
    ),
    exact("proyecto-estado", info("/data/estado")),
    exact("proyecto-objetos", info("/data/objetos")),
    prefix("proyecto-procedencia-", info("/data/fuentes/{n}/archivo")),
    exact("terreno-puntos", info("/data/terreno/puntos")),
    exact("terreno-nodos-malla", info("/data/terreno/nodos_malla")),
    // The inspector of an object: the card `objeto ver` publishes, row for row.
    exact(
        "inspector-codigo",
        Route::Command(OBJECT_CARD, Shows::Pointer("/data/codigo")),
    ),
    exact(
        "inspector-familia",
        Route::Command(
            OBJECT_CARD,
            Shows::Named("/data/familia", Naming::FamilyAndNetwork),
        ),
    ),
    exact(
        "inspector-subtipo",
        Route::Command(OBJECT_CARD, Shows::Named("/data/subtipo", Naming::Subtype)),
    ),
    exact(
        "inspector-estado",
        Route::Command(
            OBJECT_CARD,
            Shows::Named("/data/estado", Naming::Capitalised),
        ),
    ),
    prefix("inspector-", card()),
    exact(
        "inspector-atributos",
        Route::Command(OBJECT_CARD, Shows::CardRowInCapitals),
    ),
    prefix("attr-", card()),
    exact(
        "attr-sin-dato",
        shown(
            "rótulo «sin dato en el origen» entre los atributos; la ficha da `valor: null` en cada uno (nota del orquestador, ticket 04)",
        ),
    ),
    prefix(
        "attr-fuente-",
        Route::Command(OBJECT_CARD, Shows::CardSource),
    ),
    prefix("dato-", card()),
    prefix("tramo-", card()),
    prefix(
        "tramo-fuente-",
        Route::Command(OBJECT_CARD, Shows::CardSource),
    ),
    prefix("longitud-", card()),
    prefix(
        "longitud-fuente-",
        Route::Command(OBJECT_CARD, Shows::CardSource),
    ),
    prefix("despiece-", card()),
    prefix("catalogo-", card()),
    prefix("elemento-", card()),
    exact("elemento-elegir", Route::Op("asignar_elemento")),
    prefix("pieza-", card()),
    prefix("dibujo-nota-", card()),
    prefix("ficha-", card()),
    exact("btn-ficha", does("ficha")),
    prefix("procedencia-", card()),
    exact("historial", shown(CONTAINER)),
    prefix("historial-", card()),
    exact("aforador-funcion", card()),
    exact("btn-aprobar", Route::Op("aprobar_objeto")),
    exact("btn-observar", Route::Op("observar")),
    exact("btn-reabrir", Route::Op("reabrir_objeto")),
    exact("obs-texto", Route::Op("observar")),
    exact("btn-anadir-obs", Route::Op("observar")),
    prefix("btn-cerrar-obs-", Route::Op("cerrar_observacion")),
    exact(
        "btn-acercar",
        shown("cámara: la vista de revisión de la selección (D153)"),
    ),
    // The profile strip.
    exact("perfil", shown(CONTAINER)),
    exact(
        "perfil-titulo",
        shown(
            "título del perfil del colector de la selección; el perfil lo da `perfil --colector`",
        ),
    ),
    exact(
        "perfil-plegar",
        shown("pliega la tira del perfil (auditoría, fila 64)"),
    ),
    exact(
        "perfil-exageracion",
        shown("exageración vertical del dibujo del perfil (`perfil --exageracion`)"),
    ),
    exact(
        "perfil-resumen",
        shown("resumen del perfil dibujado; `perfil --colector` da sus tramos y pozos"),
    ),
    exact("perfil-tabla", Route::Command("perfil", Shows::Action)),
    prefix(
        "perfil-tabla-",
        shown(
            "tabla de pozos y tramos del perfil: `pozos` y `tramos` de `perfil --colector` (auditoría, fila 62)",
        ),
    ),
    exact(
        "perfil-dibujo",
        shown("dibujo del perfil (`perfil --colector --salida` da el SVG)"),
    ),
    prefix(
        "perfil-seleccion",
        shown("marca de la selección en el perfil"),
    ),
    prefix("perfil-tramo-", shown(SELECTION)),
    prefix("perfil-pozo-", shown(SELECTION)),
];

/// The row that speaks for `key`: an exact one, else the longest prefix, else an object's code.
pub(crate) fn row_of(key: &str, codes: &[String]) -> Option<&'static Row> {
    let exact_row = PARIDAD
        .iter()
        .find(|r| matches!(r.keys, Keys::Exact(k) if k == key));
    exact_row
        .or_else(|| {
            PARIDAD
                .iter()
                .filter_map(|r| match r.keys {
                    Keys::Prefix(p) if key.starts_with(p) => Some((p.len(), r)),
                    _ => None,
                })
                .max_by_key(|(len, _)| *len)
                .map(|(_, r)| r)
        })
        .or_else(|| {
            codes
                .iter()
                .any(|c| c == key)
                .then(|| PARIDAD.iter().find(|r| matches!(r.keys, Keys::ObjectCode)))
                .flatten()
        })
}

/// What follows the row's prefix in `key` (`procedencia-2` → `2`), for a pointer's `{n}`.
fn suffix_of(row: &Row, key: &str) -> String {
    match row.keys {
        Keys::Prefix(p) => key[p.len()..].to_string(),
        _ => String::new(),
    }
}

/// CA-22: the keys without a row, each once, in the order given.
pub(crate) fn unrowed<'a>(
    keys: impl IntoIterator<Item = &'a str>,
    codes: &[String],
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in keys {
        if row_of(key, codes).is_none() && !out.iter().any(|k| k == key) {
            out.push(key.to_string());
        }
    }
    out
}

/// CA-23: what is wrong with the routes of `rows`: an `op` outside `COMMAND_SPECS`, a command
/// outside `commands` (the `nombre` of `redes esquema`), a decision that `decisions` (docs/22) or
/// `facade` (docs/25) does not hold, a presentation without its reason, or a row still pending.
pub(crate) fn broken_routes(
    rows: &[Row],
    commands: &[String],
    decisions: &str,
    facade: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    for row in rows {
        let at = format!("{:?}", row.keys);
        match row.route {
            Route::Op(op) => {
                if !api::lote::COMMAND_SPECS.iter().any(|s| s.op == op) {
                    out.push(format!("{at}: el op {op} no está en COMMAND_SPECS"));
                }
            }
            Route::Command(command, _) => {
                if !commands.iter().any(|c| c == command) {
                    out.push(format!(
                        "{at}: la orden «{command}» no está en redes esquema"
                    ));
                }
            }
            Route::Presentation(why) => {
                if why.trim().is_empty() {
                    out.push(format!("{at}: «presentación» sin motivo"));
                }
            }
            Route::Decided(cite) => {
                if !decision_exists(cite, decisions, facade) {
                    out.push(format!(
                        "{at}: la decisión «{cite}» no existe en docs/22 ni en docs/25"
                    ));
                }
            }
        }
        if is_pending(row.route) {
            out.push(format!("{at}: fila pendiente"));
        }
    }
    out
}

/// A route left for later: a presentation or a decision that says it is pending.
fn is_pending(route: Route) -> bool {
    match route {
        Route::Presentation(text) | Route::Decided(text) => {
            text.to_lowercase().contains("pendiente")
        }
        _ => false,
    }
}

/// `D148` is a row `| D148 |` of docs/22; `docs/25 §2.2` a heading `2.2` of docs/25.
fn decision_exists(cite: &str, decisions: &str, facade: &str) -> bool {
    if let Some(section) = cite.strip_prefix("docs/25 §") {
        return !section.is_empty()
            && facade.lines().any(|l| {
                l.trim_start_matches('#')
                    .trim_start()
                    .starts_with(&format!("{section} "))
            });
    }
    cite.starts_with('D')
        && cite.len() > 1
        && cite[1..].chars().all(|c| c.is_ascii_digit())
        && decisions
            .lines()
            .any(|l| l.starts_with(&format!("| {cite} |")))
}

/// CA-23: each `op` of `COMMAND_SPECS` has its own command in `commands` by `table` (as
/// [`OP_COMMANDS`]), and `table` names no other `op`.
pub(crate) fn ops_without_command(table: &[(&str, &str)], commands: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for spec in api::lote::COMMAND_SPECS {
        match table.iter().find(|(op, _)| *op == spec.op) {
            None => out.push(format!("{}: solo lote (sin orden propia)", spec.op)),
            Some((_, command)) if !commands.iter().any(|c| c == command) => {
                out.push(format!("{}: «{command}» no está en redes esquema", spec.op));
            }
            Some(_) => {}
        }
    }
    for (op, _) in table {
        if !api::lote::COMMAND_SPECS.iter().any(|s| s.op == *op) {
            out.push(format!("{op}: no está en COMMAND_SPECS"));
        }
    }
    out
}

/// The text a keyed element writes (as `card_parity_tests`): a label is its own name; a row is
/// what follows its label, the number and its unit joined again by a space.
pub(crate) fn written(node: &Json) -> String {
    let mut leaves = Vec::new();
    leaf_names(node, &mut leaves);
    match leaves.as_slice() {
        [only] => only.clone(),
        [_label, values @ ..] => values
            .iter()
            .filter(|v| !v.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" "),
        [] => String::new(),
    }
}

fn leaf_names(node: &Json, out: &mut Vec<String>) {
    let children = node["children"].as_array().map_or(&[][..], Vec::as_slice);
    if children.is_empty() {
        out.push(node["name"].as_str().unwrap_or_default().to_string());
    }
    for c in children {
        leaf_names(c, out);
    }
}

/// Every keyed element of an accessibility tree, in the order drawn, and every pressable one
/// without a key (by its name): a press the table cannot name.
pub(crate) fn keyed<'a>(
    node: &'a Json,
    out: &mut Vec<(String, &'a Json)>,
    unkeyed: &mut Vec<String>,
) {
    let pressable = node["actions"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == "click"));
    match node["key"].as_str() {
        Some(key) => out.push((key.to_string(), node)),
        None if pressable => unkeyed.push(node["name"].as_str().unwrap_or_default().to_string()),
        None => {}
    }
    for c in node["children"].as_array().map_or(&[][..], Vec::as_slice) {
        keyed(c, out, unkeyed);
    }
}

/// A JSON value as the window would write it: a string as is, a number as serde writes it.
fn as_text(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        Json::Null => "—".to_string(),
        other => other.to_string(),
    }
}

/// The row of the card of `objeto ver` with this `clave`.
fn card_row<'a>(card: &'a Json, key: &str) -> Option<&'a Json> {
    card["data"]["secciones"]
        .as_array()?
        .iter()
        .flat_map(|s| s["filas"].as_array().map_or(&[][..], Vec::as_slice))
        .find(|r| r["clave"] == key)
}

/// The text the card of `objeto ver` gives under `key`, if it has that row.
pub(crate) fn card_text(card: &Json, key: &str) -> Option<String> {
    card_row(card, key)
        .and_then(|r| r["texto"].as_str())
        .map(str::to_string)
}

/// CA-24: what the command of `key`'s row says, for the window's text to be equal to, character
/// for character; `None` when the row shows no datum. `envelope` gives the envelope of a command
/// on the same project, and `esquema` is `redes esquema`'s.
pub(crate) fn expected_text(
    key: &str,
    row: &Row,
    envelope: &mut dyn FnMut(&str) -> Json,
    esquema: &Json,
) -> Option<Result<String, String>> {
    let Route::Command(command, shows) = row.route else {
        return None;
    };
    if !shows.is_datum() {
        return None;
    }
    let env = envelope(command);
    let at_pointer = |pointer: &str| {
        let pointer = pointer.replace("{n}", &suffix_of(row, key));
        env.pointer(&pointer)
            .map(as_text)
            .ok_or(format!("«{command}» no trae {pointer}"))
    };
    let no_row = |row_key: &str| format!("la ficha de «{command}» no trae la fila {row_key}");
    Some(match shows {
        Shows::Action => return None,
        Shows::CardRow => card_text(&env, key).ok_or(no_row(key)),
        Shows::CardRowInCapitals => card_text(&env, key)
            .map(|t| t.to_uppercase())
            .ok_or(no_row(key)),
        Shows::Pointer(pointer) => at_pointer(pointer),
        Shows::Written(pointer, form) => at_pointer(pointer).map(|v| form.replace("{}", &v)),
        Shows::CardSource => {
            let of = key.replacen("-fuente-", "-", 1);
            card_row(&env, &of)
                .and_then(|r| r["fuente"].as_str())
                .map(|f| format!("fuente: {f}"))
                .ok_or(no_row(&of))
        }
        Shows::Named(pointer, naming) => {
            at_pointer(pointer).and_then(|v| named(naming, &v, &env, esquema))
        }
    })
}

/// The window's words for `value`, a key the CLI gives (see [`Naming`]).
fn named(naming: Naming, value: &str, env: &Json, esquema: &Json) -> Result<String, String> {
    let listed = |list: &str, field: &str, name: &str| {
        esquema["data"][list]
            .as_array()
            .and_then(|all| all.iter().find(|x| x["clave"] == value))
            .and_then(|x| x[field].as_str())
            .map(str::to_string)
            .ok_or(format!("redes esquema no nombra {name} {value:?}"))
    };
    match naming {
        Naming::Datum => listed("datums_verticales", "nombre", "el datum"),
        Naming::FamilyAndNetwork => {
            let family = listed("familias", "etiqueta", "la familia")?;
            let red = env["data"]["red"].as_str().unwrap_or_default();
            let network = api::escena::NetworkLayer::from_key(red)
                .ok_or(format!("«objeto ver» da la red {red:?}, que no es una red"))?;
            Ok(format!("{family} · {}", network.label()))
        }
        Naming::Subtype => {
            let family = env["data"]["familia"].as_str().unwrap_or_default();
            esquema["data"]["familias"]
                .as_array()
                .and_then(|all| all.iter().find(|f| f["clave"] == family))
                .and_then(|f| f["subtipos"].as_array())
                .and_then(|subs| subs.iter().find(|x| x["clave"] == value))
                .and_then(|x| x["etiqueta"].as_str())
                .map(str::to_string)
                .ok_or(format!(
                    "redes esquema no nombra el subtipo {value:?} de {family}"
                ))
        }
        Naming::Capitalised => {
            let mut chars = value.chars();
            Ok(chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect())
                .unwrap_or_default())
        }
    }
}

/// CA-24: the keyed elements whose text is not what their row's command gives, and how many
/// were compared. An element whose row shows no datum, or that has no row, is not compared here
/// (CA-22 sees the latter).
pub(crate) fn text_differences(
    found: &[(String, &Json)],
    codes: &[String],
    envelope: &mut dyn FnMut(&str) -> Json,
    esquema: &Json,
) -> (Vec<String>, usize) {
    let mut wrong = Vec::new();
    let mut compared = 0;
    for (key, node) in found {
        let Some(row) = row_of(key, codes) else {
            continue;
        };
        let Some(expected) = expected_text(key, row, envelope, esquema) else {
            continue;
        };
        compared += 1;
        let shown = written(node);
        match expected {
            Ok(text) if text == shown => {}
            Ok(text) => wrong.push(format!("{key}: la ventana {shown:?}, la orden {text:?}")),
            Err(why) => wrong.push(format!("{key}: {why} (la ventana {shown:?})")),
        }
    }
    (wrong, compared)
}
