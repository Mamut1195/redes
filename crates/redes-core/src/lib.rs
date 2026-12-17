//! # redes-core
//!
//! Motor de datos de **Redes**: un visor 3D de redes de agua potable y alcantarillado.
//!
//! Esta capa **no calcula ingeniería**. Lee lo que producen otras aplicaciones (CAD, SWMM,
//! EPANET, Excel) con [`ingest`], lo guarda como documento con procedencia y estado de revisión
//! ([`model`]), lo dibuja ([`view`]) y lo devuelve al CAD ([`export`]).
//!
//! La CLI y la app entran solo por la fachada [`api`] (F15-13).
//!
//! ```
//! use redes_core::api::{demos, revision_summary};
//!
//! let proyecto = demos::project().unwrap();
//! let (pendientes, aprobados, observados) = revision_summary(&proyecto);
//! assert!(pendientes + aprobados + observados == proyecto.count());
//! ```

// F15-10: malformed input never panics in production, demos included (F15-07); F15-10b: nor
// does an internal invariant (`unreachable!`).
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable
    )
)]

pub mod acta;
pub mod api;
pub mod atomic_file;
pub mod bake;
pub mod base;
pub mod biblioteca;
pub mod blender_scene;
pub mod breakdown;
pub mod cantidades;
pub mod catalogue;
pub mod city;
pub mod crs;
pub mod deliverables;
#[cfg(feature = "demos")]
pub mod demo;
#[cfg(feature = "demos")]
pub mod demo_cadena;
#[cfg(feature = "demos")]
pub mod demo_catalog;
#[cfg(feature = "demos")]
pub mod demo_city;
#[cfg(feature = "demos")]
pub mod demo_las;
#[cfg(feature = "demos")]
pub mod demo_orthophoto;
#[cfg(feature = "demos")]
pub mod demo_surface;
#[cfg(feature = "demos")]
pub mod demo_terrain;
pub mod diff;
pub mod envelope;
pub mod error;
pub mod export;
pub mod families;
pub mod family_key;
pub mod family_schema;
pub mod family_sheet;
pub mod geom;
pub mod glb;
pub mod gltf;
pub mod grid_tin;
pub mod ifc_scene;
pub mod implantation;
pub mod ingest;
pub mod inspector_values;
pub mod joint_breakdown;
pub mod las;
pub mod library_assembly;
pub mod library_element;
pub mod library_layers;
pub mod library_manifest;
pub mod library_pin;
pub mod library_placement;
pub mod library_ref;
pub mod mallas;
pub mod model;
pub mod object_card;
pub mod object_sheet;
pub mod ortho_file;
pub mod ortho_lod;
pub mod orthophoto;
pub mod parts;
pub mod parts_cadena;
pub mod perfil;
pub mod piece_inputs;
pub mod piece_labels;
pub mod pieces;
pub mod pinned_element;
pub mod pipe_layout;
pub mod port_frame;
pub mod preferences;
pub mod project_io;
pub mod recipe_params;
pub mod reimportar;
pub mod rescue;
pub mod revision;
pub mod routing;
pub mod scene3d;
pub mod scene_lod;
#[cfg(test)]
mod scratch;
pub mod screen;
pub mod section_plane;
pub mod seleccion;
mod session;
pub mod shared_cleanup;
pub mod shared_library;
pub mod sources;
pub mod storage;
pub mod surfaces;
pub mod survey;
pub mod survey_points;
pub mod terrain;
pub mod terrain_contours;
pub mod terrain_file;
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
pub mod works_footprints;
pub mod works_window;
pub mod zone;

/// Versión del motor (la misma del crate).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
