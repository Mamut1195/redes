//! The breakdown of the joints where a piece meets its pipes (D112, D113, D117, D119, F24-25b).
//!
//! The bolting and the gasket of a flanged joint belong to the joint, not to the two pieces it
//! joins: the recipes no longer declare them and each joint counts them once. The ring at the
//! socket of a fitting is its joint's too. A line enters the bill only with a source (the
//! manufacturer's catalogue or the user's flange standard, D106 and D116, then the plan, D139);
//! without one it is `—` with why. Faces that do not match are a discrepancy, never corrected.
//! Counting does not depend on drawing (D119): nothing here reads a mesh.

use crate::biblioteca::Component;
use crate::catalogue::{
    AssignedCatalogue, Entry, FittingType, Flange, Joint, Pipe, SourcedValue, catalogue_of_link,
    catalogue_of_node, flange_entry, network_of_node, pipe_entry,
};
use crate::families::Value;
use crate::family_key::Family;
use crate::model::{Link, Node, Project};
use crate::pieces::{FLANGED_IN_LINE, sits_on_a_main};
use crate::port_frame::node_port_frame;

/// Attribute of a node or a link with the standard and class of its flange drilling, as the
/// sources write it («EN 1092-1 PN 10»).
pub const DRILLING_ATTR: &str = "taladrado";
/// Attribute of a link with the joint the design uses.
pub const JOINT_TYPE_ATTR: &str = "tipo_junta";
/// The plan's bolt count of a flanged piece, the second source of D139.
pub const PLAN_BOLT_COUNT_ATTR: &str = "numero_pernos";
const SPIGOT_SOCKET: &str = "espiga_campana";
const NOMINAL_DIAMETER_ATTR: &str = "diametro_nominal";
const PIPE_CLASS_ATTR: &str = "clase_tuberia";
/// In-line valves whose recipe draws a flange at each port.
const FLANGED_VALVES: &[&str] = &["compuerta", "mariposa", "retencion"];
/// The adapter has its only flange at the reference port (`build_flange_adapter`).
const FLANGE_ADAPTER: &str = "adaptador_brida_espiga";
const UNIT: &str = "u";

pub const BOLTS: &str = "pernos";
pub const NUTS: &str = "tuercas";
pub const WASHERS: &str = "arandelas";
pub const GASKET: &str = "empaque";
pub const RING: &str = "anillo";

/// Whether a joint is bolted flanges or a ring in a socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JointKind {
    Flanged,
    Ring,
}

/// One face of a joint: the object it belongs to, its DN and its drilling, as the design says.
#[derive(Clone, Debug, PartialEq)]
pub struct JointFace {
    pub code: String,
    pub dn_mm: Option<u32>,
    pub drilling: Option<String>,
}

/// The plan's bolt count for a flange, with where it comes from (D139).
#[derive(Clone, Debug, PartialEq)]
pub struct PlanBolts {
    pub count: f64,
    pub source: String,
}

/// The lines of one flanged joint, what does not match between its faces and what is missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlangeCount {
    pub rows: Vec<Component>,
    /// D117: the DN or drilling that differs between the two faces.
    pub mismatch: Option<String>,
    /// The datum or catalogue field a source would have to give for each `—` line or spec.
    pub missing: Vec<String>,
}

/// One joint of the project and its lines.
#[derive(Clone, Debug, PartialEq)]
pub struct JointCount {
    /// `<node> ↔ <link>`; the node alone for a flange inside a piece (an air valve on its saddle)
    /// or one whose pipe the design does not tell.
    pub id: String,
    pub node: String,
    pub link: Option<String>,
    pub kind: JointKind,
    pub rows: Vec<Component>,
    pub mismatch: Option<String>,
    pub missing: Vec<String>,
}

/// Every joint of the project with its lines, node by node: each joint once (D113).
pub fn project_joints(p: &Project) -> Vec<JointCount> {
    let mut out = Vec::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        out.extend(flanged_joints_of(p, n));
        out.extend(ring_joints_of(p, n));
    }
    out
}

