//! The review's project actions from the window (F18-02): approve the project, write the record
//! (`acta`), reimport a delivery and export, each with the same core function, the same `E_*` codes
//! and the same journal entry as its CLI command. Reopening an object is in the inspector, beside
//! approve and observe.
//!
//! Where a file goes is asked with the system's dialog, opened in the project's folder with a
//! name by default; without a dialog the file goes beside the project under that name, and the
//! notice says where (D78).

use crate::look::pal;
use std::path::{Path, PathBuf};

use redes_core::api::acta::{Acta, ActaFormat};
use redes_core::api::exportar::{DxfExport, ExportScope, GeojsonExport, OpcionesGltf, PlanExport};
use redes_core::api::reimportar::Formato;
use redes_core::api::{self, Comando, ErrorCode, InformeImportacion, RedesError};
use rune::tok::type_;
use rune::{El, FileDialogOptions, FileDialogResult, Tx, col, el, row, text};

use crate::{State, chip};

/// What the window writes from the project, each one as a CLI command does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// `redes acta --salida x.html`.
    ActaHtml,
    /// `redes acta --salida x.csv`.
    ActaCsv,
    /// `redes exportar dxf`.
    Dxf,
    /// `redes exportar geojson`.
    Geojson,
    /// `redes exportar gltf`.
    Gltf,
    /// `redes cantidades --csv`.
    QuantitiesCsv,
    /// `redes exportar planta`.
    Plan,
    /// `redes exportar perfiles --todos`.
    Profiles,
}

impl Output {
    pub const EXPORTS: [Output; 6] = [
        Output::Dxf,
        Output::Geojson,
        Output::Gltf,
        Output::QuantitiesCsv,
        Output::Plan,
        Output::Profiles,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Output::ActaHtml => "Acta HTML",
            Output::ActaCsv => "Acta CSV",
            Output::Dxf => "DXF",
            Output::Geojson => "GeoJSON",
            Output::Gltf => "glTF",
            Output::QuantitiesCsv => "Cantidades CSV",
            Output::Plan => "Planta DXF",
            Output::Profiles => "Perfiles DXF",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Output::ActaHtml => "btn-acta-html",
            Output::ActaCsv => "btn-acta-csv",
            Output::Dxf => "btn-exportar-dxf",
            Output::Geojson => "btn-exportar-geojson",
            Output::Gltf => "btn-exportar-gltf",
            Output::QuantitiesCsv => "btn-exportar-cantidades",
            Output::Plan => "btn-exportar-planta",
            Output::Profiles => "btn-exportar-perfiles",
        }
    }

    /// What follows the project's name in the file name by default.
    pub fn suffix(self) -> &'static str {
        match self {
            Output::ActaHtml => ".acta.html",
            Output::ActaCsv => ".acta.csv",
            Output::Dxf => ".dxf",
            Output::Geojson => ".geojson",
            Output::Gltf => ".glb",
            Output::QuantitiesCsv => ".cantidades.csv",
            Output::Plan => ".planta.dxf",
            Output::Profiles => ".perfiles.dxf",
        }
    }

    fn filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Output::ActaHtml => ("HTML", &["html"]),
            Output::ActaCsv | Output::QuantitiesCsv => ("CSV", &["csv"]),
            Output::Dxf | Output::Plan | Output::Profiles => ("DXF", &["dxf"]),
            Output::Geojson => ("GeoJSON", &["geojson", "json"]),
            Output::Gltf => ("glTF binario", &["glb"]),
        }
    }

    fn acta_format(self) -> Option<ActaFormat> {
        match self {
            Output::ActaHtml => Some(ActaFormat::Html),
            Output::ActaCsv => Some(ActaFormat::Csv),
            _ => None,
        }
    }
}

/// What the last action left to show in the «Proyecto» section.
#[derive(Clone, Debug)]
pub enum Outcome {
    /// The record written, with what it counts.
    Acta {
        acta: Box<Acta>,
        path: PathBuf,
        format: ActaFormat,
    },
    Done(String),
    Refused(String),
}

/// The actions' state: the last outcome and a reimport refused for its removals, to retry.
#[derive(Clone, Debug, Default)]
pub struct Actions {
    pub outcome: Option<Outcome>,
    pub refused_reimport: Option<PathBuf>,
}

