//! # redes-core
//!
//! Motor de datos de **Redes**: un visor 3D de redes de agua potable y alcantarillado.
//!
//! Esta capa **no calcula ingeniería**. Lee lo que producen otras aplicaciones (CAD, SWMM,
//! EPANET, Excel) con [`ingest`], lo guarda como documento con procedencia y estado de revisión
//! ([`model`]), lo dibuja ([`view`]) y lo devuelve al CAD ([`export`]).
//!
//! ```
//! use redes_core::{demo, export::revision_summary};
//!
//! let proyecto = demo::project();
//! let (pendientes, aprobados, observados) = revision_summary(&proyecto);
//! assert!(pendientes + aprobados + observados == proyecto.count());
//! ```

// F15-10: malformed input never panics in production; demos stay exempt until F15-07.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod acta;
pub mod atomic_file;
pub mod bake;
pub mod biblioteca;
pub mod breakdown;
pub mod cantidades;
pub mod catalogue;
pub mod city;
pub mod crs;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod demo;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod demo_cadena;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod demo_catalog;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod demo_city;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod demo_las;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod demo_orthophoto;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod demo_surface;
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod demo_terrain;
pub mod diff;
pub mod envelope;
pub mod error;
pub mod export;
pub mod families;
pub mod families_extra;
pub mod family_sheet;
pub mod geom;
pub mod gltf;
pub mod grid_tin;
pub mod indice;
pub mod ingest;
pub mod las;
pub mod mallas;
pub mod model;
pub mod ortho_file;
pub mod ortho_lod;
pub mod orthophoto;
pub mod parts;
pub mod parts_cadena;
pub mod perfil;
pub mod piece_inputs;
pub mod pieces;
pub mod pipe_layout;
pub mod project_io;
pub mod reimportar;
pub mod revision;
pub mod routing;
pub mod scene3d;
pub mod scene_lod;
pub mod seleccion;
pub mod shared_library;
pub mod surfaces;
pub mod survey;
pub mod survey_points;
pub mod terrain;
pub mod terrain_contours;
pub mod terrain_file;
pub mod terrain_lod;
pub mod terrain_look;
pub mod terrain_quality;
pub mod terrain_smoothing;
pub mod terrain_terraces;
pub mod terrain_tiles;
mod tin_blocks;
pub mod topology;
pub mod undo;
pub mod user_piece;
pub mod validar;
pub mod view;
pub mod works_window;
pub mod zone;

/// Versión del motor (la misma del crate).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod prelude {
    pub use crate::envelope::Envelope;
    pub use crate::families::{FAMILIES, FamilyDef, Value, family};
    pub use crate::geom::{Bbox, P2, P3};
    pub use crate::model::{Dato, ElementId, EstadoObjeto, EstadoProyecto, Link, Node, Project};
    pub use crate::view::{Camera, Scene};
}
