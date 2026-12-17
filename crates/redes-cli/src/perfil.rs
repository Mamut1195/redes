//! `redes perfil`: perfil longitudinal de un colector en SVG y JSON (F13-02).
//!
//! El cálculo está en `redes_core::perfil`; aquí solo se elige el recorrido, se dibuja y se
//! empaqueta en el sobre. Lo que falta en el archivo se rotula `—` y se deja en hueco.

use std::fmt::Write as _;
use std::path::PathBuf;

use redes_core::api::perfil::{Perfil, PerfilError};
use redes_core::api::{self, Diagnostic, Envelope, ErrorCode, Project, Severity};
use serde_json::json;

#[derive(clap::Args)]
pub struct PerfilArgs {
    /// Pozo de inicio (se sigue el sentido declarado de los tramos).
    #[arg(long, requires = "hasta", conflicts_with = "tramos")]
    pub desde: Option<String>,
    /// Pozo de fin.
    #[arg(long, requires = "desde")]
    pub hasta: Option<String>,
    /// Tramos consecutivos, separados por comas (`T1,T2,T3`).
    #[arg(long, value_delimiter = ',')]
    pub tramos: Vec<String>,
    /// Código de un tramo o de un pozo: se dibuja el colector que contiene el tramo, o el del
    /// primer tramo del pozo, de la cabecera a la descarga, como la tira de perfil de la app.
    #[arg(long)]
    pub colector: Option<String>,
    /// SVG de salida.
    #[arg(long)]
    pub salida: Option<PathBuf>,
    /// Exageración vertical respecto a la horizontal.
    #[arg(long, default_value_t = 10.0)]
    pub exageracion: f64,
    /// Separación (m) del muestreo del terreno entre pozos; 0 = solo los pozos.
    #[arg(long, default_value_t = 10.0)]
    pub paso: f64,
}

const ONE_WAY_HINT: &str = "Elija una sola forma: `--colector X` (un tramo o un pozo), `--tramos T1,T2` (consecutivos) o `--desde P1 --hasta P9`.";

fn falla(e: PerfilError) -> Envelope {
    Envelope::fail(
        "perfil",
        vec![Diagnostic::new(e.code.as_str(), Severity::Error, e.message).hint(ONE_WAY_HINT)],
    )
}

/// The run `a` asks for: the collector through a code, consecutive links, or the path between two
/// manholes; more than one of them is refused.
fn asked_run(p: &Project, a: &PerfilArgs) -> Result<Perfil, PerfilError> {
    let by_ends = a.desde.is_some() || a.hasta.is_some();
    match (&a.colector, &a.desde, &a.hasta, a.tramos.is_empty()) {
        (Some(_), ..) if by_ends || !a.tramos.is_empty() => Err(PerfilError {
            code: ErrorCode::ArgInvalid,
            message: "--colector no va con --tramos ni con --desde/--hasta".into(),
        }),
        (Some(code), ..) => api::perfil::collector_through(p, code)
            .and_then(|run| api::perfil::desde_tramos(p, &run, a.paso)),
        (None, Some(d), Some(h), true) => api::perfil::desde_pozos(p, d, h, a.paso),
        (None, None, None, false) => api::perfil::desde_tramos(p, &a.tramos, a.paso),
        _ => Err(PerfilError {
            code: ErrorCode::ArgMissing,
            message: "indique `--colector X`, `--desde P1 --hasta P9` o `--tramos T1,T2` (una de las tres formas)"
                .into(),
        }),
    }
}