/// Which ports of a piece are flanged.
enum FlangedPorts {
    None,
    Every,
    Reference,
    /// The flange is between two parts of the piece (a valve on its saddle or tee).
    Inside,
}

fn flanged_ports(n: &Node) -> FlangedPorts {
    let ty = n.ty.as_str();
    if Family::Valve.is(&n.family) && sits_on_a_main(n) {
        FlangedPorts::Inside
    } else if Family::Valve.is(&n.family) && FLANGED_VALVES.contains(&ty) {
        FlangedPorts::Every
    } else if Family::Fitting.is(&n.family) && ty == FLANGE_ADAPTER {
        FlangedPorts::Reference
    } else if Family::Fitting.is(&n.family) && FLANGED_IN_LINE.contains(&ty) {
        FlangedPorts::Every
    } else {
        FlangedPorts::None
    }
}

fn flanged_joints_of(p: &Project, n: &Node) -> Vec<JointCount> {
    let links: Vec<&Link> = p.tramos_de(n.id).collect();
    let faces: Vec<Option<&Link>> = match flanged_ports(n) {
        FlangedPorts::None => return Vec::new(),
        FlangedPorts::Inside => vec![None],
        FlangedPorts::Every => links.iter().copied().map(Some).collect(),
        FlangedPorts::Reference if links.is_empty() => return Vec::new(),
        FlangedPorts::Reference => vec![reference_link(p, n, &links)],
    };
    let catalogues = flange_sources(p, n);
    let plan = plan_bolts(n);
    faces
        .into_iter()
        .map(|link| {
            let count = count_flange(
                &node_face(n),
                link.map(link_face).as_ref(),
                &catalogues,
                plan.as_ref(),
            );
            joint(n, link, JointKind::Flanged, count)
        })
        .collect()
}

/// The pipe at the adapter's flange: its only pipe, or the one at its reference port.
fn reference_link<'a>(p: &Project, n: &Node, links: &[&'a Link]) -> Option<&'a Link> {
    if let [only] = links {
        return Some(*only);
    }
    let frame = node_port_frame(p, n).ok()?;
    let code = &frame.ports.first()?.link;
    links.iter().copied().find(|l| &l.code == code)
}

/// The catalogues a flange row is looked up in, in the order of D139: the piece's own catalogue,
/// then the user's flange standards of its network (D116).
fn flange_sources<'a>(p: &'a Project, n: &Node) -> Vec<&'a AssignedCatalogue> {
    let network = network_of_node(p, n).ok();
    let standards = p
        .catalogos
        .iter()
        .filter(move |c| c.catalogo.is_flange_table() && network.is_none_or(|net| c.red == net));
    catalogue_of_node(p, n)
        .ok()
        .into_iter()
        .chain(standards)
        .collect()
}

fn plan_bolts(n: &Node) -> Option<PlanBolts> {
    let count = n
        .num(PLAN_BOLT_COUNT_ATTR)
        .filter(|v| *v > 0.0 && v.fract() == 0.0)?;
    Some(PlanBolts {
        count,
        source: format!("plan, {}: {PLAN_BOLT_COUNT_ATTR}", n.code),
    })
}

fn node_face(n: &Node) -> JointFace {
    JointFace {
        code: n.code.clone(),
        dn_mm: n
            .num(NOMINAL_DIAMETER_ATTR)
            .filter(|d| d.is_finite() && *d > 0.0)
            .map(|d| d.round() as u32),
        drilling: text(n.get(DRILLING_ATTR)),
    }
}

fn link_face(l: &Link) -> JointFace {
    JointFace {
        code: l.code.clone(),
        dn_mm: l.dn(),
        drilling: text(l.get(DRILLING_ATTR)),
    }
}

fn joint(n: &Node, link: Option<&Link>, kind: JointKind, count: FlangeCount) -> JointCount {
    JointCount {
        id: match link {
            Some(l) => format!("{} ↔ {}", n.code, l.code),
            None => n.code.clone(),
        },
        node: n.code.clone(),
        link: link.map(|l| l.code.clone()),
        kind,
        rows: count.rows,
        mismatch: count.mismatch,
        missing: count.missing,
    }
}

