//! The plan for drawing sheets (F19-04, D68): a 2D DXF at Z = 0 the draughtsman lays the sheets
//! out on in AutoCAD, without a title block.
//!
//! Unlike `exportar dxf`, which hands the 3D model to the CAD and back (`REDES_INFO`), the plan is
//! a drawing: one layer per network, family, DN and review state, the symbols as blocks, and the
//! labels with only what the delivery declared. A length or a slope that was not declared is not
//! written: the plan never measures the drawing to fill a label (D68).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use super::{
    ALTO_TEXTO_DXF, CONTOUR_INDEX_LAYER, CONTOUR_INTERMEDIATE_LAYER, DxfContour, ExportScope,
    Sistema, diametro_pozo, dn_mm, dxf_contours, layer_name, r12, sistema, write_output,
};
use crate::error::RedesError;
use crate::families::Unit;
use crate::family_key::Family;
use crate::geom::P3;
use crate::model::{Link, Node, Project};

/// The text style of every label of the plan.
pub const PLAN_TEXT_STYLE: &str = "REDES_PLANTA";
/// The layer of the survey's boundary and holes.
pub const SURVEY_EDGE_LAYER: &str = "LEVANTAMIENTO_BORDE";
/// The layer of the index contours' elevations.
pub const CONTOUR_LABEL_LAYER: &str = "CURVAS_ROTULOS";

/// Width of a character of [`PLAN_TEXT_STYLE`] as a share of its height (romans.shx, generous).
pub(super) const CHAR_WIDTH: f64 = 0.8;

/// The block a node is drawn with in plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlanSymbol {
    /// A circle, scaled to the declared inner diameter.
    Manhole,
    /// A bow tie along its pipe.
    Valve,
    /// A circle with a cross.
    Hydrant,
    /// A rectangle, scaled to the declared length and width (or diameter) and turned by `giro`.
    PlantUnit,
    /// A small circle: a fitting, a meter, a marker.
    Node,
}

/// The structures drawn as a [`PlanSymbol::PlantUnit`]: treatment units and works with a
/// footprint.
const PLANT_UNITS: [Family; 24] = [
    Family::Intake,
    Family::Catchment,
    Family::TreatmentPlant,
    Family::WaterTank,
    Family::ConductionChamber,
    Family::RapidMix,
    Family::Flocculator,
    Family::WaterSettler,
    Family::Filter,
    Family::Disinfection,
    Family::WaterPumping,
    Family::SewerPumping,
    Family::GritChamber,
    Family::Screen,
    Family::Gate,
    Family::FlowGauge,
    Family::DryingBed,
    Family::Shed,
    Family::SewageSettler,
    Family::Reactor,
    Family::Lagoon,
    Family::TricklingFilter,
    Family::GritTrap,
    Family::GreaseTrap,
];

impl PlanSymbol {
    pub const ALL: [PlanSymbol; 5] = [
        PlanSymbol::Manhole,
        PlanSymbol::Valve,
        PlanSymbol::Hydrant,
        PlanSymbol::PlantUnit,
        PlanSymbol::Node,
    ];

    /// The symbol of a node of family `key`.
    pub fn of(key: &str) -> PlanSymbol {
        match Family::of(key) {
            Some(Family::Manhole | Family::InspectionBox | Family::Chamber) => PlanSymbol::Manhole,
            Some(Family::Valve | Family::Cock) => PlanSymbol::Valve,
            Some(Family::Hydrant) => PlanSymbol::Hydrant,
            Some(f) if PLANT_UNITS.contains(&f) => PlanSymbol::PlantUnit,
            _ => PlanSymbol::Node,
        }
    }

    /// The name of its block in the DXF.
    pub fn block(self) -> &'static str {
        match self {
            PlanSymbol::Manhole => "REDES_POZO",
            PlanSymbol::Valve => "REDES_VALVULA",
            PlanSymbol::Hydrant => "REDES_HIDRANTE",
            PlanSymbol::PlantUnit => "REDES_UNIDAD",
            PlanSymbol::Node => "REDES_NODO",
        }
    }

    /// The block's entities at unit size, on layer 0 so they take the INSERT's layer.
    fn geometry(self) -> String {
        let mut s = String::new();
        match self {
            PlanSymbol::Manhole => circle(&mut s, 0.5),
            PlanSymbol::Valve => closed(
                &mut s,
                &[[-0.5, -0.3], [0.5, 0.3], [0.5, -0.3], [-0.5, 0.3]],
            ),
            PlanSymbol::Hydrant => {
                circle(&mut s, 0.5);
                line(&mut s, [-0.5, 0.0], [0.5, 0.0]);
                line(&mut s, [0.0, -0.5], [0.0, 0.5]);
            }
            PlanSymbol::PlantUnit => closed(
                &mut s,
                &[[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]],
            ),
            PlanSymbol::Node => circle(&mut s, 0.25),
        }
        s
    }
}

fn circle(s: &mut String, r: f64) {
    write!(
        s,
        "0\nCIRCLE\n8\n0\n10\n0.0\n20\n0.0\n30\n0.0\n40\n{r:.3}\n"
    )
    .ok();
}

