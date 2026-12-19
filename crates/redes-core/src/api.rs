//! The single door to the engine (F15-13, docs/25 §2.1 A, D46).
//!
//! The CLI and the app import only from here (`tests/facade_only.rs` watches it); the rest of the
//! modules close to `pub(crate)` once nobody outside needs them (F15-13d). This module is the top
//! layer: it names the others and none of them names it (`tests/module_layers.rs`, D47).
//!
//! The root carries the document (`Project` and its objects), the envelope, the errors, the
//! open/save pair and the change channel (`Comando`, `aplicar`, `Efecto`, `Sesion`: F15-14a, D49)
//! with the port the imports and the model assignment read their files through (`Fuentes`,
//! `FuentesEnCarpeta`, `aplicar_con`: F15-14d, F15-14e), the one the core keeps its own files in
//! (`Storage`, `DiskStorage`, `MemoryStorage`: F15-08b, D61) and the caller's `Clock`;
//! each submodule groups one area: reading (`validar`, `perfil`, `cantidades`,
//! `acta`, `exportar`), drawing (`escena`, `terreno`, `ortofoto`), the delivered inputs
//! (`importar`, `catalogo`, `reimportar`, `diferencias`, `crs`), the piece library
//! (`biblioteca`, `familias`) and the demonstration projects (`demos`). The facade is named in
//! Spanish like docs/25 (`abrir`, `escena`, `Sesion`, `Comando`); the items it re-exports
//! keep their own names (D48).

pub use crate::VERSION;
pub use crate::base::{
    Clock, Comando, DeliveryFormat, Fingerprint, ImportedFile, Observacion, ReglasValidacion,
};
pub use crate::envelope::{
    Diagnostic, ENGINE_VERSION, ENVELOPE_SCHEMA, Envelope, Severity, exit, exit_for,
};
pub use crate::error::{ErrorCode, RedesError};
pub use crate::export::revision_summary;
pub use crate::geom::{P2, P3, closest_on_segment};
pub use crate::model::{
    COTA_SOLERA, Dato, ElementId, EstadoObjeto, EstadoProyecto, JournalEntry, Link,
    NO_DECLARED_HEIGHTS, Node, PipeDrawing, Project, SIN_DATO, journal_identity,
};
pub use crate::pinned_element::UndoCopies;
pub use crate::project_io::{
    CopyNotRemoved, ProjectHold as ProyectoRetenido, Saved, find_upwards, find_upwards_in,
    hold as retener_proyecto, load as abrir, load_from as abrir_de,
    revision_on_disk as revision_en_disco, save as guardar, save_held as guardar_retenido,
    save_if_unchanged as guardar_si_no_cambio,
    save_if_unchanged_keeping as guardar_si_no_cambio_conservando, save_in as guardar_en,
    store_pyramid_cache,
};
pub use crate::project_io::{RESCUE_SCHEMA as ESQUEMA_RESCATE, rescue_path as ruta_de_rescate};
pub use crate::redes_err;
pub use crate::rescue::{
    RescueFile as Rescate, read_rescue as leer_rescate, read_rescue_from as leer_rescate_de,
    remove_rescue as borrar_rescate, remove_rescue_in as borrar_rescate_en,
    write_rescue as escribir_rescate, write_rescue_in as escribir_rescate_en,
};
pub use crate::revision::ErrorRevision;
pub use crate::session::{
    Efecto, Importados, InformeImportacion, Sesion, aplicar, aplicar_con, aplicar_con_bibliotecas,
};
pub use crate::sources::{Fuentes, FuentesDisco, FuentesEnCarpeta, FuentesMemoria, Lectura};
pub use crate::storage::{DiskStorage, MemoryStorage, Storage, StorageLock, StoredFile, folder_of};
pub use crate::undo::History;

/// A batch of commands, `redes.comandos/1` (F15-14f, D58), and the fields of each `op`.
pub mod lote {
    pub use crate::base::{COMMAND_SPECS, CommandField, CommandSpec};
    pub use crate::session::{
        BATCH_SCHEMA, BatchFailure, apply_batch, apply_batch_in_layers, parse_batch,
    };
}

/// The project's own checks against the rules the user brings (D4: nothing is computed).
pub mod validar {
    pub use crate::validar::{
        Hallazgo, Informe, REDES_REFERENCE, REGLAS, Severidad, regla_desconocida, rules_file_label,
        validar,
    };
}