pub fn ejecutar(p: &Project, a: &PerfilArgs, dry: bool) -> Envelope {
    if !(a.exageracion.is_finite() && a.exageracion > 0.0) {
        return falla(PerfilError {
            code: ErrorCode::ArgMissing,
            message: "--exageracion debe ser un número mayor que 0".into(),
        });
    }
    let pf = match asked_run(p, a) {
        Ok(pf) => pf,
        Err(e) => return falla(e),
    };
    let (svg, efectiva) = render(&pf, a.exageracion);
    let mut env = Envelope::ok("perfil");
    let mut escrito = None;
    if let Some(salida) = &a.salida {
        if dry {
            escrito = Some(false);
        } else {
            if let Some(dir) = salida.parent()
                && !dir.as_os_str().is_empty()
            {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(e) = std::fs::write(salida, svg) {
                return Envelope::fail(
                    "perfil",
                    vec![Diagnostic::new(
                        "E_IO_PERMISSION",
                        Severity::Error,
                        format!("no se pudo escribir {}: {e}", salida.display()),
                    )],
                );
            }
            env = env.with_artifact("perfil", &salida.display().to_string());
            escrito = Some(true);
        }
    }
    env.with_data(json!({
        "perfil": redondea(serde_json::to_value(&pf).unwrap_or_default()),
        "exageracion_pedida": a.exageracion,
        "exageracion_efectiva": (efectiva * 100.0).round() / 100.0,
        "salida": a.salida.as_ref().map(|s| s.display().to_string()),
        "escrito": escrito,
        "superficie_referencia": p.reference_surface_name(),
    }))
    .with_diagnostics(
        crate::superficie::no_reference_warning(p)
            .into_iter()
            .collect(),
    )
}

/// Redondea los números del JSON a 4 decimales (ruido de coma flotante fuera).
fn redondea(v: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::Number(n) if n.is_f64() => {
            json!((n.as_f64().unwrap_or(0.0) * 1e4).round() / 1e4)
        }
        Value::Array(a) => Value::Array(a.into_iter().map(redondea).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, redondea(v))).collect()),
        o => o,
    }
}

// ---------------------------------------------------------------------------------------------
// SVG

/// One dashed line per surface other than the reference (F21-07), broken where it has no height,
/// and a legend over the plot's right corner naming the ground line and each surface.
fn surface_lines(
    s: &mut String,
    pf: &Perfil,
    x: &dyn Fn(f64) -> f64,
    y: &dyn Fn(f64) -> f64,
    right: f64,
) {
    if pf.superficies.is_empty() {
        return;
    }
    for (k, line) in pf.superficies.iter().enumerate() {
        let colour = redes_core::api::perfil::surface_colour_hex(k);
        for run in line.points.split(|q| q.z.is_none()) {
            if run.len() < 2 {
                continue;
            }
            let pts: Vec<String> = run
                .iter()
                .filter_map(|q| q.z.map(|z| format!("{:.1},{:.1}", x(q.chainage), y(z))))
                .collect();
            let _ = writeln!(
                s,
                "<polyline points=\"{}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"1.6\" stroke-dasharray=\"7 3\"/>",
                pts.join(" ")
            );
        }
    }
    let entries = std::iter::once(("Rasante (referencia)".to_string(), "#8a6232".to_string()))
        .chain(pf.superficies.iter().enumerate().map(|(k, l)| {
            (
                l.name.clone(),
                redes_core::api::perfil::surface_colour_hex(k),
            )
        }));
    for (k, (name, colour)) in entries.enumerate() {
        let yy = 18.0 + 14.0 * k as f64;
        let _ = writeln!(
            s,
            "<line x1=\"{:.1}\" y1=\"{yy:.1}\" x2=\"{:.1}\" y2=\"{yy:.1}\" stroke=\"{colour}\" stroke-width=\"2\"{}/><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" fill=\"#333\">{}</text>",
            right - 28.0,
            right,
            if k == 0 {
                ""
            } else {
                " stroke-dasharray=\"7 3\""
            },
            right - 34.0,
            yy + 4.0,
            xml_text(&name)
        );
    }
}

/// A declared axis or crown, as a labelled line: the band between invert and crown would need a
/// conversion the source did not give (D27).
fn declared_line(s: &mut String, x0: f64, x1: f64, y0: f64, y1: f64, reference: &str) {
    let _ = writeln!(
        s,
        "<line x1=\"{x0:.1}\" y1=\"{y0:.1}\" x2=\"{x1:.1}\" y2=\"{y1:.1}\" stroke=\"#1f4e79\" stroke-width=\"1.5\"/><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#1f4e79\" font-size=\"9\">{reference}</text>",
        (x0 + x1) / 2.0,
        (y0 + y1) / 2.0 - 4.0
    );
}