fn line(s: &mut String, a: [f64; 2], b: [f64; 2]) {
    write!(
        s,
        "0\nLINE\n8\n0\n10\n{:.3}\n20\n{:.3}\n30\n0.0\n11\n{:.3}\n21\n{:.3}\n31\n0.0\n",
        a[0], a[1], b[0], b[1]
    )
    .ok();
}

fn closed(s: &mut String, corners: &[[f64; 2]]) {
    for (i, a) in corners.iter().enumerate() {
        line(s, *a, corners[(i + 1) % corners.len()]);
    }
}

/// What `exportar planta` draws besides the network.
#[derive(Clone, Copy, Default)]
pub struct PlanExport<'a> {
    pub scope: ExportScope,
    /// The terrain's contour lines at this interval, at Z = 0 with the index ones labelled.
    pub contours: Option<&'a crate::terrain_contours::ContourSettings>,
}

/// What a plan export drew.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanWritten {
    pub objects: usize,
    /// Node symbols (INSERT).
    pub symbols: usize,
    /// Label lines of nodes, links and contours.
    pub labels: usize,
    /// Labels no free place was found for, set where they overlap the least.
    pub crowded_labels: usize,
    /// Contour lines, when they were asked for.
    pub contour_lines: Option<usize>,
    /// Boundary and hole rings of the survey.
    pub survey_edges: usize,
    pub layers: Vec<String>,
    pub blocks: Vec<String>,
}

/// The plan as a DXF at `path`.
pub fn export_plan_as(
    p: &Project,
    path: &Path,
    req: &PlanExport,
) -> Result<PlanWritten, RedesError> {
    let contours = req.contours.map(|c| dxf_contours(p, c, None));
    let (text, written) = plan_text(p, &req.scope, contours.as_deref());
    write_output(path, text.as_bytes())?;
    Ok(written)
}

/// The plan of the objects `scope` keeps, with `contours` if given: the export without a file.
pub fn plan_text(
    p: &Project,
    scope: &ExportScope,
    contours: Option<&[DxfContour]>,
) -> (String, PlanWritten) {
    let nodes: Vec<&Node> = p.nodes.iter().filter(|n| scope.keeps_node(p, n)).collect();
    let links: Vec<&Link> = p
        .links
        .iter()
        .filter(|l| scope.keeps_link(l) && l.path.len() >= 2)
        .collect();
    let mut sheet = Sheet::new();
    for node in &nodes {
        sheet.symbol(p, node);
    }
    for link in &links {
        sheet.pipe(link);
    }
    for node in &nodes {
        sheet.node_label(node);
    }
    for link in &links {
        sheet.link_label(link);
    }
    let contour_lines = contours.map(|lines| {
        for (z, index, points) in lines {
            sheet.contour(*z, *index, points);
        }
        lines.len()
    });
    let survey_edges = p.terrain.as_ref().map_or(0, |t| sheet.survey_edges(t));
    let written = PlanWritten {
        objects: nodes.len() + links.len(),
        symbols: nodes.len(),
        labels: sheet.labels,
        crowded_labels: sheet.crowded,
        contour_lines,
        survey_edges,
        layers: sheet.layers.keys().cloned().collect(),
        blocks: sheet.blocks.iter().map(|b| b.block().to_string()).collect(),
    };
    (sheet.document(), written)
}

/// An axis-aligned box in plan.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rect {
    lo: [f64; 2],
    hi: [f64; 2],
}

impl Rect {
    fn around(c: [f64; 2], half: [f64; 2]) -> Rect {
        Rect {
            lo: [c[0] - half[0], c[1] - half[1]],
            hi: [c[0] + half[0], c[1] + half[1]],
        }
    }

    /// The box of a one-line text of height `h` centred on `c`, turned `angle_deg`.
    pub(super) fn of_text(c: [f64; 2], content: &str, angle_deg: f64, h: f64) -> Rect {
        let w = content.chars().count() as f64 * CHAR_WIDTH * h;
        let (sn, cs) = angle_deg.to_radians().sin_cos();
        let half = [
            0.5 * (w * cs.abs() + h * sn.abs()),
            0.5 * (w * sn.abs() + h * cs.abs()),
        ];
        Rect::around(c, half)
    }

    fn overlaps(&self, o: &Rect) -> bool {
        self.lo[0] < o.hi[0] && o.lo[0] < self.hi[0] && self.lo[1] < o.hi[1] && o.lo[1] < self.hi[1]
    }
}

/// Size of a cell of the label grid (m): the boxes a label is tested against.
const GRID_CELL_M: f64 = 10.0;

