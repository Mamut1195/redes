//! Validación **geométrica** de la red importada (F13-01): las comprobaciones que el revisor
//! haría a mano sobre cotas, diámetros y trazados. No es hidráulica ni normativa:
//!
//! - Los umbrales son del usuario ([`ReglasValidacion`]). Los valores por defecto son una
//!   referencia típica, no una norma: cada proyecto los ajusta a la suya.
//! - Solo se mide lo que trajo el origen. Si falta un dato para evaluar una regla en un objeto,
//!   el resultado es «no evaluable (falta X)», nunca un valor supuesto (D4). La única excepción
//!   es la **cota segura**: si, aun sin contar lo que falta, la regla ya se incumple (p. ej. el
//!   recubrimiento sobre la solera ya es menor que el mínimo), el incumplimiento es cierto y se
//!   informa diciendo qué no se contó.
//! - Núcleo puro: sin E/S. La CLI (`redes validar`) y la app lo llaman igual.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::base::{Rango, ReglasValidacion};
use crate::catalogue::{Assignment, Material, Network, network_of_link, network_of_node};
use crate::families::{Category, caps, family};
use crate::family_key::Family;
use crate::geom::{P2, closest_on_segment};
use crate::model::{COTA_SOLERA, COTA_VERTICES, LengthMeasure, Link, Node, Project};
use crate::routing::Verdict;
use crate::topology::{Topology, es_a_presion};
use crate::zone::Member;

mod bend_angle;
mod element;
mod ground;
mod integrity;
mod joints;
mod outlet;
mod threshold_source;
pub use bend_angle::BEND_ANGLE_TOLERANCE;
pub use element::{
    SUPPORT_DISCREPANCY_NOTE, SUPPORT_DISCREPANCY_SOURCE, SUPPORT_TOLERANCE, drawing_notes,
    support_discrepancy,
};
pub use ground::{GROUND_TOLERANCE, NO_REFERENCE_SURFACE};
pub use integrity::FREE_END;
pub use threshold_source::{
    CATALOGUE_LIMIT, GEOMETRIC_RULE, NO_BEND_ANGLE_TOLERANCE, NO_GROUND_TOLERANCE,
    NO_POSITION_TOLERANCE, REDES_REFERENCE, STRAIGHT_PIECE_TURN, UNDECLARED_PROJECT_THRESHOLD,
    rules_file_label,
};

/// Reglas, en el orden en que se informan: `(clave, descripción)`.
pub const REGLAS: &[(&str, &str)] = &[
    (
        "contrapendiente",
        "tramo de gravedad cuya solera sube en el sentido declarado",
    ),
    (
        "pendiente",
        "pendiente medida (soleras y longitud en planta) fuera del rango del sistema",
    ),
    (
        "salto_pozo",
        "salto de solera a la llegada de un pozo sin subtipo de caída",
    ),
    (
        "salida_sobre_llegada",
        "solera (o clave, si es la cota declarada) de salida de un pozo por encima de la de un tramo que llega",
    ),
    (
        "recubrimiento",
        "rasante − (solera + DI + espesor) menor que el mínimo",
    ),
    (
        "profundidad_pozo",
        "tapa (o terreno) − solera del pozo mayor que el máximo",
    ),
    (
        "tapa_terreno",
        "rasante (o, sin ella, tapa) declarada del nodo que se aparta de la superficie de referencia más que la tolerancia del usuario",
    ),
    (
        "fuera_terreno",
        "nodo o tramo sin superficie de referencia (TIN) debajo",
    ),
    (
        "separacion",
        "agua potable demasiado cerca del alcantarillado (horizontal y vertical, agua arriba)",
    ),
    (
        "dn_aguas_abajo",
        "DN de salida menor que el de una llegada en gravedad",
    ),
    ("tramo_huerfano", "tramo con un extremo que no existe"),
    ("nodo_aislado", "nodo de red sin ningún tramo ni enlace"),
    (
        "longitud",
        "longitud declarada distinta de la medida (en planta y 3D)",
    ),
    (
        "cambio_direccion",
        "cambio de dirección en planta o de pendiente que el catálogo del tramo no cubre: radio de curvatura (flexible), codo o deflexión de junta (rígido); en vértices, accesorios y válvulas; una válvula en un quiebre sin codo es aviso (D150)",
    ),
    (
        "angulo_codo",
        "codo cuyo `angulo` declarado se aparta de la desviación en planta de sus dos tramos más que la tolerancia del usuario (se dibuja el declarado)",
    ),
    (
        "zona_catalogo_doble",
        "objeto en dos zonas que tienen catálogo del mismo material: la entrega debe decir cuál",
    ),
    (
        "zona_borde",
        "tramo que cruza el borde de una zona de polígono (parte del trazado dentro): no es de la zona",
    ),
    (
        "extremo_suelto",
        "extremo de tramo que no llega a su nodo (planta declarada del nodo + tolerancia)",
    ),
    (
        "puerto_libre",
        "válvula, accesorio o hidrante con menos tramos que bocas, sin `extremo_libre` en el plan",
    ),
    (
        "union_incompatible",
        "tramo y boca de pieza con distinto DN, material o clase sin reducción ni adaptador",
    ),
    (
        "brida_discrepante",
        "unión bridada cuyas dos caras declaran DN o taladrado distinto (D117): se marca, no se corrige, y la lista de materiales dice «—»",
    ),
    (
        "pieza_sin_especificacion",
        "pieza cuya tornillería, empaque o anillo de unión no tiene cantidad o especificación con fuente: nombra el dato del plan o el campo del catálogo que falta (informativo, D112)",
    ),
    (
        "duplicado",
        "dos objetos con el mismo código, o de la misma familia en el mismo sitio",
    ),
    (
        "piezas_solapadas",
        "pieza montada dentro de otra (planta declarada) sin un tramo que las una",
    ),
    (
        "cruce_sin_nodo",
        "dos tramos de la misma red que se cruzan en planta sin nodo común",
    ),
    (
        element::NOT_IN_LIBRARY,
        "nodo cuyo elemento de biblioteca no se encontró al importar: se dibuja su pieza de respaldo (docs/28 §8.4)",
    ),
    (
        element::CONNECTION,
        "conexión de un elemento de biblioteca sin tramo, o tramo sin conexión libre de su DN y su rumbo (se dibuja igual)",
    ),
    (
        element::PARAMETER,
        "parámetro del elemento de biblioteca que contradice el mismo dato del nodo (no se corrige)",
    ),
    (
        element::SUPPORT,
        "elemento fijado cuyo `apoyo` lo pondría a otra altura que sus bocas en el eje dibujado de sus tramos, más que la tolerancia del usuario (se dibuja en el eje, no se corrige; D149)",
    ),
];

/// Comprueba una lista de reglas (`--solo`): devuelve la primera desconocida.
pub fn regla_desconocida<'a>(solo: &[&'a str]) -> Option<&'a str> {
    solo.iter()
        .copied()
        .find(|s| !REGLAS.iter().any(|(k, _)| k == s))
}

/// Gravedad del hallazgo. `NoEvaluable` no es un incumplimiento: falta un dato. `Informativo`
/// tampoco: la regla se cumple, pero de un modo que el revisor debe conocer (p. ej. un giro que
/// cubren un codo del catálogo y la deflexión de la junta, decisión del usuario del 29/11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severidad {
    Grave,
    Aviso,
    Informativo,
    NoEvaluable,
}

