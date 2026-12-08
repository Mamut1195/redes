//! Longitudinal profiles for drawing sheets (F19-05, D73): one profile per collector, side by side
//! in model space, for the draughtsman to lay the sheets out on in AutoCAD.
//!
//! It draws the profile `redes perfil` builds (`crate::perfil`): the ground line of the TIN, the
//! pipe by its invert and crown, the manholes from rim to bottom, a grid of elevations and the
//! table under it (the «guitarra»). The heights are the declared ones; the length and the slope of
//! each link are the declared ones too (`Link::declared_length`, attribute `pendiente`), never
//! measured on the drawing nor derived from the inverts, and what is missing reads `—`. Like the
//! plan (D68), it is a drawing at Z = 0, not a round trip.

use std::collections::BTreeSet;
use std::path::Path;

use super::plan_view::{CHAR_WIDTH, LabelLine, Sheet, declared_slope_value};
use super::{ExportScope, Sistema, diametro_pozo, sistema, write_output};
use crate::error::{ErrorCode, RedesError};
use crate::family_key::Family;
use crate::model::{Link, Project};
use crate::perfil::{Perfil, PozoPerfil, TramoPerfil, colector_de, desde_tramos};

/// The text style of every text of the profiles.
pub const PROFILE_TEXT_STYLE: &str = "REDES_PERFIL";
/// The ground line.
pub const PROFILE_GROUND_LAYER: &str = "PERFIL_TERRENO";
/// The grid of elevations and its labels.
pub const PROFILE_GRID_LAYER: &str = "PERFIL_RETICULA";
/// The table under each profile and its values.
pub const PROFILE_TABLE_LAYER: &str = "PERFIL_GUITARRA";
/// The title of each profile, with its scales.
pub const PROFILE_TITLE_LAYER: &str = "PERFIL_TITULO";

/// The text in a cell of the table when the delivery did not declare the value.
const MISSING: &str = "—";

/// The scales a sheet of profiles is drawn for: horizontal 1:`horizontal`, vertical
/// 1:`vertical`. The drawing is in metres along X and in metres × the exaggeration along Y, so it
/// is plotted at 1:`horizontal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProfileScales {
    pub horizontal: f64,
    pub vertical: f64,
}

impl Default for ProfileScales {
    fn default() -> Self {
        ProfileScales {
            horizontal: 1000.0,
            vertical: 100.0,
        }
    }
}

impl ProfileScales {
    /// Whether both are numbers above zero.
    pub fn valid(&self) -> bool {
        [self.horizontal, self.vertical]
            .iter()
            .all(|s| s.is_finite() && *s > 0.0)
    }

    /// How much the heights are stretched: the horizontal scale over the vertical one.
    pub fn exaggeration(&self) -> f64 {
        self.horizontal / self.vertical
    }

    /// The height of the texts: 2 mm of paper at the horizontal scale.
    pub fn text_height(&self) -> f64 {
        0.002 * self.horizontal
    }

    /// The default gap between two profiles: 10 cm of paper at the horizontal scale.
    pub fn default_spacing(&self) -> f64 {
        0.1 * self.horizontal
    }

    /// The elevation step of the grid: 1 cm of paper at the vertical scale, rounded up to 1, 2 or
    /// 5 times a power of ten.
    fn grid_step(&self) -> f64 {
        let target = self.vertical / 100.0;
        let power = 10f64.powf(target.log10().floor());
        [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .map(|k| k * power)
            .find(|s| *s >= target * (1.0 - 1e-9))
            .unwrap_or(10.0 * power)
    }
}

/// What `exportar perfiles` draws.
#[derive(Clone, Copy, Debug)]
pub struct ProfileExport<'a> {
    /// The runs of links, each one in flow order: one profile each.
    pub runs: &'a [Vec<String>],
    pub scales: ProfileScales,
    /// The gap between two profiles (m of drawing).
    pub spacing_m: f64,
    /// The step the ground is sampled at between manholes (m); 0 samples only the manholes.
    pub step_m: f64,
}

/// One profile as it was drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnProfile {
    pub links: Vec<String>,
    pub from: String,
    pub to: String,
    /// The chainage of its last manhole (m, in plan along the declared vertices).
    pub length_m: f64,
    /// Where its chainage 0 lies on the drawing's X.
    pub origin_x: f64,
    /// The elevation of its lowest grid line, the top of its table.
    pub datum: f64,
}

/// What a sheet of profiles drew.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfilesWritten {
    pub profiles: Vec<DrawnProfile>,
    /// Texts written: titles, grid elevations, codes and the table's cells.
    pub labels: usize,
    /// Texts that overlap one already written.
    pub crowded_labels: usize,
    pub layers: Vec<String>,
}