/// An error as the window tells it: its `E_*` code and its message, as the CLI's envelope.
pub fn error_text(e: &RedesError) -> String {
    format!("{}: {}", e.code().as_str(), e.message())
}

impl State {
    fn project_folder(&self) -> Option<PathBuf> {
        self.path
            .as_ref()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
    }

    fn project_stem(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| self.project.name.clone())
    }

    /// Beside the project, under the name by default; `None` for a project without a file.
    pub(crate) fn default_output_path(&self, output: Output) -> Option<PathBuf> {
        let folder = self.project_folder()?;
        Some(folder.join(format!("{}{}", self.project_stem(), output.suffix())))
    }

    /// Asks where to write `output` and writes it there once answered.
    pub(crate) fn ask_where(&mut self, output: Output, tx: &mut Tx) {
        let (name, extensions) = output.filter();
        let options = FileDialogOptions {
            title: format!("Guardar {}", output.label()),
            directory: self.project_folder(),
            file_name: Some(format!("{}{}", self.project_stem(), output.suffix())),
            filters: Vec::new(),
        }
        .filter(name, extensions);
        tx.save_file(options, move |s: &mut State, answer, _tx: &mut Tx| {
            s.write_answered(output, answer)
        });
    }

    /// The dialog's answer: the path chosen, a cancel, or no dialog (beside the project).
    pub(crate) fn write_answered(&mut self, output: Output, answer: FileDialogResult) {
        match answer {
            Ok(Some(path)) => self.write_output(output, &path),
            Ok(None) => self.aviso = Some(format!("{}: cancelado", output.label())),
            Err(why) => match self.default_output_path(output) {
                Some(path) => {
                    self.write_output(output, &path);
                    if let Some(notice) = &mut self.aviso {
                        notice.push_str(&format!(" (sin diálogo de archivos: {why})"));
                    }
                }
                None => self.refuse(format!(
                    "{}: el proyecto no tiene archivo y no hay diálogo para elegir dónde ({why})",
                    output.label()
                )),
            },
        }
    }

    /// Writes `output` at `path` with the CLI command's core function; exporting changes nothing.
    pub(crate) fn write_output(&mut self, output: Output, path: &Path) {
        if let Some(format) = output.acta_format() {
            match api::acta::write_acta(&self.project, path, format) {
                Ok(acta) => {
                    self.aviso = Some(format!("Acta escrita en {}", path.display()));
                    self.actions.outcome = Some(Outcome::Acta {
                        acta: Box::new(acta),
                        path: path.to_path_buf(),
                        format,
                    });
                }
                Err(e) => self.refuse(error_text(&e)),
            }
            return;
        }
        match export(&self.project, output, path) {
            Ok(what) => self.done(format!("{}: {what} en {}", output.label(), path.display())),
            Err(e) => self.refuse(error_text(&e)),
        }
    }

    fn done(&mut self, notice: String) {
        self.aviso = Some(notice.clone());
        self.actions.outcome = Some(Outcome::Done(notice));
    }

    fn refuse(&mut self, notice: String) {
        self.aviso = Some(notice.clone());
        self.actions.outcome = Some(Outcome::Refused(notice));
    }

    /// `proyecto aprobar`: refused with pending (`E_STATE_PENDING`) or observed
    /// (`E_STATE_OBSERVED`) objects.
    pub(crate) fn approve_project(&mut self) {
        match self.apply(Comando::AprobarProyecto) {
            Ok(_) => self.done("Proyecto aprobado".into()),
            Err(e) => self.refuse(error_text(&e)),
        }
        self.rebuild();
    }

    /// `objeto reabrir`: back to pending; refused with open remarks (`E_STATE_OBS_ABIERTAS`).
    pub(crate) fn reopen(&mut self, code: &str) {
        match self.apply(Comando::ReabrirObjeto {
            codigo: code.to_string(),
        }) {
            Ok(_) => self.aviso = Some(format!("{code} vuelve a pendiente")),
            Err(e) => self.aviso = Some(error_text(&e)),
        }
        self.rebuild();
    }

    /// Asks for the new delivery and reimports it.
    pub(crate) fn ask_delivery(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Reimportar entrega".into(),
            directory: self.project_folder(),
            file_name: None,
            filters: Vec::new(),
        }
        .filter("Plan o DXF de Redes", &["json", "dxf"]);
        tx.open_file(options, |s: &mut State, answer, _tx: &mut Tx| match answer {
            Ok(Some(path)) => s.reimport(&path, false),
            Ok(None) => s.aviso = Some("Reimportar: cancelado".into()),
            Err(why) => s.refuse(format!("Reimportar: no hay diálogo para elegir la entrega ({why}); use `redes importar reimportar --archivo`")),
        });
    }

    /// `importar reimportar --archivo <path>` (with `--aceptar-bajas` when `accept_removals`):
    /// the same command through the session, so it is journalled and undone.
    pub(crate) fn reimport(&mut self, path: &Path, accept_removals: bool) {
        let comando = api::reimportar::reimport_command(
            api::ImportedFile::at(path.to_string_lossy()),
            Formato::por_extension(path),
            accept_removals,
            &api::diferencias::Opciones::default(),
            Default::default(),
        );
        self.actions.refused_reimport = None;
        let before = std::sync::Arc::clone(&self.project);
        match self.apply_reading(comando, &api::FuentesDisco) {
            Ok(efecto) => {
                let notice = match efecto.informe {
                    Some(InformeImportacion::Reimportar(i)) => format!(
                        "Reimportado: {} altas, {} bajas, {} cambiados, {} vuelven a pendiente",
                        i.altas.len(),
                        i.bajas.len(),
                        i.cambiados.len(),
                        i.reiniciados.len()
                    ),
                    _ => "Reimportado".into(),
                };
                self.follow_presentation(&before);
                self.reference_changed();
                self.done(notice);
            }
            Err(e) => {
                if e.code() == ErrorCode::StateRemovalsWithReview {
                    self.actions.refused_reimport = Some(path.to_path_buf());
                }
                self.refuse(error_text(&e));
            }
        }
        self.rebuild();
    }
}