impl Severidad {
    pub fn key(self) -> &'static str {
        match self {
            Severidad::Grave => "grave",
            Severidad::Aviso => "aviso",
            Severidad::Informativo => "informativo",
            Severidad::NoEvaluable => "no_evaluable",
        }
    }
}

/// Un resultado de una regla sobre uno o varios objetos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hallazgo {
    pub regla: String,
    pub severidad: Severidad,
    /// Códigos de los objetos implicados; el primero es el principal (al que se va con un clic).
    pub objetos: Vec<String>,
    /// Valor medido (en `unidad`); `None` si no se pudo medir.
    pub medido: Option<f64>,
    /// Umbral con el que se comparó.
    pub umbral: Option<f64>,
    pub unidad: String,
    pub mensaje: String,
    /// Dato que faltó (solo en `no_evaluable` o cuando el valor es una cota segura).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub falta: Option<String>,
    /// Ubicación en planta `[E, N]` (coordenadas del proyecto).
    pub ubicacion: Option<[f64; 2]>,
    /// Chainage in plan from the start of the link where the finding lies (m), for the rules
    /// that sample along a link (RD-I4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abscisa: Option<f64>,
    /// Where the threshold the finding was judged against comes from (D28): a threshold without
    /// its source reads as a norm, and Redes' reference values are not one.
    #[serde(rename = "fuente_umbral", default)]
    pub threshold_source: String,
}

/// Recuento por regla.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResumenRegla {
    pub regla: String,
    pub descripcion: String,
    /// Objetos (o pares) en que se pudo evaluar la regla.
    pub evaluados: usize,
    pub incumplen: usize,
    pub no_evaluables: usize,
    /// Cumplen, con un aviso informativo (no es incumplimiento).
    pub informativos: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Informe {
    pub hallazgos: Vec<Hallazgo>,
    pub resumen: Vec<ResumenRegla>,
}

impl Informe {
    pub fn incumplen(&self) -> usize {
        self.resumen.iter().map(|r| r.incumplen).sum()
    }
    pub fn no_evaluables(&self) -> usize {
        self.resumen.iter().map(|r| r.no_evaluables).sum()
    }
    pub fn informativos(&self) -> usize {
        self.resumen.iter().map(|r| r.informativos).sum()
    }
}

/// Valida el proyecto. `solo`: limita a esas reglas (claves de [`REGLAS`]); `None` = todas.
pub fn validar(p: &Project, reglas: &ReglasValidacion, solo: Option<&[&str]>) -> Informe {
    let activa = |k: &str| solo.is_none_or(|s| s.contains(&k));
    let topo = Topology::build(p);
    let mut cx = Cx::default();
    if activa("contrapendiente") {
        contrapendiente(p, &topo, &mut cx);
    }
    if activa("pendiente") {
        pendiente(p, reglas, &mut cx);
    }
    if activa("salto_pozo") {
        salto_pozo(p, reglas, &mut cx);
    }
    if activa("salida_sobre_llegada") {
        outlet::outlet_above_inlet(p, &mut cx);
    }
    if activa("recubrimiento") {
        recubrimiento(p, reglas, &mut cx);
    }
    if activa("profundidad_pozo") {
        profundidad_pozo(p, reglas, &mut cx);
    }
    if activa("tapa_terreno") {
        ground::cover_vs_ground(p, reglas.tapa_terreno_tolerancia_m, &mut cx);
    }
    if activa("fuera_terreno") {
        ground::off_the_ground(p, &mut cx);
    }
    if activa("separacion") {
        separacion(p, reglas, &mut cx);
    }
    if activa("dn_aguas_abajo") {
        dn_aguas_abajo(p, &topo, &mut cx);
    }
    if activa("tramo_huerfano") {
        tramo_huerfano(p, &mut cx);
    }
    if activa("nodo_aislado") {
        nodo_aislado(p, &topo, &mut cx);
    }
    if activa("longitud") {
        longitud(p, reglas, &mut cx);
    }
    if activa("cambio_direccion") {
        change_of_direction(p, &mut cx);
    }
    if activa("angulo_codo") {
        bend_angle::bend_angle(p, reglas.codo_angulo_tolerancia_grados, &mut cx);
    }
    if activa("zona_catalogo_doble") {
        zone_catalogue_overlap(p, &mut cx);
    }
    if activa("zona_borde") {
        zone_edge(p, &mut cx);
    }
    integrity_rules(p, reglas, &activa, &mut cx);
    element_rules(p, reglas, &activa, &mut cx);
    let sources = threshold_source::ThresholdSources::new(reglas);
    for finding in cx
        .hallazgos
        .iter_mut()
        .filter(|h| h.threshold_source.is_empty())
    {
        finding.threshold_source = sources.of_finding(p, finding);
    }

    let orden = |r: &str| REGLAS.iter().position(|(k, _)| *k == r).unwrap_or(99);
    cx.hallazgos.sort_by(|a, b| {
        (a.severidad, orden(&a.regla), &a.objetos).cmp(&(b.severidad, orden(&b.regla), &b.objetos))
    });
    let resumen = REGLAS
        .iter()
        .filter(|(k, _)| activa(k))
        .map(|(k, d)| {
            let c = cx.cuentas.get(k).copied().unwrap_or_default();
            ResumenRegla {
                regla: k.to_string(),
                descripcion: d.to_string(),
                evaluados: c.evaluated,
                incumplen: c.failed,
                no_evaluables: c.not_evaluable,
                informativos: c.informative,
            }
        })
        .collect();
    Informe {
        hallazgos: cx.hallazgos,
        resumen,
    }
}

/// A rule that compares drawn positions within the project's tolerance.
type PositionRule = fn(&Project, f64, &mut Cx);