fn xml_text(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn num(v: Option<f64>, d: usize) -> String {
    v.map_or("—".to_string(), |v| fmt(v, d))
}

fn fmt(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

fn paso_nice(min: f64) -> f64 {
    let mut m = 1e-3;
    loop {
        for k in [1.0, 2.0, 5.0] {
            if m * k >= min {
                return m * k;
            }
        }
        m *= 10.0;
    }
}

/// Left margin of the drawing (room for the table's row names).
const ML: f64 = 140.0;
const MR: f64 = 56.0;
const MT: f64 = 56.0;
/// Width of the drawing.
const W: f64 = 1200.0;
const ROWS_PER_MANHOLE: usize = 6;
const ROWS_PER_LINK: usize = 4;

/// Dibuja el perfil. Devuelve el SVG y la exageración vertical efectiva.
pub fn render(pf: &Perfil, exageracion: f64) -> (String, f64) {
    let sheet = Sheet::of(pf, exageracion);
    let mut s = String::with_capacity(64 * 1024);
    sheet.title(&mut s, pf);
    sheet.grid(&mut s);
    sheet.ground_line(&mut s, pf);
    surface_lines(&mut s, pf, &|v| sheet.x(v), &|z| sheet.y(z), ML + W);
    sheet.pipes(&mut s, pf);
    sheet.manholes(&mut s, pf);
    let table = Table {
        sheet: &sheet,
        y0: MT + sheet.alto + 24.0,
    };
    table.manhole_rows(&mut s, pf);
    table.link_rows(&mut s, pf);
    table.footer(&mut s);
    s.push_str("</svg>\n");
    (s, sheet.efectiva)
}

/// The scales and extent of the drawing.
struct Sheet {
    largo: f64,
    sx: f64,
    sy: f64,
    /// Grid step in elevation.
    gz: f64,
    zlo: f64,
    zhi: f64,
    /// Height of the drawing.
    alto: f64,
    efectiva: f64,
    /// The table's text turns when the manholes are too close for it.
    gira: bool,
    /// Height of a table row.
    rh: f64,
}

impl Sheet {
    fn of(pf: &Perfil, exageracion: f64) -> Sheet {
        let largo = pf.longitud_total.max(1.0);
        let sx = W / largo;
        let mut sy = sx * exageracion;
        let (zmin, zmax) = vertical_range(pf);
        let mut rango = (zmax - zmin).max(0.5);
        if rango * sy > 900.0 {
            sy = 900.0 / rango;
        }
        if rango * sy < 220.0 {
            rango = 220.0 / sy;
        }
        let gz = paso_nice(30.0 / sy);
        let zlo = (zmin / gz).floor() * gz;
        let zhi = (zmax.max(zlo + rango) / gz).ceil() * gz;
        let hueco_min = pf
            .pozos
            .windows(2)
            .map(|w| (w[1].abscisa - w[0].abscisa) * sx)
            .fold(f64::MAX, f64::min);
        let gira = hueco_min < 62.0;
        Sheet {
            largo,
            sx,
            sy,
            gz,
            zlo,
            zhi,
            alto: (zhi - zlo) * sy,
            efectiva: sy / sx,
            gira,
            rh: if gira { 54.0 } else { 18.0 },
        }
    }

    fn x(&self, s: f64) -> f64 {
        ML + s * self.sx
    }

    fn y(&self, z: f64) -> f64 {
        MT + (self.zhi - z) * self.sy
    }

    /// The SVG header, the title and the scale line.
    fn title(&self, s: &mut String, pf: &Perfil) {
        let tabla = self.rh * (ROWS_PER_MANHOLE + ROWS_PER_LINK) as f64 + 14.0;
        let ancho = ML + W + MR;
        let total = MT + self.alto + 24.0 + tabla + 16.0;
        let _ = writeln!(
            s,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{ancho:.0}\" height=\"{total:.0}\" viewBox=\"0 0 {ancho:.0} {total:.0}\" font-family=\"Arial, Helvetica, sans-serif\" font-size=\"11\">"
        );
        s.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n");
        let primero = pf.pozos.first().map_or("?", |p| p.codigo.as_str());
        let ultimo = pf.pozos.last().map_or("?", |p| p.codigo.as_str());
        let _ = writeln!(
            s,
            "<text x=\"{ML}\" y=\"24\" font-size=\"15\" font-weight=\"bold\" fill=\"#111\">Perfil longitudinal {primero} → {ultimo}</text>"
        );
        let _ = writeln!(
            s,
            "<text x=\"{ML}\" y=\"42\" fill=\"#444\">{} tramos · L = {} m · escala vertical exagerada ×{} (horizontal 1 : {:.0})</text>",
            pf.tramos.len(),
            fmt(pf.longitud_total, 1),
            fmt(self.efectiva, 1),
            1000.0 / (self.sx * 0.2646)
        );
    }

    /// Grid and axes.
    fn grid(&self, s: &mut String) {
        let alto = self.alto;
        let mut z = self.zlo;
        while z <= self.zhi + 1e-9 {
            let yy = self.y(z);
            let _ = writeln!(
                s,
                "<line x1=\"{ML}\" y1=\"{yy:.1}\" x2=\"{:.1}\" y2=\"{yy:.1}\" stroke=\"#d9d9d9\" stroke-width=\"0.7\"/><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" fill=\"#555\">{}</text>",
                ML + W,
                ML - 6.0,
                yy + 4.0,
                fmt(z, if self.gz < 1.0 { 1 } else { 0 })
            );
            z += self.gz;
        }
        let gx = paso_nice(70.0 / self.sx);
        let mut sa = 0.0;
        while sa <= self.largo + 1e-9 {
            let xx = self.x(sa);
            let _ = writeln!(
                s,
                "<line x1=\"{xx:.1}\" y1=\"{MT}\" x2=\"{xx:.1}\" y2=\"{:.1}\" stroke=\"#e6e6e6\" stroke-width=\"0.7\"/><text x=\"{xx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#555\">{}</text>",
                MT + alto,
                MT + alto + 14.0,
                fmt(sa, 0)
            );
            sa += gx;
        }
        let _ = writeln!(
            s,
            "<rect x=\"{ML}\" y=\"{MT}\" width=\"{W}\" height=\"{alto:.1}\" fill=\"none\" stroke=\"#888\"/>"
        );
        let _ = writeln!(
            s,
            "<text x=\"14\" y=\"{:.1}\" transform=\"rotate(-90 14 {:.1})\" text-anchor=\"middle\" fill=\"#555\">Cota (m s. n. m.)</text>",
            MT + alto / 2.0,
            MT + alto / 2.0
        );
    }

    /// The ground line: continuous runs of points with a value; a gap breaks the line.
    fn ground_line(&self, s: &mut String, pf: &Perfil) {
        let mut serie: Vec<(f64, f64)> = Vec::new();
        for r in &pf.rasante {
            match r.z {
                Some(z) => serie.push((r.abscisa, z)),
                None => self.close_ground_run(&mut serie, s),
            }
        }
        self.close_ground_run(&mut serie, s);
    }

    fn close_ground_run(&self, serie: &mut Vec<(f64, f64)>, s: &mut String) {
        if serie.len() >= 2 {
            let pts: String = serie
                .iter()
                .map(|(a, b)| format!("{:.1},{:.1}", self.x(*a), self.y(*b)))
                .collect::<Vec<_>>()
                .join(" ");
            let _ = writeln!(
                s,
                "<polygon points=\"{pts} {:.1},{:.1} {:.1},{:.1}\" fill=\"#f1e8d8\" stroke=\"none\"/>",
                self.x(serie[serie.len() - 1].0),
                MT + self.alto,
                self.x(serie[0].0),
                MT + self.alto
            );
            let _ = writeln!(
                s,
                "<polyline points=\"{pts}\" fill=\"none\" stroke=\"#8a6232\" stroke-width=\"1.6\"/>"
            );
        }
        serie.clear();
    }

    fn pipes(&self, s: &mut String, pf: &Perfil) {
        for t in &pf.tramos {
            self.pipe(s, t);
        }
    }

    fn pipe(&self, s: &mut String, t: &redes_core::api::perfil::TramoPerfil) {
        let (x0, x1) = (self.x(t.abscisa_ini), self.x(t.abscisa_fin));
        let y = |z: f64| self.y(z);
        if let (Some(a), Some(b)) = (t.eje_ini, t.eje_fin) {
            declared_line(s, x0, x1, y(a), y(b), "eje");
            return;
        }
        match (t.solera_ini, t.solera_fin, t.clave_ini, t.clave_fin) {
            (Some(a), Some(b), Some(c), Some(d)) => {
                let _ = writeln!(
                    s,
                    "<polygon points=\"{x0:.1},{:.1} {x1:.1},{:.1} {x1:.1},{:.1} {x0:.1},{:.1}\" fill=\"#8fbbe3\" stroke=\"#1f4e79\" stroke-width=\"1\"/>",
                    y(a),
                    y(b),
                    y(d),
                    y(c)
                );
            }
            (Some(a), Some(b), _, _) => {
                let _ = writeln!(
                    s,
                    "<line x1=\"{x0:.1}\" y1=\"{:.1}\" x2=\"{x1:.1}\" y2=\"{:.1}\" stroke=\"#1f4e79\" stroke-width=\"1.5\" stroke-dasharray=\"5 3\"/>",
                    y(a),
                    y(b)
                );
            }
            // A declared axis or crown is drawn as its line, never as a pipe band (D27).
            (None, None, Some(a), Some(b)) => declared_line(s, x0, x1, y(a), y(b), "clave"),
            _ => {
                let alto = self.alto;
                let _ = writeln!(
                    s,
                    "<rect x=\"{x0:.1}\" y=\"{MT}\" width=\"{:.1}\" height=\"{alto:.1}\" fill=\"#fbe9e7\" fill-opacity=\"0.6\" stroke=\"#c0392b\" stroke-dasharray=\"4 3\" stroke-width=\"0.8\"/><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#c0392b\" font-size=\"10\">sin cota de solera</text>",
                    (x1 - x0).max(1.0),
                    (x0 + x1) / 2.0,
                    MT + 14.0
                );
            }
        }
    }

    /// Manholes: from the ground or the rim down to the invert, only when both are given.
    fn manholes(&self, s: &mut String, pf: &Perfil) {
        for pz in &pf.pozos {
            let xx = self.x(pz.abscisa);
            let _ = writeln!(
                s,
                "<line x1=\"{xx:.1}\" y1=\"{MT}\" x2=\"{xx:.1}\" y2=\"{:.1}\" stroke=\"#bbb\" stroke-dasharray=\"2 3\" stroke-width=\"0.6\"/>",
                MT + self.alto
            );
            if let (Some(arriba), Some(sol)) = (pz.tapa.or(pz.terreno), pz.solera) {
                let _ = writeln!(
                    s,
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"8\" height=\"{:.1}\" fill=\"#e4e4e4\" stroke=\"#444\" stroke-width=\"1\"/>",
                    xx - 4.0,
                    self.y(arriba),
                    (self.y(sol) - self.y(arriba)).max(0.5)
                );
            }
        }
    }
}

/// The elevations the drawing must hold, with 0.3 m of margin; 0–10 m without any.
fn vertical_range(pf: &Perfil) -> (f64, f64) {
    let mut zs: Vec<f64> = pf.rasante.iter().filter_map(|r| r.z).collect();
    for line in &pf.superficies {
        zs.extend(line.points.iter().filter_map(|q| q.z));
    }
    for z in &pf.pozos {
        zs.extend([z.terreno, z.tapa, z.solera].into_iter().flatten());
    }
    for t in &pf.tramos {
        zs.extend(
            [
                t.solera_ini,
                t.solera_fin,
                t.clave_ini,
                t.clave_fin,
                t.eje_ini,
                t.eje_fin,
            ]
            .into_iter()
            .flatten(),
        );
    }
    let (zmin, zmax) = zs
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(*z), b.max(*z)));
    if zs.is_empty() {
        (0.0, 10.0)
    } else {
        (zmin - 0.3, zmax + 0.3)
    }
}

