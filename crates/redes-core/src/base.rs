//! Bottom layer of the project document (F15-15): the types that [`crate::model`] stores but
//! that belong to the layers above it, so those layers depend on `model` and never the other way
//! round. Nothing here knows the project; it only depends on [`crate::geom`].

mod breakdown_row;
pub mod catalogue;
mod clock;
mod command;
mod command_spec;
mod delivery;
mod observation;
mod terrain_look;
mod validation_rules;
pub mod zone;

pub use breakdown_row::{Component, Dato};
pub use clock::Clock;
pub use command::{Comando, Fingerprint, ImportedFile, delivery_file_name};
pub use command_spec::{COMMAND_SPECS, CommandField, CommandSpec, command_spec};
pub use delivery::{
    DEFAULT_DENSITY_CELL_M, DEFAULT_SAME_PLACE_M, DEFAULT_SPIKE_M, DeliveryFormat, LasOptions,
    QualityOptions, SourceCrs, ThinningRule, VerticalDatum,
};
pub use observation::{EstadoObservacion, Observacion, nota_vigente};
pub use terrain_look::{
    CONTOUR_INTERVAL_RANGE, ContourSettings, DEFAULT_ALTITUDE_DEG, DEFAULT_AZIMUTH_DEG,
    DEFAULT_MAX_EDGE_M, DENSITY_MAX_EDGE_RANGE, DensitySettings, INDEX_EVERY_RANGE,
    LIGHT_ALTITUDE_RANGE, LIGHT_AZIMUTH_RANGE, LOOK_RANGES, LookOutOfRange, LookRange, MAX_STOPS,
    MIN_ALTITUDE_DEG, MIN_INTERVAL_M, PHOTO_OPACITY_RANGE, PhotoSettings, RAMP_MAX_RANGE,
    RAMP_MIN_RANGE, RAMP_OPACITY_RANGE, Ramp, SINGLE_COLOUR, TerrainLook,
};
pub use validation_rules::{Rango, ReglasValidacion};

/// Versión de esquema que entiende esta compilación.
///
/// Antes de v1 solo se abre esta versión exacta (D10): no hay archivos en producción que
/// conservar y un `.redes` se regenera reimportando la entrega. Las migraciones
/// (`migrar_vN→vN+1`) empiezan cuando el formato se congele en v1.
///
/// - 3: `observaciones` con historial (F13-03).
/// - 4: survey topography with its points, breaklines, boundary and holes, and the vertical datum
///   of the terrain and of the network (F17-11, F17-12).
/// - 5: the terrain's points, triangles, constraints and survey move to the binary
///   `redes.terreno/1` file beside the `.redes`, which cites it under `terrain.datos` (F21-06).
/// - 6: the project's CRS is required and `Terrain.epsg` goes (F21-10).
/// - 7: several named surfaces: `superficies` beside the reference `terrain`, each with its own
///   terrain file, and `fuentes[].superficie` (F21-07).
/// - 8: every link declares the reference of its heights, `referencia_z` (D27).
/// - 9: each journal entry stores the full [`Comando`] under `comando` instead of a free text
///   (F15-14a, D46 P5).
/// - 10: a node keeps the library element its plan asked for (`elemento`) and the project the
///   elements it pinned (`elementos`), with their copies beside it (F25-05, D132).
/// - 11: the journal's `asignar_modelo` gives way to `asignar_elemento` (F25-06, D136, D-3 (a)).
pub const SCHEMA_VERSION: u32 = 11;