/// The network integrity rules (F20-12); the ones that compare drawn positions need the
/// project's tolerance.
fn integrity_rules(
    p: &Project,
    reglas: &ReglasValidacion,
    active: &dyn Fn(&str) -> bool,
    cx: &mut Cx,
) {
    let tolerance = reglas.tolerancia_posicion_m;
    let by_tolerance: [(&'static str, PositionRule); 3] = [
        ("extremo_suelto", integrity::loose_ends),
        ("piezas_solapadas", integrity::overlapping_pieces),
        ("cruce_sin_nodo", integrity::crossings),
    ];
    for (rule, check) in by_tolerance {
        match (active(rule), tolerance) {
            (false, _) => {}
            (true, Some(t)) => check(p, t, cx),
            (true, None) => integrity::tolerance_missing(cx, rule),
        }
    }
    if active("puerto_libre") {
        integrity::free_ports(p, cx);
    }
    if active("union_incompatible") {
        integrity::joint_mismatch(p, cx);
    }
    joints::joint_rules(p, active, cx);
    if active("duplicado") {
        integrity::duplicates(p, tolerance, cx);
    }
}

type ElementRule = (&'static str, fn(&Project, &mut Cx));

/// The library elements of the nodes (F25-05).
fn element_rules(
    p: &Project,
    reglas: &ReglasValidacion,
    active: &dyn Fn(&str) -> bool,
    cx: &mut Cx,
) {
    let rules: [ElementRule; 3] = [
        (element::NOT_IN_LIBRARY, element::not_in_library),
        (element::CONNECTION, element::connections),
        (element::PARAMETER, element::parameters),
    ];
    for (rule, check) in rules {
        if active(rule) {
            check(p, cx);
        }
    }
    if active(element::SUPPORT) {
        element::support(p, reglas, cx);
    }
}

// ---------------------------------------------------------------------------------------------
// Acumulador

#[derive(Clone, Copy, Default)]
struct Counts {
    evaluated: usize,
    failed: usize,
    not_evaluable: usize,
    informative: usize,
}

#[derive(Default)]
struct Cx {
    hallazgos: Vec<Hallazgo>,
    cuentas: BTreeMap<&'static str, Counts>,
}

impl Cx {
    fn cumple(&mut self, regla: &'static str) {
        self.cuentas.entry(regla).or_default().evaluated += 1;
    }
    fn incumple(&mut self, regla: &'static str, h: Hallazgo) {
        let c = self.cuentas.entry(regla).or_default();
        c.evaluated += 1;
        c.failed += 1;
        self.hallazgos.push(h);
    }
    /// The whole rule cannot run: one finding for it, with no object.
    fn rule_not_evaluable(&mut self, regla: &'static str, falta: &str) {
        self.cuentas.entry(regla).or_default().not_evaluable += 1;
        self.hallazgos.push(Hallazgo {
            regla: regla.into(),
            severidad: Severidad::NoEvaluable,
            objetos: Vec::new(),
            medido: None,
            umbral: None,
            unidad: String::new(),
            mensaje: format!("{regla}: no evaluable en todo el proyecto (falta {falta})"),
            falta: Some(falta.into()),
            ubicacion: None,
            abscisa: None,
            threshold_source: String::new(),
        });
    }
    /// The rule holds, with a notice the reviewer should read.
    fn inform(&mut self, regla: &'static str, h: Hallazgo) {
        let c = self.cuentas.entry(regla).or_default();
        c.evaluated += 1;
        c.informative += 1;
        self.hallazgos.push(h);
    }
    fn no_evaluable(
        &mut self,
        regla: &'static str,
        objetos: Vec<String>,
        falta: &str,
        ubicacion: Option<P2>,
    ) {
        self.cuentas.entry(regla).or_default().not_evaluable += 1;
        self.hallazgos.push(Hallazgo {
            regla: regla.into(),
            severidad: Severidad::NoEvaluable,
            mensaje: format!("{}: no evaluable (falta {falta})", objetos.join(" / ")),
            objetos,
            medido: None,
            umbral: None,
            unidad: String::new(),
            falta: Some(falta.into()),
            ubicacion: ubicacion.map(|q| [q.x, q.y]),
            abscisa: None,
            threshold_source: String::new(),
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn hallazgo(
    regla: &str,
    severidad: Severidad,
    objetos: Vec<String>,
    medido: f64,
    umbral: f64,
    unidad: &str,
    mensaje: String,
    ubicacion: Option<P2>,
) -> Hallazgo {
    Hallazgo {
        regla: regla.into(),
        severidad,
        objetos,
        medido: Some(medido),
        umbral: Some(umbral),
        unidad: unidad.into(),
        mensaje,
        falta: None,
        ubicacion: ubicacion.map(|q| [q.x, q.y]),
        abscisa: None,
        threshold_source: String::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// Lectores sin suposiciones

fn categoria(family_key: &str) -> Option<Category> {
    family(family_key).map(|f| f.category)
}

/// Tramo de alcantarillado por gravedad (las reglas de pendiente aplican). El sifón invertido
/// baja y sube por diseño: queda fuera.
fn es_gravedad(l: &Link) -> bool {
    categoria(&l.family) == Some(Category::Saneamiento)
        && !es_a_presion(&l.family, &l.ty)
        && !Family::InvertedSiphon.is(&l.family)
}

fn rango_de<'a>(l: &Link, r: &'a ReglasValidacion) -> (&'static str, &'a Rango) {
    if l.ty == "colector_pluvial" || Family::Channel.is(&l.family) {
        ("pluvial", &r.pendiente_pluvial)
    } else if l.ty == "colector_combinado" {
        ("combinado", &r.pendiente_combinado)
    } else {
        ("sanitario", &r.pendiente_sanitario)
    }
}

/// Solera en el vértice `i` del trazado, si es dato: en los extremos la declarada (o la del
/// trazado si es dato); en los intermedios, solo si sus cotas no se interpolaron (F12-15). A path
/// declared on the axis or the crown has no invert: it is never converted (D27).
fn solera_vertice(l: &Link, i: usize) -> Option<f64> {
    let n = l.path.len();
    if n == 0 || i >= n || !l.heights_are_inverts() {
        return None;
    }
    let trazado = (!l.falta(COTA_SOLERA)).then(|| l.path[i].z);
    if i == 0 {
        l.cota_solera_inicio.or(trazado)
    } else if i == n - 1 {
        l.cota_solera_fin.or(trazado)
    } else if l.falta(COTA_VERTICES) {
        None
    } else {
        trazado
    }
}

/// Diámetro interior declarado (m). El DN es una designación comercial: no se usa como DI.
fn di_m(l: &Link) -> Option<f64> {
    l.num("diametro_interior")
        .filter(|d| d.is_finite() && *d > 0.0)
        .map(|d| d / 1000.0)
}

/// Espesor de pared declarado (m), o derivado de DE y DI declarados, los dos en mm (D71).
fn espesor_m(l: &Link) -> Option<f64> {
    l.num("espesor_pared")
        .filter(|e| e.is_finite() && *e > 0.0)
        .or_else(|| {
            let de = l
                .num("diametro_exterior")
                .filter(|d| *d > 0.0)
                .map(|d| d / 1000.0)?;
            let e = (de - di_m(l)?) * 0.5;
            (e > 0.0).then_some(e)
        })
}

fn punto_medio(l: &Link) -> Option<P2> {
    let total = l.length_2d();
    let mut acum = 0.0;
    for w in l.path.windows(2) {
        let s = w[0].p2().dist(w[1].p2());
        if acum + s >= total * 0.5 && s > 0.0 {
            return Some(w[0].p2().lerp(w[1].p2(), (total * 0.5 - acum) / s));
        }
        acum += s;
    }
    l.path.first().map(|q| q.p2())
}

/// What a rule that reads inverts lacks on this link: the invert itself, or, if its heights are
/// declared in another reference, that they are not inverts (D27).
fn missing_invert(l: &Link) -> &'static str {
    match l.height_reference() {
        _ if l.falta(COTA_SOLERA) => "cota_solera",
        Some(crate::model::HeightReference::Eje) => {
            "cota_solera (las cotas del tramo son del eje y no se convierten, D27)"
        }
        Some(crate::model::HeightReference::Clave) => {
            "cota_solera (las cotas del tramo son de la clave y no se convierten, D27)"
        }
        None => "cota_solera (las cotas del tramo no declaran su referencia, D27)",
        Some(crate::model::HeightReference::Solera) => "cota_solera",
    }
}

fn faltas_texto(f: &BTreeSet<&str>) -> String {
    f.iter().copied().collect::<Vec<_>>().join(", ")
}

// ---------------------------------------------------------------------------------------------
// Reglas

fn contrapendiente(p: &Project, topo: &Topology, cx: &mut Cx) {
    const R: &str = "contrapendiente";
    for l in p.links.iter().filter(|l| !l.deleted && es_gravedad(l)) {
        let (Some(a), Some(b)) = (solera_vertice(l, 0), solera_vertice(l, l.path.len() - 1)) else {
            cx.no_evaluable(R, vec![l.code.clone()], missing_invert(l), punto_medio(l));
            continue;
        };
        // La topología marca la contrapendiente sobre el trazado; aquí, además, con la solera
        // declarada de los extremos.
        if topo.contrapendiente.contains(&l.id) || b > a + 1e-9 {
            cx.incumple(
                R,
                hallazgo(
                    R,
                    Severidad::Grave,
                    vec![l.code.clone()],
                    b - a,
                    0.0,
                    "m",
                    format!(
                        "{}: la solera sube {:.3} m en el sentido declarado ({:.3} → {:.3})",
                        l.code,
                        b - a,
                        a,
                        b
                    ),
                    punto_medio(l),
                ),
            );
        } else {
            cx.cumple(R);
        }
    }
}

fn pendiente(p: &Project, r: &ReglasValidacion, cx: &mut Cx) {
    const R: &str = "pendiente";
    for l in p.links.iter().filter(|l| !l.deleted && es_gravedad(l)) {
        let largo = l.length_2d();
        let (Some(a), Some(b)) = (solera_vertice(l, 0), solera_vertice(l, l.path.len() - 1)) else {
            cx.no_evaluable(R, vec![l.code.clone()], missing_invert(l), punto_medio(l));
            continue;
        };
        if largo <= 1e-6 {
            cx.no_evaluable(R, vec![l.code.clone()], "trazado en planta", punto_medio(l));
            continue;
        }
        let s = (a - b) / largo;
        if s < 0.0 {
            // Contrapendiente: ya la informa su regla.
            cx.cumple(R);
            continue;
        }
        let (sistema, rango) = rango_de(l, r);
        let umbral = if s < rango.min {
            Some((rango.min, "mínimo"))
        } else if s > rango.max {
            Some((rango.max, "máximo"))
        } else {
            None
        };
        match umbral {
            Some((u, cual)) => cx.incumple(
                R,
                hallazgo(
                    R,
                    Severidad::Aviso,
                    vec![l.code.clone()],
                    s,
                    u,
                    "m/m",
                    format!(
                        "{}: pendiente {:.2} % fuera del rango {sistema} ({cual} {:.2} %)",
                        l.code,
                        s * 100.0,
                        u * 100.0
                    ),
                    punto_medio(l),
                ),
            ),
            None => cx.cumple(R),
        }
    }
}

/// Subtipo de pozo con caída: el registro le exige `altura_caida`.
fn es_caida(n: &Node) -> bool {
    family(&n.family)
        .and_then(|f| f.ty(&n.ty))
        .is_some_and(|t| t.required.contains(&"altura_caida"))
}

fn salto_pozo(p: &Project, r: &ReglasValidacion, cx: &mut Cx) {
    const R: &str = "salto_pozo";
    for n in p
        .nodes
        .iter()
        .filter(|n| !n.deleted && Family::Manhole.is(&n.family))
    {
        if es_caida(n) {
            continue;
        }
        for l in p.tramos_de(n.id).filter(|l| l.to == n.id && es_gravedad(l)) {
            let objetos = vec![n.code.clone(), l.code.clone()];
            let llegada = solera_vertice(l, l.path.len().saturating_sub(1));
            let (llegada, fondo) = match (llegada, n.cota_solera()) {
                (Some(a), Some(b)) => (a, b),
                (None, Some(_)) => {
                    cx.no_evaluable(
                        R,
                        objetos,
                        &format!("{} de llegada de {}", missing_invert(l), l.code),
                        Some(n.pos),
                    );
                    continue;
                }
                (_, None) => {
                    cx.no_evaluable(
                        R,
                        objetos,
                        &format!("cota_solera del pozo {}", n.code),
                        Some(n.pos),
                    );
                    continue;
                }
            };
            let salto = llegada - fondo;
            if salto > r.salto_max_sin_caida_m {
                cx.incumple(
                    R,
                    hallazgo(
                        R,
                        Severidad::Aviso,
                        objetos,
                        salto,
                        r.salto_max_sin_caida_m,
                        "m",
                        format!(
                            "{}: {} llega {:.2} m sobre la solera y el pozo no es de caída (subtipo {}; umbral {:.2} m)",
                            n.code, l.code, salto, n.ty, r.salto_max_sin_caida_m
                        ),
                        Some(n.pos),
                    ),
                );
            } else {
                cx.cumple(R);
            }
        }
    }
}

fn recubrimiento(p: &Project, r: &ReglasValidacion, cx: &mut Cx) {
    const R: &str = "recubrimiento";
    for l in p.links.iter().filter(|l| !l.deleted && l.path.len() >= 2) {
        let umbral = match categoria(&l.family) {
            Some(Category::Agua) => r.recubrimiento_min_agua_m,
            Some(Category::Saneamiento) => r.recubrimiento_min_alcantarillado_m,
            _ => continue,
        };
        let (di, e) = (di_m(l), espesor_m(l));
        let mut faltas: BTreeSet<&str> = BTreeSet::new();
        if di.is_none() {
            faltas.insert("diametro_interior");
        }
        if e.is_none() {
            faltas.insert("espesor_pared");
        }
        let mut peor: Option<(f64, P2, f64)> = None;
        let mut todos_exactos = true;
        for sample in cover_samples(p, l) {
            let Some(rasante) = sample.ground else {
                faltas.insert("rasante (terreno del nodo o TIN)");
                todos_exactos = false;
                continue;
            };
            let Some(solera) = sample.invert else {
                faltas.insert(missing_invert(l));
                todos_exactos = false;
                continue;
            };
            // Sin DI o sin espesor el valor es una cota superior del recubrimiento real.
            let c = rasante - (solera + di.unwrap_or(0.0) + e.unwrap_or(0.0));
            if peor.is_none_or(|(m, _, _)| c < m) {
                peor = Some((c, sample.at, sample.chainage));
            }
        }
        let exacto = todos_exactos && di.is_some() && e.is_some();
        match peor {
            Some((c, q, chainage)) if c < umbral - 1e-9 => {
                let mensaje = if di.is_some() && e.is_some() {
                    format!(
                        "{}: recubrimiento {:.2} m < mínimo {:.2} m en la abscisa {:.2} m",
                        l.code, c, umbral, chainage
                    )
                } else {
                    format!(
                        "{}: recubrimiento ≤ {:.2} m en la abscisa {:.2} m aun sin contar {} (mínimo {:.2} m)",
                        l.code,
                        c,
                        chainage,
                        faltas_texto(&faltas),
                        umbral
                    )
                };
                let mut h = hallazgo(
                    R,
                    Severidad::Aviso,
                    vec![l.code.clone()],
                    c,
                    umbral,
                    "m",
                    mensaje,
                    Some(q),
                );
                if !faltas.is_empty() {
                    h.falta = Some(faltas_texto(&faltas));
                }
                h.abscisa = Some(chainage);
                cx.incumple(R, h);
            }
            _ if exacto => cx.cumple(R),
            Some((_, q, _)) => {
                cx.no_evaluable(R, vec![l.code.clone()], &faltas_texto(&faltas), Some(q))
            }
            None => cx.no_evaluable(
                R,
                vec![l.code.clone()],
                &faltas_texto(&faltas),
                punto_medio(l),
            ),
        }
    }
}

/// Spacing in plan of the cover samples between the vertices of a link (RD-I4, D38): where the
/// cover is read off the TIN and reported when it is missing. The least cover is exact anyway,
/// from the crossings with the TIN's edges ([`crossing_samples`], RD-I4b).
pub const COVER_SAMPLE_STEP_M: f64 = 1.0;

/// One point where the cover is read: the ground there and the invert, when they are data.
struct CoverSample {
    chainage: f64,
    at: P2,
    ground: Option<f64>,
    invert: Option<f64>,
}

/// The vertices of the link and, where the project has a reference TIN, a sample every
/// [`COVER_SAMPLE_STEP_M`] of chainage between them and one at each crossing with an edge of the
/// TIN. The ends read the ground of their node first; everything else reads the TIN. Without a TIN there is no ground between the nodes, so
/// only the vertices are read, as before RD-I4.
fn cover_samples(p: &Project, l: &Link) -> Vec<CoverSample> {
    let tin_ground = |at: P2| {
        p.terrain
            .as_ref()
            .and_then(|t| t.z_at(at))
            .filter(|z| z.is_finite())
    };
    let last = l.path.len().saturating_sub(1);
    let vertex = |i: usize, chainage: f64| {
        let at = l.path[i].p2();
        let node = match i {
            0 => p.node(l.from),
            _ if i == last => p.node(l.to),
            _ => None,
        };
        CoverSample {
            chainage,
            at,
            ground: node
                .and_then(|n| n.cota_terreno())
                .or_else(|| tin_ground(at)),
            invert: solera_vertice(l, i),
        }
    };
    let mut samples = Vec::new();
    let mut start = 0.0;
    for i in 0..last {
        samples.push(vertex(i, start));
        let (a, b) = (l.path[i].p2(), l.path[i + 1].p2());
        let length = a.dist(b);
        let end = start + length;
        if p.terrain.is_some() && length > 0.0 {
            let mut k = (start / COVER_SAMPLE_STEP_M).floor() + 1.0;
            while k * COVER_SAMPLE_STEP_M < end - 1e-9 {
                let chainage = k * COVER_SAMPLE_STEP_M;
                let t = (chainage - start) / length;
                let at = a.lerp(b, t);
                samples.push(CoverSample {
                    chainage,
                    at,
                    ground: tin_ground(at),
                    invert: solera_en(l, i, t),
                });
                k += 1.0;
            }
            samples.extend(crossing_samples(p, l, i, start, end));
        }
        start = end;
    }
    if !l.path.is_empty() {
        samples.push(vertex(last, start));
    }
    samples
}

/// Closer than this to a vertex or a 1 m sample, a crossing is the same place: it is not read
/// twice, so a finding keeps the chainage of the sample.
const SAME_CHAINAGE_M: f64 = 1e-6;

/// The cover samples where segment `i` of the link (from chainage `start` to `end`) crosses an
/// edge of the reference TIN (RD-I4b, D80): the TIN and the invert are linear between them, so
/// with the vertices they hold the least cover exactly.
fn crossing_samples(p: &Project, l: &Link, i: usize, start: f64, end: f64) -> Vec<CoverSample> {
    let Some(terrain) = p.terrain.as_ref() else {
        return Vec::new();
    };
    let (a, b) = (l.path[i].p2(), l.path[i + 1].p2());
    let length = end - start;
    let on_a_step = |chainage: f64| {
        let step = (chainage / COVER_SAMPLE_STEP_M).round() * COVER_SAMPLE_STEP_M;
        (chainage - step).abs() < SAME_CHAINAGE_M
    };
    terrain
        .edge_crossings(a, b)
        .into_iter()
        .map(|(t, z)| (start + t * length, t, z))
        .filter(|&(chainage, _, z)| {
            z.is_finite()
                && chainage - start >= SAME_CHAINAGE_M
                && end - chainage >= SAME_CHAINAGE_M
                && !on_a_step(chainage)
        })
        .map(|(chainage, t, z)| CoverSample {
            chainage,
            at: a.lerp(b, t),
            ground: Some(z),
            invert: solera_en(l, i, t),
        })
        .collect()
}

fn profundidad_pozo(p: &Project, r: &ReglasValidacion, cx: &mut Cx) {
    const R: &str = "profundidad_pozo";
    for n in p
        .nodes
        .iter()
        .filter(|n| !n.deleted && Family::Manhole.is(&n.family))
    {
        let Some(solera) = n.cota_solera() else {
            cx.no_evaluable(R, vec![n.code.clone()], "cota_solera", Some(n.pos));
            continue;
        };
        let (arriba, desde) = match (n.cota_tapa(), n.cota_terreno()) {
            (Some(t), _) => (t, "tapa"),
            (None, Some(t)) => (t, "terreno"),
            (None, None) => {
                cx.no_evaluable(
                    R,
                    vec![n.code.clone()],
                    "cota_tapa y cota_terreno",
                    Some(n.pos),
                );
                continue;
            }
        };
        let prof = arriba - solera;
        if prof > r.profundidad_max_pozo_m + 1e-9 {
            cx.incumple(
                R,
                hallazgo(
                    R,
                    Severidad::Aviso,
                    vec![n.code.clone()],
                    prof,
                    r.profundidad_max_pozo_m,
                    "m",
                    format!(
                        "{}: profundidad {:.2} m ({desde} − solera) > máximo {:.2} m",
                        n.code, prof, r.profundidad_max_pozo_m
                    ),
                    Some(n.pos),
                ),
            );
        } else {
            cx.cumple(R);
        }
    }
}

// --- separación agua / alcantarillado ---------------------------------------------------------

/// Rejilla de segmentos: cada segmento se apunta en las celdas de sus muestras y sus vecinas,
/// así que una consulta solo mira la celda de cada muestra del otro segmento. Con celda
/// ≥ 2 × separación, dos puntos a menos de la separación quedan siempre en celdas vecinas.
struct Rejilla {
    celda: f64,
    celdas: HashMap<(i64, i64), Vec<(usize, usize)>>,
}

impl Rejilla {
    fn new(separacion: f64) -> Rejilla {
        Rejilla {
            celda: (separacion * 2.0).max(10.0),
            celdas: HashMap::new(),
        }
    }
    fn clave(&self, q: P2) -> (i64, i64) {
        (
            (q.x / self.celda).floor() as i64,
            (q.y / self.celda).floor() as i64,
        )
    }
    /// Muestras de un segmento cada cuarto de celda (incluye los extremos).
    fn muestras(&self, a: P2, b: P2) -> impl Iterator<Item = P2> {
        let n = ((a.dist(b) / (self.celda * 0.25)).ceil() as usize).clamp(1, 100_000);
        (0..=n).map(move |k| a.lerp(b, k as f64 / n as f64))
    }
    fn insertar(&mut self, id: (usize, usize), a: P2, b: P2) {
        let mut vistas = BTreeSet::new();
        for q in self.muestras(a, b) {
            let (cx, cy) = self.clave(q);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    vistas.insert((cx + dx, cy + dy));
                }
            }
        }
        for k in vistas {
            self.celdas.entry(k).or_default().push(id);
        }
    }
    fn candidatos(&self, a: P2, b: P2) -> BTreeSet<(usize, usize)> {
        let mut out = BTreeSet::new();
        for q in self.muestras(a, b) {
            if let Some(v) = self.celdas.get(&self.clave(q)) {
                out.extend(v.iter().copied());
            }
        }
        out
    }
}

/// Distancia en planta entre dos segmentos y parámetros `(t, u)` de sus puntos más cercanos.
fn dist_segmentos(a0: P2, a1: P2, b0: P2, b1: P2) -> (f64, f64, f64) {
    let (dax, day) = (a1.x - a0.x, a1.y - a0.y);
    let (dbx, dby) = (b1.x - b0.x, b1.y - b0.y);
    let den = dax * dby - day * dbx;
    if den.abs() > 1e-12 {
        let t = ((b0.x - a0.x) * dby - (b0.y - a0.y) * dbx) / den;
        let u = ((b0.x - a0.x) * day - (b0.y - a0.y) * dax) / den;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            return (0.0, t, u);
        }
    }
    let mut mejor = (f64::INFINITY, 0.0, 0.0);
    for (punto, t_fijo, en_a) in [
        (a0, 0.0, true),
        (a1, 1.0, true),
        (b0, 0.0, false),
        (b1, 1.0, false),
    ] {
        let (q, s) = if en_a {
            closest_on_segment(punto, b0, b1)
        } else {
            closest_on_segment(punto, a0, a1)
        };
        let d = punto.dist(q);
        if d < mejor.0 {
            mejor = if en_a { (d, t_fijo, s) } else { (d, s, t_fijo) };
        }
    }
    mejor
}

/// Solera en el parámetro `t` del segmento `i` (interpolada entre dos vértices con dato).
fn solera_en(l: &Link, i: usize, t: f64) -> Option<f64> {
    let a = solera_vertice(l, i)?;
    let b = solera_vertice(l, i + 1)?;
    Some(a + (b - a) * t)
}

fn separacion(p: &Project, r: &ReglasValidacion, cx: &mut Cx) {
    const R: &str = "separacion";
    let sep_h = r.separacion_horizontal_min_m;
    let sep_v = r.separacion_vertical_min_m;
    let vivos: Vec<&Link> = p
        .links
        .iter()
        .filter(|l| !l.deleted && l.path.len() >= 2)
        .collect();
    let mut rejilla = Rejilla::new(sep_h);
    for (k, l) in vivos.iter().enumerate() {
        if categoria(&l.family) == Some(Category::Saneamiento) {
            for (s, w) in l.path.windows(2).enumerate() {
                rejilla.insertar((k, s), w[0].p2(), w[1].p2());
            }
        }
    }
    for agua in vivos
        .iter()
        .filter(|l| categoria(&l.family) == Some(Category::Agua))
    {
        // Por cada colector cercano: (distancia mínima, punto), peor holgura vertical en los
        // tramos a menos de la separación y lo que faltó.
        struct Par {
            d_min: f64,
            en: P2,
            holgura: Option<(f64, P2)>,
            exacta: bool,
            faltas: BTreeSet<&'static str>,
        }
        let mut pares: BTreeMap<usize, Par> = BTreeMap::new();
        for (i, w) in agua.path.windows(2).enumerate() {
            let (a0, a1) = (w[0].p2(), w[1].p2());
            for (k, s) in rejilla.candidatos(a0, a1) {
                let alc = vivos[k];
                let (b0, b1) = (alc.path[s].p2(), alc.path[s + 1].p2());
                let (d, t, u) = dist_segmentos(a0, a1, b0, b1);
                let en = a0.lerp(a1, t);
                let par = pares.entry(k).or_insert(Par {
                    d_min: f64::INFINITY,
                    en,
                    holgura: None,
                    exacta: true,
                    faltas: BTreeSet::new(),
                });
                if d < par.d_min {
                    par.d_min = d;
                    par.en = en;
                }
                if d >= sep_h {
                    continue;
                }
                let (zw, zs) = (solera_en(agua, i, t), solera_en(alc, s, u));
                let (Some(zw), Some(zs)) = (zw, zs) else {
                    par.exacta = false;
                    par.faltas
                        .insert(missing_invert(if zw.is_none() { agua } else { alc }));
                    continue;
                };
                // Fondo exterior del agua y clave exterior del colector. Lo que falta se toma
                // como 0: la holgura resultante es una cota superior de la real.
                let (ew, di_s, es) = (espesor_m(agua), di_m(alc), espesor_m(alc));
                for (falta, v) in [
                    ("espesor_pared del agua", ew.is_none()),
                    ("diametro_interior del colector", di_s.is_none()),
                    ("espesor_pared del colector", es.is_none()),
                ] {
                    if v {
                        par.exacta = false;
                        par.faltas.insert(falta);
                    }
                }
                let holgura =
                    (zw - ew.unwrap_or(0.0)) - (zs + di_s.unwrap_or(0.0) + es.unwrap_or(0.0));
                if par.holgura.is_none_or(|(h, _)| holgura < h) {
                    par.holgura = Some((holgura, en));
                }
            }
        }
        for (k, par) in pares {
            let alc = vivos[k];
            let objetos = vec![agua.code.clone(), alc.code.clone()];
            if par.d_min >= sep_h {
                cx.cumple(R);
                continue;
            }
            match par.holgura {
                Some((h, en)) if h < sep_v - 1e-9 => {
                    let posicion = if h < 0.0 {
                        "el agua no queda por encima".to_string()
                    } else {
                        format!("el agua queda {h:.2} m por encima")
                    };
                    let mut msg = format!(
                        "{} a {:.2} m de {} entre ejes en planta (mín. {:.2} m) y {posicion} (mín. {:.2} m)",
                        agua.code, par.d_min, alc.code, sep_h, sep_v
                    );
                    if !par.exacta {
                        msg.push_str(&format!(
                            "; cota segura, sin contar {}",
                            faltas_texto(&par.faltas)
                        ));
                    }
                    let mut hz = hallazgo(
                        R,
                        if h < 0.0 {
                            Severidad::Grave
                        } else {
                            Severidad::Aviso
                        },
                        objetos,
                        h,
                        sep_v,
                        "m",
                        msg,
                        Some(en),
                    );
                    if !par.exacta {
                        hz.falta = Some(faltas_texto(&par.faltas));
                    }
                    cx.incumple(R, hz);
                }
                Some(_) if par.exacta => cx.cumple(R),
                _ => cx.no_evaluable(
                    R,
                    objetos,
                    &format!(
                        "{} para la separación vertical (entre ejes en planta {:.2} m < {:.2} m)",
                        faltas_texto(&par.faltas),
                        par.d_min,
                        sep_h
                    ),
                    Some(par.en),
                ),
            }
        }
    }
}

fn dn_aguas_abajo(p: &Project, topo: &Topology, cx: &mut Cx) {
    const R: &str = "dn_aguas_abajo";
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let tramos: Vec<&Link> = topo
            .links_at(n.id)
            .iter()
            .filter_map(|id| p.link(*id))
            .filter(|l| es_gravedad(l))
            .collect();
        let llegadas: Vec<&Link> = tramos.iter().copied().filter(|l| l.to == n.id).collect();
        if llegadas.is_empty() {
            continue;
        }
        for sale in tramos.iter().filter(|l| l.from == n.id) {
            let mut objetos = vec![sale.code.clone()];
            let Some(dn_sale) = sale.dn() else {
                cx.no_evaluable(
                    R,
                    objetos,
                    &format!("diametro_nominal de {}", sale.code),
                    Some(n.pos),
                );
                continue;
            };
            let mayor = llegadas
                .iter()
                .filter_map(|l| l.dn().map(|d| (d, l)))
                .max_by_key(|(d, _)| *d);
            let sin_dn: Vec<&str> = llegadas
                .iter()
                .filter(|l| l.dn().is_none())
                .map(|l| l.code.as_str())
                .collect();
            match mayor {
                Some((d, l)) if d > dn_sale => {
                    objetos.push(l.code.clone());
                    objetos.push(n.code.clone());
                    cx.incumple(
                        R,
                        hallazgo(
                            R,
                            Severidad::Aviso,
                            objetos,
                            dn_sale as f64,
                            d as f64,
                            "mm",
                            format!(
                                "{}: sale de {} con DN {} menor que la llegada {} (DN {})",
                                sale.code, n.code, dn_sale, l.code, d
                            ),
                            Some(n.pos),
                        ),
                    );
                }
                _ if !sin_dn.is_empty() => {
                    objetos.extend(sin_dn.iter().map(|s| s.to_string()));
                    cx.no_evaluable(
                        R,
                        objetos,
                        &format!("diametro_nominal de {}", sin_dn.join(", ")),
                        Some(n.pos),
                    );
                }
                _ => cx.cumple(R),
            }
        }
    }
}

fn tramo_huerfano(p: &Project, cx: &mut Cx) {
    const R: &str = "tramo_huerfano";
    for l in p.links.iter().filter(|l| !l.deleted) {
        let faltan: Vec<&str> = [(l.from, "inicio"), (l.to, "fin")]
            .into_iter()
            .filter(|(id, _)| p.node(*id).is_none())
            .map(|(_, k)| k)
            .collect();
        if faltan.is_empty() {
            cx.cumple(R);
        } else {
            cx.incumple(
                R,
                Hallazgo {
                    regla: R.into(),
                    severidad: Severidad::Grave,
                    objetos: vec![l.code.clone()],
                    medido: None,
                    umbral: None,
                    unidad: String::new(),
                    mensaje: format!(
                        "{}: el nodo de {} no existe o está borrado",
                        l.code,
                        faltan.join(" y del ")
                    ),
                    falta: None,
                    ubicacion: punto_medio(l).map(|q| [q.x, q.y]),
                    abscisa: None,
                    threshold_source: String::new(),
                },
            );
        }
    }
}

fn nodo_aislado(p: &Project, topo: &Topology, cx: &mut Cx) {
    const R: &str = "nodo_aislado";
    let es_de_red = |n: &Node| family(&n.family).is_some_and(|f| f.can(caps::HYDRAULIC_NODE));
    let aislados: BTreeSet<_> = topo.isolated(p).collect();
    for n in p.nodes.iter().filter(|n| !n.deleted && es_de_red(n)) {
        if aislados.contains(&n.id) {
            cx.incumple(
                R,
                Hallazgo {
                    regla: R.into(),
                    severidad: Severidad::Aviso,
                    objetos: vec![n.code.clone()],
                    medido: None,
                    umbral: None,
                    unidad: String::new(),
                    mensaje: format!("{}: no tiene ningún tramo ni enlace", n.code),
                    falta: None,
                    ubicacion: Some([n.pos.x, n.pos.y]),
                    abscisa: None,
                    threshold_source: String::new(),
                },
            );
        } else {
            cx.cumple(R);
        }
    }
}

fn longitud(p: &Project, r: &ReglasValidacion, cx: &mut Cx) {
    const R: &str = "longitud";
    for l in p.links.iter().filter(|l| !l.deleted) {
        let declarada = match declared_length_m(l) {
            Ok(v) => v,
            Err(falta) => {
                cx.no_evaluable(R, vec![l.code.clone()], falta, punto_medio(l));
                continue;
            }
        };
        if l.path.len() < 2 {
            cx.no_evaluable(R, vec![l.code.clone()], "trazado", None);
            continue;
        }
        let (medida, cual) = measured_length_like(l, declarada);
        let tol = r
            .longitud_tolerancia_m
            .max(r.longitud_tolerancia_rel * medida);
        let desvio = declarada - medida;
        if desvio.abs() > tol {
            cx.incumple(
                R,
                hallazgo(
                    R,
                    Severidad::Aviso,
                    vec![l.code.clone()],
                    medida,
                    tol,
                    "m",
                    format!(
                        "{}: longitud declarada {:.2} m, medida {:.2} m {cual}: desvío {:+.2} m > tolerancia {:.2} m",
                        l.code, declarada, medida, desvio, tol
                    ),
                    punto_medio(l),
                ),
            );
        } else {
            cx.cumple(R);
        }
    }
}

/// The measured length the declared one is compared with, and what it measures (D30). A declared
/// length may be in plan or along the slope, so the nearer of the two is taken; but the 3D one
/// only when the heights are data (RD-M5b): a drawing Z would make up a slope.
fn measured_length_like(l: &Link, declarada: f64) -> (f64, String) {
    let plan = l.length_2d();
    match l.length_3d_from_data() {
        Ok(l3) if (declarada - l3).abs() < (declarada - plan).abs() => {
            (l3, LengthMeasure::Grid3d.label())
        }
        Ok(_) => (plan, LengthMeasure::GridPlan { why: "" }.kind().to_string()),
        Err(why) => (plan, LengthMeasure::GridPlan { why }.label()),
    }
}

/// The declared length in m, or what the rule lacks: a length in another unit is not converted
/// (the contract writes lengths in m; another unit is a translation slip to report, D4).
fn declared_length_m(l: &Link) -> Result<f64, &'static str> {
    const MISSING: &str = "longitud declarada";
    let (value, unit) = l.declared_length().ok_or(MISSING)?;
    if unit != "m" {
        return Err("longitud declarada en m");
    }
    Some(value)
        .filter(|v| v.is_finite() && *v > 0.0)
        .ok_or(MISSING)
}

// --- zonas (F20-00f): informan, no reparten ni corrigen (D6) -----------------------------------

/// An object in two or more zones that each have a catalogue of one material in its network: the
/// app does not choose between them, so the object is left without a zone catalogue.
fn zone_catalogue_overlap(p: &Project, cx: &mut Cx) {
    const R: &str = "zona_catalogo_doble";
    let zone_catalogues: Vec<(&str, Network, Material)> = p
        .catalogos
        .iter()
        .filter_map(|c| match &c.asignacion {
            Assignment::Zona { zona } => Some((zona.as_str(), c.red, c.material())),
            _ => None,
        })
        .collect();
    if zone_catalogues.is_empty() {
        return;
    }
    let links = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .map(|l| (Member::of_link(l), network_of_link(l).ok(), punto_medio(l)));
    let nodes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| (Member::of_node(n), network_of_node(p, n).ok(), Some(n.pos)));
    for (member, network, at) in links.chain(nodes) {
        let Some(network) = network else { continue };
        let mut by_material: BTreeMap<Material, Vec<&str>> = BTreeMap::new();
        for (zone, _, material) in zone_catalogues.iter().filter(|(zone, red, _)| {
            *red == network
                && p.zonas
                    .iter()
                    .any(|z| z.name == *zone && z.contains(&member))
        }) {
            by_material.entry(*material).or_default().push(*zone);
        }
        let overlaps: Vec<_> = by_material.iter().filter(|(_, z)| z.len() > 1).collect();
        if overlaps.is_empty() {
            cx.cumple(R);
            continue;
        }
        for (material, zones) in overlaps {
            let names: Vec<String> = zones.iter().map(|z| format!("«{z}»")).collect();
            cx.incumple(
                R,
                Hallazgo {
                    regla: R.into(),
                    severidad: Severidad::Aviso,
                    objetos: vec![member.code.to_string()],
                    medido: None,
                    umbral: None,
                    unidad: String::new(),
                    mensaje: format!(
                        "{}: está en las zonas {}, que tienen catálogo de {} de la red de {}; queda sin catálogo de zona hasta que la entrega diga cuál",
                        member.code,
                        names.join(" y "),
                        material.key(),
                        network.key()
                    ),
                    falta: None,
                    ubicacion: at.map(|q| [q.x, q.y]),
                    abscisa: None,
                    threshold_source: String::new(),
                },
            );
        }
    }
}