/// The boxes already taken on the sheet, by grid cell, so a label is tested only against its
/// neighbours.
#[derive(Default)]
struct Taken {
    boxes: Vec<Rect>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

impl Taken {
    fn cells_of(r: &Rect) -> impl Iterator<Item = (i64, i64)> {
        let cell = |v: f64| (v / GRID_CELL_M).floor() as i64;
        let (x0, x1, y0, y1) = (cell(r.lo[0]), cell(r.hi[0]), cell(r.lo[1]), cell(r.hi[1]));
        (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
    }

    fn hits(&self, r: &Rect) -> usize {
        let mut seen = BTreeSet::new();
        for c in Self::cells_of(r) {
            for &i in self.cells.get(&c).into_iter().flatten() {
                if self.boxes[i].overlaps(r) {
                    seen.insert(i);
                }
            }
        }
        seen.len()
    }

    fn take(&mut self, r: Rect) {
        let i = self.boxes.len();
        self.boxes.push(r);
        for c in Self::cells_of(&r) {
            self.cells.entry(c).or_default().push(i);
        }
    }
}

/// One line of a label: where its centre goes, its angle and what it says.
pub(super) struct LabelLine {
    pub(super) at: [f64; 2],
    pub(super) angle_deg: f64,
    pub(super) content: String,
}

/// The drawing being written; the header, tables and blocks are composed at the end. The profiles
/// (F19-05) draw on it too, with their own text style and height.
pub(super) struct Sheet {
    ent: String,
    text_style: &'static str,
    text_height: f64,
    layers: BTreeMap<String, i16>,
    names: r12::SymbolNames,
    blocks: BTreeSet<PlanSymbol>,
    lo: [f64; 2],
    hi: [f64; 2],
    taken: Taken,
    pub(super) labels: usize,
    pub(super) crowded: usize,
}

impl Sheet {
    fn new() -> Sheet {
        Sheet::with_text(PLAN_TEXT_STYLE, ALTO_TEXTO_DXF)
    }

    /// An empty drawing whose labels go in `style`, `height` metres high.
    pub(super) fn with_text(style: &'static str, height: f64) -> Sheet {
        let mut layers = BTreeMap::new();
        layers.insert("0".to_string(), 7);
        Sheet {
            ent: String::with_capacity(64 * 1024),
            text_style: style,
            text_height: height,
            layers,
            names: r12::SymbolNames::default(),
            blocks: BTreeSet::new(),
            lo: [f64::INFINITY; 2],
            hi: [f64::NEG_INFINITY; 2],
            taken: Taken::default(),
            labels: 0,
            crowded: 0,
        }
    }

    /// Declares the layer `wanted` and returns its R12 name (D94), the one entities must use.
    pub(super) fn layer(&mut self, wanted: &str, colour: i16) -> String {
        let name = self.names.name(wanted);
        self.layers.entry(name.clone()).or_insert(colour);
        name
    }

    pub(super) fn layer_names(&self) -> Vec<String> {
        self.layers.keys().cloned().collect()
    }

    pub(super) fn extend(&mut self, x: f64, y: f64) {
        if x.is_finite() && y.is_finite() {
            self.lo = [self.lo[0].min(x), self.lo[1].min(y)];
            self.hi = [self.hi[0].max(x), self.hi[1].max(y)];
        }
    }

    /// The node's symbol as an INSERT of its block, at Z = 0.
    fn symbol(&mut self, p: &Project, node: &Node) {
        let symbol = PlanSymbol::of(&node.family);
        let sis = sistema(&node.family, &node.ty, &node.attrs);
        let layer = self.layer(&node_layer(node, sis), sis.color());
        self.blocks.insert(symbol);
        let (sx, sy) = symbol_scale(node, symbol);
        let angle = symbol_angle(p, node, symbol);
        let (x, y) = (node.pos.x, node.pos.y);
        write!(
            self.ent,
            "0\nINSERT\n8\n{layer}\n2\n{}\n10\n{x:.4}\n20\n{y:.4}\n30\n0.0\n41\n{sx:.3}\n42\n{sy:.3}\n43\n1.0\n50\n{angle:.3}\n",
            symbol.block()
        )
        .ok();
        let reach = 0.5 * sx.max(sy);
        self.extend(x - reach, y - reach);
        self.extend(x + reach, y + reach);
        self.taken.take(Rect::around([x, y], [reach, reach]));
    }

    /// The network's label layer, in the lighter tone of its colour.
    fn label_layer(&mut self, sis: Sistema) -> String {
        self.layer(&format!("{}_ROTULOS", sis.sigla()), sis.color_rotulo())
    }

    /// The link's plan: a 2D polyline at Z = 0.
    fn pipe(&mut self, link: &Link) {
        let sis = sistema(&link.family, &link.ty, &link.attrs);
        let layer = self.layer(&link_layer(link, sis), sis.color());
        self.polyline(&layer, link.path.iter().map(|v| [v.x, v.y]), false);
    }

    pub(super) fn polyline(
        &mut self,
        layer: &str,
        points: impl Iterator<Item = [f64; 2]>,
        closed: bool,
    ) {
        write!(
            self.ent,
            "0\nPOLYLINE\n8\n{layer}\n66\n1\n10\n0.0\n20\n0.0\n30\n0.0\n70\n{}\n",
            u8::from(closed)
        )
        .ok();
        for [x, y] in points {
            self.extend(x, y);
            write!(
                self.ent,
                "0\nVERTEX\n8\n{layer}\n10\n{x:.4}\n20\n{y:.4}\n30\n0.0\n"
            )
            .ok();
        }
        write!(self.ent, "0\nSEQEND\n8\n{layer}\n").ok();
    }

