//! The layers of the library in the CLI (F25-03, D130, D142; docs/28 §6, §7, §11): `biblioteca
//! lista --capa --nivel --versiones [--sin-oficial]`, `biblioteca validar --capa <raíz>
//! [--indexar]` and `biblioteca importar --elemento <carpeta> --capa usuario|empresa`.
//!
//! The CLI finds the layers' folders and gives them to the core, which never reads the
//! environment (F15-08).

use std::path::{Path, PathBuf};

use redes_core::api::biblioteca::{
    AlteredElement, COMPANY_ELEMENTS_DIR, ElementCheck, IndexEntry, Layer, LayerWarning, Library,
    LibraryRoots, OFFICIAL_LIBRARY_ENV, RootsFromEnvironment, SHARED_LIBRARY_ENV, USER_LIBRARY_ENV,
    Version, altered_elements, check_layer, import_element, library_roots, write_index,
};
use redes_core::api::{
    Diagnostic, DiskStorage, Envelope, ErrorCode, FuentesDisco, Project, RedesError, Severity,
};
use serde_json::{Value, json};

pub const LIST_CMD: &str = "biblioteca.lista";
pub const IMPORT_CMD: &str = "biblioteca.importar";
use crate::element_check::CMD as VALIDATE_CMD;

const HINT: &str = "Vea docs/28 §6 (capas, versiones e índice) y §7 (importación).";

/// The layers `lista --capa` may show.
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownLayer {
    Oficial,
    Empresa,
    Usuario,
    Todas,
}

impl ShownLayer {
    fn layer(self) -> Option<Layer> {
        match self {
            ShownLayer::Oficial => Some(Layer::Official),
            ShownLayer::Empresa => Some(Layer::Company),
            ShownLayer::Usuario => Some(Layer::User),
            ShownLayer::Todas => None,
        }
    }
}

/// The layers an element may be imported into: the official one only grows by reviewed
/// contribution (P9).
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WritableLayer {
    Usuario,
    Empresa,
}

impl WritableLayer {
    fn layer(self) -> Layer {
        match self {
            WritableLayer::Usuario => Layer::User,
            WritableLayer::Empresa => Layer::Company,
        }
    }
}

/// What `lista` was asked to show of the layers.
pub struct ListRequest {
    pub layer: ShownLayer,
    pub level: Option<u8>,
    pub versions: bool,
    pub without_official: bool,
}

/// The layers' folders from the environment: `$REDES_BIBLIOTECA_USUARIO` or
/// `%APPDATA%\Redes\biblioteca`, `$REDES_BIBLIOTECA/elementos`, and `$REDES_BIBLIOTECA_OFICIAL`
/// or `biblioteca/` beside the program, unless `--sin-oficial` (D142).
/// Only the environment is read here; the core turns it into the folders, as for the app.
pub fn roots(without_official: bool) -> LibraryRoots {
    let var = std::env::var_os;
    library_roots(RootsFromEnvironment {
        user: var(USER_LIBRARY_ENV),
        appdata: var("APPDATA"),
        shared: var(SHARED_LIBRARY_ENV),
        official: var(OFFICIAL_LIBRARY_ENV),
        program_dir: std::env::current_exe()
            .ok()
            .and_then(|program| program.parent().map(Path::to_path_buf)),
        without_official,
    })
}

const ALTERED_HINT: &str = "El proyecto sigue con su copia: nada cambia hasta que fije otra versión con `redes biblioteca fijar`. `redes biblioteca validar --capa <raíz>` dice qué cambió en la capa; una versión publicada no se altera, se publica otra (docs/28 §6.3).";

/// `W_ELEMENTO_ALTERADO` for a project just opened (F25-06, D-1 (a)): each pinned version that the
/// layers this command uses index with another fingerprint, read from their indexes alone. A
/// project without pinned elements reads no layer.
pub fn altered_on_opening(p: &Project, without_official: bool) -> Vec<Diagnostic> {
    altered_elements(p, &FuentesDisco, &roots(without_official))
        .iter()
        .map(altered_warning)
        .collect()
}

fn altered_warning(altered: &AlteredElement) -> Diagnostic {
    let warning = altered.warning();
    Diagnostic::new(warning.code, Severity::Warning, warning.message)
        .details(json!({
            "referencia": altered.reference,
            "nodos": altered.nodes,
            "huella_proyecto": altered.pinned,
            "huella_capa": altered.in_layer,
        }))
        .hint(ALTERED_HINT)
}