/// The collector that contains link `code`, from its head to its outlet, as `redes perfil` follows
/// it (the same family; at a fork, the larger DN).
pub fn collector_of(p: &Project, code: &str) -> Result<Vec<String>, RedesError> {
    colector_de(p, code).map_err(|e| RedesError::new(e.code, e.message))
}

/// Every collector the scope keeps, in the order of their first link in the project: each link of
/// a main once, a branch ending where it meets the collector already drawn. Service connections are
/// left out. A link the scope leaves out cuts the collector there (D73).
pub fn collectors(p: &Project, scope: &ExportScope) -> Result<Vec<Vec<String>>, RedesError> {
    let wanted = |l: &Link| {
        l.path.len() >= 2
            && scope.keeps_link(l)
            && !Family::SewerConnection.is(&l.family)
            && !Family::WaterConnection.is(&l.family)
    };
    let mut drawn: BTreeSet<String> = BTreeSet::new();
    let mut runs = Vec::new();
    for seed in p.links.iter().filter(|l| wanted(l)) {
        if drawn.contains(&seed.code) {
            continue;
        }
        let whole = collector_of(p, &seed.code)?;
        let free =
            |code: &String| !drawn.contains(code) && p.link_by_code(code).is_some_and(&wanted);
        let Some(at) = whole.iter().position(|c| *c == seed.code) else {
            continue;
        };
        let first = whole[..at]
            .iter()
            .rposition(|c| !free(c))
            .map_or(0, |i| i + 1);
        let last = whole[at..]
            .iter()
            .position(|c| !free(c))
            .map_or(whole.len(), |i| at + i);
        let run = whole[first..last].to_vec();
        drawn.extend(run.iter().cloned());
        runs.push(run);
    }
    Ok(runs)
}

/// The profiles as a DXF at `path`.
pub fn export_profiles_as(
    p: &Project,
    path: &Path,
    req: &ProfileExport,
) -> Result<ProfilesWritten, RedesError> {
    let (text, written) = profiles_text(p, req)?;
    write_output(path, text.as_bytes())?;
    Ok(written)
}

/// The profiles of `req.runs`, one beside the other from X = 0: the export without a file.
pub fn profiles_text(
    p: &Project,
    req: &ProfileExport,
) -> Result<(String, ProfilesWritten), RedesError> {
    if !req.scales.valid() {
        return Err(RedesError::new(
            ErrorCode::ArgInvalid,
            "las escalas del perfil deben ser números mayores que 0",
        ));
    }
    let h = req.scales.text_height();
    let mut sheet = Sheet::with_text(PROFILE_TEXT_STYLE, h);
    let mut x0 = title_column_width(h);
    let mut profiles = Vec::new();
    for run in req.runs {
        let perfil =
            desde_tramos(p, run, req.step_m).map_err(|e| RedesError::new(e.code, e.message))?;
        let frame = Frame::new(&perfil, x0, &req.scales);
        draw_profile(&mut sheet, p, &perfil, &frame, &req.scales);
        profiles.push(DrawnProfile {
            links: run.clone(),
            from: perfil
                .pozos
                .first()
                .map_or(String::new(), |z| z.codigo.clone()),
            to: perfil
                .pozos
                .last()
                .map_or(String::new(), |z| z.codigo.clone()),
            length_m: perfil.longitud_total,
            origin_x: x0,
            datum: frame.datum,
        });
        x0 += perfil.longitud_total + req.spacing_m.max(0.0) + title_column_width(h);
    }
    let written = ProfilesWritten {
        profiles,
        labels: sheet.labels,
        crowded_labels: sheet.crowded,
        layers: sheet.layer_names(),
    };
    Ok((sheet.document(), written))
}

/// The width of the column of row titles left of each table.
fn title_column_width(h: f64) -> f64 {
    14.0 * CHAR_WIDTH * h
}

/// Where one profile lies on the drawing: chainage `s` at X = `x0 + s`, elevation `z` at
/// Y = `z × exaggeration`, the grid from `datum` to `top` every `step`.
struct Frame {
    x0: f64,
    length: f64,
    exaggeration: f64,
    datum: f64,
    top: f64,
    step: f64,
    h: f64,
}

impl Frame {
    fn new(perfil: &Perfil, x0: f64, scales: &ProfileScales) -> Frame {
        let step = scales.grid_step();
        let heights: Vec<f64> = profile_heights(perfil)
            .into_iter()
            .filter(|z| z.is_finite())
            .collect();
        let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let highest = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let (datum, top) = if heights.is_empty() {
            (0.0, step)
        } else {
            (
                (lowest / step).floor() * step - step,
                (highest / step).ceil() * step + step,
            )
        };
        Frame {
            x0,
            length: perfil.longitud_total,
            exaggeration: scales.exaggeration(),
            datum,
            top,
            step,
            h: scales.text_height(),
        }
    }