/// The bolts, nuts, washers and gasket of one flanged joint between face `a` and face `b` (absent
/// when the flange is inside a piece or its pipe is not known), from the first catalogue that has
/// the flange's row, else the plan's bolt count; `—` with why for what no source gives.
pub fn count_flange(
    a: &JointFace,
    b: Option<&JointFace>,
    catalogues: &[&AssignedCatalogue],
    plan: Option<&PlanBolts>,
) -> FlangeCount {
    let dn = a.dn_mm.or(b.and_then(|b| b.dn_mm));
    let lines = Lines {
        dn_mm: dn,
        class: a.drilling.clone().or(b.and_then(|b| b.drilling.clone())),
    };
    if let Some(why) = b.and_then(|b| mismatch(a, b)) {
        return FlangeCount {
            rows: lines.all_missing(&format!(
                "discrepancia entre las caras (D117): {why}; no se corrige"
            )),
            mismatch: Some(why),
            missing: vec!["DN y taladrado iguales en las dos caras (D117)".into()],
        };
    }
    match flange_row(dn, lines.class.as_deref(), catalogues) {
        Ok(entry) => lines.by_row(&entry, plan),
        Err((why, missing)) => lines.by_plan(plan, &why, missing),
    }
}

/// The DN or drilling that differs between the faces, if any.
fn mismatch(a: &JointFace, b: &JointFace) -> Option<String> {
    let mut out = Vec::new();
    if let (Some(x), Some(y)) = (a.dn_mm, b.dn_mm)
        && x != y
    {
        out.push(format!("DN {x} en {} y DN {y} en {}", a.code, b.code));
    }
    if let (Some(x), Some(y)) = (&a.drilling, &b.drilling)
        && !same_drilling(x, y)
    {
        out.push(format!(
            "taladrado «{x}» en {} y «{y}» en {}",
            a.code, b.code
        ));
    }
    (!out.is_empty()).then(|| out.join("; "))
}

fn same_drilling(a: &str, b: &str) -> bool {
    let words = |s: &str| {
        s.split_whitespace()
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    words(a) == words(b)
}

/// The flange row of the first catalogue that has it; else why not and what is missing.
fn flange_row<'a>(
    dn: Option<u32>,
    drilling: Option<&str>,
    catalogues: &[&'a AssignedCatalogue],
) -> Result<Entry<'a, Flange>, (String, String)> {
    let Some(dn) = dn else {
        return Err((
            "la unión no declara su DN".into(),
            format!("{NOMINAL_DIAMETER_ATTR} (plan)"),
        ));
    };
    let Some(drilling) = drilling else {
        return Err((
            format!("la unión DN {dn} no declara su taladrado: la brida no se busca"),
            format!("{DRILLING_ATTR} (plan)"),
        ));
    };
    catalogues
        .iter()
        .find_map(|c| flange_entry(c, dn, drilling).ok())
        .ok_or_else(|| {
            (
                format!(
                    "ningún catálogo ni norma de bridas del proyecto tiene la brida DN {dn} «{drilling}»"
                ),
                format!("bridas[DN {dn}, {drilling}] (catálogo o norma de bridas)"),
            )
        })
}

/// The DN and drilling every line of a joint carries.
struct Lines {
    dn_mm: Option<u32>,
    class: Option<String>,
}

impl Lines {
    fn counted(
        &self,
        name: &str,
        description: String,
        quantity: f64,
        source: String,
        material: Option<String>,
    ) -> Component {
        Component {
            name: name.into(),
            description,
            quantity: Some(quantity),
            unit: UNIT.into(),
            material,
            dn_mm: self.dn_mm,
            class: self.class.clone(),
            source: Some(source),
            reason: None,
            density: None,
        }
    }

    fn missing(&self, name: &str, description: &str, reason: &str) -> Component {
        Component {
            name: name.into(),
            description: description.into(),
            quantity: None,
            unit: UNIT.into(),
            material: None,
            dn_mm: self.dn_mm,
            class: self.class.clone(),
            source: None,
            reason: Some(reason.into()),
            density: None,
        }
    }