/// A link that crosses the edge of a polygon zone: it is not in the zone, since membership asks
/// for the whole path inside, and the delivery may not have meant that.
fn zone_edge(p: &Project, cx: &mut Cx) {
    const R: &str = "zona_borde";
    let polygons: Vec<_> = p.zonas.iter().filter(|z| !z.polygon.is_empty()).collect();
    for l in p.links.iter().filter(|l| !l.deleted) {
        let member = Member::of_link(l);
        for zone in &polygons {
            let Some(at) = zone.edge_crossing(&member) else {
                cx.cumple(R);
                continue;
            };
            cx.incumple(
                R,
                Hallazgo {
                    regla: R.into(),
                    severidad: Severidad::Aviso,
                    objetos: vec![l.code.clone()],
                    medido: None,
                    umbral: None,
                    unidad: String::new(),
                    mensaje: format!(
                        "{}: cruza el borde de la zona «{}» con parte del trazado dentro; no es de la zona (solo lo es un tramo con todo el trazado dentro)",
                        l.code, zone.name
                    ),
                    falta: None,
                    ubicacion: Some([at.x, at.y]),
                    abscisa: None,
                    threshold_source: String::new(),
                },
            );
        }
    }
}

// --- trazado flexible o rígido (F20-00d): informa, no corrige (D6) -------------------------------