/// Writes one export and says what it carries, as the CLI's envelope counts it.
fn export(p: &api::Project, output: Output, path: &Path) -> Result<String, RedesError> {
    let scope = ExportScope::default();
    Ok(match output {
        Output::Dxf => {
            let req = DxfExport {
                scope,
                to: None,
                contours: None,
                terrain: false,
            };
            let w = api::exportar::export_dxf_as(p, path, &req)?;
            format!("{} entidades", w.objects)
        }
        Output::Geojson => {
            let req = GeojsonExport {
                scope,
                to: None,
                terrain: false,
            };
            let w = api::exportar::export_geojson_as(p, path, &req)?;
            format!("{} elementos", w.features)
        }
        Output::Gltf => {
            let w = api::exportar::write_glb(p, path, OpcionesGltf { con_terreno: true })?;
            format!("{} primitivas, {} bytes", w.primitives, w.bytes)
        }
        Output::QuantitiesCsv => {
            let rows =
                api::cantidades::write_quantities_csv(p, path, api::cantidades::ALL_QUANTITIES)?;
            format!("{rows} filas")
        }
        Output::Plan => {
            let req = PlanExport {
                scope,
                contours: None,
            };
            let w = api::exportar::export_plan_as(p, path, &req)?;
            format!("{} objetos", w.objects)
        }
        Output::Profiles => {
            let w = api::exportar::write_all_profiles(p, path)?;
            format!("{} perfiles", w.profiles.len())
        }
        Output::ActaHtml | Output::ActaCsv => {
            return Err(redes_core::api::redes_err!(
                Internal,
                "el acta se escribe con write_acta"
            ));
        }
    })
}

fn action(label: &str, key: &str) -> El {
    chip(label, false).key(key.to_string())
}