/// Longitudinal profile of a run of pipes, read from the design.
pub mod perfil {
    pub use crate::perfil::{
        Perfil, PerfilError, PozoPerfil, SurfaceLine, TramoPerfil, colector_de, collector_through,
        desde_pozos, desde_tramos,
    };
    pub use crate::surfaces::surface_colour_hex;
}

/// Quantities read from the design and the models, and the bill of components (D3, D24).
pub mod cantidades {
    pub use crate::breakdown::{
        BREAKDOWN_SUFFIX, Component, bill_csv, object_breakdown, project_bill, quantity_text,
    };
    pub use crate::cantidades::{
        Fila, GRID_OF_PROJECT_CRS, LengthMeasure, NO_DECLARED_DENSITY, Weight, a_csv, de_modelos,
        discrepancias, longitudes, node_weight, pesos, por_familia, sin_peso, totales,
    };
    pub use crate::deliverables::{
        ALL_QUANTITIES, quantity_rows, unreadable_measures, write_quantities_csv,
    };
}

/// What the inspector lists of one object: its attributes, fields and lengths with their source
/// (F18-03, D63), and the lines of its baked piece and of its breakdown (D20, D24).
pub mod inspector {
    pub use crate::cantidades::node_weight_text;
    pub use crate::inspector_values::{
        HISTORY_ROWS, NO_HISTORY, flume_function, history_line, object_history,
        survey_density_text, terrain_counts, typed_code_history,
    };
    pub use crate::object_card::{
        CardContext, CardElement, CardKind, CardRow, CardSection, CardValue, NO_ELEMENT,
        ObjectCard, catalogue_title_line, delivery_line, drawing_note_line, element_source_line,
        no_catalogue_line, object_card, object_card_in, piece_source_line,
    };
    pub use crate::object_sheet::{
        DECLARED_LENGTH, FROM_DECLARED_VERTICES_3D, FROM_DECLARED_VERTICES_PLAN,
        FROM_DESIGN_ELEVATIONS, FROM_PIECE_MESH, SOME_DELIVERY, SheetRow, delivery_source,
        elevation, height_reference_row, imported_data, length_note, link_attributes, link_fields,
        link_lengths, node_attributes, node_measures, provenance_rows,
    };
    pub use crate::piece_labels::{
        PieceLine, adaptable_lines, breakdown_line, breakdown_weight_line, missing_breakdown_line,
        piece_lines,
    };
}

/// The review record (D2, D43).
pub mod acta {
    pub use crate::acta::Acta;
    pub use crate::deliverables::{ActaFormat, acta_now, write_acta};
}

/// Back to the CAD and to other viewers: DXF, GeoJSON and glTF.
pub mod exportar {
    pub use crate::base::catalogue::Network;
    pub use crate::deliverables::{
        DEFAULT_PROFILE_STEP_M, GlbWritten, glb_bytes, write_all_profiles, write_file, write_glb,
    };
    pub use crate::export::{
        CONTOUR_INDEX_LAYER, CONTOUR_INTERMEDIATE_LAYER, CONTOUR_LABEL_LAYER, DrawnProfile,
        DxfExport, DxfExtras, DxfWritten, ExportScope, GeojsonExport, GeojsonWritten,
        PLAN_TEXT_STYLE, PROFILE_GRID_LAYER, PROFILE_GROUND_LAYER, PROFILE_TABLE_LAYER,
        PROFILE_TEXT_STYLE, PROFILE_TITLE_LAYER, PlanExport, PlanSymbol, PlanWritten,
        ProfileExport, ProfileScales, ProfilesWritten, SURVEY_EDGE_LAYER, TERRAIN_LAYER,
        TerrainMesh, collector_of, collectors, dxf_text, export_dxf_as, export_geojson_as,
        export_plan_as, export_profiles_as, geojson_text, plan_text, profiles_text,
    };
    pub use crate::gltf::{OpcionesGltf, contar_primitivas, exportar_glb};
}

/// Projected coordinate systems and reprojection (D25).
pub mod crs {
    pub use crate::crs::{
        Crs, Reprojection, SUPPORTED, TRANSFORMATIONS, export_reprojection, latitude_longitude,
    };
}