/// A change of direction the link's catalogue (tramo → zona → red) does not cover. Without the
/// catalogue or the value the rule needs, the turn is not evaluable and says why, except at a
/// straight valve, which never turns: there it is a notice (D150). A curve drawn with many
/// vertices is one finding per link, at its worst vertex.
fn change_of_direction(p: &Project, cx: &mut Cx) {
    const R: &str = "cambio_direccion";
    let mut uncovered: BTreeMap<Vec<String>, (usize, Hallazgo)> = BTreeMap::new();
    for turn in crate::routing::turns(p) {
        let objects = turn.codes();
        let verdict = crate::routing::judge(p, &turn);
        if let Some(kink) = crate::routing::straight_piece_kink(p, &turn, &verdict) {
            cx.incumple(R, straight_piece_kink_finding(R, &kink));
            continue;
        }
        match verdict {
            Verdict::Covered => cx.cumple(R),
            Verdict::NotEvaluable(why) => cx.no_evaluable(R, objects, &why, Some(turn.at)),
            Verdict::CoveredByElbowAndJoint {
                elbow_deg,
                leftover_deg,
                deflection_deg,
            } => {
                let message = format!(
                    "{}: giro de {:.1}° con el codo de {elbow_deg}° del catálogo; la diferencia de {leftover_deg:.1}° cabe en la deflexión de junta de {deflection_deg}° (informativo, no es incumplimiento)",
                    objects.join(" / "),
                    turn.angle_deg
                );
                cx.inform(
                    R,
                    hallazgo(
                        R,
                        Severidad::Informativo,
                        objects,
                        leftover_deg,
                        deflection_deg,
                        "°",
                        message,
                        Some(turn.at),
                    ),
                );
            }
            Verdict::Uncovered {
                measured,
                limit,
                unit,
                why,
            } => {
                let message = format!(
                    "{}: cambio de dirección de {:.1}°{} que el catálogo no cubre; {why}",
                    objects.join(" / "),
                    turn.angle_deg,
                    turn.parts_text()
                );
                let finding = hallazgo(
                    R,
                    Severidad::Aviso,
                    objects.clone(),
                    measured,
                    limit,
                    unit,
                    message,
                    Some(turn.at),
                );
                let entry = uncovered.entry(objects).or_insert((0, finding.clone()));
                entry.0 += 1;
                if worse(&finding, &entry.1) {
                    entry.1 = finding;
                }
            }
        }
    }
    for (_, (vertices, mut finding)) in uncovered {
        if vertices > 1 {
            finding.mensaje.push_str(&format!(
                " (peor de {vertices} vértices del tramo que no cubre)"
            ));
        }
        cx.incumple(R, finding);
    }
}

