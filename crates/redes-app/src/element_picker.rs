//! The «Elemento» picker of the inspector (F25-06, D136, docs/28 §6.3): with a node selected, the
//! elements of the layers that are on whose Redes family is the node's, each with its versions and
//! the pinned one marked. Choosing one applies `asignar_elemento` through the session with the
//! layers, as `redes biblioteca fijar` does, so `Ctrl Z` takes it back like any other change.
//!
//! The layers are found at launch from the same variables as the CLI's, and the official one beside
//! the program; the library is read the first time the picker opens, never when the project opens
//! (D-1 (a): a company folder on a slow network must not hold up the window).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use redes_core::api::biblioteca::{
    Layer, Library, LibraryRoots, OFFICIAL_LIBRARY_ENV, RootsFromEnvironment, SHARED_LIBRARY_ENV,
    USER_LIBRARY_ENV, Version, library_roots,
};
use redes_core::api::{self, Comando};
use rune::tok::type_;
use rune::{El, row, text};

use crate::{State, chip, pal};

/// Where the layers are configured, for the picker that finds none on (docs/04 §5.7).
pub(crate) const NO_LAYERS_HINT: &str = "Se configuran con REDES_BIBLIOTECA_USUARIO (o %APPDATA%\\Redes\\biblioteca), REDES_BIBLIOTECA (su carpeta elementos) y REDES_BIBLIOTECA_OFICIAL (o la carpeta biblioteca junto a la app).";

/// The layers' folders from the environment the app was launched with, as the CLI finds them: the
/// app reads the variables and the core turns them into folders (F15-08).
pub(crate) fn roots_at_launch() -> LibraryRoots {
    let var = std::env::var_os;
    library_roots(RootsFromEnvironment {
        user: var(USER_LIBRARY_ENV),
        appdata: var("APPDATA"),
        shared: var(SHARED_LIBRARY_ENV),
        official: var(OFFICIAL_LIBRARY_ENV),
        program_dir: std::env::current_exe()
            .ok()
            .and_then(|program| program.parent().map(Path::to_path_buf)),
        without_official: false,
    })
}

/// The picker's state: the layers found at launch and, once it has been opened, what they hold.
#[derive(Default)]
pub(crate) struct ElementPicker {
    pub(crate) roots: LibraryRoots,
    open: bool,
    /// The layers as read the first time the picker opened, or why they could not be read.
    library: Option<Result<Library, String>>,
    /// How long that first read took (docs/21).
    pub(crate) first_read: Option<Duration>,
    /// How many times the layers were read: once a session at most (D-1 (a)).
    pub(crate) reads: usize,
    /// Why the last choice was refused, until the next one.
    pub(crate) refusal: Option<String>,
    /// The node that refusal was for: under another node it is not shown (revisar, observación 2).
    refused_on: Option<String>,
}

/// What the picker offers for a node's family.
#[derive(Debug, PartialEq)]
pub(crate) enum Offer {
    /// No layer is on: nothing to choose from, and where they are configured.
    NoLayers,
    /// A layer could not be read, with the reason.
    Unreadable(String),
    /// The layers are read and none has an element of the family.
    NoneOfFamily,
    Elements(Vec<Offered>),
}

/// An element of the node's family with the versions the layers on hold of it.
#[derive(Debug, PartialEq)]
pub(crate) struct Offered {
    pub(crate) id: String,
    pub(crate) versions: Vec<OfferedVersion>,
}

/// A version of an element, from the closest layer that has it.
#[derive(Debug, PartialEq)]
pub(crate) struct OfferedVersion {
    pub(crate) version: String,
    pub(crate) layer: Layer,
    /// The reference `fijar` is asked for: with the layer, so the node keeps what was chosen.
    pub(crate) reference: String,
}