/// What is drawn: the painter's scene, the camera, the layers, the works window and the pieces.
pub mod escena {
    pub use crate::mallas::CachePiezas;
    pub use crate::parts::{Material, Mesh, Parte};
    pub use crate::piece_inputs::fallback_drawing_notes;
    pub use crate::pipe_layout::{PieceKind, PipePieces, PipeSegment, drawn_axis_local};
    /// The amber marks of the pipes that come into a valve from the side (VR-06, D154).
    pub use crate::routing::SidePipeMarks;
    pub use crate::section_plane::SectionPlane;
    pub use crate::seleccion::RejillaSeleccion;
    pub use crate::validar::drawing_notes;
    pub use crate::view::{
        Camera, Etiqueta, Layers, ModelPiece, ModelPieces, NetworkLayer, Opciones, Prim,
        ReviewFilter, Scene, SurfaceOverlay, build, build_opts, build_with_library,
        distant_link_lines, etiquetas, filtered_node_marks, pieza_con_detalle, selection_frame_box,
        side_pipe_marks,
    };
    pub use crate::works_footprints::footprints;
    pub use crate::works_window::{
        DEFAULT_MARGIN_M, EDGE_LEVEL, Footprint, MAX_MARGIN_M, PieceExtent, TRANSLUCENT_ALPHA,
        WorksMask, WorksStyle, WorksVisible,
    };

    /// The 3D pass with depth: draw plan, budgets and detail by distance (F21-11).
    pub mod pase3d {
        pub use crate::scene_lod::{Focus, SceneDetail, reduced_model};
        pub use crate::scene3d::{
            DrawPlan, GPU_BUDGET, INSTANCE_BYTES, LOD_BOX, LOD_FULL, LOD_SIMPLE, LodMemory,
            NearMesh, PlacedModel, PlanOptions, Scene, VERTEX_BYTES, plan_with, px_per_metre,
        };
    }
}

/// The terrain and the other surfaces: model, look, tiles, contours, quality and smoothing.
pub mod terreno {
    pub use crate::surfaces::{SURFACE_OPACITY, SurfaceImport, surface_colour};
    pub use crate::terrain::lod::{LodView, SelectedTile, TerrainPyramid};
    pub use crate::terrain::{
        SurfacePoint, Survey, SurveyChain, SurveyPoint, SurveyPoints, Terrain, VerticalDatum,
    };
    pub use crate::terrain_look::{
        GPU_UNIFORM_FLOATS, Ramp, SINGLE_COLOUR, TerrainLook, terrain_height_range,
    };

    /// Contour lines (F21-05).
    pub mod curvas {
        pub use crate::terrain_contours::{
            ContourOverlay, ContourSet, ContourSettings, INDEX_EVERY, INDEX_OPACITY,
            INDEX_WIDTH_PX, INTERMEDIATE_OPACITY, INTERMEDIATE_WIDTH_PX, INTERVALS_M, LINE_COLOUR,
            MIN_INTERVAL_M, SEGMENT_BYTES, gpu_segments, labels, shows_intermediate,
        };
    }

    /// Survey quality: sparse zones, spikes and repeated points.
    pub mod calidad {
        pub use crate::terrain_quality::{
            DEFAULT_DENSITY_CELL_M, DEFAULT_MAX_EDGE_M, DEFAULT_SAME_PLACE_M, DEFAULT_SPIKE_M,
            MAX_EDGE_STEPS_M, QualityOptions, SPARSE_COLOUR, SPARSE_MASK_SIDE, SPARSE_OPACITY,
            SparseMask, SurveyQuality, WARNING_CODES, assess, long_triangle_count,
        };
    }

    /// The ranges a `vista_terreno` admits: the saneo of a `.redes` read and the strict check of
    /// an order share them (Paridad CLI–app).
    pub mod rangos {
        pub use crate::base::{INDEX_EVERY_RANGE, LookOutOfRange};
    }

    /// Drawn smoothing of the terrain (presentation only).
    pub mod suavizado {
        pub use crate::terrain_smoothing::{
            MAX_OFFSET_FRACTION, MAX_OFFSET_M, MIN_SPLIT_EDGE_M, SmoothedSize, choose_smoothed,
            is_smoothed_key, node_of_key, smoothed_key, smoothed_tile_chunks, smoothing_lift,
        };
    }

    /// Terrain tiles and their GPU residency.
    pub mod teselas {
        pub use crate::terrain_tiles::{
            TERRAIN_TOLERANCE_PX, TERRAIN_TRIANGLE_BUDGET, TILE_VERTEX_BYTES, TileChunk,
            TileResidency, UPLOAD_CAP, chunks_bytes, lod_view, order_by_focus, parents,
            selected_triangles, split_budget, tile_cache_budget, tile_chunks, tiles_to_draw,
            uploads_this_frame,
        };
    }
}