    /// The node's code beside its symbol: right, left, above or below, the first place free.
    fn node_label(&mut self, node: &Node) {
        if node.code.trim().is_empty() {
            return;
        }
        let (sx, sy) = symbol_scale(node, PlanSymbol::of(&node.family));
        let reach = 0.5 * sx.max(sy);
        let w = node.code.chars().count() as f64 * CHAR_WIDTH * ALTO_TEXTO_DXF;
        let gap = reach + 0.5 * ALTO_TEXTO_DXF;
        let (x, y) = (node.pos.x, node.pos.y);
        let candidates = [
            [x + gap + 0.5 * w, y],
            [x - gap - 0.5 * w, y],
            [x, y + gap + 0.5 * ALTO_TEXTO_DXF],
            [x, y - gap - 0.5 * ALTO_TEXTO_DXF],
        ]
        .map(|at| {
            vec![LabelLine {
                at,
                angle_deg: 0.0,
                content: node.code.clone(),
            }]
        });
        let layer = self.label_layer(sistema(&node.family, &node.ty, &node.attrs));
        self.place(&layer, candidates.into_iter().collect(), true);
    }

    /// The link's declared data along it: code, DN and material above, length and slope below;
    /// at the middle or, if taken, at another point along it.
    fn link_label(&mut self, link: &Link) {
        let (above, below) = link_label_lines(link);
        if above.is_empty() && below.is_empty() {
            return;
        }
        let offset = 0.9 * ALTO_TEXTO_DXF;
        let candidates = [0.5, 0.35, 0.65, 0.2, 0.8]
            .into_iter()
            .map(|t| {
                let (q, angle) = point_along(&link.path, t);
                let (sn, cs) = angle.to_radians().sin_cos();
                let side = |k: f64| [q.x - sn * k, q.y + cs * k];
                [(side(offset), &above), (side(-offset), &below)]
                    .into_iter()
                    .filter(|(_, text)| !text.is_empty())
                    .map(|(at, text)| LabelLine {
                        at,
                        angle_deg: angle,
                        content: text.clone(),
                    })
                    .collect()
            })
            .collect();
        let layer = self.label_layer(sistema(&link.family, &link.ty, &link.attrs));
        self.place(&layer, candidates, true);
    }

    /// Writes the first candidate whose lines touch no taken box; if every one does, the one that
    /// touches the fewest when `always`, or none.
    pub(super) fn place(&mut self, layer: &str, candidates: Vec<Vec<LabelLine>>, always: bool) {
        let h = self.text_height;
        let hits = |c: &[LabelLine]| -> usize {
            c.iter()
                .map(|l| {
                    self.taken
                        .hits(&Rect::of_text(l.at, &l.content, l.angle_deg, h))
                })
                .sum()
        };
        let scored: Vec<(usize, usize)> = candidates
            .iter()
            .enumerate()
            .map(|(i, c)| (hits(c), i))
            .collect();
        let Some(&(least, best)) = scored.iter().min() else {
            return;
        };
        if least > 0 && !always {
            return;
        }
        if least > 0 {
            self.crowded += 1;
        }
        for line in candidates.into_iter().nth(best).into_iter().flatten() {
            self.taken
                .take(Rect::of_text(line.at, &line.content, line.angle_deg, h));
            self.text(layer, &line);
            self.labels += 1;
        }
    }

    /// TEXT in the sheet's style, centred (72 = 1, 73 = 2) on its point.
    fn text(&mut self, layer: &str, line: &LabelLine) {
        let [x, y] = line.at;
        let (h, style) = (self.text_height, self.text_style);
        write!(
            self.ent,
            "0\nTEXT\n8\n{layer}\n10\n{x:.4}\n20\n{y:.4}\n30\n0.0\n40\n{h:.3}\n1\n{}\n50\n{:.3}\n7\n{style}\n72\n1\n11\n{x:.4}\n21\n{y:.4}\n31\n0.0\n73\n2\n",
            r12::r12_text(&line.content),
            line.angle_deg
        )
        .ok();
    }

    /// A contour line at Z = 0 on its layer; an index line carries its elevation where it is free.
    fn contour(&mut self, z: f64, index: bool, points: &[[f64; 2]]) {
        if points.len() < 2 {
            return;
        }
        let (layer, colour) = if index {
            (CONTOUR_INDEX_LAYER, 33)
        } else {
            (CONTOUR_INTERMEDIATE_LAYER, 41)
        };
        let layer = self.layer(layer, colour);
        self.polyline(&layer, points.iter().copied(), false);
        if !index {
            return;
        }
        let path: Vec<P3> = points.iter().map(|q| P3::new(q[0], q[1], 0.0)).collect();
        let candidates = [0.5, 0.25, 0.75]
            .into_iter()
            .map(|t| {
                let (q, angle) = point_along(&path, t);
                vec![LabelLine {
                    at: [q.x, q.y],
                    angle_deg: angle,
                    content: level_text(z),
                }]
            })
            .collect();
        let labels = self.layer(CONTOUR_LABEL_LAYER, 33);
        self.place(&labels, candidates, false);
    }

    /// The survey's boundary and holes as closed polylines, if the terrain has them.
    fn survey_edges(&mut self, t: &crate::terrain::Terrain) -> usize {
        let rings: Vec<Vec<[f64; 2]>> = t
            .boundary
            .iter()
            .chain(&t.holes)
            .filter(|r| r.vertices.len() >= 3)
            .map(|r| r.vertices.iter().map(|v| [v.x, v.y]).collect())
            .collect();
        if rings.is_empty() {
            return 0;
        }
        let layer = self.layer(SURVEY_EDGE_LAYER, 8);
        for ring in &rings {
            self.polyline(&layer, ring.iter().copied(), true);
        }
        rings.len()
    }