/// The notice of two pipes turning at a straight valve the catalogue could not judge (D150, D-1
/// (a) of «Respaldo visual»): the turn against «runs straight on», with its own source; the valve
/// is not turned nor an elbow drawn, and what the catalogue lacked is still said.
fn straight_piece_kink_finding(
    rule: &str,
    kink: &crate::routing::StraightPieceKink<'_>,
) -> Hallazgo {
    let objects = kink.codes();
    let message = format!(
        "{}: giro de {:.1}°{} en una válvula, que es una pieza recta: el diseño no trae codo y no se \
         corrige; {}; no se sabe si una junta lo absorbe (falta {})",
        objects.join(" / "),
        kink.turn.angle_deg,
        kink.turn.parts_text(),
        straight_piece_kink_words(kink),
        kink.missing
    );
    let mut finding = hallazgo(
        rule,
        Severidad::Aviso,
        objects,
        kink.turn.angle_deg,
        crate::routing::STRAIGHT_DEG,
        "°",
        message,
        Some(kink.turn.at),
    );
    finding.threshold_source = threshold_source::STRAIGHT_PIECE_TURN.to_string();
    finding
}

/// Which pipe comes in from the side of the valve, or that only the slope breaks (ADV-T1-02).
fn straight_piece_kink_words(kink: &crate::routing::StraightPieceKink<'_>) -> String {
    if kink.is_slope_break() {
        "es un quiebre de pendiente: los dos tramos van por el eje de la válvula".to_string()
    } else {
        format!("entra de costado {}", kink.side_text())
    }
}

/// The tighter of two findings of one link: the smaller radius, or the larger turn.
fn worse(a: &Hallazgo, b: &Hallazgo) -> bool {
    match (a.medido, b.medido) {
        (Some(x), Some(y)) if a.unidad == "m" => x < y,
        (Some(x), Some(y)) => x > y,
        _ => false,
    }
}