fn missing_layer(command: &str, layer: Layer) -> Envelope {
    let how = match layer {
        Layer::User => format!("indíquela con ${USER_LIBRARY_ENV} (o %APPDATA%)"),
        Layer::Company => format!(
            "indique la biblioteca compartida con ${SHARED_LIBRARY_ENV}: sus elementos van en {COMPANY_ELEMENTS_DIR}/"
        ),
        Layer::Official => "quite --sin-oficial".to_string(),
    };
    failed(
        command,
        &RedesError::new(
            ErrorCode::LibraryLayer,
            format!("la capa {} no tiene carpeta: {how}", layer.name()),
        ),
    )
}

fn failed(command: &str, error: &RedesError) -> Envelope {
    Envelope::fail(
        command,
        vec![Diagnostic::new(error.code().as_str(), Severity::Error, error.to_string()).hint(HINT)],
    )
}

fn warning(w: &LayerWarning) -> Diagnostic {
    Diagnostic::new(w.code, Severity::Warning, w.message.clone()).hint(HINT)
}

fn with_diagnostics(env: Envelope, diagnostics: Vec<Diagnostic>) -> Envelope {
    if diagnostics.is_empty() {
        env
    } else {
        env.with_diagnostics(diagnostics)
    }
}

/// `biblioteca lista` over the layers: one row per element (its highest version unless
/// `--versiones`), with its layer and the closer layer that shadows it, if one does.
pub fn list(request: &ListRequest) -> Envelope {
    let roots = roots(request.without_official);
    if let Some(layer) = request.layer.layer()
        && roots.root(layer).is_none()
    {
        return missing_layer(LIST_CMD, layer);
    }
    let library = match Library::load(&FuentesDisco, &roots) {
        Ok(library) => library,
        Err(e) => return failed(LIST_CMD, &e),
    };
    let rows: Vec<Value> = library
        .layers()
        .iter()
        .filter(|l| request.layer.layer().is_none_or(|asked| asked == l.layer))
        .flat_map(|l| {
            shown(l.entries(), request)
                .into_iter()
                .map(|e| element_row(&library, l.layer, e))
                .collect::<Vec<_>>()
        })
        .collect();
    let layers: Vec<Value> = library
        .layers()
        .iter()
        .map(|l| {
            json!({
                "capa": l.layer.name(),
                "raiz": l.root.display().to_string(),
                "elementos": l.entries().count(),
                "indice": if l.from_index { "usado" } else { "recorrida" },
            })
        })
        .collect();
    let env = Envelope::ok(LIST_CMD).with_data(json!({
        "capas": layers,
        "sin_oficial": request.without_official,
        "elementos": rows,
    }));
    with_diagnostics(env, library.warnings().iter().map(warning).collect())
}

/// The entries of one layer that `request` shows: of its level, and only the highest version of
/// each element unless every version is asked.
fn shown<'a>(
    entries: impl Iterator<Item = &'a IndexEntry>,
    request: &ListRequest,
) -> Vec<&'a IndexEntry> {
    let of_level: Vec<&IndexEntry> = entries
        .filter(|e| request.level.is_none_or(|level| level == e.level))
        .collect();
    if request.versions {
        return of_level;
    }
    // The entries come by identity and version, so the last of each identity is its highest.
    let mut highest: Vec<&IndexEntry> = Vec::new();
    for entry in of_level {
        match highest.last_mut() {
            Some(last) if last.id == entry.id => *last = entry,
            _ => highest.push(entry),
        }
    }
    highest
}

fn element_row(library: &Library, layer: Layer, e: &IndexEntry) -> Value {
    let shadowed_by = Version::parse(&e.version)
        .and_then(|v| library.shadowed_by(layer, &e.id, v))
        .map(Layer::name);
    json!({
        "capa": layer.name(),
        "id": e.id,
        "version": e.version,
        "referencia": format!("{}/{}@{}", layer.name(), e.id, e.version),
        "nivel": e.level,
        "familia_redes": e.redes_family,
        "subtipo": e.subtype,
        "huella": e.fingerprint,
        "ruta": e.path,
        "sombreado_por": shadowed_by,
    })
}