impl ElementPicker {
    pub(crate) fn with_roots(roots: LibraryRoots) -> ElementPicker {
        ElementPicker {
            roots,
            ..ElementPicker::default()
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the layers have been read (only once the picker opens: D-1 (a)).
    #[cfg(test)]
    pub(crate) fn has_read(&self) -> bool {
        self.library.is_some()
    }

    /// Reads the layers the first time; later openings reuse that read.
    fn read_once(&mut self) {
        if self.library.is_some() || self.roots.enabled().is_empty() {
            return;
        }
        let started = Instant::now();
        self.library = Some(
            Library::load(&api::FuentesDisco, &self.roots).map_err(|e| e.message().to_string()),
        );
        self.first_read = Some(started.elapsed());
        self.reads += 1;
    }

    /// What the picker shows for a node of `family`.
    pub(crate) fn offer(&self, family: &str) -> Offer {
        if self.roots.enabled().is_empty() {
            return Offer::NoLayers;
        }
        match &self.library {
            None => Offer::NoLayers,
            Some(Err(why)) => Offer::Unreadable(why.clone()),
            // The official layer is always on beside the program and the user's under %APPDATA%:
            // layers whose folders hold nothing are, for the reviewer, no library on.
            Some(Ok(library))
                if library
                    .layers()
                    .iter()
                    .all(|l| l.entries().next().is_none()) =>
            {
                Offer::NoLayers
            }
            Some(Ok(library)) => {
                let offered = of_family(library, family);
                if offered.is_empty() {
                    Offer::NoneOfFamily
                } else {
                    Offer::Elements(offered)
                }
            }
        }
    }
}

/// The elements of `family` in the layers, by identity, each version from the closest layer that
/// has it (the one `fijar` without a layer would take).
fn of_family(library: &Library, family: &str) -> Vec<Offered> {
    let mut by_id: BTreeMap<&str, BTreeMap<Version, OfferedVersion>> = BTreeMap::new();
    for layer in library.layers() {
        for entry in layer
            .entries()
            .filter(|e| e.redes_family.as_deref() == Some(family))
        {
            let Some(version) = Version::parse(&entry.version) else {
                continue;
            };
            by_id
                .entry(entry.id.as_str())
                .or_default()
                .entry(version)
                .or_insert_with(|| OfferedVersion {
                    version: entry.version.clone(),
                    layer: layer.layer,
                    reference: format!("{}/{}@{}", layer.layer.name(), entry.id, entry.version),
                });
        }
    }
    by_id
        .into_iter()
        .map(|(id, versions)| Offered {
            id: id.to_string(),
            versions: versions.into_values().collect(),
        })
        .collect()
}

impl State {
    /// Opens the picker, reading the layers the first time, or closes it.
    pub(crate) fn toggle_element_picker(&mut self) {
        if self.element_picker.open {
            self.element_picker.open = false;
            return;
        }
        self.element_picker.open = true;
        self.element_picker.read_once();
    }

    /// Pins `reference` in the selected node through the session with the layers, as `redes
    /// biblioteca fijar --codigo` does; a refusal says why in the status bar and changes nothing.
    pub(crate) fn fijar_elemento(&mut self, reference: &str) {
        let Some(code) = self.sel.clone() else {
            return;
        };
        let comando = Comando::AsignarElemento {
            elemento: reference.to_string(),
            codigos: vec![code.clone()],
            familia: None,
            subtipo: None,
            huella: None,
        };
        let roots = self.element_picker.roots.clone();
        let result = self
            .sesion
            .aplicar_con_bibliotecas(comando, &api::FuentesDisco, &roots);
        self.element_picker.refusal = None;
        self.element_picker.refused_on = None;
        self.aviso = Some(match result {
            Ok(efecto) if efecto.aplicados.unwrap_or(0) > 0 => {
                self.take_session_project();
                self.forget_drawn_elements();
                let pinned = efecto.referencia.as_deref().unwrap_or(reference);
                format!("Elemento {pinned} fijado en {code}")
            }
            Ok(_) => format!("{code} ya tiene {reference}"),
            Err(e) => {
                let why = format!("No se fijó {reference} en {code}: {}", e.message());
                // The status bar cuts a long reason; the picker keeps it whole under the list.
                self.element_picker.refusal = Some(why.clone());
                self.element_picker.refused_on = Some(code.clone());
                why
            }
        });
        self.rebuild();
    }

    /// The pieces drawn for the pinned elements are found again at the next rebuild: the trees
    /// changed, or their copies were just written beside the project.
    pub(crate) fn forget_drawn_elements(&mut self) {
        self.bib = None;
        self.clave_malla = None;
        self.modelos.forget_failures();
    }
}

/// The picker under the node's element: the button that opens it and, open, what it offers.
pub(crate) fn rows(s: &State, n: &api::Node) -> Vec<El> {
    let picker = &s.element_picker;
    let label = if picker.is_open() {
        "Ocultar elementos"
    } else {
        "Cambiar elemento"
    };
    let mut rows = vec![
        chip(label, picker.is_open())
            .key("elemento-elegir")
            .on_press(|s: &mut State| s.toggle_element_picker()),
    ];
    if !picker.is_open() {
        return rows;
    }
    let pinned = n.elemento.as_ref().and_then(|e| e.pinned.as_deref());
    match picker.offer(&n.family) {
        Offer::NoLayers => {
            rows.push(notice(
                "No hay bibliotecas encendidas",
                "elemento-sin-capas",
            ));
            rows.push(hint(NO_LAYERS_HINT));
        }
        Offer::Unreadable(why) => {
            rows.push(notice(
                &format!("No se pudieron leer las bibliotecas: {why}"),
                "elemento-capas-ilegibles",
            ));
            rows.push(hint(
                "`redes biblioteca validar --capa <raíz>` dice qué falla en la capa.",
            ));
        }
        Offer::NoneOfFamily => {
            rows.push(notice(&none_of_family(&n.family), "elemento-sin-familia"))
        }
        Offer::Elements(offered) => {
            for element in offered {
                rows.push(element_row(&element, pinned));
            }
        }
    }
    if let Some(why) = &picker.refusal
        && picker.refused_on.as_deref() == Some(n.code.as_str())
    {
        rows.push(notice(why, "elemento-rechazo"));
    }
    rows
}

fn none_of_family(family: &str) -> String {
    format!("Ninguna biblioteca encendida trae elementos de {family}")
}

/// A version's chip: its number and layer, and «(actual)» on the one the node has pinned.
fn version_label(v: &OfferedVersion, pinned: Option<&str>) -> (String, bool) {
    let current = pinned == Some(v.reference.as_str());
    let label = format!(
        "{} · {}{}",
        v.version,
        v.layer.name(),
        if current { " (actual)" } else { "" }
    );
    (label, current)
}

fn notice(line: &str, key: &str) -> El {
    text(line.to_string())
        .key(key.to_string())
        .font(type_::LABEL)
        .color(pal::pending())
        .wrap()
}

fn hint(line: &str) -> El {
    text(line.to_string())
        .font(type_::LABEL)
        .color(pal::muted())
        .wrap()
}

/// An element and a chip per version; the pinned one is lit and says so.
fn element_row(element: &Offered, pinned: Option<&str>) -> El {
    // Wrapped: three versions with their layers do not fit the card's width on one line.
    let mut versions = row().w_full().gap(6.0).items_center().flex_wrap();
    for v in &element.versions {
        let (label, current) = version_label(v, pinned);
        let reference = v.reference.clone();
        versions = versions.child(
            chip(&label, current)
                .key(format!("elemento-version-{}", v.reference))
                .on_press(move |s: &mut State| s.fijar_elemento(&reference)),
        );
    }
    rune::col()
        .w_full()
        .gap(4.0)
        .key(format!("elemento-opcion-{}", element.id))
        .child(
            text(element.id.clone())
                .font(type_::LABEL)
                .color(pal::ink())
                .wrap(),
        )
        .child(versions)
}

#[cfg(test)]
pub(crate) mod tests;