    fn x(&self, chainage: f64) -> f64 {
        self.x0 + chainage
    }

    fn y(&self, z: f64) -> f64 {
        z * self.exaggeration
    }
}

/// Every height the profile draws: ground, rims, bottoms, inverts, crowns and axes.
fn profile_heights(perfil: &Perfil) -> Vec<f64> {
    let manholes = perfil
        .pozos
        .iter()
        .flat_map(|z| [z.terreno, z.tapa, z.solera]);
    let links = perfil.tramos.iter().flat_map(|t| {
        [
            t.solera_ini,
            t.solera_fin,
            t.clave_ini,
            t.clave_fin,
            t.eje_ini,
            t.eje_fin,
        ]
    });
    let ground = perfil.rasante.iter().map(|r| r.z);
    manholes.chain(links).chain(ground).flatten().collect()
}

fn draw_profile(
    sheet: &mut Sheet,
    p: &Project,
    perfil: &Perfil,
    frame: &Frame,
    scales: &ProfileScales,
) {
    draw_grid(sheet, perfil, frame);
    draw_ground(sheet, perfil, frame);
    for t in &perfil.tramos {
        draw_pipe(sheet, p, t, frame);
    }
    for z in &perfil.pozos {
        draw_manhole(sheet, p, z, frame);
    }
    draw_table(sheet, p, perfil, frame);
    draw_title(sheet, perfil, frame, scales);
}

/// A label written where it was asked, counted as crowded if it overlaps another.
fn label(sheet: &mut Sheet, layer: &str, at: [f64; 2], angle_deg: f64, content: String) {
    sheet.place(
        layer,
        vec![vec![LabelLine {
            at,
            angle_deg,
            content,
        }]],
        true,
    );
}

/// The width of a one-line text of height `h`.
fn text_width(content: &str, h: f64) -> f64 {
    content.chars().count() as f64 * CHAR_WIDTH * h
}

/// A horizontal line at every grid elevation, labelled on the left, and a vertical one at every
/// manhole.
fn draw_grid(sheet: &mut Sheet, perfil: &Perfil, frame: &Frame) {
    let layer = sheet.layer(PROFILE_GRID_LAYER, 9);
    let (left, right) = (frame.x(0.0), frame.x(frame.length));
    let lines = ((frame.top - frame.datum) / frame.step).round() as i64;
    for k in 0..=lines {
        let z = frame.datum + k as f64 * frame.step;
        let y = frame.y(z);
        sheet.polyline(&layer, [[left, y], [right, y]].into_iter(), false);
        let text = format!("{z:.2}");
        let at = [left - 0.5 * text_width(&text, frame.h) - frame.h, y];
        label(sheet, &layer, at, 0.0, text);
    }
    let (bottom, top) = (frame.y(frame.datum), frame.y(frame.top));
    for z in &perfil.pozos {
        let x = frame.x(z.abscisa);
        sheet.polyline(&layer, [[x, bottom], [x, top]].into_iter(), false);
    }
}

/// The ground line, broken where neither the manhole nor the TIN gives a height.
fn draw_ground(sheet: &mut Sheet, perfil: &Perfil, frame: &Frame) {
    let layer = sheet.layer(PROFILE_GROUND_LAYER, 34);
    for run in perfil.rasante.split(|r| r.z.is_none()) {
        if run.len() < 2 {
            continue;
        }
        let points: Vec<[f64; 2]> = run
            .iter()
            .filter_map(|r| r.z.map(|z| [frame.x(r.abscisa), frame.y(z)]))
            .collect();
        sheet.polyline(&layer, points.into_iter(), false);
    }
}

fn network_of_link(p: &Project, code: &str) -> Sistema {
    p.link_by_code(code)
        .map_or(Sistema::Comun, |l| sistema(&l.family, &l.ty, &l.attrs))
}

/// The pipe by its declared invert and crown or, for a pressure link, its declared axis; a line
/// whose two ends are not both known is not drawn.
fn draw_pipe(sheet: &mut Sheet, p: &Project, t: &TramoPerfil, frame: &Frame) {
    let sis = network_of_link(p, &t.codigo);
    let layer = sheet.layer(&format!("{}_PERFIL_TUBO", sis.sigla()), sis.color());
    let ends = [
        (t.solera_ini, t.solera_fin),
        (t.clave_ini, t.clave_fin),
        (t.eje_ini, t.eje_fin),
    ];
    for (a, b) in ends {
        if let (Some(a), Some(b)) = (a, b) {
            let points = [
                [frame.x(t.abscisa_ini), frame.y(a)],
                [frame.x(t.abscisa_fin), frame.y(b)],
            ];
            sheet.polyline(&layer, points.into_iter(), false);
        }
    }
}