/// The table of manholes and links under the drawing.
struct Table<'a> {
    sheet: &'a Sheet,
    y0: f64,
}

impl Table<'_> {
    fn row_name(&self, s: &mut String, k: usize, txt: &str) {
        let rh = self.sheet.rh;
        let yy = self.y0 + rh * k as f64;
        let _ = writeln!(
            s,
            "<line x1=\"{:.1}\" y1=\"{yy:.1}\" x2=\"{:.1}\" y2=\"{yy:.1}\" stroke=\"#ccc\" stroke-width=\"0.6\"/><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-weight=\"bold\" fill=\"#333\">{txt}</text>",
            10.0,
            ML + W,
            ML - 36.0,
            yy + rh / 2.0 + 4.0
        );
    }

    fn cell(&self, s: &mut String, k: usize, xx: f64, txt: &str, color: &str) {
        let rh = self.sheet.rh;
        let yy = self.y0 + rh * k as f64;
        if self.sheet.gira {
            let (cx, cy) = (xx + 4.0, yy + rh - 4.0);
            let _ = writeln!(
                s,
                "<text x=\"{cx:.1}\" y=\"{cy:.1}\" transform=\"rotate(-90 {cx:.1} {cy:.1})\" fill=\"{color}\">{txt}</text>"
            );
        } else {
            let _ = writeln!(
                s,
                "<text x=\"{xx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"{color}\">{txt}</text>",
                yy + rh / 2.0 + 4.0
            );
        }
    }

    fn manhole_rows(&self, s: &mut String, pf: &Perfil) {
        let filas: [(
            &str,
            Box<dyn Fn(&redes_core::api::perfil::PozoPerfil) -> String>,
        ); ROWS_PER_MANHOLE] = [
            ("Pozo", Box::new(|p| p.codigo.clone())),
            ("Abscisa (m)", Box::new(|p| fmt(p.abscisa, 1))),
            ("Terreno", Box::new(|p| num(p.terreno, 2))),
            ("Tapa", Box::new(|p| num(p.tapa, 2))),
            ("Solera", Box::new(|p| num(p.solera, 2))),
            ("Prof. (m)", Box::new(|p| num(p.profundidad, 2))),
        ];
        for (k, (nombre, f)) in filas.iter().enumerate() {
            self.row_name(s, k, nombre);
            for pz in &pf.pozos {
                let t = f(pz);
                self.cell(s, k, self.sheet.x(pz.abscisa), &t, missing_colour(&t));
            }
        }
    }

    fn link_rows(&self, s: &mut String, pf: &Perfil) {
        let tramo_rows: [(
            &str,
            Box<dyn Fn(&redes_core::api::perfil::TramoPerfil) -> String>,
        ); ROWS_PER_LINK] = [
            ("Tramo", Box::new(|t| t.codigo.clone())),
            (
                "DN (mm)",
                Box::new(|t| t.dn_mm.map_or("—".into(), |d| d.to_string())),
            ),
            ("L (m)", Box::new(|t| fmt(t.longitud, 1))),
            (
                "S (%)",
                Box::new(|t| num(t.pendiente.map(|v| v * 100.0), 2)),
            ),
        ];
        for (k, (nombre, f)) in tramo_rows.iter().enumerate() {
            let row = ROWS_PER_MANHOLE + k;
            self.row_name(s, row, nombre);
            for t in &pf.tramos {
                self.link_cell(s, row, t, &f(t));
            }
        }
    }

    fn link_cell(
        &self,
        s: &mut String,
        row: usize,
        t: &redes_core::api::perfil::TramoPerfil,
        txt: &str,
    ) {
        let sheet = self.sheet;
        let color = missing_colour(txt);
        let mid = sheet.x((t.abscisa_ini + t.abscisa_fin) / 2.0);
        let ancho_t = (t.abscisa_fin - t.abscisa_ini) * sheet.sx;
        if ancho_t < 62.0 && !sheet.gira {
            // Sin espacio horizontal: se gira solo esta celda.
            let (cx, cy) = (mid + 4.0, self.y0 + sheet.rh * row as f64 + sheet.rh - 4.0);
            let _ = writeln!(
                s,
                "<text x=\"{cx:.1}\" y=\"{cy:.1}\" transform=\"rotate(-90 {cx:.1} {cy:.1})\" fill=\"{color}\">{txt}</text>"
            );
        } else {
            self.cell(s, row, mid, txt, color);
        }
    }

    fn footer(&self, s: &mut String) {
        let yf = self.y0 + self.sheet.rh * (ROWS_PER_MANHOLE + ROWS_PER_LINK) as f64;
        let _ = writeln!(
            s,
            "<line x1=\"10\" y1=\"{yf:.1}\" x2=\"{:.1}\" y2=\"{yf:.1}\" stroke=\"#ccc\" stroke-width=\"0.6\"/>",
            ML + W
        );
        let _ = writeln!(
            s,
            "<text x=\"{ML}\" y=\"{:.1}\" fill=\"#666\" font-size=\"10\">Clave = solera + diámetro interior. S = pendiente de solera en el sentido del flujo. — = el archivo no trae el dato (no se interpola).</text>",
            yf + 14.0
        );
    }
}

/// A missing value (`—`) is written in red.
fn missing_colour(txt: &str) -> &'static str {
    if txt == "—" { "#c0392b" } else { "#111" }
}