    fn all_missing(&self, reason: &str) -> Vec<Component> {
        vec![
            self.missing(BOLTS, BOLT_LINE, reason),
            self.missing(NUTS, NUT_LINE, reason),
            self.missing(WASHERS, WASHER_LINE, reason),
            self.missing(GASKET, GASKET_LINE, reason),
        ]
    }

    /// No flange row: the plan's bolt count if it gives one, the rest `—`.
    fn by_plan(&self, plan: Option<&PlanBolts>, why: &str, missing: String) -> FlangeCount {
        let mut rows = self.all_missing(why);
        let mut missing = vec![missing];
        if let Some(plan) = plan {
            rows[0] = self.counted(
                BOLTS,
                format!("{BOLT_LINE} (diámetro y largo no constan)"),
                plan.count,
                plan.source.clone(),
                None,
            );
            missing.extend(["diametro_pernos".into(), "largo_pernos".into()]);
        }
        FlangeCount {
            rows,
            mismatch: None,
            missing,
        }
    }

    fn by_row(&self, entry: &Entry<Flange>, plan: Option<&PlanBolts>) -> FlangeCount {
        let row = entry.row;
        let mut missing = Vec::new();
        let bolts = row
            .bolt_count
            .as_ref()
            .map(|v| (v.value, entry.datum(v).fuente, material_of(row)))
            .or_else(|| plan.map(|p| (p.count, p.source.clone(), None)));
        if row.bolt_count.is_none() {
            missing.push("numero_pernos".to_string());
        }
        for (key, value) in [
            ("diametro_pernos", &row.bolt_diameter),
            ("largo_pernos", &row.bolt_length),
        ] {
            if value.is_none() {
                missing.push(key.into());
            }
        }
        let bolt_line = match &bolts {
            Some((n, source, material)) => {
                self.counted(BOLTS, bolt_spec(row), *n, source.clone(), material.clone())
            }
            None => self.missing(BOLTS, BOLT_LINE, &absent(entry, "numero_pernos")),
        };
        let per_bolt = |name: &str,
                        line: &str,
                        key: &str,
                        value: &Option<SourcedValue>,
                        missing: &mut Vec<String>| {
            match (&bolts, value) {
                (Some((n, source, material)), Some(v)) => self.counted(
                    name,
                    format!("{line} de {}", bolt_spec(row)),
                    n * v.value,
                    format!("{source} + {}", entry.datum(v).fuente),
                    v.material.clone().or(material.clone()),
                ),
                (None, _) => self.missing(name, line, "sin número de pernos con fuente"),
                (Some(_), None) => {
                    missing.push(key.into());
                    self.missing(name, line, &absent(entry, key))
                }
            }
        };
        let nuts = per_bolt(
            NUTS,
            NUT_LINE,
            "tuercas_por_perno",
            &row.nuts_per_bolt,
            &mut missing,
        );
        let washers = per_bolt(
            WASHERS,
            WASHER_LINE,
            "arandelas_por_perno",
            &row.washers_per_bolt,
            &mut missing,
        );
        let gasket = match &row.gasket {
            Some(v) => self.counted(
                GASKET,
                format!("{GASKET_LINE}, espesor {} mm", v.value),
                1.0,
                entry.datum(v).fuente,
                v.material.clone(),
            ),
            None => {
                missing.push("empaque".into());
                self.missing(GASKET, GASKET_LINE, &absent(entry, "empaque"))
            }
        };
        FlangeCount {
            rows: vec![bolt_line, nuts, washers, gasket],
            mismatch: None,
            missing,
        }
    }
}

const BOLT_LINE: &str = "perno de brida";
const NUT_LINE: &str = "tuerca";
const WASHER_LINE: &str = "arandela";
const GASKET_LINE: &str = "empaque de brida";

/// Why a line of a flange row is `—`: the row does not publish that field.
fn absent(entry: &Entry<Flange>, key: &str) -> String {
    format!(
        "{} no publica `{key}` para la brida DN {} «{}»",
        entry.catalogue.catalogo.source_prefix(),
        entry.row.dn,
        entry.row.drilling
    )
}