/// The orthophoto: its report, tile file and selection by distance (F21-03); it is imported with
/// `Comando::ImportarOrtofoto`.
pub mod ortofoto {
    pub use crate::ortho_file::{
        OrthoStore, PhotoTile, Rgba, RgbaImage, SLOT_PX, file_name, halve,
    };
    pub use crate::ortho_lod::{
        PhotoView, SLOT_BYTES, TileHeights, index_cells, index_size, order_for_loading,
        photo_slots, select_photo_tiles,
    };
    pub use crate::orthophoto::{OrthoReport, Orthophoto, PhotoSettings, WARNING_CODES};
}

/// What other applications deliver: plan, own DXF, survey and LAS cloud (D5, D18). They go in
/// as `Comando`s through `aplicar_con` (F15-14d); this module carries what those commands ask.
pub mod importar {
    pub use crate::ingest::{EPOCH_MIX, ImportReport, SourceCrs};
    pub use crate::las::{LasOptions, ThinningRule};
    pub use crate::survey::{SurveyReport, WARNING_CODES, on_import_stage};
}

/// The manufacturer's catalogue `redes.catalogo/1` (D22), imported with
/// `Comando::ImportarCatalogo`.
pub mod catalogo {
    pub use crate::catalogue::{
        AssignedCatalogue, Assignment, CatalogueReport, NO_MANUFACTURER_SPEC, Network,
        catalogue_of_link, catalogue_of_node, check_declared_network, parse_catalogue,
    };
}

/// A new delivery of the same network over the project (D9).
pub mod reimportar {
    pub use crate::deliverables::reimport_command;
    pub use crate::reimportar::{Formato, Informe, preparar};
}

/// The app's own preferences, kept in the user's Redes folder and never in the `.redes` (VR-08,
/// D-2 (a)).
pub mod preferencias {
    pub use crate::preferences::{AppPreferences, read_preferences, write_preferences};
}

/// Differences between two projects.
pub mod diferencias {
    pub use crate::diff::{Clase, Diff, Opciones, a_csv, comparar};
}

/// Families of objects and their sheets.
pub mod familias {
    pub use crate::families::{AttrType, Category, Value, caps, families, family};
    pub use crate::family_key::Family;
    pub use crate::family_sheet::{
        INDEX_FILE, NO_SHEET, SHEETS_DIR, Sheet, SheetIndex, SheetLine, WHOLE_FAMILY, find_sheet,
        find_topic_sheets, sheets_dir_from, topic_sheets,
    };
}