/// The «Proyecto» section of the left panel: approve, record, reimport and export, and what the
/// last of them did.
pub fn section(s: &State) -> El {
    let mut exports = row().gap(4.0).flex_wrap();
    for output in Output::EXPORTS {
        exports = exports.child(
            action(output.label(), output.key())
                .on_press_tx(move |s: &mut State, tx: &mut Tx| s.ask_where(output, tx)),
        );
    }
    let mut c =
        col()
            .key("acciones-proyecto")
            .w_full()
            .gap(4.0)
            .child(text("Proyecto").font(type_::TITLE).color(pal::ink()))
            .child(
                text(format!("estado: {}", s.project.estado.key()))
                    .key("estado-proyecto")
                    .font(type_::LABEL)
                    .color(pal::muted()),
            )
            .child(
                row()
                    .gap(4.0)
                    .flex_wrap()
                    .child(
                        action("Aprobar proyecto", "btn-aprobar-proyecto")
                            .on_press(|s: &mut State| s.approve_project()),
                    )
                    .child(
                        action("Reimportar…", "btn-reimportar")
                            .on_press_tx(|s: &mut State, tx: &mut Tx| s.ask_delivery(tx)),
                    ),
            )
            .child(
                row()
                    .gap(4.0)
                    .flex_wrap()
                    .child(action("Acta HTML", Output::ActaHtml.key()).on_press_tx(
                        |s: &mut State, tx: &mut Tx| s.ask_where(Output::ActaHtml, tx),
                    ))
                    .child(action("Acta CSV", Output::ActaCsv.key()).on_press_tx(
                        |s: &mut State, tx: &mut Tx| s.ask_where(Output::ActaCsv, tx),
                    )),
            )
            .child(text("Exportar").font(type_::LABEL).color(pal::muted()))
            .child(exports);
    if let Some(path) = s.actions.refused_reimport.clone() {
        c = c.child(
            action("Reimportar aceptando bajas", "btn-reimportar-bajas")
                .on_press(move |s: &mut State| s.reimport(&path, true)),
        );
    }
    c.children(s.actions.outcome.as_ref().map(outcome_card))
}

fn outcome_card(outcome: &Outcome) -> El {
    let card = col()
        .key("resultado-accion")
        .w_full()
        .gap(2.0)
        .padding(6.0)
        .radius(4.0)
        .border(1.0, pal::edge());
    let card = match outcome {
        Outcome::Acta { acta, path, format } => acta_lines(card, acta, path, *format),
        Outcome::Done(notice) => card.child(
            text(notice.clone())
                .font(type_::LABEL)
                .color(pal::approved())
                .wrap(),
        ),
        Outcome::Refused(notice) => card.key("aviso-accion").border(1.0, pal::observed()).child(
            text(notice.clone())
                .font(type_::LABEL)
                .color(pal::observed())
                .wrap(),
        ),
    };
    card.child(
        el().child(
            chip("Cerrar", false)
                .key("btn-cerrar-resultado")
                .on_press(|s: &mut State| s.actions.outcome = None),
        ),
    )
}

/// The record's summary as `redes acta` gives it in its envelope.
fn acta_lines(card: El, acta: &Acta, path: &Path, format: ActaFormat) -> El {
    let r = acta.resumen;
    let line = |t: String| text(t).font(type_::LABEL).color(pal::ink()).wrap();
    card.child(
        text(format!("Acta {} escrita", format.key().to_uppercase()))
            .key("acta-titulo")
            .font(type_::LABEL)
            .color(pal::approved()),
    )
    .child(line(format!(
        "revisión {} · proyecto {}",
        acta.revision, acta.estado_proyecto
    )))
    .child(line(format!(
        "emitida {}",
        acta.emitida_utc.as_deref().unwrap_or(api::SIN_DATO)
    )))
    .child(line(format!(
        "{} objetos: {} aprobados, {} pendientes, {} observados",
        r.objetos, r.aprobados, r.pendientes, r.observados
    )))
    .child(line(format!(
        "{} observaciones: {} abiertas, {} cerradas",
        r.observaciones, r.abiertas, r.cerradas
    )))
    .child(
        col().key("acta-ruta").children(
            path_lines(&path.display().to_string(), fits_in_the_card)
                .into_iter()
                .map(|l| text(l).font(type_::MONO_CAPTION).color(pal::muted()).wrap_anywhere()),
        ),
    )
}

/// The text width inside the outcome card, in points: the 214 of the left panel less its padding
/// (10 each side) and the card's padding and border (7 each side).
const CARD_TEXT_WIDTH_PT: f32 = 214.0 - 2.0 * 10.0 - 2.0 * 7.0;
/// The folder takes at most this many lines; past them it loses folders from its middle.
const MAX_FOLDER_LINES: usize = 2;
const ELLIPSIS: char = '…';

fn fits_in_the_card(line: &str) -> bool {
    rune::text::measure(line, &[], type_::MONO_CAPTION, None).0 <= CARD_TEXT_WIDTH_PT
}