/// The manhole from its rim to its bottom, as wide as its declared inner diameter (1 m, a sign,
/// without it); with only one of the two, a tick at it. Its code goes above.
fn draw_manhole(sheet: &mut Sheet, p: &Project, z: &PozoPerfil, frame: &Frame) {
    let node = p.node_by_code(&z.codigo);
    let sis = node.map_or(Sistema::Comun, |n| sistema(&n.family, &n.ty, &n.attrs));
    let width = node.and_then(diametro_pozo).unwrap_or(1.0);
    let layer = sheet.layer(&format!("{}_PERFIL_POZO", sis.sigla()), sis.color());
    let (l, r) = (
        frame.x(z.abscisa) - 0.5 * width,
        frame.x(z.abscisa) + 0.5 * width,
    );
    match (z.tapa, z.solera) {
        (Some(rim), Some(bottom)) => {
            let (t, b) = (frame.y(rim), frame.y(bottom));
            sheet.polyline(&layer, [[l, b], [r, b], [r, t], [l, t]].into_iter(), true);
        }
        (Some(only), None) | (None, Some(only)) => {
            let y = frame.y(only);
            sheet.polyline(&layer, [[l, y], [r, y]].into_iter(), false);
        }
        (None, None) => {}
    }
    if z.codigo.trim().is_empty() {
        return;
    }
    let above = [z.tapa, z.terreno, z.solera]
        .into_iter()
        .flatten()
        .fold(f64::NEG_INFINITY, f64::max);
    let base = if above.is_finite() {
        frame.y(above)
    } else {
        frame.y(frame.top)
    };
    let at = [
        frame.x(z.abscisa),
        base + frame.h + 0.5 * text_width(&z.codigo, frame.h),
    ];
    let labels = sheet.layer(
        &format!("{}_PERFIL_ROTULOS", sis.sigla()),
        sis.color_rotulo(),
    );
    label(sheet, &labels, at, 90.0, z.codigo.clone());
}

/// A row of the table: its title and its cells, at a manhole (written upright) or along a link.
struct Row {
    title: &'static str,
    cells: Vec<(f64, String)>,
    upright: bool,
}

/// A declared height as the table writes it, in metres to the millimetre (D65), or `—`.
fn height(z: Option<f64>) -> String {
    z.map_or(MISSING.to_string(), |z| format!("{z:.3}"))
}

/// A chainage as `k+mmm.mm`.
fn chainage(s: f64) -> String {
    let km = (s / 1000.0).floor();
    format!("{km:.0}+{:06.2}", s - km * 1000.0)
}

/// The table's rows: at each manhole its chainage, ground, rim, bottom and depth (and the pipe's
/// axis if a link declares one); along each link its code, DN, declared length and declared slope.
fn table_rows(p: &Project, perfil: &Perfil) -> Vec<Row> {
    let at_manholes = |title, value: &dyn Fn(&PozoPerfil) -> String| Row {
        title,
        cells: perfil.pozos.iter().map(|z| (z.abscisa, value(z))).collect(),
        upright: true,
    };
    let mut rows = vec![
        at_manholes("Abscisa", &|z| chainage(z.abscisa)),
        at_manholes("Cota terreno", &|z| height(z.terreno)),
        at_manholes("Cota tapa", &|z| height(z.tapa)),
        at_manholes("Cota solera", &|z| height(z.solera)),
        at_manholes("Profundidad", &|z| height(z.profundidad)),
    ];
    if perfil
        .tramos
        .iter()
        .any(|t| t.eje_ini.is_some() || t.eje_fin.is_some())
    {
        rows.push(axis_row(perfil));
    }
    rows.extend(link_rows(p, perfil));
    rows
}

/// The declared axis at each manhole: of the link leaving it, or at the last one of the link
/// arriving.
fn axis_row(perfil: &Perfil) -> Row {
    let n = perfil.tramos.len();
    let cells = perfil
        .pozos
        .iter()
        .enumerate()
        .map(|(i, z)| {
            let axis = if i < n {
                perfil.tramos[i].eje_ini
            } else {
                perfil.tramos.get(n.wrapping_sub(1)).and_then(|t| t.eje_fin)
            };
            (z.abscisa, height(axis))
        })
        .collect();
    Row {
        title: "Cota eje",
        cells,
        upright: true,
    }
}