    pub(super) fn document(&self) -> String {
        let mut s = String::with_capacity(self.ent.len() + 16 * 1024);
        self.header(&mut s);
        self.tables(&mut s);
        self.block_section(&mut s);
        s.push_str("0\nSECTION\n2\nENTITIES\n");
        s.push_str(&self.ent);
        s.push_str("0\nENDSEC\n0\nEOF\n");
        s
    }

    fn header(&self, s: &mut String) {
        let (lo, hi) = if self.lo[0].is_finite() {
            (self.lo, self.hi)
        } else {
            ([0.0; 2], [0.0; 2])
        };
        write!(
            s,
            "0\nSECTION\n2\nHEADER\n\
9\n$ACADVER\n1\nAC1009\n\
9\n$DWGCODEPAGE\n3\nANSI_1252\n\
9\n$INSUNITS\n70\n6\n\
9\n$EXTMIN\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n\
9\n$EXTMAX\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n\
9\n$TEXTSTYLE\n7\n{style}\n\
9\n$TEXTSIZE\n40\n{h:.3}\n\
0\nENDSEC\n",
            lo[0],
            lo[1],
            hi[0],
            hi[1],
            style = self.text_style,
            h = self.text_height,
        )
        .ok();
    }

    fn tables(&self, s: &mut String) {
        s.push_str("0\nSECTION\n2\nTABLES\n");
        s.push_str(
            "0\nTABLE\n2\nLTYPE\n70\n1\n\
0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n\
0\nENDTAB\n",
        );
        write!(s, "0\nTABLE\n2\nLAYER\n70\n{}\n", self.layers.len()).ok();
        for (name, colour) in &self.layers {
            write!(
                s,
                "0\nLAYER\n2\n{name}\n70\n0\n62\n{colour}\n6\nCONTINUOUS\n"
            )
            .ok();
        }
        s.push_str("0\nENDTAB\n");
        write!(
            s,
            "0\nTABLE\n2\nSTYLE\n70\n2\n\
0\nSTYLE\n2\nSTANDARD\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n1.0\n3\ntxt\n4\n\n\
0\nSTYLE\n2\n{style}\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n{h:.3}\n3\nromans.shx\n4\n\n\
0\nENDTAB\n",
            style = self.text_style,
            h = self.text_height,
        )
        .ok();
        s.push_str("0\nENDSEC\n");
    }