/// A path as lines that break only after a separator, with the file name whole on the last one
/// (F18-02e): wrapped at any character the card cut `cadena-` / `completa.acta.html`. A folder
/// that needs more than [`MAX_FOLDER_LINES`] loses folders from its middle (`…`), and a folder
/// name that alone does not fit is shortened by its middle. Only a file name wider than the card
/// wraps, and still whole.
pub(crate) fn path_lines(path: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut folders = split_after_separators(path);
    let name = folders.pop().unwrap_or_default();
    let separator = if path.contains('\\') { '\\' } else { '/' };
    let mut skipped = false;
    let mut lines = loop {
        let mut shown = folders.clone();
        if skipped {
            shown.insert(1.min(shown.len()), format!("{ELLIPSIS}{separator}"));
        }
        let lines = pack_lines(&shown, &fits);
        if lines.len() <= MAX_FOLDER_LINES || folders.len() <= 2 {
            break lines;
        }
        folders.remove(1);
        skipped = true;
    };
    lines.push(name);
    lines
}

/// Each folder keeps its separator at its end: `C:\`, `out\`, `cadena-completa.acta.html`.
fn split_after_separators(path: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut piece = String::new();
    for c in path.chars() {
        piece.push(c);
        if c == '\\' || c == '/' {
            pieces.push(std::mem::take(&mut piece));
        }
    }
    pieces.push(piece);
    pieces
}

fn pack_lines(pieces: &[String], fits: &impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for piece in pieces {
        let longer = format!("{line}{piece}");
        if fits(&longer) {
            line = longer;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        line = shorten_middle(piece, fits);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// `piece` as is if it fits, else its first and last characters around `…`.
fn shorten_middle(piece: &str, fits: &impl Fn(&str) -> bool) -> String {
    let chars: Vec<char> = piece.chars().collect();
    let mut keep = chars.len();
    loop {
        let head = keep.div_ceil(2);
        let tail = keep / 2;
        let shown: String = if keep == chars.len() {
            piece.to_string()
        } else {
            let mut s: String = chars[..head].iter().collect();
            s.push(ELLIPSIS);
            s.extend(&chars[chars.len() - tail..]);
            s
        };
        if keep <= 2 || fits(&shown) {
            return shown;
        }
        keep -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A monospaced card 28 characters wide, as the left panel holds the path.
    fn fits(line: &str) -> bool {
        line.chars().count() <= 28
    }

    #[test]
    fn the_record_path_breaks_at_separators_and_keeps_the_file_name_whole() {
        let lines = path_lines(
            r"C:\Usuarios\ana\documentos\trabajo\proyectos\redes\out\f18-02\despues\cadena-completa.acta.html",
            fits,
        );
        assert_eq!(
            lines.last().map(String::as_str),
            Some("cadena-completa.acta.html")
        );
        let (folder, _) = lines.split_at(lines.len() - 1);
        assert!(folder.len() <= MAX_FOLDER_LINES, "{lines:?}");
        assert!(lines.iter().all(|l| fits(l)), "{lines:?}");
        assert!(folder.iter().all(|l| l.ends_with('\\')), "{lines:?}");
        assert!(folder.concat().starts_with(r"C:\"), "{lines:?}");
        assert!(folder.concat().ends_with(r"\despues\"), "{lines:?}");
        assert!(folder.concat().contains(ELLIPSIS), "{lines:?}");
    }

    #[test]
    fn a_short_path_is_shown_whole() {
        let lines = path_lines("out/f18/acta.csv", fits);
        assert_eq!(lines, ["out/f18/", "acta.csv"]);
    }

    #[test]
    fn a_folder_wider_than_the_card_is_shortened_by_its_middle() {
        let lines = path_lines(
            "/datos/una-carpeta-con-un-nombre-larguisimo-de-verdad/acta.html",
            fits,
        );
        assert!(lines.iter().all(|l| fits(l)), "{lines:?}");
        assert_eq!(lines.last().map(String::as_str), Some("acta.html"));
        let long = lines
            .iter()
            .find(|l| l.contains(ELLIPSIS))
            .expect("shortened folder");
        assert!(
            long.starts_with("una-carpeta") && long.ends_with("verdad/"),
            "{lines:?}"
        );
    }
}