fn link_rows(p: &Project, perfil: &Perfil) -> Vec<Row> {
    let along = |title, value: &dyn Fn(&TramoPerfil) -> String| Row {
        title,
        cells: perfil
            .tramos
            .iter()
            .map(|t| (0.5 * (t.abscisa_ini + t.abscisa_fin), value(t)))
            .collect(),
        upright: false,
    };
    let declared = |t: &TramoPerfil, read: &dyn Fn(&Link) -> Option<String>| {
        p.link_by_code(&t.codigo)
            .and_then(read)
            .unwrap_or_else(|| MISSING.to_string())
    };
    vec![
        along("Tramo", &|t| t.codigo.clone()),
        along("DN", &|t| {
            t.dn_mm.map_or(MISSING.into(), |d| format!("DN{d}"))
        }),
        along("Longitud", &|t| declared(t, &declared_length_text)),
        along("Pendiente", &|t| declared(t, &declared_slope_value)),
    ]
}

/// The link's declared length with its unit ([`Link::declared_length`]); the profile's length
/// in plan is never written here.
fn declared_length_text(link: &Link) -> Option<String> {
    link.declared_length()
        .filter(|(v, _)| v.is_finite())
        .map(|(v, unit)| format!("{v:.2} {unit}").trim_end().to_string())
}

/// The height of a row: an upright cell is as tall as its longest text, a row along the links
/// fits one line.
fn row_height(row: &Row, h: f64) -> f64 {
    if !row.upright {
        return 2.5 * h;
    }
    let longest = row
        .cells
        .iter()
        .map(|(_, text)| text.chars().count())
        .max()
        .unwrap_or(0)
        .max(4);
    text_width(&"0".repeat(longest), h) + 1.5 * h
}

/// The table under the grid: a row per datum, the title on the left and each value under its
/// manhole or the middle of its link.
fn draw_table(sheet: &mut Sheet, p: &Project, perfil: &Perfil, frame: &Frame) {
    let layer = sheet.layer(PROFILE_TABLE_LAYER, 7);
    let (left, start, right) = (
        frame.x(0.0) - title_column_width(frame.h),
        frame.x(0.0),
        frame.x(frame.length),
    );
    let mut y = frame.y(frame.datum);
    sheet.polyline(&layer, [[left, y], [right, y]].into_iter(), false);
    let top = y;
    for row in table_rows(p, perfil) {
        let height = row_height(&row, frame.h);
        let middle = y - 0.5 * height;
        label(
            sheet,
            &layer,
            [0.5 * (left + start), middle],
            0.0,
            row.title.to_string(),
        );
        let angle = if row.upright { 90.0 } else { 0.0 };
        for (s, text) in row.cells {
            label(sheet, &layer, [frame.x(s), middle], angle, text);
        }
        y -= height;
        sheet.polyline(&layer, [[left, y], [right, y]].into_iter(), false);
    }
    for x in [left, start, right] {
        sheet.polyline(&layer, [[x, top], [x, y]].into_iter(), false);
    }
}

/// The title over the profile: which collector, and the scales it is drawn at.
fn draw_title(sheet: &mut Sheet, perfil: &Perfil, frame: &Frame, scales: &ProfileScales) {
    let layer = sheet.layer(PROFILE_TITLE_LAYER, 7);
    let (from, to) = (
        perfil.pozos.first().map_or("", |z| z.codigo.as_str()),
        perfil.pozos.last().map_or("", |z| z.codigo.as_str()),
    );
    let (first, last) = (
        perfil.tramos.first().map_or("", |t| t.codigo.as_str()),
        perfil.tramos.last().map_or("", |t| t.codigo.as_str()),
    );
    let name = format!("PERFIL LONGITUDINAL {from} – {to} (TRAMOS {first} A {last})");
    let scale = format!(
        "ESCALA H 1:{} V 1:{} (EXAGERACIÓN VERTICAL ×{})",
        number(scales.horizontal),
        number(scales.vertical),
        number(scales.exaggeration())
    );
    let x = frame.x(0.5 * frame.length);
    let y = frame.y(frame.top) + 2.0 * frame.h;
    label(sheet, &layer, [x, y + 2.0 * frame.h], 0.0, name);
    label(sheet, &layer, [x, y], 0.0, scale);
    sheet.extend(x, y + 3.0 * frame.h);
}

/// A scale as it is written: whole without decimals.
fn number(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{v:.0}")
    } else {
        format!("{v:.2}")
    }
}

#[cfg(test)]
mod tests;