fn material_of(row: &Flange) -> Option<String> {
    [&row.bolt_count, &row.bolt_diameter, &row.bolt_length]
        .into_iter()
        .find_map(|v| v.as_ref().and_then(|v| v.material.clone()))
}

/// «perno de brida ⌀20 mm × 80 mm», with what the row does not publish said.
fn bolt_spec(row: &Flange) -> String {
    let size = |v: &Option<SourcedValue>| v.as_ref().map(|v| v.value);
    match (size(&row.bolt_diameter), size(&row.bolt_length)) {
        (Some(d), Some(l)) => format!("{BOLT_LINE} ⌀{d} mm × {l} mm"),
        (Some(d), None) => format!("{BOLT_LINE} ⌀{d} mm (largo no consta)"),
        (None, Some(l)) => format!("{BOLT_LINE} de {l} mm (diámetro no consta)"),
        (None, None) => format!("{BOLT_LINE} (diámetro y largo no constan)"),
    }
}

// --- rings ---------------------------------------------------------------------------------------

const RING_LINE: &str = "anillo de la junta de la boca";

/// The ring of each socket of a catalogue fitting (elbow, tee, reducer…) where its pipe meets it
/// with a spigot and socket joint.
fn ring_joints_of(p: &Project, n: &Node) -> Vec<JointCount> {
    let socket_fitting = Family::Fitting.is(&n.family)
        && !FLANGED_IN_LINE.contains(&n.ty.as_str())
        && FittingType::parse(&n.ty).is_some();
    if !socket_fitting {
        return Vec::new();
    }
    p.tramos_de(n.id)
        .filter_map(|l| {
            let count = count_ring(p, l)?;
            Some(joint(n, Some(l), JointKind::Ring, count))
        })
        .collect()
}

/// The ring of a pipe's spigot in a fitting's socket, from the pipe's catalogue row; `None` when
/// the joint has no ring.
fn count_ring(p: &Project, l: &Link) -> Option<FlangeCount> {
    let lines = Lines {
        dn_mm: l.dn(),
        class: text(l.get(PIPE_CLASS_ATTR)),
    };
    let declared = text(l.get(JOINT_TYPE_ATTR));
    if declared.as_deref().is_some_and(|j| j != SPIGOT_SOCKET) {
        return None;
    }
    let row = catalogue_of_link(p, l).and_then(|c| {
        let dn = l
            .dn()
            .ok_or_else(|| "el tramo no declara su DN".to_string())?;
        pipe_entry(c, dn, lines.class.as_deref())
    });
    let entry = match row {
        Ok(entry) => entry,
        Err(why) => {
            return Some(ring_missing(
                &lines,
                &format!("{why}: la junta de la boca no consta"),
                "fila del tubo en el catálogo del fabricante",
            ));
        }
    };
    if !entry.row.joints.contains(&Joint::Elastomeric) {
        return None;
    }
    if declared.is_some() || entry.row.joints == [Joint::Elastomeric] {
        return Some(ring_of_row(&lines, &entry));
    }
    Some(ring_missing(
        &lines,
        "el catálogo publica varias juntas para el tubo y el tramo no declara cuál",
        &format!("{JOINT_TYPE_ATTR} (plan)"),
    ))
}

fn ring_of_row(lines: &Lines, entry: &Entry<Pipe>) -> FlangeCount {
    match &entry.row.ring_section {
        Some(v) => FlangeCount {
            rows: vec![lines.counted(
                RING,
                format!("anillo de junta elastomérica, sección {} mm", v.value),
                1.0,
                entry.datum(v).fuente,
                v.material.clone(),
            )],
            ..FlangeCount::default()
        },
        None => ring_missing(
            lines,
            &format!(
                "{} no publica `anillo` para el tubo DN {}",
                entry.catalogue.catalogo.source_prefix(),
                entry.row.dn
            ),
            "anillo",
        ),
    }
}

fn ring_missing(lines: &Lines, reason: &str, missing: &str) -> FlangeCount {
    FlangeCount {
        rows: vec![lines.missing(RING, RING_LINE, reason)],
        mismatch: None,
        missing: vec![missing.into()],
    }
}

fn text(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::Text(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
        _ => None,
    }
}