    fn block_section(&self, s: &mut String) {
        s.push_str("0\nSECTION\n2\nBLOCKS\n");
        for symbol in &self.blocks {
            let name = symbol.block();
            write!(
                s,
                "0\nBLOCK\n8\n0\n2\n{name}\n70\n0\n10\n0.0\n20\n0.0\n30\n0.0\n3\n{name}\n"
            )
            .ok();
            s.push_str(&symbol.geometry());
            s.push_str("0\nENDBLK\n8\n0\n");
        }
        s.push_str("0\nENDSEC\n");
    }
}

fn state_key(estado: crate::model::EstadoObjeto) -> String {
    estado.key().to_uppercase()
}

/// `<network>_<family>_<STATE>` as wanted: `SAN_PZ_Pozo de revisión_APROBADO`, which the sheet
/// writes as the R12 name `SAN_PZ_POZO_REVISION_APROBADO` (D94).
fn node_layer(node: &Node, sis: Sistema) -> String {
    format!(
        "{}_{}_{}",
        sis.sigla(),
        layer_name(&node.family),
        state_key(node.estado)
    )
}

/// `<network>_<family>_DN<dn>_<STATE>`; without a declared DN the DN part is left out.
fn link_layer(link: &Link, sis: Sistema) -> String {
    let dn = dn_mm(link).map_or(String::new(), |dn| format!("_DN{dn}"));
    format!(
        "{}_{}{dn}_{}",
        sis.sigla(),
        layer_name(&link.family),
        state_key(link.estado)
    )
}

/// A declared length in metres: the family attribute in the unit its family declares for it (the
/// same key is `mm` in one family and `m` in another, audit ING-01), or a datum in metres. An
/// attribute whose unit the family does not give in m or mm is not taken as a size.
fn declared_m(node: &Node, key: &str) -> Option<f64> {
    let attribute = node.num(key).and_then(|value| {
        match crate::families::family(&node.family)?.attr(key)?.unit {
            Unit::M => Some(value),
            Unit::Mm => Some(value / 1000.0),
            _ => None,
        }
    });
    attribute
        .or_else(|| {
            node.datos
                .get(key)
                .filter(|d| d.unidad == "m")
                .map(|d| d.valor)
        })
        .filter(|v| v.is_finite() && *v > 0.0)
}

/// How much the unit block is stretched: a manhole to its declared inner diameter, a plant unit to
/// its declared length and width (or diameter); otherwise the symbol at 1 m, a sign and not a size.
fn symbol_scale(node: &Node, symbol: PlanSymbol) -> (f64, f64) {
    let declared = match symbol {
        PlanSymbol::Manhole => diametro_pozo(node).map(|d| (d, d)),
        PlanSymbol::PlantUnit => declared_m(node, "largo")
            .zip(declared_m(node, "ancho"))
            .or_else(|| {
                ["diametro_interior", "diametro"]
                    .iter()
                    .find_map(|k| declared_m(node, k))
                    .map(|d| (d, d))
            }),
        _ => None,
    };
    declared.unwrap_or((1.0, 1.0))
}

/// A plant unit turns by its declared `giro`; a valve lies along its first pipe, which only places
/// the sign; the other symbols are round.
fn symbol_angle(p: &Project, node: &Node, symbol: PlanSymbol) -> f64 {
    match symbol {
        PlanSymbol::PlantUnit => node.num("giro").filter(|g| g.is_finite()).unwrap_or(0.0),
        PlanSymbol::Valve => p
            .tramos_de(node.id)
            .find_map(|l| pipe_direction_at(l, node))
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

fn pipe_direction_at(link: &Link, node: &Node) -> Option<f64> {
    let n = link.path.len();
    let (a, b) = if link.from == node.id {
        (link.path.first()?, link.path.get(1)?)
    } else {
        (link.path.get(n.checked_sub(2)?)?, link.path.last()?)
    };
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    (dx != 0.0 || dy != 0.0).then(|| dy.atan2(dx).to_degrees())
}

/// The label of a link: `código DN200 PVC` above, `L=45.20 m i=0.50 %` below, each part only if
/// declared. The length is the declared one ([`Link::declared_length`]) and the slope the
/// attribute `pendiente` (m/m) or a `pendiente` datum with its unit; neither is ever measured.
fn link_label_lines(link: &Link) -> (String, String) {
    let mut above: Vec<String> = Vec::new();
    if !link.code.trim().is_empty() {
        above.push(link.code.clone());
    }
    if let Some(dn) = dn_mm(link) {
        above.push(format!("DN{dn}"));
    }
    if let Some(m) = link
        .get("material")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        above.push(m.to_uppercase());
    }
    let mut below: Vec<String> = Vec::new();
    if let Some((v, unit)) = link.declared_length().filter(|(v, _)| v.is_finite()) {
        below.push(format!("L={v:.2} {unit}").trim_end().to_string());
    }
    if let Some(slope) = declared_slope(link) {
        below.push(slope);
    }
    (above.join(" "), below.join(" "))
}

fn declared_slope(link: &Link) -> Option<String> {
    declared_slope_value(link).map(|i| format!("i={i}"))
}

/// The declared slope as it is written: the attribute `pendiente` (m/m) as a percentage, or a
/// `pendiente` datum with its unit; never derived from the inverts.
pub(super) fn declared_slope_value(link: &Link) -> Option<String> {
    if let Some(i) = link.num("pendiente").filter(|i| i.is_finite()) {
        return Some(format!("{:.2} %", i * 100.0));
    }
    link.datos
        .get("pendiente")
        .filter(|d| d.valor.is_finite())
        .map(|d| {
            format!("{:.2} {}", d.valor, d.unidad)
                .trim_end()
                .to_string()
        })
}

/// The point at fraction `t` of the plan length of `path`, and the readable angle (−90°, 90°] of
/// the segment it lies on.
fn point_along(path: &[P3], t: f64) -> (P3, f64) {
    let total: f64 = path.windows(2).map(|w| w[0].p2().dist(w[1].p2())).sum();
    let mut rest = total * t;
    for w in path.windows(2) {
        let l = w[0].p2().dist(w[1].p2());
        if l <= 0.0 {
            continue;
        }
        if rest <= l {
            let k = rest / l;
            let q = P3::new(
                w[0].x + (w[1].x - w[0].x) * k,
                w[0].y + (w[1].y - w[0].y) * k,
                0.0,
            );
            return (q, super::giro_legible(w[0], w[1]));
        }
        rest -= l;
    }
    let q = path[path.len() / 2];
    (P3::new(q.x, q.y, 0.0), 0.0)
}

/// A contour's elevation as its level: whole metres without decimals.
fn level_text(z: f64) -> String {
    if (z - z.round()).abs() < 1e-6 {
        format!("{z:.0}")
    } else {
        format!("{z:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::families::Value;
    use crate::model::EstadoObjeto;

    fn entities(dxf: &str) -> &str {
        let start = dxf.find("2\nENTITIES\n").expect("entities");
        &dxf[start..]
    }

    /// The pairs (group code, value) of a DXF text.
    fn pairs(dxf: &str) -> Vec<(&str, &str)> {
        let lines: Vec<&str> = dxf.lines().collect();
        lines.chunks(2).map(|c| (c[0].trim(), c[1])).collect()
    }

    fn texts(dxf: &str) -> Vec<String> {
        let pairs = pairs(entities(dxf));
        let mut out = Vec::new();
        let mut in_text = false;
        for (code, value) in pairs {
            if code == "0" {
                in_text = value == "TEXT";
            } else if in_text && code == "1" {
                out.push(value.to_string());
            }
        }
        out
    }

    #[test]
    fn every_entity_lies_on_the_plane_z_zero() {
        let p = crate::demo_cadena::cadena().unwrap();
        let settings = crate::terrain_contours::ContourSettings {
            shown: true,
            interval_m: 5.0,
            index_every: 5,
            labels: false,
        };
        let contours = dxf_contours(&p, &settings, None);
        let (dxf, w) = plan_text(&p, &ExportScope::default(), Some(&contours));
        assert!(w.contour_lines.unwrap() > 0);
        let zs: Vec<&str> = pairs(entities(&dxf))
            .into_iter()
            .filter(|(c, _)| matches!(*c, "30" | "31"))
            .map(|(_, v)| v)
            .collect();
        assert!(!zs.is_empty());
        assert!(zs.iter().all(|z| *z == "0.0"), "a Z off the plan");
        assert!(
            texts(&dxf).iter().any(|t| t.parse::<f64>().is_ok()),
            "index levels"
        );
    }

    #[test]
    fn layers_go_by_network_family_dn_and_state() {
        let mut p = crate::demo::project().unwrap();
        let link = p.links.iter_mut().find(|l| dn_mm(l).is_some()).unwrap();
        link.estado = EstadoObjeto::Aprobado;
        let (code, dn) = (link.code.clone(), dn_mm(link).unwrap());
        let sis = sistema(&link.family, &link.ty, &link.attrs);
        let expected = r12::r12_name(&format!(
            "{}_{}_DN{dn}_APROBADO",
            sis.sigla(),
            layer_name(&link.family)
        ));
        let (dxf, w) = plan_text(&p, &ExportScope::default(), None);
        assert!(w.layers.contains(&expected), "{expected} in {:?}", w.layers);
        assert!(dxf.contains(&format!("0\nLAYER\n2\n{expected}\n")));
        assert!(w.layers.iter().any(|l| l.ends_with("_PENDIENTE")));
        assert!(!code.is_empty());
        let manhole = p
            .nodes
            .iter()
            .find(|n| Family::Manhole.is(&n.family))
            .unwrap();
        let layer = node_layer(
            manhole,
            sistema(&manhole.family, &manhole.ty, &manhole.attrs),
        );
        let state = format!("_{}", manhole.estado.key().to_uppercase());
        assert!(
            layer.starts_with("SAN_") && layer.ends_with(&state),
            "{layer}"
        );
    }

    #[test]
    fn symbols_are_blocks_inserted_by_family() {
        assert_eq!(PlanSymbol::of(Family::Manhole.key()), PlanSymbol::Manhole);
        assert_eq!(PlanSymbol::of(Family::Valve.key()), PlanSymbol::Valve);
        assert_eq!(PlanSymbol::of(Family::Hydrant.key()), PlanSymbol::Hydrant);
        assert_eq!(PlanSymbol::of(Family::Filter.key()), PlanSymbol::PlantUnit);
        assert_eq!(PlanSymbol::of(Family::Fitting.key()), PlanSymbol::Node);
        let p = crate::demo_cadena::cadena().unwrap();
        let (dxf, w) = plan_text(&p, &ExportScope::default(), None);
        for symbol in [
            PlanSymbol::Manhole,
            PlanSymbol::Valve,
            PlanSymbol::PlantUnit,
        ] {
            let block = symbol.block();
            assert!(
                w.blocks.iter().any(|b| b == block),
                "{block} in {:?}",
                w.blocks
            );
            assert!(dxf.contains(&format!("0\nBLOCK\n8\n0\n2\n{block}\n")));
        }
        assert_eq!(entities(&dxf).matches("0\nINSERT\n").count(), w.symbols);
        assert_eq!(w.symbols, p.nodes.iter().filter(|n| !n.deleted).count());
    }

    #[test]
    fn a_plant_unit_takes_its_declared_footprint_and_turn() {
        let mut p = crate::demo_cadena::cadena().unwrap();
        let unit = p
            .nodes
            .iter_mut()
            .find(|n| {
                PlanSymbol::of(&n.family) == PlanSymbol::PlantUnit && n.num("largo").is_some()
            })
            .unwrap();
        unit.attrs.insert("largo".into(), Value::Num(7.0));
        unit.attrs.insert("ancho".into(), Value::Num(3.0));
        unit.attrs.insert("giro".into(), Value::Num(30.0));
        let unit = unit.clone();
        assert_eq!(symbol_scale(&unit, PlanSymbol::PlantUnit), (7.0, 3.0));
        assert_eq!(symbol_angle(&p, &unit, PlanSymbol::PlantUnit), 30.0);
        let mut bare = unit.clone();
        bare.attrs.remove("largo");
        bare.datos.remove("largo");
        bare.attrs.remove("diametro_interior");
        bare.attrs.remove("diametro");
        assert_eq!(symbol_scale(&bare, PlanSymbol::PlantUnit), (1.0, 1.0));
    }

    /// Audit ING-01: `diametro` is in mm in a tank and in m in a filter; the plan reads each in the
    /// unit its family declares, so a 12 000 mm tank is 12 m across, as in 3D, and not 12 km.
    #[test]
    fn a_plant_unit_diameter_is_read_in_its_family_unit() {
        let p = crate::demo_cadena::cadena().unwrap();
        let mut unit = p
            .nodes
            .iter()
            .find(|n| PlanSymbol::of(&n.family) == PlanSymbol::PlantUnit)
            .unwrap()
            .clone();
        for key in ["largo", "ancho", "diametro_interior", "diametro"] {
            unit.attrs.remove(key);
            unit.datos.remove(key);
        }
        let mut tank = unit.clone();
        tank.family = Family::WaterTank.key().to_string();
        tank.attrs.insert("diametro".into(), Value::Int(12_000));
        assert_eq!(symbol_scale(&tank, PlanSymbol::PlantUnit), (12.0, 12.0));
        let mut filter = unit;
        filter.family = Family::Filter.key().to_string();
        filter.attrs.insert("diametro".into(), Value::Num(3.0));
        assert_eq!(symbol_scale(&filter, PlanSymbol::PlantUnit), (3.0, 3.0));
    }

    #[test]
    fn a_link_label_writes_only_what_was_declared() {
        let mut p = crate::demo::project().unwrap();
        let link = p
            .links
            .iter_mut()
            .find(|l| dn_mm(l).is_some() && l.get("material").is_some())
            .unwrap();
        link.attrs.remove("pendiente");
        link.datos.remove("pendiente");
        link.attrs.remove(crate::model::LENGTH_KEY);
        link.datos.remove(crate::model::LENGTH_KEY);
        link.datos.remove(crate::model::DECLARED_LENGTH_KEY);
        let (above, below) = link_label_lines(link);
        assert!(
            above.starts_with(&link.code) && above.contains("DN"),
            "{above}"
        );
        assert_eq!(below, "", "nothing measured fills the label");

        link.attrs.insert("pendiente".into(), Value::Num(0.012));
        link.datos.insert(
            crate::model::DECLARED_LENGTH_KEY.into(),
            crate::model::Dato {
                valor: 45.2,
                unidad: "m".into(),
                fuente: "plano".into(),
            },
        );
        let (_, below) = link_label_lines(link);
        assert_eq!(below, "L=45.20 m i=1.20 %");
        let code = link.code.clone();
        let (dxf, _) = plan_text(&p, &ExportScope::default(), None);
        let texts = texts(&dxf);
        assert!(texts.iter().any(|t| t.starts_with(&code)));
        assert!(texts.iter().any(|t| t == "L=45.20 m i=1.20 %"));
    }

    #[test]
    fn labels_of_the_city_seldom_overlap() {
        let p = crate::demo_city::ciudad().unwrap();
        let (dxf, w) = plan_text(&p, &ExportScope::default(), None);
        assert!(w.labels > 0);
        assert_eq!(texts(&dxf).len(), w.labels);
        assert!(
            w.crowded_labels * 20 <= w.objects,
            "{} crowded of {}",
            w.crowded_labels,
            w.objects
        );
        assert!(dxf.contains(&format!("0\nSTYLE\n2\n{PLAN_TEXT_STYLE}\n")));
        assert!(entities(&dxf).contains(&format!("7\n{PLAN_TEXT_STYLE}\n")));
    }

    #[test]
    fn a_free_place_is_taken_before_a_crowded_one() {
        let mut sheet = Sheet::new();
        sheet.taken.take(Rect::around([0.0, 0.0], [5.0, 5.0]));
        let line = |x: f64| {
            vec![LabelLine {
                at: [x, 0.0],
                angle_deg: 0.0,
                content: "AB".into(),
            }]
        };
        sheet.place("SAN_ROTULOS", vec![line(0.0), line(20.0)], true);
        assert_eq!((sheet.labels, sheet.crowded), (1, 0));
        assert!(sheet.ent.contains("10\n20.0000\n"));
        sheet.place("SAN_ROTULOS", vec![line(0.0)], false);
        assert_eq!(sheet.labels, 1, "an optional label is dropped when crowded");
        sheet.place("SAN_ROTULOS", vec![line(0.0)], true);
        assert_eq!((sheet.labels, sheet.crowded), (2, 1));
    }

    #[test]
    fn the_survey_edges_are_drawn_when_the_terrain_has_them() {
        let mut p = crate::demo_cadena::cadena().unwrap();
        let (_, before) = plan_text(&p, &ExportScope::default(), None);
        let had = before.survey_edges;
        let t = p.terrain.as_mut().expect("the chain has terrain");
        t.boundary = Some(crate::terrain::ClipRing {
            vertices: vec![
                crate::geom::P2::new(0.0, 0.0),
                crate::geom::P2::new(10.0, 0.0),
                crate::geom::P2::new(10.0, 10.0),
            ],
            on_tin: false,
        });
        t.holes.clear();
        let (dxf, w) = plan_text(&p, &ExportScope::default(), None);
        assert_eq!(w.survey_edges, 1, "had {had}");
        assert!(w.layers.iter().any(|l| l == SURVEY_EDGE_LAYER));
        assert!(entities(&dxf).contains(&format!("0\nPOLYLINE\n8\n{SURVEY_EDGE_LAYER}\n")));
    }

    #[test]
    fn the_scope_leaves_out_what_it_does_not_keep() {
        let p = crate::demo::project().unwrap();
        let (_, all) = plan_text(&p, &ExportScope::default(), None);
        let approved = ExportScope {
            only_approved: true,
            network: None,
        };
        let (_, only) = plan_text(&p, &approved, None);
        let live_approved =
            |deleted: bool, estado: EstadoObjeto| !deleted && estado == EstadoObjeto::Aprobado;
        let nodes = p
            .nodes
            .iter()
            .filter(|n| live_approved(n.deleted, n.estado))
            .count();
        let links = p
            .links
            .iter()
            .filter(|l| live_approved(l.deleted, l.estado) && l.path.len() >= 2)
            .count();
        assert!(only.objects < all.objects);
        assert_eq!((only.symbols, only.objects), (nodes, nodes + links));
    }
}