/// The piece library: models, baking with Blender, breakdowns and the shared library (D14–D16,
/// D24, F20-13).
pub mod biblioteca {
    pub use crate::bake::{
        CACHE_DIR, EXTRAS_PREFIX, LoadedRecipe, ORIGIN_DESIGN, ORIGIN_NONE, ORIGIN_RECIPE,
        ORIGIN_RECIPE_CITED, ORIGIN_RECIPE_UNSOURCED, ORIGIN_RIM_MINUS_INVERT, ORIGINS_EXTRA,
        ParamSet, ParamSource, Placement, SPEC_EXTRA, Unanchored, bake_jobs_file, bake_recipe_dir,
        baked_entry, cached_blend, cached_breakdown, cached_glb, model_placement, node_connections,
        origin_is_sourced, piece_anchors, piece_library_line, piece_origins, piece_source,
        staged_piece,
    };
    pub use crate::biblioteca::{
        ANCLA_SOLERA, Biblioteca, Entrada, Expectativa, Gravedad, PROJECT_LIBRARY_SCHEMA,
        anclas_de_glb, anclas_normalizadas, cantidades_glb, color_sugerido, leer_glb, mesh_objects,
        normalizar_glb, revisar, triangulos_de_glb,
    };
    pub use crate::breakdown::BREAKDOWN_SCHEMA;
    pub use crate::gltf::{Vertice, glb_desde_vertices};
    pub use crate::library_assembly::{
        Assembly, AssemblyComponent, AssemblyError, AssemblyNode, ElementKey, MAX_ASSEMBLY_DEPTH,
        MAX_RESOLVED_INSTANCES, Parameters, PlacedInstance, RouteStep, Transform, UsedElement,
        resolve_assembly, route_text,
    };
    pub use crate::library_element::{
        ELEMENT_SCHEMA, ElementCheck, ElementError, ElementWarning, MANIFEST_FILE, SOURCE_FOLDER,
        WARNING_CODES, check_element, triangle_cap,
    };
    pub use crate::library_layers::{
        COMPANY_ELEMENTS_DIR, ElementRef, INDEX_FILE, INDEX_SCHEMA, Imported, IndexEntry,
        IndexState, Layer, LayerCheck, LayerIndex, LayerWarning, Library, LibraryRoots,
        OFFICIAL_LIBRARY_ENV, OFFICIAL_PACKAGE_DIR, RECIPE_CONTRACT_SUFFIX, Resolution, Resolved,
        RootsFromEnvironment, USER_LIBRARY_ENV, Version, VersionRequest, check_layer,
        import_element, layer_recipes, library_roots, write_index,
    };
    pub use crate::library_layers::{
        SHADOWED_WARNING, STALE_INDEX_WARNING, UNREADABLE_ELEMENT_WARNING,
        WARNING_CODES as LAYER_WARNING_CODES,
    };
    pub use crate::library_manifest::{
        ImportedPiece, MANIFEST, PieceRequest, import_piece, prune_stale_pieces,
        record_baked_pieces,
    };
    pub use crate::library_pin::{
        AlteredElement, ELEMENT_NOT_FOUND_WARNING, WARNING_CODES as PIN_WARNING_CODES,
        altered_elements,
    };
    pub use crate::library_placement::{
        ELEMENT_EXTRA, ELEMENT_PIECE_PREFIX, ElementPlacement, damaged_copies, drawn_piece_id,
        draws_element, element_pieces, element_placement, pinned_element_of,
    };
    pub use crate::library_ref::REFERENCE_FORM;
    pub use crate::pinned_element::{
        NodeElement, PINNED_ELEMENTS_DIR, PinnedConnection, PinnedElement, PinnedSheet,
    };
    pub use crate::shared_cleanup::{
        Leftover, SharedSurvey, UnusedPiece, clean_shared, survey_shared,
    };
    pub use crate::shared_library::{
        CatalogueSet, SHARED_LIBRARY_ENV, catalogue_sets, library_root, unreadable_manifest,
        valve_sets,
    };
    pub use crate::user_piece::{
        PIECE_UNITS, Problem, check_user_breakdown, invalid_breakdown_reason,
        missing_breakdown_reason,
    };
}

/// The project as a Blender scene (F19-01, D75): the scene text `build_scene.py` builds a
/// `.blend` from.
pub mod escena_blender {
    pub use crate::blender_scene::{
        BLENDER_SCENE_SCHEMA, BlenderScene, BlenderSceneRequest, LOCAL_HEIGHTS_WARNING,
        LocalCoordinates, SCENE_CONTRACT, SCENE_SCRIPT, SceneSummary, blender_scene,
    };
}

/// The project as IFC 4.3 for Bonsai (F19-02, D77): the text `export_ifc.py` writes the `.ifc`
/// from, with IfcOpenShell.
pub mod ifc {
    pub use crate::ifc_scene::{
        IFC_CONTRACT, IFC_RELEASE, IFC_SCENE_SCHEMA, IFC_SCRIPT, IfcClass, IfcScene, IfcSummary,
        PROXY_ENTITY, UNREADABLE_STAGE_WARNING, UnreadableStage, WARNING_CODES, ifc_class,
        ifc_scene,
    };
}

/// Demonstration projects and synthetic benches (feature `demos`, F15-07).
#[cfg(feature = "demos")]
pub mod demos {
    pub use crate::demo::{plantilla, project};
    pub use crate::demo_cadena::cadena;
    pub use crate::demo_catalog::{catalogo, catalogo_completo};
    pub use crate::demo_city::ciudad;
    pub use crate::demo_las::{LasCrs, LasLayout, LasSite, write_site_las};
    pub use crate::demo_orthophoto::{SYNTHETIC_NOTE, write_synthetic};
    pub use crate::demo_surface::add_proposed_surface;
    pub use crate::demo_terrain::{
        BENCH_SEED, BenchSurvey, SITE_CRS, bench_network_plan, bench_survey, query_points,
        row_link_codes, write_grid_json,
    };
}