/// `biblioteca validar --capa <raíz> [--indexar] [--estricto]`: validates every element of the
/// layer and its index; with `--indexar` and no element refused, writes `indice.json`. With
/// `--estricto` a warning fails too, and nothing is indexed (F25-12).
pub fn validate_layer(root: &Path, index: bool, strict: bool) -> Envelope {
    let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
    let check = match check_layer(&FuentesDisco, &root) {
        Ok(check) => check,
        Err(e) => return failed(VALIDATE_CMD, &e),
    };
    let mut diagnostics: Vec<Diagnostic> = check
        .elements
        .iter()
        .flat_map(|(_, c)| crate::element_check::diagnostics(c))
        .collect();
    diagnostics.extend(check.misplaced.iter().map(|m| {
        Diagnostic::new(
            ErrorCode::LibraryElementInvalid.as_str(),
            Severity::Error,
            format!(
                "{}: un elemento.json fuera de <familia>/<nombre>/<MAYOR.MENOR>/",
                root.join(m).display()
            ),
        )
        .hint(HINT)
    }));
    diagnostics.extend(check.warnings.iter().map(warning));
    let stale = check.index == redes_core::api::biblioteca::IndexState::Stale;
    if stale && !index {
        diagnostics.push(warning(&LayerWarning {
            code: redes_core::api::biblioteca::STALE_INDEX_WARNING,
            message: format!(
                "{}: no cuadra con los elementos de la capa; rehágalo con --indexar",
                root.join(redes_core::api::biblioteca::INDEX_FILE).display()
            ),
        }));
    }
    let strict_failure = strict
        .then(|| crate::element_check::strict_failure(&diagnostics))
        .flatten();
    let refused = check.has_errors() || strict_failure.is_some();
    diagnostics.extend(strict_failure);
    let mut written = None;
    if index && !refused {
        match write_index(&DiskStorage, &root, &check.entries) {
            Ok(path) => written = Some(path),
            Err(e) => return failed(VALIDATE_CMD, &e),
        }
    }
    let elements: Vec<Value> = check
        .elements
        .iter()
        .map(|(folder, c)| element_summary(folder, c))
        .collect();
    let mut env = Envelope::ok(VALIDATE_CMD).with_data(json!({
        "capa": root.display().to_string(),
        "elementos": elements,
        "fuera_de_sitio": check.misplaced.iter().map(|m| m.display().to_string()).collect::<Vec<_>>(),
        "indice": check.index.name(),
        "indexado": written.as_ref().map(|p| p.display().to_string()),
    }));
    if let Some(path) = &written {
        env = env.with_artifact("indice", &path.display().to_string());
    }
    with_diagnostics(env, diagnostics)
}

fn element_summary(folder: &Path, check: &ElementCheck) -> Value {
    let manifest = check.manifest.as_ref();
    json!({
        "elemento": folder.display().to_string(),
        "id": manifest.map(|m| &m.id),
        "version": manifest.map(|m| &m.version),
        "nivel": manifest.map(|m| m.level),
        "estado": check.state(),
        "errores": check.errors.len(),
        "avisos": check.warnings.len(),
    })
}

/// `biblioteca importar --elemento <carpeta> --capa usuario|empresa`: validates the element and,
/// if nothing refuses it, copies it into the layer (the layer is left as it was otherwise).
pub fn import(folder: &Path, layer: WritableLayer) -> Envelope {
    let layer = layer.layer();
    let roots = roots(false);
    let Some(root) = roots.root(layer).map(Path::to_path_buf) else {
        return missing_layer(IMPORT_CMD, layer);
    };
    // The identity is read from the folder's own names, so `.` must become them.
    let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let imported = match import_element(&FuentesDisco, &DiskStorage, &folder, &root) {
        Ok(imported) => imported,
        Err(e) => return failed(IMPORT_CMD, &e),
    };
    let mut diagnostics = crate::element_check::diagnostics(&imported.check);
    diagnostics.extend(imported.warnings.iter().map(warning));
    let destination: Option<PathBuf> = imported.destination.clone();
    let manifest = imported.check.manifest.as_ref();
    let mut env = Envelope::ok(IMPORT_CMD).with_data(json!({
        "elemento": folder.display().to_string(),
        "capa": layer.name(),
        "raiz": root.display().to_string(),
        "estado": imported.check.state(),
        "referencia": manifest
            .filter(|_| destination.is_some())
            .map(|m| format!("{}/{}@{}", layer.name(), m.id, m.version)),
        "destino": destination.as_ref().map(|d| d.display().to_string()),
        "copiados": imported.copied.iter().map(|c| c.display().to_string()).collect::<Vec<_>>(),
        "ya_estaba": imported.already_there,
        "indice": imported.index.as_ref().map(|p| p.display().to_string()),
    }));
    if let Some(index) = &imported.index {
        env = env.with_artifact("indice", &index.display().to_string());
    }
    with_diagnostics(env, diagnostics)
}
