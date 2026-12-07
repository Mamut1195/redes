//! Redes — visor 3D (Rune).
//!
//! No calcula nada: dibuja el modelo que importó la CLI, deja revisarlo y aprobarlo, y lo
//! entrega en DXF. La escena 3D sale de `redes_core::view`, la misma que usa `redes vista`.
//!
//! `cargo run -p redes-app` · `-- --snap vista.png --scene iso` · `-- --tree arbol.json`

// F15-10: a malformed input or a poisoned lock never panics outside the tests; F15-10b: nor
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

mod banco_terreno;
#[cfg(test)]
mod cli_equals_app;
mod contour_gpu;
mod detail;
mod gpu3d;
mod gpu_choice;
mod modelos;
mod observaciones;
mod ortho_gpu;
mod perfil_panel;
mod piece_labels;
mod saving;
mod sheet_link;
mod surface_gpu;
mod surfaces_panel;
mod terrain_gpu;
mod validacion;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use redes_core::api::escena::{
    Camera, Layers, Opciones, Prim, RejillaSeleccion, Scene, WorksMask, WorksStyle, WorksVisible,
};
use redes_core::api::familias::{Family, family};
use redes_core::api::terreno::calidad::SparseMask;
use redes_core::api::terreno::curvas::{ContourOverlay, ContourSet};
use redes_core::api::terreno::{Ramp, Terrain, TerrainLook, terrain_height_range};
use redes_core::api::{self, ElementId, EstadoObjeto, Project};
use rune::tok::type_;
use rune::{
    AppSpec, Color, Cx, Drag, El, LineCap, Phase, PointerButton, ScrollSpec, Shape, Tx, WheelEvent,
    canvas, col, el, row, text,
};
use std::path::PathBuf;

// ---------------------------------------------------------------------------------------------
// Paleta

const BG: Color = Color {
    r: 0.062,
    g: 0.068,
    b: 0.082,
    a: 1.0,
};
const AL: Color = Color {
    r: 0.87,
    g: 0.60,
    b: 0.31,
    a: 1.0,
};
const AP: Color = Color {
    r: 0.33,
    g: 0.63,
    b: 0.96,
    a: 1.0,
};
const PANEL: Color = Color {
    r: 0.100,
    g: 0.107,
    b: 0.124,
    a: 1.0,
};
const PANEL_HI: Color = Color {
    r: 0.145,
    g: 0.152,
    b: 0.174,
    a: 1.0,
};
const LINE: Color = Color {
    r: 0.185,
    g: 0.194,
    b: 0.220,
    a: 1.0,
};
const INK: Color = Color {
    r: 0.910,
    g: 0.920,
    b: 0.945,
    a: 1.0,
};
const DIM: Color = Color {
    r: 0.560,
    g: 0.588,
    b: 0.645,
    a: 1.0,
};
const OK: Color = Color {
    r: 0.360,
    g: 0.900,
    b: 0.560,
    a: 1.0,
};
const WARN: Color = Color {
    r: 0.980,
    g: 0.760,
    b: 0.300,
    a: 1.0,
};
const ERR: Color = Color {
    r: 0.980,
    g: 0.420,
    b: 0.400,
    a: 1.0,
};

// ---------------------------------------------------------------------------------------------
// Estado

/// Rejilla (m) del proxy de los modelos de biblioteca sin pase 3D (F6-05).
const PASO_PROXY: f32 = 0.05;

struct State {
    project: Arc<Project>,
    cam: Camera,
    scene: Scene,
    /// Terreno aligerado para dibujar (el TIN completo se reserva a consultas).
    display: Option<Terrain>,
    /// `display` is a cut of the pyramid (not the thinned stand-in used while it is built).
    display_from_pyramid: bool,
    layers: Layers,
    sel: Option<String>,
    cursor: [f32; 2],
    /// Tamaño del viewport en puntos (lo reporta `on_layout`).
    viewport: [f32; 2],
    fitted: bool,
    /// Archivo del proyecto, si se abrió desde disco.
    path: Option<PathBuf>,
    /// Hay cambios de revisión sin guardar.
    dirty: bool,
    /// Edits made since the window opened: a save clears `dirty` only if it wrote the last one.
    edits: u64,
    /// Writes the project on a worker thread (F15-09).
    saver: saving::Saver,
    /// Último `dx/dy` aplicado del gesto (los de `Drag` son acumulados desde la pulsación).
    drag_last: [f32; 2],
    /// Modos de detalle: corte, explosión y foco.
    opts: Opciones,
    /// The only way the window changes the project (F15-14c): each command is journalled and
    /// undone from here, 20 steps by differences (F14-08). `project` is its shared copy.
    sesion: api::Sesion,
    /// Aviso breve en la barra de estado.
    aviso: Option<String>,
    /// The GPU view is on: the default (F21-11), off with `--cpu` or without an adapter.
    gpu3d: bool,
    /// Which adapter draws, or why the painter does.
    adapter: gpu_choice::AdapterStatus,
    /// Detail of the GPU view: the user's setting and the automatic controller.
    detail: detail::Detail,
    /// What the network's levels are with this camera, for «Rendimiento» (F21-12).
    levels_line: String,
    /// The user closed the no-graphics-card warning.
    no_gpu_warning_closed: bool,
    /// Geometría compartida con el compositor GPU.
    geom: Arc<Mutex<gpu3d::Geometry>>,
    /// De qué se generó la malla del pase 3D: si no cambia, la cámara no la regenera (F14-02).
    clave_malla: Option<ClaveMalla>,
    /// Rectángulo del lienzo en puntos (x, y, ancho, alto): el pase 3D se limita a él.
    canvas_rect: [f32; 4],
    /// Caché de mallas de la biblioteca (un `.glb` se lee una vez).
    modelos: modelos::Cache,
    /// Mallas paramétricas por pieza (F14-06): una pieza sin cambios no se vuelve a generar.
    piezas: redes_core::api::escena::CachePiezas,
    /// Manifiesto del proyecto y su carpeta, si declara biblioteca. En `Arc`: se comparte, no se
    /// clona en cada reconstrucción (F14-06).
    bib: Option<(
        std::path::PathBuf,
        Arc<redes_core::api::biblioteca::Biblioteca>,
    )>,
    /// Aviso de política de dibujo (modelos pesados sin `--gpu3d`).
    aviso_modelos: Option<String>,
    /// Aviso del pase 3D cuando la escena no cabe en el tope de GPU (el compositor baja el tope
    /// al límite del dispositivo y regenera la escena).
    aviso_gpu: Option<String>,
    /// Perfil longitudinal abierto desde el inspector de un tramo (F13-02).
    perfil: Option<redes_core::api::perfil::Perfil>,
    /// Última validación geométrica (F13-01).
    validacion: validacion::Panel,
    /// Campo de texto del inspector para observar o cerrar observaciones (F13-03).
    obs_texto: rune::TextEdit,
    /// Rejilla de selección de la cámara actual (F14-07); `None` tras cada `rebuild`.
    rejilla: Option<RejillaSeleccion>,
    /// How the terrain looks (F21-01): the project's, or the command line's for a capture until the
    /// user changes it (`aspecto_terreno`, F15-14c).
    terrain_look: TerrainLook,
    /// Lowest and highest point of the terrain, for the ramp and its legend.
    terrain_heights: Option<(f64, f64)>,
    /// Which works the terrain leaves visible and with what margin (F21-09).
    works_visible: WorksVisible,
    works_margin_m: f64,
    /// How the ground shows over them (F21-09b): translucent unless the user picks a hole.
    works_style: WorksStyle,
    /// The contour lines of the terrain at the chosen interval, traced on demand (F21-02).
    contour_set: Option<Arc<ContourSet>>,
    /// The window those make, and what it was made from: a camera move does not remake it.
    works_window: Option<Arc<WorksMask>>,
    works_key: Option<WorksKey>,
    /// The sparse zones the «Densidad» layer marks, built from the full TIN when it is on (F21-04).
    sparse_mask: Option<Arc<SparseMask>>,
    /// Surfaces other than the reference the user hid (F21-07); the view's only, not saved.
    hidden_surfaces: std::collections::BTreeSet<String>,
    /// The painter's cut of each shown surface and whether it came from its pyramid.
    surface_displays: HashMap<String, (bool, Arc<Terrain>)>,
}

/// What the works window depends on.
#[derive(Clone, Debug, PartialEq)]
struct WorksKey {
    project: usize,
    revision: u64,
    scope: WorksVisible,
    selected: Option<String>,
    margin_m: f64,
    nodes: bool,
    agua: bool,
    alcantarillado: bool,
    edificios: bool,
    library: bool,
}

impl WorksKey {
    fn of(s: &State) -> WorksKey {
        WorksKey {
            project: Arc::as_ptr(&s.project) as usize,
            revision: s.project.revision,
            scope: s.works_visible,
            selected: (s.works_visible == WorksVisible::AroundSelection)
                .then(|| s.sel.clone())
                .flatten(),
            margin_m: s.works_margin_m,
            nodes: s.layers.nodos,
            agua: s.layers.agua,
            alcantarillado: s.layers.alcantarillado,
            edificios: s.layers.edificios,
            library: s.bib.is_some(),
        }
    }
}

/// The works window's grid has at most this many cells a side: a texture every adapter Rune opens
/// can hold.
const WORKS_MASK_SIDE: u32 = 4096;
/// The «Densidad» layer's grid, likewise.
const SPARSE_MASK_SIDE: u32 = 4096;

/// Lo que define la malla del pase 3D. La cámara, la selección y los modos de detalle no entran:
/// la malla se dibuja con su color de material y la exageración vertical va en la matriz.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ClaveMalla {
    /// Identidad del proyecto: cambia al deshacer o al sustituirlo entero.
    proyecto: usize,
    /// Revisión del journal: cambia con cada edición confirmada, aunque el `Arc` sea el mismo.
    revision: u64,
    terreno: bool,
    agua: bool,
    alcantarillado: bool,
    edificios: bool,
    /// La biblioteca se resuelve al primer `rebuild`: al llegar hay que añadir sus modelos.
    biblioteca: bool,
}

impl ClaveMalla {
    fn de(s: &State) -> ClaveMalla {
        ClaveMalla {
            proyecto: Arc::as_ptr(&s.project) as usize,
            revision: s.project.revision,
            terreno: s.layers.terreno,
            agua: s.layers.agua,
            alcantarillado: s.layers.alcantarillado,
            edificios: s.layers.edificios,
            biblioteca: s.bib.is_some(),
        }
    }
}

impl State {
    fn new() -> State {
        let (project, path, error_carga) = load_project();
        State::open(project, path, error_carga)
    }

    /// The window over `project`, read from `path` if it has one.
    fn open(mut project: Project, path: Option<PathBuf>, error_carga: Option<String>) -> State {
        // F15-08: the core reads no environment; D2 decides here whether the journal names anyone.
        project.set_journal_user(redes_core::api::journal_identity(|k| std::env::var(k).ok()));
        let mut cam = Camera::default();
        // Coherente con `canvas_rect` inicial: si no, el primer frame (y cualquier `--snap`)
        // sale con el aspecto de la ventana y el modelo estirado.
        cam.viewport = [742.0, 714.0];
        cam.fit(&project);
        if let Some(t) = &project.terrain
            && t.tris.len() <= TERRAIN_BUILT_IN_PLACE
        {
            t.ensure_pyramid();
        }
        let display = project.terrain.as_ref().map(painter_terrain);
        let display_from_pyramid = project
            .terrain
            .as_ref()
            .is_some_and(|t| t.pyramid().is_some());
        // La ciudad en ladera se lee mejor con algo más de exageración vertical.
        cam.z_scale = if project.entorno.is_some() { 2.6 } else { 2.0 };
        // La escena se arma en el `rebuild` del final, ya con el modo de dibujo decidido.
        let scene = Scene::default();
        // Unit tests have no compositor: they draw with the painter.
        let gpu_wanted = !cfg!(test) && gpu3d::wanted();
        let detail = detail::Detail::with_setting(detail::DetailSetting::from_env());
        let geometry = gpu3d::Geometry {
            detail: detail.current(),
            ..Default::default()
        };
        let project = Arc::new(project);
        let mut estado = State {
            sesion: api::Sesion::con_historial(Arc::clone(&project), Default::default()),
            project,
            cam,
            scene,
            display,
            display_from_pyramid,
            layers: Layers::default(),
            sel: None,
            cursor: [0.0, 0.0],
            viewport: [742.0, 714.0],
            fitted: false,
            path,
            dirty: false,
            edits: 0,
            saver: saving::Saver::default(),
            drag_last: [0.0, 0.0],
            opts: Opciones::default(),
            gpu3d: gpu_wanted,
            adapter: if gpu_wanted {
                gpu_choice::AdapterStatus::Waiting
            } else {
                gpu_choice::AdapterStatus::NotWanted
            },
            detail,
            levels_line: String::new(),
            no_gpu_warning_closed: false,
            aviso: error_carga,
            geom: Arc::new(Mutex::new(geometry)),
            clave_malla: None,
            // Estimación para el primer frame (el layout aún no ha corrido): 1280×800 con los
            // paneles de 214 y 292 pt. `on_layout` la sustituye por el rectángulo real.
            canvas_rect: [230.0, 51.0, 742.0, 714.0],
            modelos: modelos::Cache::default(),
            piezas: Default::default(),
            bib: None,
            aviso_modelos: None,
            aviso_gpu: None,
            perfil: None,
            validacion: Default::default(),
            obs_texto: rune::TextEdit::new(""),
            rejilla: None,
            terrain_look: TerrainLook::default(),
            terrain_heights: None,
            works_visible: WorksVisible::None,
            works_margin_m: api::escena::DEFAULT_MARGIN_M,
            works_style: WorksStyle::default(),
            contour_set: None,
            works_window: None,
            works_key: None,
            sparse_mask: None,
            hidden_surfaces: surfaces_panel::hidden_from_args(rune::extra_args()),
            surface_displays: HashMap::new(),
        };
        estado.terrain_heights = estado.project.terrain.as_ref().map(terrain_height_range);
        estado.terrain_look =
            look_from_args(estado.project.effective_terrain_look(), rune::extra_args());
        // Modo rayos X por línea de comandos (útil para capturas y para los agentes).
        if rune::extra_args().iter().any(|a| a == "--rayos-x") {
            estado.opts.rayos_x = true;
        }
        if terrain_hidden_by(rune::extra_args()) {
            estado.layers.terreno = false;
        }
        (estado.works_visible, estado.works_margin_m) = works_from_args(
            (estado.works_visible, estado.works_margin_m),
            rune::extra_args(),
        );
        estado.works_style = works_style_from_args(estado.works_style, rune::extra_args());
        build_pyramid_in_background(&estado.project, estado.path.clone());
        prepare_terrain_in_background(&estado.project, gpu_wanted);
        estado.prepare_shown_surfaces();
        estado.rebuild();
        estado
    }

    /// The reference surface changed (F21-07): the painter's copy, the heights of the ramp and
    /// what was traced on the former one are remade for it.
    fn reference_changed(&mut self) {
        if let Some(t) = &self.project.terrain
            && t.tris.len() <= TERRAIN_BUILT_IN_PLACE
        {
            t.ensure_pyramid();
        }
        self.display = self.project.terrain.as_ref().map(painter_terrain);
        self.display_from_pyramid = self
            .project
            .terrain
            .as_ref()
            .is_some_and(|t| t.pyramid().is_some());
        self.terrain_heights = self.project.terrain.as_ref().map(terrain_height_range);
        self.contour_set = None;
        self.sparse_mask = None;
        build_pyramid_in_background(&self.project, self.path.clone());
        prepare_terrain_in_background(&self.project, self.gpu3d);
    }

    /// The pyramid built in the background is ready: the painter swaps its thinned copy for it.
    fn take_ready_pyramid(&mut self) {
        let Some(t) = &self.project.terrain else {
            return;
        };
        if !self.display_from_pyramid && t.pyramid().is_some() {
            self.display = Some(painter_terrain(t));
            self.display_from_pyramid = true;
        }
    }

    /// Saves a snapshot of the project on a worker thread (F15-09) and returns at once; the
    /// window learns how it went in `take_finished_save`.
    ///
    /// The write stays atomic and refuses NaN (`project_io::save`). A former version wrote the
    /// live file on a thread and set `dirty = false` without waiting: a failed write left the
    /// window saying «guardado» and a reader could see 0 bytes.
    fn save(&mut self) {
        let Some(path) = self.path.clone() else {
            self.aviso = Some(
                "Este proyecto no tiene archivo: usa `redes proyecto nuevo --crs --salida`".into(),
            );
            return;
        };
        self.aviso = Some(saving_notice(&path));
        self.saver
            .request(Arc::clone(&self.project), path, self.edits);
    }

    /// Applies the saves that ended; true when the window changed.
    fn take_finished_save(&mut self) -> bool {
        let mut changed = false;
        while let Some(finished) = self.saver.take_finished() {
            self.apply_save(finished);
            changed = true;
        }
        changed
    }

    /// Closing the window waits for the save in flight and the queued one: no file is lost.
    fn finish_saving(&mut self) {
        for finished in self.saver.wait() {
            self.apply_save(finished);
        }
    }

    fn apply_save(&mut self, finished: saving::Finished) {
        let saving::Finished { path, edit, result } = finished;
        self.aviso = Some(match result {
            Ok(()) => {
                if edit == self.edits {
                    self.dirty = false;
                }
                format!("Guardado {}", path.display())
            }
            Err(e) => format!("No se pudo guardar: {e}"),
        });
        if self.saver.is_saving() {
            self.aviso = Some(saving_notice(&path));
        }
    }

    /// Something the user changed that the next save writes.
    pub(crate) fn mark_edited(&mut self) {
        self.edits += 1;
        self.dirty = true;
    }

    /// Pone la vista al día tras cualquier cambio (cámara, capas, selección o proyecto).
    ///
    /// Sin pase 3D, el pintor necesita la escena entera proyectada para cada cámara. Con
    /// `--gpu3d` la escena del pintor no se dibuja: solo se recalculan las etiquetas y la matriz,
    /// y la malla se regenera únicamente si cambió lo que la define (F14-02).
    fn rebuild(&mut self) {
        self.take_ready_pyramid();
        self.cam.viewport = self.viewport;
        // La selección se proyecta con esta cámara y este proyecto: se rehace al primer clic.
        self.rejilla = None;
        let on_gpu = self.draws_on_gpu();
        if on_gpu {
            let prims = api::escena::distant_link_lines(
                &self.project,
                &self.cam,
                self.layers,
                self.sel.as_deref(),
            );
            self.scene = Scene {
                etiquetas: api::escena::etiquetas(
                    &self.project,
                    &self.cam,
                    self.layers,
                    self.sel.as_deref(),
                ),
                line_count: prims.len(),
                prims,
                ..Scene::default()
            };
        }
        // Manifiesto de la biblioteca: se resuelve una vez por proyecto.
        if self.bib.is_none() && self.project.biblioteca.is_some() {
            let dir = self
                .path
                .as_ref()
                .and_then(|p| p.parent())
                .map(|d| d.to_path_buf())
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            self.bib = modelos::biblioteca_del_proyecto(&self.project, &dir);
        }
        self.refresh_works_window();
        self.refresh_contour_set();
        self.refresh_sparse_mask();
        if let Ok(mut g) = self.geom.lock() {
            g.works_window = self.works_window.clone();
            g.works_style = self.works_style;
            g.contours = self.contour_set.clone();
            g.density = self.sparse_mask.clone();
        }
        let biblioteca_rota = self.bib.is_none() && self.project.biblioteca.is_some();
        self.aviso_modelos = biblioteca_rota
            .then(|| "El proyecto declara una biblioteca que no se pudo abrir".to_string());

        if !on_gpu {
            let (modelos, simplificados) = self.piezas_pintor();
            let tuberias = self.tuberias();
            let other_surfaces = self.painter_surfaces();
            let opts = Opciones {
                other_surfaces,
                terrain_look: Some(self.terrain_look),
                works_window: self.works_window.clone(),
                works_style: self.works_style,
                contours: self.contour_overlay(true),
                density: self.sparse_mask.clone(),
                ..self.opts.clone()
            };
            self.scene = api::escena::build_with_library(
                &self.project,
                self.display.as_ref(),
                &self.cam,
                self.layers,
                self.sel.as_deref(),
                &opts,
                &modelos,
                &tuberias,
            );
            if simplificados > 0 {
                self.aviso_modelos = Some(format!(
                    "{simplificados} objetos tienen un modelo de más de {} triángulos: sin la vista GPU se ven simplificados.",
                    modelos::TRIANGULOS_PINTOR
                ));
            }
        }

        if on_gpu {
            let clave = ClaveMalla::de(self);
            let instancias = if self.clave_malla != Some(clave) {
                let instancias = match &self.bib {
                    Some((carpeta, bib)) => {
                        modelos::instancias(&self.project, carpeta, bib, &mut self.modelos)
                    }
                    None => Vec::new(),
                };
                Some((instancias, self.tuberias()))
            } else {
                None
            };
            if let Ok(mut g) = self.geom.lock() {
                if let Some((instancias, tuberias)) = instancias {
                    g.load_with_models(
                        &self.project,
                        self.layers,
                        &instancias,
                        &tuberias,
                        &mut self.piezas,
                    );
                    self.clave_malla = Some(clave);
                    self.aviso_gpu = g.scene.warning.clone();
                }
                g.set_surfaces(&self.project, self.layers.terreno, self.surface_draws());
                g.terrain_look = self.terrain_look;
                g.set_camera(&self.cam);
                // La barra de estado cuenta los triángulos que dibuja la GPU con esta cámara.
                self.scene.tri_count = g.plan.triangles as usize + g.terrain_triangles();
                self.levels_line = detail::describe_levels(&g.plan);
            }
            self.refresh_contour_labels();
        }
    }

    /// The contours a view draws, when they are on and the pyramid is there. `trace_now`: the
    /// missing tiles are traced on the spot (the painter, a capture) instead of on the GPU's
    /// worker.
    fn contour_overlay(&self, trace_now: bool) -> Option<ContourOverlay> {
        Some(ContourOverlay {
            set: Arc::clone(self.contour_set.as_ref()?),
            settings: self.terrain_look.contours,
            trace_now,
        })
    }

    /// A new contour set when the interval or the surface changed (F21-02); none while they are
    /// off, so their memory goes.
    fn refresh_contour_set(&mut self) {
        let settings = self.terrain_look.contours;
        let terrain = self.project.terrain.as_ref().filter(|_| settings.shown);
        self.contour_set = match terrain {
            Some(t)
                if self
                    .contour_set
                    .as_ref()
                    .is_some_and(|s| s.fits(t, settings.interval_m)) =>
            {
                self.contour_set.take()
            }
            Some(t) => ContourSet::new(t, settings.interval_m).map(Arc::new),
            None => None,
        };
    }

    /// The «Densidad» layer's mask for the user's threshold (F21-04), remade only when the
    /// threshold or the surface changes; none while the layer is off, so its memory goes.
    fn refresh_sparse_mask(&mut self) {
        let settings = self.terrain_look.density;
        let terrain = self.project.terrain.as_ref().filter(|_| settings.shown);
        self.sparse_mask = match terrain {
            Some(t)
                if self
                    .sparse_mask
                    .as_ref()
                    .is_some_and(|m| m.fits(t, settings.max_edge_m)) =>
            {
                self.sparse_mask.take()
            }
            Some(t) => {
                let origin = redes_core::api::P2::new(self.project.origin.x, self.project.origin.y);
                Some(Arc::new(SparseMask::build(
                    t,
                    origin,
                    settings.max_edge_m,
                    SPARSE_MASK_SIDE,
                )))
            }
            None => None,
        };
    }

    /// The elevation labels of the index lines the GPU view draws, from the tiles already traced
    /// (a capture traces them here). The compositor calls it again when new tiles arrive.
    fn refresh_contour_labels(&mut self) {
        self.scene.contour_labels = Vec::new();
        if !self.draws_on_gpu() || !self.layers.terreno || !self.terrain_look.contours.labels {
            return;
        }
        let capture = std::env::args().any(|a| a == "--snap");
        let (Some(overlay), Some(t)) =
            (self.contour_overlay(capture), self.project.terrain.as_ref())
        else {
            return;
        };
        let nodes: Vec<u32> = match self.geom.lock() {
            Ok(g) => g.terrain_selection().iter().map(|s| s.node).collect(),
            Err(_) => return,
        };
        let o = self.project.origin;
        let cam = self.cam.clone();
        let (zr, k) = (cam.target[2], cam.z_scale);
        let to_local = move |q: redes_core::api::P3| [q.x - o.x, q.y - o.y, (q.z - zr) * k + zr];
        self.scene.contour_labels = api::terreno::curvas::labels(
            &overlay,
            t,
            &nodes,
            cam.viewport,
            &cam.proyector(),
            &to_local,
            self.works_window.as_deref(),
        );
    }

    /// Remakes the works window when what it depends on changed (F21-09).
    fn refresh_works_window(&mut self) {
        let key = WorksKey::of(self);
        if self.works_key.as_ref() == Some(&key) {
            return;
        }
        let extents = if key.scope == WorksVisible::None {
            HashMap::new()
        } else {
            self.baked_extents()
        };
        let footprints = api::escena::footprints(
            &self.project,
            self.layers,
            key.scope,
            key.selected.as_deref(),
            key.margin_m,
            &extents,
        );
        self.works_window = WorksMask::build(&footprints, WORKS_MASK_SIDE).map(Arc::new);
        self.works_key = Some(key);
    }

    /// The plan box of each baked piece in its node's frame, turned as it is placed.
    fn baked_extents(&mut self) -> HashMap<ElementId, api::escena::PieceExtent> {
        let Some((folder, bib)) = self.bib.clone() else {
            return HashMap::new();
        };
        let project = Arc::clone(&self.project);
        let mut extents = HashMap::new();
        for n in project.nodes.iter().filter(|n| !n.deleted) {
            let Some(id) = &n.modelo else { continue };
            let Some(piece) = bib.piezas.iter().find(|x| &x.id == id) else {
                continue;
            };
            let Some(mesh) = self.modelos.malla(&folder, piece) else {
                continue;
            };
            let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
            for v in mesh.iter() {
                for k in 0..2 {
                    lo[k] = lo[k].min(f64::from(v.pos[k]));
                    hi[k] = hi[k].max(f64::from(v.pos[k]));
                }
            }
            if lo[0] > hi[0] {
                continue;
            }
            let at = redes_core::api::biblioteca::model_placement(&project, n, piece);
            extents.insert(
                n.id,
                api::escena::PieceExtent {
                    lo,
                    hi,
                    rotation_deg: at.rotation_deg,
                },
            );
        }
        extents
    }

    fn choose_works_visible(&mut self, scope: WorksVisible) {
        self.works_visible = scope;
        self.rebuild();
    }

    fn choose_works_style(&mut self, style: WorksStyle) {
        self.works_style = style;
        self.rebuild();
    }

    fn change_works_margin(&mut self, step_m: f64) {
        self.works_margin_m = (self.works_margin_m + step_m).clamp(0.0, api::escena::MAX_MARGIN_M);
        self.rebuild();
    }

    /// The 3D pass draws: the GPU view is on and no mode only the painter draws (cut, explosion,
    /// X-ray) is active.
    fn draws_on_gpu(&self) -> bool {
        self.gpu3d && !needs_painter(&self.opts)
    }

    /// A frame of the compositor: the first one makes the adapter known (true then); the next
    /// ones feed the automatic detail with their time.
    fn on_gpu_frame(&mut self, device: &wgpu::Device, dt_s: f64) -> bool {
        if !matches!(self.adapter, gpu_choice::AdapterStatus::Found(_)) {
            self.adapter_found(gpu_choice::AdapterSummary::of(device));
            return true;
        }
        self.detail_frame(dt_s);
        false
    }

    /// One drawn frame of `dt_s` seconds for the automatic detail.
    fn detail_frame(&mut self, dt_s: f64) {
        if self.draws_on_gpu()
            && let Some(d) = self.detail.observe(dt_s * 1000.0)
        {
            self.set_terrain_detail(d);
        }
    }

    /// The detail starts where the adapter's class and limits say; an adapter that comes after
    /// the painter took over gives the GPU view back.
    fn adapter_found(&mut self, adapter: gpu_choice::AdapterSummary) {
        self.detail
            .start_for(adapter.class, adapter.max_buffer_size);
        self.adapter = gpu_choice::AdapterStatus::Found(adapter);
        self.gpu3d = true;
        self.set_terrain_detail(self.detail.current());
        self.rebuild();
    }

    /// No adapter after [`gpu_choice::NO_ADAPTER_AFTER_S`]: the painter draws. True when it
    /// switched.
    fn check_adapter(&mut self, seconds: f64) -> bool {
        use gpu_choice::AdapterStatus;
        if self.adapter != AdapterStatus::Waiting {
            return false;
        }
        self.adapter = AdapterStatus::Waiting.after(seconds);
        if self.adapter != AdapterStatus::Missing {
            return false;
        }
        self.gpu3d = false;
        self.rebuild();
        true
    }

    fn set_terrain_detail(&mut self, detail: detail::TerrainDetail) {
        if let Ok(mut g) = self.geom.lock() {
            g.set_detail(detail);
        }
    }

    fn choose_detail(&mut self, setting: detail::DetailSetting) {
        self.detail.choose(setting);
        self.set_terrain_detail(self.detail.current());
        self.rebuild();
    }

    /// The warning on screen: no graphics card, until the user closes it.
    fn no_gpu_warning(&self) -> Option<&'static str> {
        self.adapter
            .no_gpu_warning()
            .filter(|_| !self.no_gpu_warning_closed)
    }

    /// The one way the window changes the project (F15-14c, docs/25 §1.2): the session journals
    /// the command and keeps the step to undo it; a refused command changes nothing.
    pub(crate) fn apply(&mut self, comando: api::Comando) -> Result<api::Efecto, api::RedesError> {
        let efecto = self.sesion.aplicar(comando)?;
        self.take_session_project();
        Ok(efecto)
    }

    /// The views move to the session's project after it changed.
    fn take_session_project(&mut self) {
        self.project = self.sesion.compartido();
        self.mark_edited();
    }

    /// What the views derive from the project follows a change of the reference surface or of
    /// the terrain's look, also when it comes from undo or redo.
    pub(crate) fn follow_presentation(&mut self, before: &Project) {
        if before.reference_surface_name() != self.project.reference_surface_name()
            || before.surface_names() != self.project.surface_names()
        {
            self.surface_displays.clear();
            self.reference_changed();
            self.prepare_shown_surfaces();
        }
        if before.terrain_look != self.project.terrain_look {
            self.terrain_look = self.project.effective_terrain_look();
        }
    }

    /// Enfoca el objeto seleccionado: cámara encuadrada y modo foco.
    fn enfocar(&mut self) {
        let Some(code) = self.sel.clone() else {
            self.aviso = Some("Selecciona un objeto para enfocar".into());
            return;
        };
        let Some(n) = self.project.node_by_code(&code) else {
            return;
        };
        let (pos, rim, inv, diam) = (n.pos, n.z_rim, n.z_invert, n.drawing_diameter_m());
        let id = n.id;
        let modelo_id = n.modelo.clone();
        let alto = (rim - inv).max(0.4);
        let tam = diam.max(alto);

        // Si el objeto tiene modelo, se encuadra el modelo, no la pieza paramétrica: una tapa
        // modelada de 3 m no cabe con el encuadre de un pozo de 1,2 m.
        let mut centro = [
            pos.x - self.project.origin.x,
            pos.y - self.project.origin.y,
            rim,
        ];
        let mut tamano = tam;
        if let (Some(modelo_id), Some((carpeta, bib))) = (modelo_id, self.bib.clone())
            && let Some(pieza) = bib.piezas.iter().find(|x| x.id == modelo_id).cloned()
            && let Some(malla) = self.modelos.malla(&carpeta, &pieza)
            && let Some(n) = self.project.node_by_code(&code)
        {
            let at = redes_core::api::biblioteca::model_placement(&self.project, n, &pieza);
            let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
            for v in malla.iter() {
                for k in 0..3 {
                    min[k] = min[k].min(v.pos[k]);
                    max[k] = max[k].max(v.pos[k]);
                }
            }
            if min[0] < max[0] {
                let (cx, cy) = (
                    ((min[0] + max[0]) * 0.5) as f64,
                    ((min[1] + max[1]) * 0.5) as f64,
                );
                let (sin, cos) = at.rotation_deg.to_radians().sin_cos();
                centro = [
                    (pos.x - self.project.origin.x) + cx * cos - cy * sin,
                    (pos.y - self.project.origin.y) + cx * sin + cy * cos,
                    at.base_m + ((min[2] + max[2]) * 0.5) as f64,
                ];
                tamano = ((max[0] - min[0]).hypot(max[1] - min[1])).max(max[2]) as f64;
            }
        }
        self.cam.target = centro;
        self.cam.distance = (tamano * 3.4).clamp(2.5, 400.0);
        self.cam.azimuth = -48.0;
        self.cam.elevation = 16.0;
        self.cam.z_scale = 1.0;
        self.opts.foco = Some(id);
        self.opts.explosion = 0.0;
        self.opts.corte_x = None;
        self.fitted = true;
        self.aviso = Some("Foco: rueda para acercar, Flechas para girar".into());
        self.rebuild();
    }

    /// Half the plan diagonal of what is drawn for the object: its baked model, else its piece.
    fn plan_radius(&mut self, code: &str) -> f64 {
        let Some(n) = self.project.node_by_code(code).cloned() else {
            return 0.0;
        };
        let (lo, hi) = match (&n.modelo, self.bib.clone()) {
            (Some(id), Some((folder, bib))) => bib
                .piezas
                .iter()
                .find(|x| &x.id == id)
                .and_then(|piece| self.modelos.malla(&folder, piece))
                .map(|mesh| {
                    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                    for v in mesh.iter() {
                        for k in 0..3 {
                            lo[k] = lo[k].min(v.pos[k]);
                            hi[k] = hi[k].max(v.pos[k]);
                        }
                    }
                    (lo, hi)
                })
                .unwrap_or_else(|| {
                    redes_core::api::escena::pieza_con_detalle(&self.project, &n, 1).bbox()
                }),
            _ => redes_core::api::escena::pieza_con_detalle(&self.project, &n, 1).bbox(),
        };
        if lo[0] > hi[0] {
            return 0.0;
        }
        // The farthest corner from the node: a baked model is not centred on it.
        let far_x = lo[0].abs().max(hi[0].abs());
        let far_y = lo[1].abs().max(hi[1].abs());
        far_x.hypot(far_y) as f64
    }

    /// Sale de foco/corte/explosión.
    fn salir_modo(&mut self) {
        let habia =
            self.opts.foco.is_some() || self.opts.corte_x.is_some() || self.opts.explosion > 0.0;
        self.opts = Opciones::default();
        self.cam.z_scale = if self.project.entorno.is_some() {
            2.6
        } else {
            2.0
        };
        if habia {
            self.fit();
            self.aviso = Some("Modo normal".into());
        }
    }

    /// Activa o desactiva el corte vertical por el centro del objeto seleccionado.
    fn alternar_corte(&mut self) {
        if self.opts.corte_x.is_some() {
            self.opts.corte_x = None;
            self.aviso = Some("Corte desactivado".into());
        } else {
            let x = self
                .sel
                .as_deref()
                .and_then(|c| self.project.node_by_code(c))
                .map(|n| (n.pos.x - self.project.origin.x) as f32)
                .unwrap_or(self.cam.target[0] as f32);
            self.opts.corte_x = Some(x);
            self.aviso = Some("Corte activo: Shift + rueda lo desplaza".into());
        }
        self.rebuild();
    }

    /// The library models the painter draws in place of the parametric pieces (no `--gpu3d`).
    ///
    /// The library is shared by `Arc` and each piece is shaded (or decimated) once (F14-06).
    fn piezas_pintor(&mut self) -> (api::escena::ModelPieces, usize) {
        match self.bib.clone() {
            Some((carpeta, bib)) => {
                modelos::piezas_pintor(&self.project, &carpeta, &bib, &mut self.modelos, PASO_PROXY)
            }
            None => (api::escena::ModelPieces::new(), 0),
        }
    }

    /// The baked pipes and the node anchors they start and end at (F17-04).
    fn tuberias(&mut self) -> redes_core::api::escena::PipePieces {
        match self.bib.clone() {
            Some((carpeta, bib)) => {
                modelos::tuberias(&self.project, &carpeta, &bib, &mut self.modelos)
            }
            None => Default::default(),
        }
    }

    /// Asigna un modelo de la biblioteca al objeto seleccionado y le pasa sus medidas.
    fn aplicar_modelo(&mut self, modelo: &str) {
        let Some((_, bib)) = self.bib.clone() else {
            self.aviso = Some("El proyecto no tiene biblioteca de modelos".into());
            return;
        };
        let Some(pieza) = bib.piezas.iter().find(|x| x.id == modelo).cloned() else {
            return;
        };
        let Some(code) = self.sel.clone() else { return };
        // Until F15-14e moves `asignar_modelo` into the channel (it needs the piece library), the
        // edit is made on a copy and handed to the session, which keeps the step to undo it.
        let mut nuevo = self.sesion.proyecto().clone();
        let conservados = {
            let Some(n) = nuevo.node_by_code_mut(&code) else {
                return;
            };
            redes_core::api::biblioteca::aplicar_a(n, &pieza)
        };
        // Los arcos que tocan el objeto entran por el puerto del modelo, si lo declara.
        let anclados =
            redes_core::api::biblioteca::anclar_conexiones(&mut nuevo, &code, &pieza.anclas);
        nuevo.commit(redes_core::api::Comando::AsignarModelo {
            modelo: Some(modelo.to_string()),
            codigos: vec![code.clone()],
            familia: None,
            subtipo: None,
        });
        self.sesion.sustituir(nuevo);
        self.take_session_project();
        self.aviso = Some(if conservados.is_empty() {
            if anclados > 0 {
                format!("Modelo {modelo} aplicado a {code}; {anclados} extremos anclados")
            } else {
                format!("Modelo {modelo} aplicado a {code}")
            }
        } else {
            format!(
                "Modelo {modelo} aplicado; {} datos conservados por otra fuente",
                conservados.len()
            )
        });
        self.rebuild();
    }

    /// Activa o desactiva los rayos X: lo enterrado se dibuja translúcido.
    fn alternar_rayos_x(&mut self) {
        self.opts.rayos_x = !self.opts.rayos_x;
        self.aviso = Some(if self.opts.rayos_x {
            "Rayos X: lo enterrado se ve translúcido".into()
        } else {
            "Rayos X desactivado".into()
        });
        self.rebuild();
    }

    /// Activa o desactiva la explosión de la pieza enfocada.
    fn alternar_explosion(&mut self) {
        if self.opts.explosion > 0.0 {
            self.opts.explosion = 0.0;
            self.aviso = Some("Explosión desactivada".into());
        } else {
            if self.opts.foco.is_none()
                && let Some(code) = self.sel.clone()
            {
                self.opts.foco = self.project.node_by_code(&code).map(|n| n.id);
            }
            self.opts.explosion = 0.9;
            self.aviso = Some("Explosión activa: Shift + rueda la abre".into());
        }
        self.rebuild();
    }

    fn deshacer(&mut self) {
        let before = Arc::clone(&self.project);
        if self.sesion.deshacer() {
            self.after_history_step(&before, "Deshecho");
        } else {
            self.aviso = Some("Nada que deshacer".into());
        }
    }

    fn rehacer(&mut self) {
        let before = Arc::clone(&self.project);
        if self.sesion.rehacer() {
            self.after_history_step(&before, "Rehecho");
        } else {
            self.aviso = Some("Nada que rehacer".into());
        }
    }

    fn after_history_step(&mut self, before: &Project, notice: &str) {
        self.take_session_project();
        self.follow_presentation(before);
        self.aviso = Some(notice.into());
        self.rebuild();
    }

    /// Changes the terrain's look (F21-01): a command, so it is journalled and undone (D46 P7).
    fn change_terrain_look(&mut self, change: impl FnOnce(&mut TerrainLook, (f64, f64))) {
        let heights = self.terrain_heights.unwrap_or((0.0, 1.0));
        let mut look = self.terrain_look;
        change(&mut look, heights);
        let look = look.sanitised();
        if look == self.terrain_look {
            return;
        }
        match self.apply(api::Comando::AspectoTerreno { aspecto: look }) {
            Ok(_) => self.terrain_look = look,
            Err(e) => self.aviso = Some(e.message().to_string()),
        }
        self.rebuild();
    }

    fn fit(&mut self) {
        self.cam.fit(&self.project);
        self.rebuild();
        self.fitted = true;
    }

    /// Selecciona el objeto más cercano al puntero en pantalla.
    ///
    /// Con la rejilla de selección (F14-07): se arma una vez por cámara (`rebuild` la invalida)
    /// y cada clic mira solo los objetos de su celda.
    fn pick(&mut self, at: [f32; 2]) -> Option<String> {
        let rejilla = self
            .rejilla
            .get_or_insert_with(|| RejillaSeleccion::nueva(&self.project, &self.cam));
        rejilla.elegir(at).map(str::to_string)
    }
}
/// `--sin-terreno` starts with the terrain layer off: with `--gpu3d` the ground hides the buried
/// network, and a capture of any scene can show it (F17-08) until F21-09 cuts the excavations.
fn terrain_hidden_by(args: &[String]) -> bool {
    args.iter().any(|a| a == "--sin-terreno")
}

/// Modes the 3D pass does not draw: while one is on, the painter draws (F21-11).
fn needs_painter(opts: &Opciones) -> bool {
    opts.corte_x.is_some() || opts.explosion > 0.0 || opts.rayos_x
}

fn load_project() -> (Project, Option<PathBuf>, Option<String>) {
    // 1) Argumento propio: `--abrir <ruta>` (o una ruta `*.redes` suelta).
    let extra = rune::extra_args();
    let mut pedido: Option<PathBuf> = None;
    let mut i = 0;
    while i < extra.len() {
        let a = &extra[i];
        if a == "--abrir" || a == "--project" || a == "-p" {
            if let Some(v) = extra.get(i + 1) {
                pedido = Some(PathBuf::from(v));
                i += 1;
            }
        } else if a.ends_with(".redes") {
            pedido = Some(PathBuf::from(a));
        }
        i += 1;
    }

    let mut candidatos: Vec<PathBuf> = pedido.into_iter().collect();
    if let Ok(env) = std::env::var("REDES_PROJECT") {
        candidatos.push(PathBuf::from(env));
    }
    cargar_de(candidatos)
}

/// Terrains up to this many triangles get their pyramid built while opening (a few hundred
/// milliseconds at most), so the first frame and every `--snap` draw the same cut.
const TERRAIN_BUILT_IN_PLACE: usize = 400_000;
/// Triangles of terrain the painter draws (F21-06; the thinned copy drew about 23 700).
const PAINTER_TERRAIN_TRIANGLES: usize = 30_000;

/// What the painter draws of the terrain: a cut of the pyramid within its budget (breaklines,
/// peaks and boundary kept, D21), or the thinned copy while a large pyramid is being built.
fn painter_terrain(t: &Terrain) -> Terrain {
    match t.pyramid() {
        Some(pyramid) => pyramid.display_terrain(t, PAINTER_TERRAIN_TRIANGLES),
        None => {
            let diag = (t.bbox.width().powi(2) + t.bbox.height().powi(2)).sqrt();
            t.thinned((diag / 46.0).max(2.0))
        }
    }
}

/// Builds a large terrain's pyramid off the UI thread and caches it beside the project, so the
/// next opening reads it. The painter picks it up at its next rebuild (`take_ready_pyramid`).
fn build_pyramid_in_background(project: &Arc<Project>, path: Option<PathBuf>) {
    let needs_one = project
        .terrain
        .as_ref()
        .is_some_and(|t| t.pyramid().is_none());
    if !needs_one {
        return;
    }
    let project = Arc::clone(project);
    std::thread::spawn(move || {
        let Some(t) = &project.terrain else { return };
        t.ensure_pyramid();
        if let Some(path) = path {
            let _ = redes_core::api::store_pyramid_cache(&path, &project);
        }
    });
}

/// While the window opens, two threads build what an opened terrain lacks: the `z_at` index
/// (1.5 s at 5 M points) and, for the GPU view, the tiles' shading normals (0.7 s), so neither
/// waits in the first 3D frame or in the first height query (F21-11).
fn prepare_terrain_in_background(project: &Arc<Project>, for_the_gpu: bool) {
    if project.terrain.is_none() {
        return;
    }
    let for_heights = Arc::clone(project);
    std::thread::spawn(move || {
        if let Some(t) = &for_heights.terrain {
            t.prepare_height_index();
        }
    });
    if for_the_gpu {
        let for_shading = Arc::clone(project);
        std::thread::spawn(move || {
            if let Some(t) = &for_shading.terrain {
                t.shading();
            }
        });
    }
}

/// Abre el primer candidato que funcione.
///
/// Si el usuario pidió un archivo y falla, **no** se cae al demo: se devuelve un proyecto vacío
/// con el motivo, para que la barra de estado lo muestre. Antes la app mostraba el proyecto de
/// demostración sin avisar y el usuario creía haber abierto el suyo.
fn cargar_de(candidatos: Vec<PathBuf>) -> (Project, Option<PathBuf>, Option<String>) {
    let pidieron_algo = !candidatos.is_empty();
    let mut ultimo: Option<String> = None;
    for ruta in candidatos {
        match redes_core::api::abrir(&ruta) {
            Ok(p) => return (p, Some(ruta), None),
            Err(e) => ultimo = Some(format!("No se pudo abrir {}: {e}", ruta.display())),
        }
    }
    if pidieron_algo {
        let vacio = Project::new("Sin proyecto", "");
        return (vacio, None, ultimo);
    }
    match redes_core::api::demos::project() {
        Ok(demo) => (demo, None, None),
        Err(e) => (
            Project::new("Sin proyecto", ""),
            None,
            Some(format!("No se pudo construir la demostración: {e}")),
        ),
    }
}

fn color(c: [f32; 4]) -> Color {
    Color {
        r: c[0],
        g: c[1],
        b: c[2],
        a: c[3],
    }
}

// ---------------------------------------------------------------------------------------------
// Vista

fn button(label: &str) -> El {
    el().padding(6.0)
        .radius(6.0)
        .fill(PANEL_HI)
        .border(1.0, LINE)
        .cursor(rune::Cursor::Pointer)
        .child(text(label).font(type_::LABEL).color(INK))
}

fn chip(label: &str, on: bool) -> El {
    el().padding(5.0)
        .radius(5.0)
        .fill(if on { PANEL_HI } else { PANEL })
        .border(1.0, LINE)
        .cursor(rune::Cursor::Pointer)
        .child(
            text(label)
                .font(type_::LABEL)
                .color(if on { INK } else { DIM }),
        )
}

/// Un valor en metros, o `—` si el origen no lo trajo (F12-03).
fn metros(v: Option<f64>, decimales: usize) -> String {
    v.map(|x| format!("{x:.decimales$} m"))
        .unwrap_or_else(|| redes_core::api::SIN_DATO.to_string())
}

/// The declared inner diameter, or `—`: the fallback drawing size is not data (D4).
fn inner_diameter_text(n: &redes_core::api::Node) -> String {
    metros(n.inner_diameter_m(), 2)
}

/// What the fallback piece draws that is not the object's own data (RD-I3, RD-I7, RD-M4, RD-M8):
/// a drawing size, a presentation wall, the DN of the connected pipes, or the «sin dato» symbol.
fn drawing_note_rows(p: &Project, n: &redes_core::api::Node) -> Vec<El> {
    redes_core::api::escena::fallback_drawing_notes(p, n)
        .into_iter()
        .enumerate()
        .map(|(i, note)| {
            text(format!("dibujo: {note}"))
                .key(format!("dibujo-nota-{i}"))
                .font(type_::LABEL)
                .color(WARN)
                .wrap()
        })
        .collect()
}

/// Whether a flume measures or mixes, as the design declares it, or `—` (council of 01/12 on
/// F20-08, Q3): never inferred from where the unit sits. `None` for any other family.
fn flume_function_text(n: &redes_core::api::Node) -> Option<String> {
    Family::FlowGauge
        .is(&n.family)
        .then(|| match n.get("funcion") {
            Some(api::familias::Value::Text(f)) if !f.trim().is_empty() => f.clone(),
            _ => redes_core::api::SIN_DATO.to_string(),
        })
}

/// What the project inspector counts of the terrain: every point that entered the TIN, surveyed
/// or taken from an elevation grid, and how many of them came from the grid. Counting only the
/// surveyed points said «0» for a TIN built from a grid alone (F17-14).
fn terrain_counts(t: &redes_core::api::terreno::Terrain) -> Vec<(&'static str, usize)> {
    let Some(survey) = &t.survey else {
        return vec![("puntos de terreno", t.points.len())];
    };
    match &survey.grid {
        Some(grid) => vec![
            ("puntos de terreno", survey.points.len() + grid.nodes_used),
            ("de ellos, nodos de malla", grid.nodes_used),
        ],
        None => vec![("puntos de terreno", survey.points.len())],
    }
}

fn kv(k: &str, v: String) -> El {
    row()
        .w_full()
        .justify_between()
        .gap(8.0)
        .child(text(k).font(type_::LABEL).color(DIM))
        .child(text(v).font(type_::MONO_CAPTION).color(INK))
}

/// The weight of a node with a volume (D26): from its declared density, naming its source, or
/// `—` and why. `None` when there is no volume to weigh.
fn weight_row(n: &redes_core::api::Node) -> Option<String> {
    Some(match redes_core::api::cantidades::node_weight(n)? {
        Ok(w) => format!(
            "{:.2} t · {:.2} t/m³ · {}",
            w.tonnes, w.density_t_m3, w.density_source
        ),
        Err(why) => format!("{} ({why})", redes_core::api::SIN_DATO),
    })
}

/// The link's lengths (D30): the main one first, 3D when its heights are data, and the plan one.
fn length_rows(l: &redes_core::api::Link) -> [(&'static str, String); 2] {
    let plan = format!("{:.2} m", l.length_2d());
    match l.length_3d_from_data() {
        Ok(length) => [
            ("longitud 3D", format!("{length:.2} m")),
            ("longitud en planta", plan),
        ],
        Err(_) => [
            ("longitud en planta", plan),
            ("longitud 3D", redes_core::api::SIN_DATO.to_string()),
        ],
    }
}

/// What the lengths measure, and why there is no 3D one when there is not.
fn length_note(l: &redes_core::api::Link) -> String {
    let grid = redes_core::api::cantidades::GRID_OF_PROJECT_CRS;
    match l.length_3d_from_data() {
        Ok(_) => format!("longitudes {grid}, sin factor de escala"),
        Err(why) => format!("longitud {grid}, sin factor de escala; sin 3D: {why}"),
    }
}

fn section(t: &str) -> El {
    text(t).font(type_::SECTION).color(DIM).padding(4.0)
}

/// Which manufacturer's catalogue an object is drawn with and at which level the delivery assigned
/// it (link, zone or network and material, F20-00e), or why it has none. Nothing while the
/// project has no catalogue.
fn catalogue_rows(
    p: &Project,
    assigned: Result<&redes_core::api::catalogo::AssignedCatalogue, String>,
) -> Vec<El> {
    if p.catalogos.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![el().h(6.0), section("Catálogo del fabricante")];
    match assigned {
        Ok(c) => {
            rows.push(
                text(format!("catálogo: {}", c.title()))
                    .key("catalogo-titulo")
                    .font(type_::LABEL)
                    .color(INK)
                    .wrap(),
            );
            rows.push(kv("asignado por", c.asignacion.label()).key("catalogo-nivel"));
        }
        Err(why) => rows.push(
            text(format!("sin catálogo: {why}"))
                .key("catalogo-nivel")
                .font(type_::LABEL)
                .color(WARN)
                .wrap(),
        ),
    }
    rows
}

/// Where the baked piece of an object takes its measures (D22, F20-00c): the catalogue row, or
/// «sin especificación de fabricante», and the source of each value. Nothing for a piece whose
/// recipe reads no catalogue.
fn piece_source_rows(s: &State, modelo: Option<&str>) -> Vec<El> {
    let piece = modelo.and_then(|id| {
        let (_, bib) = s.bib.as_ref()?;
        bib.piezas.iter().find(|x| x.id == id)
    });
    let adaptable = piece.map(piece_labels::adaptable_lines).unwrap_or_default();
    let Some((line, values)) = piece.and_then(piece_labels::piece_lines) else {
        return adaptable_rows(adaptable);
    };
    let generic = |label: &str| label.contains(redes_core::api::catalogo::NO_MANUFACTURER_SPEC);
    // The values go first: the catalogue's source line is long and would push them out of view.
    let mut rows = vec![el().h(6.0), section("Pieza horneada")];
    for value in values.into_iter().chain(adaptable) {
        rows.push(
            text(value.text)
                .font(type_::LABEL)
                .color(if value.generic { WARN } else { DIM })
                .wrap(),
        );
    }
    rows.push(
        text(format!("fuente: {line}"))
            .key("pieza-fuente")
            .font(type_::LABEL)
            .color(if generic(&line) { WARN } else { INK })
            .wrap(),
    );
    rows
}

/// The measures adaptable to the site of a piece that reads no catalogue (D20, F20-02): what the
/// design gave and, in amber, what the recipe drew with its own shape.
fn adaptable_rows(lines: Vec<piece_labels::PieceLine>) -> Vec<El> {
    if lines.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![el().h(6.0), section("Pieza horneada")];
    for line in lines {
        rows.push(
            text(line.text)
                .font(type_::LABEL)
                .color(if line.generic { WARN } else { DIM })
                .wrap(),
        );
    }
    rows
}

/// The placeholder shown when a project could not be opened has no CRS: it is never assumed (D25).
fn crs_label(p: &Project) -> &str {
    if p.crs.is_empty() { "—" } else { &p.crs }
}

/// The survey's density around the object, while the «Densidad» layer is on (F21-04): points per
/// hectare on its one-hectare grid, or «—» where there is no surface.
fn survey_density_row(s: &State, at: redes_core::api::P2) -> Option<El> {
    let mask = s.sparse_mask.as_ref()?;
    let value = mask
        .points_per_ha(at)
        .map_or_else(|| "—".to_string(), |d| format!("{d:.0} pts/ha"));
    Some(kv("densidad levantamiento", value).key("inspector-densidad"))
}

/// Latitude and longitude on the project's own datum (F21-10); nothing when its CRS cannot be
/// read, never a guess.
fn latitude_longitude_rows(p: &Project, at: redes_core::api::P2) -> Vec<El> {
    let Some((lat, lon, datum)) = redes_core::api::crs::latitude_longitude(&p.crs, at.x, at.y)
    else {
        return Vec::new();
    };
    vec![
        kv(&format!("latitud ({datum})"), format!("{lat:.7}°")),
        kv(&format!("longitud ({datum})"), format!("{lon:.7}°")),
    ]
}

/// Where the baked piece of an object comes from (F20-13): the shared library or the project's
/// own, with the start of its key.
fn library_rows(s: &State, modelo: Option<&str>) -> Vec<El> {
    let piece = modelo.and_then(|id| {
        let (_, bib) = s.bib.as_ref()?;
        bib.piezas.iter().find(|x| x.id == id)
    });
    piece
        .and_then(redes_core::api::biblioteca::piece_library_line)
        .map(|line| {
            vec![
                text(line)
                    .key("pieza-biblioteca")
                    .font(type_::LABEL)
                    .color(DIM)
                    .wrap(),
            ]
        })
        .unwrap_or_default()
}

/// The breakdown of the selected object's piece (D24, F20-11): one line per component with its
/// quantity, material, DN and source; a `—` in amber with its reason. A piece without breakdown
/// (a user's own piece that failed its check, F20-15) says «sin despiece» and why, in amber.
/// Nothing for an object drawn without a library piece.
fn breakdown_rows(s: &State, code: &str) -> Vec<El> {
    let bib = s.bib.as_ref().map(|(_, b)| b.as_ref());
    let mut out = vec![el().h(6.0), section("Despiece")];
    let rows = match redes_core::api::cantidades::object_breakdown(&s.project, bib, code) {
        Some(Ok(rows)) => rows,
        Some(Err(reason)) => {
            let Some(line) = piece_labels::missing_breakdown_line(&s.project, code, &reason) else {
                return Vec::new();
            };
            out.push(
                text(line)
                    .key("despiece-sin")
                    .font(type_::LABEL)
                    .color(WARN)
                    .wrap(),
            );
            return out;
        }
        _ => return Vec::new(),
    };
    for row in rows {
        let missing = row.quantity.is_none();
        out.push(
            text(piece_labels::breakdown_line(&row))
                .key(format!("despiece-{}", row.name))
                .font(type_::LABEL)
                .color(if missing { WARN } else { DIM })
                .wrap(),
        );
    }
    out
}

fn view(s: &State, _cx: &mut Cx<State>) -> El {
    // --- escena a un solo Shape (con `--gpu3d`, solo las líneas de los tubos lejanos) ---
    let mut shape = Shape::new();
    for p in &s.scene.prims {
        match p {
            Prim::Poly { pts, fill, .. } => {
                if pts.len() >= 3 {
                    shape = shape.fill(pts.clone(), color(*fill));
                }
            }
            Prim::Line {
                a, b, w, color: c, ..
            } => {
                shape = shape.line(*a, *b, *w, LineCap::Round, color(*c));
            }
        }
    }
    let stage = canvas(shape)
        .key("plano3d")
        .w_full()
        .h_full()
        .on_layout(|s: &mut State, r: [f32; 4]| {
            let cambia = (s.viewport[0] - r[2]).abs() > 0.5 || (s.viewport[1] - r[3]).abs() > 0.5;
            s.viewport = [r[2], r[3]];
            s.canvas_rect = r;
            if !s.fitted && r[2] > 20.0 {
                s.fit();
            } else if cambia && r[2] > 20.0 {
                // La matriz vista-proyección usa el aspecto del lienzo: al redimensionar hay que
                // reconstruir, o el pase 3D queda estirado hasta el siguiente cambio.
                s.rebuild();
            }
        })
        .on_pointer_move_local(|s: &mut State, e, _tx| {
            s.cursor = [e.x, e.y];
        })
        .pointer_buttons([PointerButton::Middle, PointerButton::Secondary])
        .on_drag(|s: &mut State, d: &mut Drag, tx: &mut Tx| {
            let primary = tx.button() == PointerButton::Primary;
            match d.phase {
                Phase::Down => {
                    s.drag_last = [0.0, 0.0];
                }
                Phase::Move => {
                    // `Drag::dx/dy` son acumulados desde la pulsación: se aplica el incremento.
                    let dx = d.dx - s.drag_last[0];
                    let dy = d.dy - s.drag_last[1];
                    s.drag_last = [d.dx, d.dy];
                    if primary {
                        s.cam.orbit(dx * 0.35, -dy * 0.28);
                    } else {
                        s.cam.pan(dx, dy);
                    }
                    s.rebuild();
                    tx.live_only();
                }
                Phase::Up => {
                    s.drag_last = [0.0, 0.0];
                    // Un clic es una pulsación sin recorrido: selecciona en el punto soltado.
                    if primary && d.dx.abs() + d.dy.abs() < 5.0 {
                        s.sel = s.pick([d.x, d.y]);
                        s.rebuild();
                    }
                }
            }
        })
        .on_wheel(|s: &mut State, e: WheelEvent, _tx| {
            // Shift + rueda: mueve el plano de corte o abre la explosión.
            if e.mods.shift {
                if let Some(x) = s.opts.corte_x {
                    s.opts.corte_x = Some(x + (e.dy * 0.02));
                } else if s.opts.explosion > 0.0 {
                    s.opts.explosion = (s.opts.explosion + (e.dy * 0.004)).clamp(0.0, 2.5);
                } else {
                    s.cam.dolly(((e.dy * 0.0015).exp()) as f64);
                }
            } else {
                // Rueda hacia arriba (dy negativo) acerca.
                s.cam.dolly(((e.dy * 0.0015).exp()) as f64);
            }
            s.rebuild();
            true
        });

    // Etiquetas: texto absoluto sobre el canvas, en coordenadas de pantalla.
    // La capa de etiquetas se superpone al canvas (pin a los cuatro bordes).
    let mut capa = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    // Elevations of the index contours (F21-02), under the labels of the objects.
    for et in &s.scene.contour_labels {
        capa = capa.child(
            el().absolute(et.pos[0] - 16.0, et.pos[1] - 7.0)
                .padding(1.0)
                .radius(2.0)
                .fill(Color {
                    r: 0.93,
                    g: 0.90,
                    b: 0.84,
                    a: 0.78,
                })
                .child(
                    text(et.texto.clone())
                        .font(type_::MONO_CAPTION)
                        .color(Color {
                            r: 0.16,
                            g: 0.10,
                            b: 0.05,
                            a: 1.0,
                        }),
                ),
        );
    }
    for et in s.scene.etiquetas.iter().take(28) {
        let color_txt = if et.seleccion {
            OK
        } else {
            Color {
                r: 0.86,
                g: 0.88,
                b: 0.92,
                a: 0.92,
            }
        };
        capa = capa.child(
            el().absolute(et.pos[0] + 8.0, et.pos[1] - 6.0)
                .padding(2.0)
                .fill(Color {
                    r: 0.04,
                    g: 0.045,
                    b: 0.055,
                    a: 0.78,
                })
                .child(
                    text(et.texto.clone())
                        .font(type_::MONO_CAPTION)
                        .color(color_txt),
                ),
        );
    }

    let stage = stage;
    let viewport = el()
        .key("viewport")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(8.0)
        .fill(if s.draws_on_gpu() {
            // Transparente: deja ver el pase 3D que se dibuja debajo de la interfaz.
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }
        } else {
            let [r, g, b] = gpu3d::CANVAS_BACKGROUND;
            Color { r, g, b, a: 1.0 }
        })
        .child(stage)
        .child(capa.children(validacion::marker(s)))
        .children(view_legend(s))
        .children(s.no_gpu_warning().map(no_gpu_banner));

    // --- panel izquierdo ---
    let (pend, ok, obs) = s.project.revision_counts();
    let mut left = col()
        .w(214.0)
        .h_full()
        .padding(10.0)
        .gap(3.0)
        .fill(PANEL)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    left = left
        .child(text("Revisión").font(type_::TITLE).color(INK))
        .child(
            row()
                .gap(6.0)
                .child(text(format!("{ok}")).font(type_::TITLE).color(OK))
                .child(text("aprobados").font(type_::LABEL).color(DIM)),
        )
        .child(
            row()
                .gap(6.0)
                .child(text(format!("{pend}")).font(type_::TITLE).color(WARN))
                .child(text("pendientes").font(type_::LABEL).color(DIM)),
        )
        .child(
            row()
                .gap(6.0)
                .child(text(format!("{obs}")).font(type_::TITLE).color(ERR))
                .child(text("observados").font(type_::LABEL).color(DIM)),
        )
        .child(el().h(10.0))
        .child(text("Capas").font(type_::TITLE).color(INK))
        .child(
            col()
                .gap(4.0)
                .child(chip("Terreno", s.layers.terreno).on_press(|s: &mut State| {
                    s.layers.terreno = !s.layers.terreno;
                    s.rebuild();
                }))
                .child(
                    chip("Alcantarillado", s.layers.alcantarillado).on_press(|s: &mut State| {
                        s.layers.alcantarillado = !s.layers.alcantarillado;
                        s.rebuild();
                    }),
                )
                .child(
                    chip("Agua potable", s.layers.agua).on_press(|s: &mut State| {
                        s.layers.agua = !s.layers.agua;
                        s.rebuild();
                    }),
                )
                .child(
                    chip("Edificios", s.layers.edificios)
                        .key("btn-edificios")
                        .on_press(|s: &mut State| {
                            s.layers.edificios = !s.layers.edificios;
                            s.rebuild();
                        }),
                ),
        )
        .child(el().h(10.0))
        .child(text("Leyenda").font(type_::TITLE).color(INK));

    // La leyenda usa forma + texto, no solo color: se lee también sin distinguir tonos.
    let (n_alc, n_agua) = contar_redes(&s.project);
    for (glifo, nombre, n, col) in [
        ("●", "Alcantarillado", n_alc, AL),
        ("◆", "Agua potable", n_agua, AP),
        ("◇", "Aprobado", s.project.revision_counts().1, OK),
        ("○", "Pendiente", s.project.revision_counts().0, WARN),
        ("✕", "Observado", s.project.revision_counts().2, ERR),
    ] {
        left = left.child(
            row()
                .gap(6.0)
                .items_center()
                .child(text(glifo).font(type_::TITLE).color(col))
                .child(
                    text(format!("{nombre} · {n}"))
                        .font(type_::LABEL)
                        .color(DIM),
                ),
        );
    }

    left = left
        .child(el().h(10.0))
        .child(text("Cámaras").font(type_::TITLE).color(INK));

    for (label, az, ev) in [
        // Azimut -90: se mira desde el sur, así que el norte queda arriba y el este a la derecha.
        ("Planta", -90.0f32, 88.0f32),
        ("Isométrica", -55.0, 32.0),
        ("Perfil", -90.0, 4.0),
    ] {
        left = left.child(chip(label, false).on_press(move |s: &mut State| {
            s.cam.azimuth = az;
            s.cam.elevation = ev;
            s.rebuild();
        }));
    }
    left = left.child(el().h(10.0)).child(validacion::seccion(s));
    left = left.child(el().h(10.0)).child(terrain_section(s));
    left = left.child(el().h(10.0)).child(performance_section(s));

    // --- panel derecho: inspector ---
    let mut right = col()
        .w(292.0)
        .h_full()
        .padding(12.0)
        .gap(6.0)
        .fill(PANEL)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    right = right.child(text("Inspector").font(type_::TITLE).color(INK));

    let sel_node = s.sel.as_deref().and_then(|c| s.project.node_by_code(c));
    let sel_link = s.sel.as_deref().and_then(|c| s.project.link_by_code(c));
    match (sel_node, sel_link) {
        (Some(n), _) => {
            right = right.child(text(n.code.clone()).font(type_::TITLE).color(OK));
            right = right.child(kv("familia", family_label(&n.family).to_string()));
            right = right.child(kv("subtipo", n.ty.clone()));
            right = right.child(kv("estado", n.estado.key().to_string()));
            right = right.children(sheet_link::rows(&n.family, &n.ty));
            if let Some(function) = flume_function_text(n) {
                right = right.child(kv("función", function).key("aforador-funcion"));
            }
            {
                let code_a = n.code.clone();
                let code_o = n.code.clone();
                right = right.child(
                    row()
                        .gap(4.0)
                        .child(
                            chip("Aprobar", n.estado == EstadoObjeto::Aprobado)
                                .key("btn-aprobar")
                                .on_press(move |s: &mut State| s.aprobar(&code_a)),
                        )
                        .child(
                            chip("Observar", n.estado == EstadoObjeto::Observado)
                                .key("btn-observar")
                                .on_press(move |s: &mut State| s.observar(&code_o)),
                        ),
                );
                right = right.child(observaciones::panel(s, &n.code, &n.observaciones));
            }
            right = right.child(el().h(6.0));
            right = right.child(section("Geometría"));
            right = right.child(kv("E", format!("{:.3}", n.pos.x)));
            right = right.child(kv("N", format!("{:.3}", n.pos.y)));
            right = right.children(latitude_longitude_rows(&s.project, n.pos));
            right = right.child(kv("cota terreno", metros(n.cota_terreno(), 3)));
            right = right.children(survey_density_row(s, n.pos));
            right = right.child(kv("cota tapa", metros(n.cota_tapa(), 3)));
            right = right.child(kv("cota solera", metros(n.cota_solera(), 3)));
            right = right.child(kv("altura", metros(n.altura_dato(), 2)));
            right = right.child(kv("diámetro", inner_diameter_text(n)));
            right = right.children(drawing_note_rows(&s.project, n));
            // The breakdown goes first: the catalogue's source lines are long and would push it
            // out of view.
            for row in breakdown_rows(s, &n.code) {
                right = right.child(row);
            }
            right = right.children(library_rows(s, n.modelo.as_deref()));
            // The only nodes a catalogue row describes: pipe fittings (D22).
            if Family::Fitting.is(&n.family) {
                let assigned = redes_core::api::catalogo::catalogue_of_node(&s.project, n);
                for row in catalogue_rows(&s.project, assigned) {
                    right = right.child(row);
                }
            }
            for row in piece_source_rows(s, n.modelo.as_deref()) {
                right = right.child(row);
            }
            // Modelos de la biblioteca para esta familia: se eligen aquí, sin tocar la CLI.
            if let Some((_, bib)) = s.bib.clone() {
                let candidatos: Vec<String> = bib
                    .piezas
                    .iter()
                    .filter(|x| x.familia == n.family)
                    .map(|x| x.id.clone())
                    .collect();
                if !candidatos.is_empty() {
                    right = right.child(el().h(6.0));
                    right = right.child(section("Modelos de la biblioteca"));
                    for id in candidatos {
                        let actual = n.modelo.as_deref() == Some(id.as_str());
                        let elegido = id.clone();
                        let etiqueta = if actual {
                            format!("{id} *")
                        } else {
                            id.clone()
                        };
                        right = right.child(
                            chip(&etiqueta, actual)
                                .on_press(move |s: &mut State| s.aplicar_modelo(&elegido)),
                        );
                    }
                }
            }

            // Sin controles de edición: la app no edita el diseño (D12).
            if !n.datos.is_empty() {
                right = right.child(el().h(6.0));
                right = right.child(section("Datos importados (no calculados)"));
                for (k, d) in &n.datos {
                    right =
                        right.child(kv(k, format!("{:.2} {} · {}", d.valor, d.unidad, d.fuente)));
                }
                if let Some(weight) = weight_row(n) {
                    right = right.child(kv("peso", weight).key("inspector-peso"));
                }
            }
            if let Some(def) = family(&n.family) {
                right = right.child(el().h(6.0));
                right = right.child(section("Atributos"));
                for a in def.attrs.iter().take(10) {
                    let v = n
                        .attrs
                        .get(a.key)
                        .map(|v| match v {
                            api::familias::Value::Num(x) => format!("{x:.3}"),
                            api::familias::Value::Int(x) => x.to_string(),
                            api::familias::Value::Bool(b) => b.to_string(),
                            api::familias::Value::Text(t) => t.clone(),
                        })
                        .unwrap_or_else(|| "—".into());
                    right = right.child(kv(a.label, format!("{v} {}", a.unit.symbol())));
                }
            }
        }
        (None, Some(l)) => {
            right = right.child(text(l.code.clone()).font(type_::TITLE).color(OK));
            right = right.child(kv("familia", family_label(&l.family).to_string()));
            right = right.child(kv("subtipo", l.ty.clone()));
            right = right.child(kv("estado", l.estado.key().to_string()));
            right = right.children(sheet_link::rows(&l.family, &l.ty));
            {
                let code_a = l.code.clone();
                let code_o = l.code.clone();
                right = right.child(
                    row()
                        .gap(4.0)
                        .child(
                            chip("Aprobar", l.estado == EstadoObjeto::Aprobado)
                                .key("btn-aprobar")
                                .on_press(move |s: &mut State| s.aprobar(&code_a)),
                        )
                        .child(
                            chip("Observar", l.estado == EstadoObjeto::Observado)
                                .key("btn-observar")
                                .on_press(move |s: &mut State| s.observar(&code_o)),
                        ),
                );
                right = right.child(observaciones::panel(s, &l.code, &l.observaciones));
            }
            {
                let code_p = l.code.clone();
                right = right.child(button("Perfil").key("btn-perfil").on_press(
                    move |s: &mut State| match perfil_panel::abrir(&s.project, &code_p) {
                        Ok(pf) => s.perfil = Some(pf),
                        Err(e) => s.aviso = Some(e),
                    },
                ));
            }
            right = right.child(el().h(6.0));
            right = right.child(section("Geometría"));
            right = right.child(kv(
                "DN",
                l.dn()
                    .map(|d| format!("{d} mm"))
                    .unwrap_or_else(|| redes_core::api::SIN_DATO.to_string()),
            ));
            for (label, value) in length_rows(l) {
                right = right.child(kv(label, value));
            }
            right = right.child(
                text(length_note(l))
                    .key("inspector-longitud-nota")
                    .font(type_::LABEL)
                    .color(DIM)
                    .wrap(),
            );
            let cotas = l.cotas_trazado();
            right = right.child(kv("cota inicial", metros(cotas.map(|c| c.0), 3)));
            right = right.child(kv("cota final", metros(cotas.map(|c| c.1), 3)));
            right = right.child(kv(
                "referencia de Z",
                l.height_reference.as_ref().map_or_else(
                    || redes_core::api::SIN_DATO.to_string(),
                    |r| format!("{} · {}", r.value.key(), r.source),
                ),
            ));
            if let Some(reason) = l.line_reason() {
                right = right.child(kv("dibujo", reason.to_string()));
            }
            for row in breakdown_rows(s, &l.code) {
                right = right.child(row);
            }
            let assigned = redes_core::api::catalogo::catalogue_of_link(&s.project, l);
            for row in catalogue_rows(&s.project, assigned) {
                right = right.child(row);
            }
            for row in piece_source_rows(s, l.modelo.as_deref()) {
                right = right.child(row);
            }
            if !l.datos.is_empty() {
                right = right.child(el().h(6.0));
                right = right.child(section("Datos importados (no calculados)"));
                for (k, d) in &l.datos {
                    right =
                        right.child(kv(k, format!("{:.2} {} · {}", d.valor, d.unidad, d.fuente)));
                }
            }
        }
        _ => {
            right = right.child(text("Nada seleccionado").font(type_::BODY).color(DIM));
            right = right.child(
                text("Gire con el botón izquierdo, desplace con el derecho, acerque con la rueda.")
                    .font(type_::LABEL)
                    .color(DIM)
                    .wrap(),
            );
            right = right.child(el().h(10.0));
            right = right.child(section("Proyecto"));
            right = right.child(kv("nombre", s.project.name.clone()));
            right = right.child(kv("CRS", crs_label(&s.project).to_string()));
            right = right.child(kv(
                "datum de la red",
                s.project.vertical_datum.label().to_string(),
            ));
            if let Some(t) = &s.project.terrain {
                right = right.child(kv(
                    "datum del terreno",
                    t.vertical_datum.label().to_string(),
                ));
                for (label, count) in terrain_counts(t) {
                    right = right.child(kv(label, count.to_string()));
                }
            }
            right = right.child(kv("estado", s.project.estado.key().to_string()));
            right = right.child(kv("objetos", s.project.count().to_string()));
            right = right.child(el().h(8.0));
            right = right.child(section("Procedencia"));
            for f in &s.project.fuentes {
                right = right.child(kv(&f.app, f.archivo.clone()));
            }
        }
    }

    // --- barra superior ---
    let header = row()
        .w_full()
        .padding(8.0)
        .gap(8.0)
        .items_center()
        .fill(PANEL)
        .child(text("Redes").font(type_::TITLE).color(INK))
        .child(text(s.project.name.clone()).font(type_::LABEL).color(DIM))
        .child(
            text(format!(
                "· {} · {}",
                crs_label(&s.project),
                s.project.estado.key()
            ))
            .font(type_::LABEL)
            .color(DIM),
        )
        .child(el().grow(1.0))
        .child(
            button(save_label(s))
                .key("btn-guardar")
                .on_press(|s: &mut State| s.save()),
        )
        .child(
            button("Encuadrar")
                .key("btn-encuadrar")
                .on_press(|s: &mut State| s.fit()),
        )
        .child(
            button("Planta")
                .key("btn-planta")
                .on_press(|s: &mut State| {
                    s.cam.azimuth = -90.0;
                    s.cam.elevation = 88.0;
                    s.rebuild();
                }),
        )
        .child(
            button("Isométrica")
                .key("btn-iso")
                .on_press(|s: &mut State| {
                    s.cam.azimuth = -55.0;
                    s.cam.elevation = 32.0;
                    s.rebuild();
                }),
        )
        .child(
            button("Foco")
                .key("btn-foco")
                .on_press(|s: &mut State| s.enfocar()),
        )
        .child(
            button(if s.opts.corte_x.is_some() {
                "Corte *"
            } else {
                "Corte"
            })
            .key("btn-corte")
            .on_press(|s: &mut State| s.alternar_corte()),
        )
        .child(
            button(if s.opts.rayos_x {
                "Rayos X *"
            } else {
                "Rayos X"
            })
            .key("btn-rayos-x")
            .on_press(|s: &mut State| s.alternar_rayos_x()),
        )
        .child(
            button(if s.opts.explosion > 0.0 {
                "Explosión *"
            } else {
                "Explosión"
            })
            .key("btn-explosion")
            .on_press(|s: &mut State| s.alternar_explosion()),
        )
        .child(
            button("Salir")
                .key("btn-salir")
                .on_press(|s: &mut State| s.salir_modo()),
        )
        .child(
            button("Deshacer")
                .key("btn-deshacer")
                .on_press(|s: &mut State| s.deshacer()),
        )
        .child(
            button("Rehacer")
                .key("btn-rehacer")
                .on_press(|s: &mut State| s.rehacer()),
        );

    // --- barra de estado ---
    let status = row()
        .w_full()
        .padding(6.0)
        .gap(16.0)
        .items_center()
        .fill(PANEL)
        .child(
            text(format!(
                "az {:.0}°  el {:.0}°  d {:.0} m",
                s.cam.azimuth, s.cam.elevation, s.cam.distance
            ))
            .font(type_::MONO_CAPTION)
            .color(DIM),
        )
        .child(
            text(format!(
                "{} objetos · {} malla · {} líneas · {} etq",
                s.project.count(),
                s.scene.tri_count,
                s.scene.line_count,
                s.scene.etiquetas.len()
            ))
            .font(type_::MONO_CAPTION)
            .color(DIM),
        )
        .child(el().grow(1.0))
        .child(
            text(format!(
                "{}{}",
                if s.opts.foco.is_some() {
                    "foco · "
                } else {
                    ""
                },
                if s.opts.corte_x.is_some() {
                    "corte · "
                } else if s.opts.explosion > 0.0 {
                    "explosión · "
                } else {
                    ""
                },
            ))
            .font(type_::MONO_CAPTION)
            .color(OK),
        )
        .child(
            text(
                s.aviso_gpu
                    .clone()
                    .or_else(|| s.aviso_modelos.clone())
                    .or_else(|| s.aviso.clone())
                    .unwrap_or_default(),
            )
            .font(type_::LABEL)
            .color(DIM),
        )
        .child(text(unsaved_label(s)).font(type_::LABEL).color(WARN))
        .child(
            text(if obs_count(&s.project) > 0 {
                "hay observaciones"
            } else {
                "revisión al día"
            })
            .font(type_::LABEL)
            .color(if obs_count(&s.project) > 0 { ERR } else { DIM }),
        );

    col()
        .w_full()
        .h_full()
        // Con el pase 3D, el fondo lo pone el compositor: si el contenedor pintara, taparía el
        // modelo antes de que se dibujara la interfaz.
        .fill(if s.draws_on_gpu() {
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }
        } else {
            BG
        })
        .child(header)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(8.0)
                .gap(8.0)
                .child(left)
                .child(viewport)
                .child(right),
        )
        .children(
            s.perfil
                .as_ref()
                .map(|pf| perfil_panel::panel(pf, &s.hidden_surfaces)),
        )
        .child(status)
}

/// Non-blocking warning across the top of the canvas: the view stays usable under it.
fn no_gpu_banner(message: &'static str) -> El {
    row()
        .key("aviso-sin-gpu")
        .pin(Some(10.0), Some(10.0), Some(10.0), None)
        .padding(8.0)
        .gap(10.0)
        .items_center()
        .radius(6.0)
        .fill(Color {
            r: 0.20,
            g: 0.15,
            b: 0.05,
            a: 0.94,
        })
        .border(1.0, WARN)
        .child(
            el().grow(1.0)
                .child(text(message).font(type_::LABEL).color(WARN)),
        )
        .child(
            button("Entendido")
                .key("btn-cerrar-aviso-gpu")
                .on_press(|s: &mut State| s.no_gpu_warning_closed = true),
        )
}

/// The terrain look of a capture or a session: the project's, changed by `--sombreado si|no`,
/// `--luz <azimut>,<altura>`, `--rampa <nombre>`, `--rampa-cotas <mín>,<máx>` and
/// `--rampa-opacidad <0..1>`, and the orthophoto's `--ortofoto si|no`,
/// `--ortofoto-opacidad <0..1>` and `--ortofoto-sombreado si|no` (F21-03), and `--suavizado`
/// (F21-05). Not saved unless the user then changes the look in the app.
fn look_from_args(base: TerrainLook, args: &[String]) -> TerrainLook {
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let pair = |flag: &str| {
        let (a, b) = value(flag)?.split_once(',')?;
        Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?))
    };
    let mut look = base;
    match value("--sombreado") {
        Some("si" | "sí") => look.shading = true,
        Some("no") => look.shading = false,
        Some(other) => eprintln!("--sombreado {other}: se espera si o no"),
        None => {}
    }
    if let Some((az, alt)) = pair("--luz") {
        look.light_azimuth_deg = az;
        look.light_altitude_deg = alt;
    }
    if let Some(name) = value("--rampa") {
        match Ramp::from_name(name) {
            Some(r) => look.ramp = r,
            None => eprintln!(
                "--rampa {name}: se espera {}",
                Ramp::ALL.map(Ramp::name).join(", ")
            ),
        }
    }
    if let Some((lo, hi)) = pair("--rampa-cotas") {
        look.ramp_min = Some(lo);
        look.ramp_max = Some(hi);
    }
    if let Some(o) = value("--rampa-opacidad").and_then(|v| v.parse().ok()) {
        look.ramp_opacity = o;
    }
    if let Some(m) = value("--densidad").and_then(|v| v.parse::<f64>().ok()) {
        look.density.shown = true;
        look.density.max_edge_m = m;
    }
    if let Some(m) = value("--curvas").and_then(|v| v.parse::<f64>().ok()) {
        look.contours.shown = true;
        look.contours.interval_m = m;
    }
    if let Some(n) = value("--curvas-maestra").and_then(|v| v.parse::<u32>().ok()) {
        look.contours.index_every = n;
    }
    if args.iter().any(|a| a == "--curvas-sin-rotulos") {
        look.contours.labels = false;
    }
    let yes_no = |flag: &str| match value(flag) {
        Some("si" | "sí") => Some(true),
        Some("no") => Some(false),
        Some(other) => {
            eprintln!("{flag} {other}: se espera si o no");
            None
        }
        None => None,
    };
    if let Some(shown) = yes_no("--ortofoto") {
        look.photo.shown = shown;
    }
    if let Some(shading) = yes_no("--ortofoto-sombreado") {
        look.photo.shading = shading;
    }
    if let Some(o) = value("--ortofoto-opacidad").and_then(|v| v.parse().ok()) {
        look.photo.opacity = o;
    }
    if args.iter().any(|a| a == "--suavizado") {
        look.smoothing = true;
    }
    look.sanitised()
}

/// The works a capture leaves visible: `--obras-visibles no|seleccion|todas` and
/// `--margen-obras <m>` over `base` (F21-09).
fn works_from_args(base: (WorksVisible, f64), args: &[String]) -> (WorksVisible, f64) {
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let (mut scope, mut margin) = base;
    if let Some(name) = value("--obras-visibles") {
        match WorksVisible::from_name(name) {
            Some(w) => scope = w,
            None => eprintln!("--obras-visibles {name}: se espera no, seleccion o todas"),
        }
    }
    if let Some(m) = value("--margen-obras").and_then(|v| v.parse::<f64>().ok())
        && m.is_finite()
    {
        margin = m.clamp(0.0, api::escena::MAX_MARGIN_M);
    }
    (scope, margin)
}

/// How the ground shows over the works in a capture: `--obras-estilo translucido|hueco` (F21-09b).
fn works_style_from_args(base: WorksStyle, args: &[String]) -> WorksStyle {
    let Some(name) = args
        .iter()
        .position(|a| a == "--obras-estilo")
        .and_then(|i| args.get(i + 1))
    else {
        return base;
    };
    WorksStyle::from_name(name).unwrap_or_else(|| {
        eprintln!("--obras-estilo {name}: se espera translucido o hueco");
        base
    })
}

/// The next value of `options` after `current` (`step` 1) or before it (−1), stopping at the ends.
fn step_through<T: Copy + PartialOrd>(options: &[T], current: T, step: f64) -> T {
    let at = options
        .iter()
        .position(|o| *o >= current)
        .unwrap_or(options.len() - 1);
    let next = if step > 0.0 {
        if options[at] > current { at } else { at + 1 }
    } else {
        at.saturating_sub(1)
    };
    options[next.min(options.len() - 1)]
}

/// A round step for the ramp's heights: about a twentieth of the terrain's span.
fn ramp_step_m(heights: (f64, f64)) -> f64 {
    let raw = ((heights.1 - heights.0) / 20.0).max(0.01);
    let power = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * power)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * power)
}

fn small_button(label: &str, key: &str) -> El {
    el().padding(2.0)
        .w(22.0)
        .radius(4.0)
        .fill(PANEL_HI)
        .border(1.0, LINE)
        .cursor(rune::Cursor::Pointer)
        .items_center()
        .key(key)
        .child(text(label).font(type_::LABEL).color(INK))
}

/// A setting with «−» and «+»: `step` is called with -1 or +1.
fn stepper(label: &str, value: String, key: &'static str, step: fn(&mut State, f64)) -> El {
    row()
        .w_full()
        .justify_between()
        .items_center()
        .gap(4.0)
        .child(text(label).font(type_::LABEL).color(DIM))
        .child(
            row()
                .gap(3.0)
                .items_center()
                .child(
                    small_button("−", &format!("{key}-menos"))
                        .on_press(move |s: &mut State| step(s, -1.0)),
                )
                .child(
                    text(value)
                        .key(format!("{key}-valor"))
                        .font(type_::MONO_CAPTION)
                        .color(INK),
                )
                .child(
                    small_button("+", &format!("{key}-mas"))
                        .on_press(move |s: &mut State| step(s, 1.0)),
                ),
        )
}

/// «Terreno»: shading, the light and the hypsometric ramp (F21-01). Presentation only (D21).
fn terrain_section(s: &State) -> El {
    let look = s.terrain_look;
    let heights = s.terrain_heights.unwrap_or((0.0, 1.0));
    let (lo, hi) = look.ramp_range(heights);
    let mut ramps = col().gap(3.0);
    for pair in Ramp::ALL.chunks(2) {
        let mut line = row().gap(3.0);
        for &ramp in pair {
            line = line.child(
                chip(ramp.label(), look.ramp == ramp)
                    .key(format!("rampa-{}", ramp.name()))
                    .on_press(move |s: &mut State| s.change_terrain_look(|l, _| l.ramp = ramp)),
            );
        }
        ramps = ramps.child(line);
    }
    let height_text =
        |v: f64, own: Option<f64>| format!("{v:.1} m{}", if own.is_some() { "" } else { " ·auto" });
    let mut section = col()
        .gap(4.0)
        .child(text("Terreno").font(type_::TITLE).color(INK))
        .children(surfaces_panel::section(s))
        .child(
            chip("Sombreado", look.shading)
                .key("btn-sombreado")
                .on_press(|s: &mut State| s.change_terrain_look(|l, _| l.shading = !l.shading)),
        )
        .child(stepper(
            "Luz, azimut",
            format!("{:.0}°", look.light_azimuth_deg),
            "luz-azimut",
            |s, d| s.change_terrain_look(|l, _| l.light_azimuth_deg += 15.0 * d),
        ))
        .child(stepper(
            "Luz, altura",
            format!("{:.0}°", look.light_altitude_deg),
            "luz-altura",
            |s, d| s.change_terrain_look(|l, _| l.light_altitude_deg += 5.0 * d),
        ))
        .child(text("Rampa por cota").font(type_::LABEL).color(DIM))
        .child(ramps);
    if look.ramp != Ramp::None {
        section = section
            .child(stepper(
                "Mínima",
                height_text(lo, look.ramp_min),
                "rampa-min",
                |s, d| {
                    s.change_terrain_look(|l, h| {
                        let (lo, hi) = l.ramp_range(h);
                        let step = ramp_step_m(h);
                        l.ramp_min = Some((lo + step * d).min(hi - step));
                    })
                },
            ))
            .child(stepper(
                "Máxima",
                height_text(hi, look.ramp_max),
                "rampa-max",
                |s, d| {
                    s.change_terrain_look(|l, h| {
                        let (lo, hi) = l.ramp_range(h);
                        let step = ramp_step_m(h);
                        l.ramp_max = Some((hi + step * d).max(lo + step));
                    })
                },
            ))
            .child(stepper(
                "Opacidad",
                format!("{:.0} %", look.ramp_opacity * 100.0),
                "rampa-opacidad",
                |s, d| s.change_terrain_look(|l, _| l.ramp_opacity += 0.1 * d),
            ));
        if look.ramp_min.is_some() || look.ramp_max.is_some() {
            section = section.child(button("Cotas del terreno").key("rampa-auto").on_press(
                |s: &mut State| {
                    s.change_terrain_look(|l, _| {
                        l.ramp_min = None;
                        l.ramp_max = None;
                    })
                },
            ));
        }
    }
    section
        .children(photo_controls(s))
        .child(contour_controls(s))
        .child(density_controls(s))
        .child(smoothing_controls(s))
        .child(works_controls(s))
}

/// «Vista suavizada» (F21-05): the near tiles of a sparse survey drawn smoother, only in the GPU
/// view and labelled. Presentation only: no height, profile or output reads it (D4, D21).
fn smoothing_controls(s: &State) -> El {
    let on = s.terrain_look.smoothing;
    let mut controls = col()
        .gap(3.0)
        .child(text("Vista suavizada").font(type_::LABEL).color(DIM))
        .child(
            row()
                .gap(3.0)
                .child(
                    chip("No", !on)
                        .key("suavizado-no")
                        .on_press(|s: &mut State| {
                            s.change_terrain_look(|l, _| l.smoothing = false)
                        }),
                )
                .child(
                    chip("Sí", on)
                        .key("suavizado-si")
                        .on_press(|s: &mut State| s.change_terrain_look(|l, _| l.smoothing = true)),
                ),
        );
    if on {
        controls = controls.child(
            text(smoothing_note(s))
                .key("suavizado-nota")
                .font(type_::MONO_CAPTION)
                .color(DIM)
                .wrap(),
        );
    }
    controls
}

/// What «Vista suavizada» does, or why this view does not show it.
fn smoothing_note(s: &State) -> String {
    use redes_core::api::terreno::suavizado::{
        MAX_OFFSET_FRACTION, MAX_OFFSET_M, MIN_SPLIT_EDGE_M,
    };
    if !s.draws_on_gpu() {
        return "Solo en la vista GPU: este dibujo (CPU) muestra el TIN levantado".into();
    }
    format!(
        "Solo presentación: teselas cercanas, lados > {MIN_SPLIT_EDGE_M:.0} m, desvío ≤ {:.0} % del lado (máx. {MAX_OFFSET_M:.0} m); cotas, perfil y salidas leen el TIN levantado",
        MAX_OFFSET_FRACTION * 100.0
    )
}

/// «Ortofoto» (F21-03): on or off, its opacity and whether the hillshade goes over it. Only with
/// an orthophoto imported; one whose file is missing says so. Presentation only (D21).
fn photo_controls(s: &State) -> Option<El> {
    let photo = s.project.ortofoto.as_ref()?;
    let settings = s.terrain_look.photo;
    let mut controls = col()
        .gap(3.0)
        .child(text("Ortofoto").font(type_::LABEL).color(DIM));
    if let Some(problem) = &photo.problem {
        return Some(
            controls.child(
                text(format!("No se puede dibujar: {problem}"))
                    .font(type_::MONO_CAPTION)
                    .color(DIM)
                    .key("ortofoto-problema"),
            ),
        );
    }
    controls = controls.child(
        row()
            .gap(3.0)
            .child(
                chip("No", !settings.shown)
                    .key("ortofoto-no")
                    .on_press(|s: &mut State| s.change_terrain_look(|l, _| l.photo.shown = false)),
            )
            .child(
                chip("Sí", settings.shown)
                    .key("ortofoto-si")
                    .on_press(|s: &mut State| s.change_terrain_look(|l, _| l.photo.shown = true)),
            ),
    );
    if settings.shown {
        controls = controls
            .child(stepper(
                "Opacidad",
                format!("{:.0} %", settings.opacity * 100.0),
                "ortofoto-opacidad",
                |s, d| s.change_terrain_look(|l, _| l.photo.opacity += 0.1 * d),
            ))
            .child(
                row()
                    .gap(3.0)
                    .child(
                        chip("Sola", !settings.shading)
                            .key("ortofoto-sola")
                            .on_press(|s: &mut State| {
                                s.change_terrain_look(|l, _| l.photo.shading = false)
                            }),
                    )
                    .child(
                        chip("Con sombreado", settings.shading)
                            .key("ortofoto-sombreado")
                            .on_press(|s: &mut State| {
                                s.change_terrain_look(|l, _| l.photo.shading = true)
                            }),
                    ),
            );
    }
    Some(controls)
}

/// «Densidad del levantamiento»: marks the triangles longer than the user's threshold, the
/// zones with few points (F21-04). It marks, never fills or smooths (D4, D21).
fn density_controls(s: &State) -> El {
    let d = s.terrain_look.density;
    let mut controls = col()
        .gap(3.0)
        .child(
            text("Densidad del levantamiento")
                .font(type_::LABEL)
                .color(DIM),
        )
        .child(
            row()
                .gap(3.0)
                .child(
                    chip("No", !d.shown)
                        .key("densidad-no")
                        .on_press(|s: &mut State| {
                            s.change_terrain_look(|l, _| l.density.shown = false)
                        }),
                )
                .child(
                    chip("Sí", d.shown)
                        .key("densidad-si")
                        .on_press(|s: &mut State| {
                            s.change_terrain_look(|l, _| l.density.shown = true)
                        }),
                ),
        );
    if d.shown {
        controls = controls.child(stepper(
            "Lado máximo",
            format!("{} m", d.max_edge_m),
            "densidad-lado",
            |s, step| {
                s.change_terrain_look(|l, _| {
                    l.density.max_edge_m = step_through(
                        &api::terreno::calidad::MAX_EDGE_STEPS_M,
                        l.density.max_edge_m,
                        step,
                    )
                })
            },
        ));
    }
    controls
}

/// «Curvas de nivel»: on or off, the interval, every how many an index line and its labels
/// (F21-02). Presentation only (D21).
fn contour_controls(s: &State) -> El {
    let c = s.terrain_look.contours;
    let mut controls = col()
        .gap(3.0)
        .child(text("Curvas de nivel").font(type_::LABEL).color(DIM))
        .child(
            row()
                .gap(3.0)
                .child(
                    chip("No", !c.shown)
                        .key("curvas-no")
                        .on_press(|s: &mut State| {
                            s.change_terrain_look(|l, _| l.contours.shown = false)
                        }),
                )
                .child(
                    chip("Sí", c.shown)
                        .key("curvas-si")
                        .on_press(|s: &mut State| {
                            s.change_terrain_look(|l, _| l.contours.shown = true)
                        }),
                ),
        );
    if c.shown {
        controls = controls
            .child(stepper(
                "Intervalo",
                format!("{} m", c.interval_m),
                "curvas-intervalo",
                |s, d| {
                    s.change_terrain_look(|l, _| {
                        l.contours.interval_m = step_through(
                            &api::terreno::curvas::INTERVALS_M,
                            l.contours.interval_m,
                            d,
                        )
                    })
                },
            ))
            .child(stepper(
                "Maestra cada",
                format!("{}", c.index_every),
                "curvas-maestra",
                |s, d| {
                    s.change_terrain_look(|l, _| {
                        l.contours.index_every = step_through(
                            &api::terreno::curvas::INDEX_EVERY,
                            l.contours.index_every,
                            d,
                        )
                    })
                },
            ))
            .child(
                chip("Rótulos de cota", c.labels)
                    .key("curvas-rotulos")
                    .on_press(|s: &mut State| {
                        s.change_terrain_look(|l, _| l.contours.labels = !l.contours.labels)
                    }),
            );
    }
    controls
}

/// «Obras visibles»: the terrain left out around the works, so buried ones show (F21-09).
/// Presentation only: heights, profile and `validar` stay (D4, D21).
fn works_controls(s: &State) -> El {
    let mut scopes = row().gap(3.0);
    for scope in WorksVisible::ALL {
        scopes = scopes.child(
            chip(scope.label(), s.works_visible == scope)
                .key(format!("obras-{}", scope.name()))
                .on_press(move |s: &mut State| s.choose_works_visible(scope)),
        );
    }
    let mut controls = col()
        .gap(3.0)
        .child(text("Obras visibles").font(type_::LABEL).color(DIM))
        .child(scopes);
    if s.works_visible != WorksVisible::None {
        let mut styles = row().gap(3.0);
        for style in WorksStyle::ALL {
            styles = styles.child(
                chip(style.label(), s.works_style == style)
                    .key(format!("obras-{}", style.name()))
                    .on_press(move |s: &mut State| s.choose_works_style(style)),
            );
        }
        controls = controls.child(styles);
        controls = controls.child(stepper(
            "Margen",
            format!("{:.1} m", s.works_margin_m),
            "obras-margen",
            |s, d| s.change_works_margin(0.5 * d),
        ));
    }
    controls
}

/// The legend over the view, bottom left: while the terrain shows, the ramp's heights from the top
/// down with their colour and what the «Densidad» layer marks; and the pipes drawn as a line.
fn view_legend(s: &State) -> Option<El> {
    let terrain = s.layers.terreno;
    let shown = |part: fn(&State) -> Option<El>| terrain.then(|| part(s)).flatten();
    let mut parts = [
        shown(ramp_legend),
        shown(photo_legend),
        shown(density_legend),
        shown(smoothing_legend),
        pipe_line_legend(s),
    ]
    .into_iter()
    .flatten();
    let first = parts.next()?;
    Some(legend_panel(first).children(parts))
}

/// How many pipes are drawn as a line at their declared heights, and why (D27): a missing
/// reference or diameter is never filled in to draw a pipe solid.
fn pipe_line_legend(s: &State) -> Option<El> {
    let mut by_reason: std::collections::BTreeMap<&'static str, usize> = Default::default();
    for l in s.project.links.iter().filter(|l| !l.deleted) {
        if let redes_core::api::PipeDrawing::Line(reason) = l.drawing() {
            *by_reason.entry(reason.label()).or_default() += 1;
        }
    }
    if by_reason.is_empty() {
        return None;
    }
    let lines = by_reason.into_iter().map(|(reason, n)| {
        text(format!("{n} · {reason}"))
            .font(type_::MONO_CAPTION)
            .color(DIM)
    });
    Some(
        col()
            .key("leyenda-tubos-linea")
            .gap(2.0)
            .child(text("Tuberías como línea").font(type_::LABEL).color(INK))
            .children(lines),
    )
}

/// Where the orthophoto comes from: source, resolution and CRS, and «sintética» when it is.
fn photo_legend(s: &State) -> Option<El> {
    let photo = s.project.ortofoto.as_ref()?;
    if !s.terrain_look.photo.shown || photo.problem.is_some() {
        return None;
    }
    let mut panel = col()
        .key("leyenda-ortofoto")
        .gap(2.0)
        .child(text("Ortofoto").font(type_::LABEL).color(DIM))
        .child(text(photo.summary()).font(type_::MONO_CAPTION).color(INK));
    if let Some(note) = &photo.note {
        let shown = if note.starts_with("sintética") {
            "Sintética: no es una fotografía".to_string()
        } else {
            note.clone()
        };
        panel = panel.child(text(shown).font(type_::MONO_CAPTION).color(DIM));
    }
    Some(panel)
}

/// «Vista suavizada» while it is on, so no capture passes the smoothed ground off as surveyed.
fn smoothing_legend(s: &State) -> Option<El> {
    if !s.terrain_look.smoothing {
        return None;
    }
    let sub = if s.draws_on_gpu() {
        "solo presentación: no es terreno levantado"
    } else {
        "solo en la vista GPU; aquí, el TIN levantado"
    };
    Some(
        col()
            .key("leyenda-suavizado")
            .gap(2.0)
            .child(text("Vista suavizada").font(type_::LABEL).color(INK))
            .child(text(sub).font(type_::MONO_CAPTION).color(DIM)),
    )
}

fn legend_panel(content: El) -> El {
    col()
        .pin(Some(10.0), None, None, Some(10.0))
        .padding(6.0)
        .gap(4.0)
        .radius(6.0)
        .fill(Color {
            r: 0.04,
            g: 0.045,
            b: 0.055,
            a: 0.82,
        })
        .child(content)
}

/// What the «Densidad» layer marks, with its colour and the user's threshold.
fn density_legend(s: &State) -> Option<El> {
    let mask = s.sparse_mask.as_ref()?;
    let [r, g, b] = api::terreno::calidad::SPARSE_COLOUR;
    Some(
        col()
            .key("leyenda-densidad")
            .gap(2.0)
            .child(
                row()
                    .gap(6.0)
                    .items_center()
                    .child(el().w(18.0).h(12.0).radius(2.0).fill(Color {
                        r,
                        g,
                        b,
                        a: api::terreno::calidad::SPARSE_OPACITY,
                    }))
                    .child(
                        text(format!("Pocos puntos: lado > {} m", mask.max_edge_m))
                            .font(type_::LABEL)
                            .color(INK),
                    ),
            )
            .child(
                text(format!(
                    "{} triángulos del TIN levantado; sin rellenar",
                    mask.long_triangles
                ))
                .font(type_::MONO_CAPTION)
                .color(DIM),
            ),
    )
}

fn ramp_legend(s: &State) -> Option<El> {
    let legend = s.terrain_look.legend(s.terrain_heights?, 5);
    if legend.is_empty() {
        return None;
    }
    let mut panel = col()
        .key("leyenda-rampa")
        .gap(2.0)
        .child(text("Cota del terreno").font(type_::LABEL).color(DIM));
    for (z, c) in legend {
        panel = panel.child(
            row()
                .gap(6.0)
                .items_center()
                .child(el().w(18.0).h(12.0).radius(2.0).fill(Color {
                    r: c[0],
                    g: c[1],
                    b: c[2],
                    a: 1.0,
                }))
                .child(
                    text(format!("{z:.1} m"))
                        .font(type_::MONO_CAPTION)
                        .color(INK),
                ),
        );
    }
    Some(panel)
}

/// «Rendimiento»: the adapter that draws and the terrain detail, with the manual override.
fn performance_section(s: &State) -> El {
    let mut section = col()
        .gap(4.0)
        .child(text("Rendimiento").font(type_::TITLE).color(INK))
        .child(
            text(s.adapter.line())
                .key("rendimiento-gpu")
                .font(type_::LABEL)
                .color(DIM)
                .wrap(),
        );
    if !s.gpu3d {
        return section;
    }
    section = section
        .child(
            text(format!("Detalle {}", s.detail.describe()))
                .key("rendimiento-detalle")
                .font(type_::LABEL)
                .color(DIM)
                .wrap(),
        )
        .child(
            text(s.levels_line.clone())
                .key("rendimiento-niveles")
                .font(type_::LABEL)
                .color(DIM)
                .wrap(),
        );
    if s.terrain_look.smoothing {
        section = section.child(
            text(
                "Vista suavizada: las teselas cercanas se subdividen dentro del mismo presupuesto",
            )
            .key("rendimiento-suavizado")
            .font(type_::LABEL)
            .color(DIM)
            .wrap(),
        );
    }
    let mut chips = row().gap(3.0);
    for setting in detail::DetailSetting::ALL {
        chips = chips.child(
            chip(setting.label(), s.detail.setting() == setting)
                .key(setting.key())
                .on_press(move |s: &mut State| s.choose_detail(setting)),
        );
    }
    section.child(chips)
}

/// Cuenta objetos por red (para la leyenda).
fn contar_redes(p: &Project) -> (usize, usize) {
    let n = p.nodes.iter().filter(|n| !n.deleted).count();
    let l = p.links.iter().filter(|l| !l.deleted).count();
    let agua = p
        .nodes
        .iter()
        .filter(|n| !n.deleted && n.family.starts_with("agua"))
        .count()
        + p.links
            .iter()
            .filter(|l| !l.deleted && l.family.starts_with("agua"))
            .count();
    (n + l - agua, agua)
}

fn saving_notice(path: &std::path::Path) -> String {
    format!("Guardando {}…", path.display())
}

fn save_label(s: &State) -> &'static str {
    if s.saver.is_saving() {
        "Guardando…"
    } else if s.dirty {
        "Guardar *"
    } else {
        "Guardar"
    }
}

fn unsaved_label(s: &State) -> &'static str {
    if s.saver.is_saving() {
        "guardando…"
    } else if s.dirty {
        "cambios sin guardar"
    } else {
        ""
    }
}

fn obs_count(p: &Project) -> usize {
    p.nodes
        .iter()
        .filter(|n| !n.deleted && n.estado == EstadoObjeto::Observado)
        .count()
        + p.links
            .iter()
            .filter(|l| !l.deleted && l.estado == EstadoObjeto::Observado)
            .count()
}

fn family_label(key: &str) -> &'static str {
    family(key).map(|f| f.label).unwrap_or("Otro")
}

// ---------------------------------------------------------------------------------------------
// Arranque

fn main() {
    gpu_choice::prefer_strongest_adapter();
    if let Some(code) = banco_terreno::run_if_requested() {
        std::process::exit(code);
    }
    let spec = AppSpec {
        setup: Some(|s: &mut State, wake: rune::Waker| {
            s.saver.set_waker(Arc::clone(&wake));
            wake_when_no_adapter_came(s, wake);
        }),
        poll: Some(|s: &mut State, seconds: f64, _tx: &mut Tx| {
            let saved = s.take_finished_save();
            s.check_adapter(seconds) || saved
        }),
        scenes: &[
            ("iso", camara_iso as fn(&mut State)),
            ("ptap", camara_ptap as fn(&mut State)),
            ("ptar", camara_ptar as fn(&mut State)),
            (
                "planta",
                (|s: &mut State| {
                    s.cam.azimuth = -90.0;
                    s.cam.elevation = 88.0;
                    // En planta se encuadra el proyecto completo: es la vista de revisión general.
                    s.fitted = false;
                    s.fit();
                    s.fitted = true;
                }) as fn(&mut State),
            ),
            ("detalle", camara_detalle as fn(&mut State)),
            ("terreno-cerca", camera_close_to_terrain as fn(&mut State)),
            ("pueblo", camara_pueblo as fn(&mut State)),
            (
                "ciudad",
                (|s: &mut State| {
                    s.cam.azimuth = -62.0;
                    s.cam.elevation = 26.0;
                    s.cam.z_scale = 2.6;
                    s.fitted = true;
                    s.fit();
                    s.cam.azimuth = -62.0;
                    s.cam.elevation = 26.0;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            (
                "calle",
                (|s: &mut State| {
                    // Cámara a nivel de calle sobre el pozo más céntrico del troncal.
                    let centro = s.project.bbox().center();
                    let elegido = s
                        .project
                        .nodes
                        .iter()
                        .filter(|n| !n.deleted && Family::Manhole.is(&n.family))
                        .min_by(|a, b| a.pos.dist(centro).total_cmp(&b.pos.dist(centro)))
                        .map(|n| (n.code.clone(), n.pos, n.z_rim));
                    if let Some((code, pos, z)) = elegido {
                        s.cam.target = [pos.x - s.project.origin.x, pos.y - s.project.origin.y, z];
                        s.cam.distance = 165.0;
                        s.cam.azimuth = -90.0;
                        s.cam.elevation = 27.0;
                        s.sel = Some(code);
                    }
                    s.fitted = true;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            (
                "catalogo",
                (|s: &mut State| {
                    // Vista de catálogo: las dos hileras de piezas, cerca.
                    // Hilera de pozos, vista amplia: seis tipos juntos.
                    s.cam.target = [32.0, 36.0, 2502.4];
                    s.cam.distance = 30.0;
                    s.cam.azimuth = 118.0;
                    s.cam.elevation = 22.0;
                    s.fitted = true;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            (
                "vitrina",
                (|s: &mut State| {
                    // Las cuatro hileras del catálogo, desde arriba.
                    s.cam.target = [32.0, 24.0, 2501.6];
                    s.cam.distance = 52.0;
                    s.cam.azimuth = -58.0;
                    s.cam.elevation = 34.0;
                    s.fitted = true;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            ("pozos", camara_pozos as fn(&mut State)),
            ("captacion", camara_captacion as fn(&mut State)),
            ("obra", works_close_up as fn(&mut State)),
            (
                "pieza",
                (|s: &mut State| {
                    // Primer plano de una válvula: se ven cuerpo, bridas y volante.
                    let objetivo = s
                        .project
                        .nodes
                        .iter()
                        .filter(|n| !n.deleted && Family::Valve.is(&n.family))
                        .map(|n| (n.code.clone(), n.pos, n.z_rim))
                        .next();
                    if let Some((code, pos, z)) = objetivo {
                        s.cam.target = [pos.x - s.project.origin.x, pos.y - s.project.origin.y, z];
                        s.cam.distance = 4.5;
                        s.cam.azimuth = -48.0;
                        s.cam.elevation = 18.0;
                        s.sel = Some(code);
                    }
                    s.fitted = true;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            (
                "foco",
                (|s: &mut State| {
                    s.sel = scene_object(&s.project);
                    s.enfocar();
                }) as fn(&mut State),
            ),
            (
                "pozo-modelo",
                (|s: &mut State| {
                    // The sample manhole up close, without terrain or selection tint: the piece
                    // as it was baked, with its materials, also under the ground in `--gpu3d`.
                    s.sel = scene_object(&s.project);
                    s.enfocar();
                    s.layers.terreno = false;
                    s.sel = None;
                    s.cam.elevation = 24.0;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            (
                "codo-modelo",
                (|s: &mut State| show_baked(s, Family::Fitting, "codo", 1.4)) as fn(&mut State),
            ),
            (
                "tee-modelo",
                (|s: &mut State| show_baked(s, Family::Fitting, "tee", 1.4)) as fn(&mut State),
            ),
            (
                "reduccion-modelo",
                (|s: &mut State| show_baked(s, Family::Fitting, "reduccion", 1.4))
                    as fn(&mut State),
            ),
            (
                "valvula-modelo",
                (|s: &mut State| show_baked(s, Family::Valve, "", 1.8)) as fn(&mut State),
            ),
            (
                "hidrante-modelo",
                (|s: &mut State| show_baked(s, Family::Hydrant, "", 6.0)) as fn(&mut State),
            ),
            (
                "corte",
                (|s: &mut State| {
                    s.sel = scene_object(&s.project);
                    s.enfocar();
                    s.alternar_corte();
                    // Un paso de corte para que se vea el interior.
                    if let Some(x) = s.opts.corte_x {
                        s.opts.corte_x = Some(x + 0.15);
                    }
                    s.cam.azimuth = -20.0;
                    s.cam.elevation = 12.0;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            (
                "explosion",
                (|s: &mut State| {
                    s.sel = scene_object(&s.project);
                    s.enfocar();
                    s.alternar_explosion();
                    s.opts.explosion = 1.1;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            (
                "perfil",
                (|s: &mut State| {
                    s.cam.azimuth = -90.0;
                    s.cam.elevation = 4.0;
                    s.fitted = true;
                    s.rebuild();
                }) as fn(&mut State),
            ),
            ("perfil-colector", collector_profile as fn(&mut State)),
            ("unidad", unit_close_up as fn(&mut State)),
            ("unidad-corte", unit_cut as fn(&mut State)),
            ("tubo", escena_tubo as fn(&mut State)),
            ("fuente", source_scene as fn(&mut State)),
            ("tubo-corte", escena_tubo_corte as fn(&mut State)),
            ("guardando", saving_in_progress as fn(&mut State)),
            (
                "validar",
                (|s: &mut State| {
                    validacion::escena(s, &validacion::Shot::from_args(rune::extra_args()))
                }) as fn(&mut State),
            ),
        ],
        ..AppSpec::new("Redes — visor 3D", (1280.0, 800.0), State::new, view)
    };
    // Closing or quitting waits for a save in flight, so the file is never left behind.
    let app = rune::App::new(spec)
        .on_close(|s: &mut State, _: &mut Tx| s.finish_saving())
        .on_quit(|s: &mut State, _: &mut Tx| s.finish_saving());
    if gpu3d::wanted() {
        app.compositor(gpu3d::Compositor3d::new()).run();
    } else {
        app.run();
    }
}

/// An idle window draws no frames: once the wait for an adapter is over, a frame is asked for so
/// `check_adapter` can hand the view to the painter. A capture has its GPU on the first frame.
fn wake_when_no_adapter_came(s: &mut State, wake: rune::Waker) {
    if s.adapter != gpu_choice::AdapterStatus::Waiting || rune::is_headless() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs_f64(
            gpu_choice::NO_ADAPTER_AFTER_S + 0.5,
        ));
        wake();
    });
}

/// Close oblique view of the middle of the terrain, 400 m away: the tiles near the camera at full
/// resolution and the far ones coarser, to check the level-of-detail cut for cracks (F21-06 B).
fn camera_close_to_terrain(s: &mut State) {
    if let Some(t) = &s.project.terrain {
        let centre = t.bbox.center();
        let z = t.z_at(centre).unwrap_or_else(|| t.z_range().0);
        s.cam.target = [
            centre.x - s.project.origin.x,
            centre.y - s.project.origin.y,
            z,
        ];
        s.cam.distance = 400.0;
        s.cam.azimuth = -55.0;
        s.cam.elevation = 22.0;
    }
    s.fitted = true;
    s.rebuild();
}

/// Object the focus, cut and explosion scenes show: the one named with `--objeto <código>` (to
/// review any baked structure), else the sample manhole.
fn scene_object(p: &Project) -> Option<String> {
    requested_object(p, rune::extra_args()).or_else(|| sample_manhole(p))
}

/// Scene `fuente`: the node or link named with `--objeto`, selected and framed with what lies
/// within 10 m, so the inspector shows where its baked piece takes its measures (F20-00c).
fn source_scene(s: &mut State) {
    let code = rune::extra_args()
        .iter()
        .skip_while(|a| *a != "--objeto")
        .nth(1)
        .cloned();
    let centre = code.as_deref().and_then(|c| {
        let p = &s.project;
        p.node_by_code(c).map(|n| n.pos).or_else(|| {
            let l = p.link_by_code(c)?;
            let (a, b) = (l.path.first()?.p2(), l.path.last()?.p2());
            Some(redes_core::api::P2::new(
                (a.x + b.x) / 2.0,
                (a.y + b.y) / 2.0,
            ))
        })
    });
    s.sel = code;
    s.layers.terreno = false;
    frame_around(s, centre, 10.0);
}

fn requested_object(p: &Project, args: &[String]) -> Option<String> {
    let code = args.iter().skip_while(|a| *a != "--objeto").nth(1)?;
    p.node_by_code(code).map(|n| n.code.clone())
}

/// Scene `captacion`: the intake works around the first intake (bocatoma) seen from above.
fn camara_captacion(s: &mut State) {
    frame_works_around(s, Family::Intake, 70.0);
}

/// Scene `obra`: the object named with `--objeto`, selected, with the terrain on and what lies
/// within 12 m, seen obliquely: a buried work and the ground around it (F21-09).
fn works_close_up(s: &mut State) {
    let code = requested_object(&s.project, rune::extra_args());
    let centre = code
        .as_deref()
        .and_then(|c| s.project.node_by_code(c))
        .map(|n| n.pos);
    s.sel = code;
    frame_around(s, centre, 12.0);
}

/// Scene `ptap`: the line of units of the water treatment plant, with its sheds and drying bed.
fn camara_ptap(s: &mut State) {
    frame_works_around(s, Family::Flocculator, 70.0);
}

/// Scene `ptar`: screen, grit chamber, reactor, clarifier and pond of the wastewater plant.
fn camara_ptar(s: &mut State) {
    frame_works_around(s, Family::Reactor, 90.0);
}

/// Scene `detalle`: the town blocks next to the sample manhole, close enough that the manholes
/// and valves read as pieces (at 400 m of reach the camera stood 691 m away, F17-14).
fn camara_detalle(s: &mut State) {
    s.sel = sample_manhole(&s.project);
    frame_around_selection(s, TOWN_DETAIL_REACH_M);
}

/// Scene `pueblo`: the town network up close, the sample manhole and the pipes that meet there,
/// as tubes with their bells and not lines.
fn camara_pueblo(s: &mut State) {
    s.sel = sample_manhole(&s.project);
    frame_around_selection(s, TOWN_STREET_REACH_M);
}

/// Reach of `detalle`: the sample manhole's block and the streets around it (blocks are 120 m).
const TOWN_DETAIL_REACH_M: f64 = 130.0;
/// Reach of `pueblo`: the sample manhole alone, so the camera stands at its 20 m minimum.
const TOWN_STREET_REACH_M: f64 = 12.0;

fn frame_around_selection(s: &mut State, reach_m: f64) {
    let centre = s
        .sel
        .as_deref()
        .and_then(|code| s.project.node_by_code(code))
        .map(|n| n.pos);
    frame_around(s, centre, reach_m);
}

/// Frames the objects within `reach_m` of the first object of `family`, seen from above. The
/// target comes from the objects, so the scene follows the demo wherever its terrain puts it.
fn frame_works_around(s: &mut State, family: Family, reach_m: f64) {
    let centre = s
        .project
        .nodes
        .iter()
        .find(|n| !n.deleted && family.is(&n.family))
        .map(|n| n.pos);
    frame_around(s, centre, reach_m);
}

/// Some room around the framed objects: the camera looks at them obliquely and the canvas is
/// wider than tall, so their footprint alone left the corner works cut at the edge.
const FRAME_MARGIN: f64 = 1.5;

fn frame_around(s: &mut State, centre: Option<redes_core::api::P2>, reach_m: f64) {
    if let Some(centre) = centre {
        let near: Vec<_> = s
            .project
            .nodes
            .iter()
            .filter(|n| !n.deleted && n.pos.dist(centre) <= reach_m)
            .map(|n| (n.code.clone(), n.pos, n.z_rim))
            .collect();
        let origin = s.project.origin;
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for (code, pos, z) in &near {
            let r = s.plan_radius(code);
            let (x, y) = (pos.x - origin.x, pos.y - origin.y);
            for (k, (a, b)) in [(x - r, x + r), (y - r, y + r), (*z, *z)]
                .into_iter()
                .enumerate()
            {
                lo[k] = lo[k].min(a);
                hi[k] = hi[k].max(b);
            }
        }
        s.cam.target = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
        s.cam.distance = ((hi[0] - lo[0]).hypot(hi[1] - lo[1]) * FRAME_MARGIN).max(20.0);
        s.cam.azimuth = -62.0;
        s.cam.elevation = 30.0;
        s.cam.z_scale = 1.0;
    }
    s.fitted = true;
    s.rebuild();
}

/// Scene `iso`: the whole network from the south-east. It frames the network, not the terrain
/// crop around it: the crop of the chain is wider than the chain, and the network was a few
/// pixels across (F17-14).
fn camara_iso(s: &mut State) {
    if let Some((target, diagonal)) = network_extent(&s.project) {
        s.cam.target = target;
        s.cam.distance = (diagonal * 1.25).max(120.0);
    }
    s.cam.azimuth = -55.0;
    s.cam.elevation = 32.0;
    s.fitted = true;
    s.sel = s
        .project
        .nodes
        .iter()
        .find(|n| !n.deleted)
        .map(|n| n.code.clone());
    s.rebuild();
}

/// Centre (local) and plan diagonal of the nodes and link paths, without terrain or context.
fn network_extent(p: &Project) -> Option<([f64; 3], f64)> {
    let nodes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| [n.pos.x, n.pos.y, n.z_rim]);
    let paths = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .flat_map(|l| l.path.iter().map(|q| [q.x, q.y, q.z]));
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for q in nodes.chain(paths) {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    let centre = [
        (lo[0] + hi[0]) * 0.5 - p.origin.x,
        (lo[1] + hi[1]) * 0.5 - p.origin.y,
        (lo[2] + hi[2]) * 0.5,
    ];
    Some((centre, (hi[0] - lo[0]).hypot(hi[1] - lo[1]).max(60.0)))
}

/// Manhole the focus, cut and explosion scenes show: the first one drawn with a library model
/// and connected to pipes (its anchors and channel are then in view), else the first manhole.
fn sample_manhole(p: &Project) -> Option<String> {
    let manholes = || {
        p.nodes
            .iter()
            .filter(|n| !n.deleted && Family::Manhole.is(&n.family))
    };
    manholes()
        .find(|n| n.modelo.is_some() && p.tramos_de(n.id).count() >= 2)
        .or_else(|| manholes().next())
        .map(|n| n.code.clone())
}

/// The profile panel of the collector of the pipe in `$REDES_OBJETO` (F21-07 captures: one line
/// per visible surface), over the plan view.
fn collector_profile(s: &mut State) {
    let Some(code) = std::env::var("REDES_OBJETO").ok() else {
        return;
    };
    match perfil_panel::abrir(&s.project, &code) {
        Ok(pf) => s.perfil = Some(pf),
        Err(e) => s.aviso = Some(e),
    }
    s.sel = Some(code);
    s.cam.azimuth = -90.0;
    s.cam.elevation = 88.0;
    s.fitted = false;
    s.fit();
    s.fitted = true;
}

/// Object the `unidad` scenes show: the code in `$REDES_OBJETO`, else the first object drawn with
/// a library model that is not a manhole (a treatment unit in the chain demo, F17-07).
fn sample_unit(p: &Project) -> Option<String> {
    let alive = || p.nodes.iter().filter(|n| !n.deleted);
    let wanted = std::env::var("REDES_OBJETO").ok();
    match wanted {
        Some(code) => alive().find(|n| n.code == code),
        None => alive().find(|n| n.modelo.is_some() && !Family::Manhole.is(&n.family)),
    }
    .map(|n| n.code.clone())
}

/// The focus frames a whole unit with room for its pipes; a review wants the unit to fill the view.
const CLOSE_UP_ZOOM: f64 = 0.65;

/// Scene `guardando`: the window while a save is in flight (F15-09). The capture's writer holds
/// for a few seconds and writes nothing, so the frame always catches «guardando…».
fn saving_in_progress(s: &mut State) {
    s.saver = saving::Saver::with_writer(Arc::new(|_, _| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        Ok(())
    }));
    s.path
        .get_or_insert_with(|| PathBuf::from("la-esperanza.redes"));
    s.mark_edited();
    s.save();
}

/// Scene `unidad`: the sample unit up close without terrain or selection tint, as it was baked.
fn unit_close_up(s: &mut State) {
    s.sel = sample_unit(&s.project);
    s.enfocar();
    s.layers.terreno = false;
    s.sel = None;
    s.cam.distance *= CLOSE_UP_ZOOM;
    s.cam.elevation = 30.0;
    s.rebuild();
}

/// Scene `unidad-corte`: the sample unit cut by the vertical plane through its centre, seen from
/// the removed side (painter only: the 3D pass does not cut).
fn unit_cut(s: &mut State) {
    s.sel = sample_unit(&s.project);
    s.enfocar();
    s.layers.terreno = false;
    s.alternar_corte();
    s.sel = None;
    s.cam.distance *= CLOSE_UP_ZOOM;
    s.cam.azimuth = -25.0;
    s.cam.elevation = 18.0;
    s.rebuild();
}

/// Where the pipe that ends at the sample manhole meets its wall: the point on its axis
/// `along` metres upstream of the wall and its plan direction (degrees, towards the manhole).
/// From there the trimmed end, the last bell and a spigot are in view (F17-04).
fn pipe_entering_sample_manhole(s: &State, along: f64) -> Option<([f64; 3], f64)> {
    let p = &s.project;
    let manhole = p.node_by_code(&sample_manhole(p)?)?;
    let link = p
        .links
        .iter()
        .filter(|l| !l.deleted && l.to == manhole.id)
        .max_by_key(|l| l.modelo.is_some())?;
    let axis = redes_core::api::escena::drawn_axis_local(p, link, &Default::default());
    let (end, before) = (axis[axis.len() - 1], axis[axis.len() - 2]);
    let d = [end[0] - before[0], end[1] - before[1], end[2] - before[2]];
    let plan = d[0].hypot(d[1]).max(1e-6);
    let t = along / plan;
    let target = [end[0] - d[0] * t, end[1] - d[1] * t, end[2] - d[2] * t];
    Some((target, d[1].atan2(d[0]).to_degrees()))
}

/// Escena `tubo`: a pipe entering a manhole up close, without terrain or selection.
fn escena_tubo(s: &mut State) {
    s.layers.terreno = false;
    s.sel = None;
    if let Some((target, heading)) = pipe_entering_sample_manhole(s, 1.6) {
        s.cam.target = target;
        s.cam.distance = 5.5;
        s.cam.azimuth = (heading - 120.0) as f32;
        s.cam.elevation = 22.0;
        s.cam.z_scale = 1.0;
    }
    s.fitted = true;
    s.rebuild();
}

/// Escena `tubo-corte`: the same pipe cut across through the ring of its last joint, seen from
/// the manhole side: socket, ring and spigot in section (painter only).
fn escena_tubo_corte(s: &mut State) {
    escena_tubo(s);
    if let Some((target, heading)) = last_joint_ring(s) {
        s.opts.corte_x = Some(target[0] as f32);
        s.cam.target = target;
        s.cam.distance = 1.6;
        s.cam.azimuth = (heading - 200.0) as f32;
        s.cam.elevation = 12.0;
    }
    s.rebuild();
}

/// The middle of the socket of the last whole segment of the pipe entering the sample manhole,
/// where its ring is, and the pipe heading (degrees).
fn last_joint_ring(s: &mut State) -> Option<([f64; 3], f64)> {
    let pipes = s.tuberias();
    let p = &s.project;
    let manhole = p.node_by_code(&sample_manhole(p)?)?;
    let (link, seg) = p
        .links
        .iter()
        .filter(|l| !l.deleted && l.to == manhole.id)
        .find_map(|l| pipes.by_link.get(&l.id).map(|seg| (l, seg)))?;
    let axis = redes_core::api::escena::drawn_axis_local(p, link, &pipes.node_anchors);
    let last_whole = pipes
        .lay(link.id, &axis, seg)
        .into_iter()
        .rev()
        .find(|piece| piece.kind == redes_core::api::escena::PieceKind::Full)?;
    let ring = seg.laying_length_m + 0.65 * (seg.span_m.1 - seg.laying_length_m);
    let [dx, dy, _] = last_whole.direction;
    Some((
        last_whole.place([ring as f32, 0.0, 0.0]),
        dy.atan2(dx).to_degrees(),
    ))
}

/// Scenes `codo-modelo`, `valvula-modelo`…: the first object of the family (and subtype, if
/// given) drawn with a baked piece, up close without terrain or selection tint, as
/// `pozo-modelo` does for the manhole (docs/familias/F17-05-accesorios.md).
fn show_baked(s: &mut State, family: Family, subtype: &str, distance_m: f64) {
    s.sel = s
        .project
        .nodes
        .iter()
        .find(|n| {
            !n.deleted
                && n.modelo.is_some()
                && family.is(&n.family)
                && (subtype.is_empty() || n.ty == subtype)
        })
        .map(|n| n.code.clone());
    s.enfocar();
    s.layers.terreno = false;
    s.sel = None;
    s.cam.elevation = 28.0;
    s.cam.distance = distance_m;
    s.rebuild();
}

/// Escena `pozos`: primer plano del primer pozo (cono, marco, tapa y escalera). El objetivo sale
/// del pozo, en coordenadas locales: un objetivo fijo quedaba lejos de la red al cambiar el demo y
/// el lienzo salía vacío, con y sin `--gpu3d`.
fn camara_pozos(s: &mut State) {
    let pozo = s
        .project
        .nodes
        .iter()
        .find(|n| !n.deleted && Family::Manhole.is(&n.family))
        .map(|n| (n.code.clone(), n.pos, n.z_rim));
    if let Some((code, pos, z)) = pozo {
        s.cam.target = [
            pos.x - s.project.origin.x,
            pos.y - s.project.origin.y,
            z - 0.5,
        ];
        s.cam.distance = 16.0;
        s.cam.azimuth = -64.0;
        s.cam.elevation = 22.0;
        s.sel = Some(code);
    }
    s.fitted = true;
    s.rebuild();
}

#[cfg(test)]
mod tests {
    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// D30: a sloped link shows its 3D grid length first with the plan one beside it; without
    /// heights that are data, the plan one alone, and the note says why.
    #[test]
    fn the_inspector_gives_the_3d_grid_length_and_the_plan_one() {
        let p = redes_core::api::demos::catalogo().unwrap();
        let mut l = p.links.iter().find(|l| !l.deleted).unwrap().clone();
        l.sin_dato.clear();
        let start = l.path[0];
        let mut end = start;
        end.x += 30.0;
        end.z -= 4.0;
        l.path = vec![start, end];
        let rows = super::length_rows(&l);
        assert_eq!(rows[0], ("longitud 3D", "30.27 m".to_string()));
        assert_eq!(rows[1], ("longitud en planta", "30.00 m".to_string()));
        assert!(super::length_note(&l).contains("de cuadrícula (CRS del proyecto)"));

        l.sin_dato.push(redes_core::api::COTA_SOLERA.into());
        let rows = super::length_rows(&l);
        assert_eq!(rows[0], ("longitud en planta", "30.00 m".to_string()));
        assert_eq!(rows[1], ("longitud 3D", "—".to_string()));
        assert!(
            super::length_note(&l).contains(redes_core::api::NO_DECLARED_HEIGHTS),
            "{}",
            super::length_note(&l)
        );
    }

    /// D26: no weight without a declared density, and the declared one names its source.
    #[test]
    fn the_inspector_weighs_only_with_a_declared_density() {
        let p = redes_core::api::demos::catalogo().unwrap();
        let mut n = p.nodes[0].clone();
        n.datos.clear();
        assert_eq!(super::weight_row(&n), None);
        let datum = |valor: f64, unidad: &str, fuente: &str| redes_core::api::Dato {
            valor,
            unidad: unidad.into(),
            fuente: fuente.into(),
        };
        n.datos
            .insert("volumen_m3".into(), datum(2.0, "m3", "modelo:pozo"));
        let missing = super::weight_row(&n).unwrap();
        assert!(missing.starts_with("— (sin densidad"), "{missing}");
        n.datos
            .insert("densidad".into(), datum(2.4, "t/m3", "planos EPMAPS"));
        assert_eq!(
            super::weight_row(&n).unwrap(),
            "4.80 t · 2.40 t/m³ · planos EPMAPS"
        );
    }

    #[test]
    fn the_terrain_starts_off_only_when_asked_on_the_command_line() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(super::terrain_hidden_by(&args(&[
            "--snap",
            "x.png",
            "--sin-terreno"
        ])));
        assert!(!super::terrain_hidden_by(&args(&[
            "--snap",
            "x.png",
            "--rayos-x"
        ])));
    }

    /// F21-01: a capture sets the terrain's look from the command line over the project's.
    #[test]
    fn the_command_line_sets_the_terrain_look() {
        use redes_core::api::terreno::{Ramp, TerrainLook};
        let base = TerrainLook::default();
        assert_eq!(
            super::look_from_args(base, &args(&["--snap", "x.png"])),
            base
        );
        let look = super::look_from_args(
            base,
            &args(&[
                "--sombreado",
                "no",
                "--luz",
                "270,30",
                "--rampa",
                "grises",
                "--rampa-cotas",
                "2500,2400",
                "--rampa-opacidad",
                "0.5",
            ]),
        );
        assert!(!look.shading);
        assert_eq!(
            (look.light_azimuth_deg, look.light_altitude_deg),
            (270.0, 30.0)
        );
        assert_eq!(look.ramp, Ramp::Greys);
        assert_eq!((look.ramp_min, look.ramp_max), (Some(2400.0), Some(2500.0)));
        assert_eq!(look.ramp_opacity, 0.5);
        let wrong = super::look_from_args(base, &args(&["--rampa", "arcoiris"]));
        assert_eq!(
            wrong.ramp, base.ramp,
            "an unknown ramp leaves the project's"
        );
    }

    #[test]
    fn the_ramp_steps_are_round() {
        assert_eq!(super::ramp_step_m((2400.0, 2600.0)), 10.0);
        assert_eq!(super::ramp_step_m((0.0, 30.0)), 2.0);
        assert_eq!(super::ramp_step_m((0.0, 900.0)), 50.0);
    }

    /// A look changed in the app goes into the project on save; untouched, the project keeps
    /// saying nothing.
    #[test]
    fn a_changed_terrain_look_is_saved_with_the_project() {
        let dir = std::env::temp_dir().join("redes_app_look_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.redes");
        let mut s = super::State::new();
        s.path = Some(path.clone());
        s.save();
        s.finish_saving();
        let untouched = redes_core::api::abrir(&path).unwrap();
        assert_eq!(untouched.terrain_look, None);
        s.change_terrain_look(|l, _| l.ramp = redes_core::api::terreno::Ramp::Greys);
        assert!(s.dirty);
        s.save();
        s.finish_saving();
        let saved = redes_core::api::abrir(&path).unwrap();
        assert_eq!(saved.terrain_look, Some(s.terrain_look));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn wait_for_the_save(s: &mut super::State) {
        let start = std::time::Instant::now();
        while !s.take_finished_save() {
            assert!(start.elapsed().as_secs() < 10, "the save never ended");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Guardar returns while the worker writes the snapshot taken at the press; an edit made
    /// meanwhile is not in that file, so the window stays dirty until the next save (F15-09).
    #[test]
    fn an_edit_during_a_save_keeps_the_project_dirty() {
        let (writer, gate) = crate::saving::tests::gated_writer();
        let mut s = super::State::new();
        s.path = Some(PathBuf::from("no-se-escribe.redes"));
        s.saver = crate::saving::Saver::with_writer(writer);
        let before = s.project.revision;
        let code = s.project.nodes[0].code.clone();
        let observe = move || redes_core::api::Comando::Observar {
            codigo: code.clone(),
            texto: "Tapa".into(),
            ubicacion: None,
        };
        s.apply(observe()).unwrap();
        s.save();
        let snapshot = gate
            .started
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        assert!(snapshot > before, "the first edit is in the snapshot");
        assert_eq!(super::save_label(&s), "Guardando…");
        assert_eq!(super::unsaved_label(&s), "guardando…");
        assert!(s.aviso.as_deref().unwrap_or("").starts_with("Guardando"));

        s.apply(observe()).unwrap();
        assert!(s.project.revision > snapshot);
        gate.release.send(()).unwrap();
        wait_for_the_save(&mut s);
        assert!(s.dirty, "the edit made during the save is not in the file");
        assert_eq!(super::unsaved_label(&s), "cambios sin guardar");
        assert!(s.aviso.as_deref().unwrap_or("").starts_with("Guardado"));

        s.save();
        assert_eq!(
            gate.started
                .recv_timeout(std::time::Duration::from_secs(10)),
            Ok(s.project.revision)
        );
        gate.release.send(()).unwrap();
        s.finish_saving();
        assert!(!s.dirty);
        assert_eq!(super::save_label(&s), "Guardar");
    }

    /// A failed save says why and leaves the window dirty.
    #[test]
    fn a_failed_save_keeps_the_project_dirty() {
        let mut s = super::State::new();
        s.path = Some(PathBuf::from("no-se-escribe.redes"));
        s.saver = crate::saving::Saver::with_writer(std::sync::Arc::new(|_, _| {
            Err(redes_core::api::redes_err!(IoLocked, "disco ocupado"))
        }));
        s.mark_edited();
        s.save();
        s.finish_saving();
        assert!(s.dirty);
        let notice = s.aviso.clone().unwrap_or_default();
        assert!(notice.starts_with("No se pudo guardar") && notice.contains("disco ocupado"));
    }

    #[test]
    fn the_inspector_counts_the_grid_nodes_of_the_terrain() {
        let p = redes_core::api::demos::cadena().unwrap();
        let terrain = p.terrain.as_ref().expect("the chain lies on its crop");
        let grid = terrain.survey.as_ref().and_then(|s| s.grid.as_ref());
        let nodes = grid.expect("the crop is a grid").nodes_used;
        assert!(nodes > 0);
        let counts = super::terrain_counts(terrain);
        assert_eq!(counts[0].0, "puntos de terreno");
        assert!(
            counts[0].1 >= nodes,
            "{counts:?} with {nodes} grid nodes in the TIN"
        );
        assert!(counts.contains(&("de ellos, nodos de malla", nodes)));
    }

    #[test]
    fn the_scenes_show_the_object_named_on_the_command_line() {
        let p = redes_core::api::demos::cadena().unwrap();
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            super::requested_object(&p, &args(&["--snap", "x.png", "--objeto", "DZ-001"])),
            Some("DZ-001".to_string())
        );
        assert_eq!(
            super::requested_object(&p, &args(&["--objeto", "NO-EXISTE"])),
            None
        );
        assert_eq!(super::requested_object(&p, &args(&["--objeto"])), None);
    }

    #[test]
    fn a_manhole_without_inner_diameter_shows_no_diameter() {
        let mut n = redes_core::api::demos::project()
            .unwrap()
            .nodes
            .into_iter()
            .find(|n| n.family == "saneamiento.pozo")
            .unwrap();
        n.attrs.insert(
            "diametro_interior".into(),
            redes_core::api::familias::Value::Num(1.5),
        );
        assert_eq!(super::inner_diameter_text(&n), "1.50 m");
        n.attrs.remove("diametro_interior");
        assert_eq!(super::inner_diameter_text(&n), redes_core::api::SIN_DATO);
        assert!(
            n.drawing_diameter_m() > 0.0,
            "the fallback piece still has a size"
        );
    }

    #[test]
    fn a_flume_shows_the_function_the_design_declares_or_a_dash() {
        let mut p = redes_core::api::demos::cadena().unwrap();
        let flume = p.node_by_code_mut("AF-001").unwrap();
        flume.attrs.remove("funcion");
        assert_eq!(
            super::flume_function_text(flume).as_deref(),
            Some(redes_core::api::SIN_DATO)
        );
        flume.attrs.insert(
            "funcion".into(),
            redes_core::api::familias::Value::Text("mezcla".into()),
        );
        assert_eq!(super::flume_function_text(flume).as_deref(), Some("mezcla"));
        let tank = p.node_by_code("TQ-002").unwrap();
        assert_eq!(super::flume_function_text(tank), None);

        let declared = family("comun.aforador").unwrap().attr("funcion").unwrap();
        assert!(!declared.required && declared.default.is_none());
        assert!(matches!(
            declared.ty,
            api::familias::AttrType::Enum(options) if options == ["aforo", "mezcla"]
        ));
    }

    use super::*;
    use rune::{Env, Runtime};

    /// Un clic en el chip del inspector cambia el estado y marca el documento como sucio.
    #[test]
    fn observar_desde_el_inspector_cambia_el_estado() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        let (x, y) = rt
            .find("btn-observar")
            .expect("el chip Observar debe estar montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        let n = rt
            .state
            .project
            .node_by_code("PZ-001")
            .expect("PZ-001 existe");
        assert_eq!(
            n.estado,
            EstadoObjeto::Observado,
            "el clic debe observar el pozo"
        );
        assert_eq!(
            n.nota_vigente(),
            Some(observaciones::TEXTO_POR_DEFECTO),
            "la observacion queda en el historial"
        );
        assert!(rt.state.dirty, "queda un cambio sin guardar");
    }

    /// Foco: la cámara se acerca a la pieza y queda marcada como enfocada.
    #[test]
    fn el_boton_foco_acerca_la_camara() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        let (x, y) = rt
            .find("btn-foco")
            .expect("el botón Foco debe estar montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.opts.foco.is_some(), "queda un objeto enfocado");
        assert!(
            rt.state.cam.distance < 20.0,
            "la cámara se acerca: {}",
            rt.state.cam.distance
        );
        assert!(
            (rt.state.cam.z_scale - 1.0).abs() < 1e-9,
            "en foco se dibuja a escala real"
        );
    }

    /// La escena `pozos` mira al pozo elegido: su tapa y su solera caen dentro del lienzo.
    #[test]
    fn la_escena_pozos_encuadra_el_pozo() {
        let mut st = State::new();
        camara_pozos(&mut st);
        let code = st.sel.clone().expect("elige un pozo");
        let n = st.project.node_by_code(&code).expect("pozo vivo");
        let (x, y) = (n.pos.x - st.project.origin.x, n.pos.y - st.project.origin.y);
        let [w, h] = st.cam.viewport;
        for z in [n.z_rim, n.z_invert] {
            let q = st.cam.project([x, y, z]).expect("delante de la cámara");
            assert!(
                (0.0..=w).contains(&q[0]) && (0.0..=h).contains(&q[1]),
                "{code} a cota {z} cae fuera del lienzo: {q:?} en {w}x{h}"
            );
        }
    }

    /// Con `--gpu3d`, arrastrar, girar con la rueda o cambiar de cámara solo mueve la matriz: la
    /// malla (`triangulos_exportables`) no se regenera. Apagar una capa sí la regenera (F14-02).
    #[test]
    fn mover_la_camara_en_3d_no_regenera_la_malla() {
        let mut st = State::new();
        st.gpu3d = true;
        st.rebuild();
        let generacion = |rt: &Runtime<State>| rt.state.geom.lock().unwrap().generation;
        let vp = |rt: &Runtime<State>| rt.state.geom.lock().unwrap().view_proj;
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        let g0 = generacion(&rt);
        assert!(g0 > 0, "la malla inicial se generó");
        assert!(!rt.state.geom.lock().unwrap().scene.is_empty());
        assert!(
            rt.state
                .scene
                .prims
                .iter()
                .all(|p| matches!(p, Prim::Line { .. })),
            "in 3D the painter scene is not built: only the lines of distant pipes"
        );
        let (az0, vp0) = (rt.state.cam.azimuth, vp(&rt));

        let (x, y) = rt.find("plano3d").expect("lienzo montado");
        rt.pointer_down(x, y);
        for i in 1..=6 {
            rt.pointer_move(x + 12.0 * i as f32, y + 4.0 * i as f32);
            rt.frame(1.0 / 60.0);
        }
        rt.pointer_up(x + 72.0, y + 24.0);
        rt.wheel(x, y, -120.0);
        rt.frame(1.0 / 60.0);

        assert!(
            (rt.state.cam.azimuth - az0).abs() > 1.0,
            "el arrastre orbitó la cámara"
        );
        assert_ne!(vp(&rt), vp0, "la matriz sigue a la cámara");
        assert_eq!(
            generacion(&rt),
            g0,
            "mover la cámara no debe regenerar la malla"
        );

        let (x, y) = rt.find("btn-edificios").expect("chip Edificios montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(generacion(&rt), g0 + 1, "apagar una capa regenera una vez");
    }

    /// Perfil: el botón del inspector de un tramo abre el perfil del colector y se puede cerrar.
    #[test]
    fn el_boton_perfil_abre_y_cierra_el_perfil_del_colector() {
        let mut st = State::new();
        st.sel = Some("CL-003".to_string());
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        let (x, y) = rt.find("btn-perfil").expect("botón Perfil montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        let pf = rt.state.perfil.as_ref().expect("perfil abierto");
        assert_eq!(
            pf.tramos.len(),
            8,
            "troncal más emisario, de cabecera a descarga"
        );
        assert!(rt.find("panel-perfil").is_some());
        let (x, y) = rt.find("btn-perfil-cerrar").expect("botón cerrar");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.perfil.is_none());
    }

    /// Corte: el plano se activa y se puede desactivar.
    #[test]
    fn el_boton_corte_activa_y_desactiva_el_plano() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        let (x, y) = rt
            .find("btn-corte")
            .expect("el botón Corte debe estar montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.opts.corte_x.is_some(), "el corte queda activo");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.opts.corte_x.is_none(), "el segundo clic lo apaga");
    }

    /// Explosión: las piezas del objeto enfocado se separan.
    #[test]
    fn el_boton_explosion_separa_la_pieza() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        let (x, y) = rt
            .find("btn-explosion")
            .expect("el botón Explosión debe estar montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.opts.explosion > 0.0, "la explosión queda activa");
    }

    /// La app no edita el diseño (D12): con un pozo seleccionado el inspector no monta ningún
    /// control para cambiar DN, diámetro o profundidad (se retiró «Parámetros (en vivo)»).
    #[test]
    fn el_inspector_no_edita_parametros_del_diseno() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        st.rebuild();
        let revision = st.project.revision;
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        // El inspector sí está montado: la revisión sigue disponible.
        assert!(rt.find("btn-deshacer").is_some(), "Deshacer montado");
        for clave in [
            "btn-dn-menos",
            "btn-dn-mas",
            "btn-dia-menos",
            "btn-dia-mas",
            "btn-prof-menos",
            "btn-prof-mas",
        ] {
            assert!(
                rt.find(clave).is_none(),
                "{clave}: la app no edita parámetros del diseño (D12)"
            );
        }
        assert_eq!(rt.state.project.revision, revision);
        assert!(!rt.state.dirty);
    }

    /// Salir vuelve al modo normal.
    #[test]
    fn salir_del_modo_vuelve_a_la_vista_general() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        let (x, y) = rt.find("btn-corte").expect("Corte montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        let (x, y) = rt.find("btn-salir").expect("Salir montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.opts.corte_x.is_none());
        assert!(rt.state.opts.foco.is_none());
        assert!(rt.state.cam.distance > 20.0, "vuelve al encuadre general");
    }

    /// Abrir un archivo que no existe no debe caer en silencio al proyecto de demostración.
    #[test]
    fn abrir_un_archivo_inexistente_no_cae_al_demo() {
        let (p, ruta, error) = cargar_de(vec![PathBuf::from("no-existe-de-verdad.redes")]);
        assert!(ruta.is_none());
        assert_eq!(p.count(), 0, "no debe cargar el demo");
        let msg = error.expect("debe explicar el fallo");
        assert!(msg.contains("no-existe-de-verdad.redes"), "{msg}");
    }

    /// Sin candidatos sí se carga el demo (primer arranque sin proyecto).
    #[test]
    fn sin_candidatos_carga_el_demo() {
        let (p, ruta, error) = cargar_de(Vec::new());
        assert!(ruta.is_none() && error.is_none());
        assert!(p.count() > 0, "el demo debe tener objetos");
    }

    /// Sin seleccion no hay botones de revision.
    #[test]
    fn sin_seleccion_no_hay_chips() {
        let st = State::new();
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        assert!(rt.find("btn-observar").is_none());
    }

    /// A window tall enough that the «Rendimiento» section is on screen without scrolling.
    fn runtime(st: State) -> Runtime<State> {
        let mut rt = Runtime::new(
            st,
            view,
            // Tall enough for the whole left panel: a button below its fold takes no press.
            (1280.0, 1400.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        rt
    }

    fn press(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} mounted"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    /// The GPU view waiting for Rune's device, as a window opens (F21-11).
    fn waiting_for_the_gpu() -> State {
        let mut st = State::new();
        st.gpu3d = true;
        st.adapter = gpu_choice::AdapterStatus::Waiting;
        st.rebuild();
        st
    }

    /// F21-11: an adapter that runs on the CPU (WARP) opens the project with the warning, on the
    /// low detail, and the user can close the warning and raise the detail.
    #[test]
    fn a_software_adapter_warns_and_starts_low() {
        let mut st = waiting_for_the_gpu();
        st.adapter_found(gpu_choice::fake_adapter(wgpu::DeviceType::Cpu));
        assert_eq!(st.no_gpu_warning(), Some(gpu_choice::NO_GPU_WARNING));
        assert_eq!(st.geom.lock().unwrap().detail.triangle_budget, 200_000);
        assert!(st.draws_on_gpu(), "it still draws with the GPU view");
        let mut rt = runtime(st);
        assert!(
            rt.find("aviso-sin-gpu").is_some(),
            "the warning is on screen"
        );
        assert!(rt.find("rendimiento-gpu").is_some());
        press(&mut rt, "btn-cerrar-aviso-gpu");
        assert!(rt.find("aviso-sin-gpu").is_none(), "closed");
        press(&mut rt, "btn-detalle-alto");
        let raised = rt.state.geom.lock().unwrap().detail;
        assert_eq!(raised, detail::LEVELS[6], "the user raises the detail");
    }

    /// F21-02: «Curvas de nivel» draws the contours in the painter with their labels, changes
    /// interval and index lines from the panel, keeps them in the look that is saved, and «No»
    /// lets the traced lines go.
    #[test]
    fn the_terrain_panel_turns_the_contours_on() {
        let contour_lines = |s: &State| {
            s.scene
                .prims
                .iter()
                .filter(|p| {
                    matches!(p, api::escena::Prim::Line { color, .. }
                        if color[..3] == api::terreno::curvas::LINE_COLOUR)
                })
                .count()
        };
        let mut rt = runtime(State::new());
        assert_eq!(contour_lines(&rt.state), 0);
        press(&mut rt, "curvas-si");
        assert!(
            rt.state.terrain_look.contours.shown
                && rt.state.project.terrain_look == Some(rt.state.terrain_look)
        );
        let set = rt.state.contour_set.clone().expect("a contour set");
        let lines = contour_lines(&rt.state);
        assert!(lines > 0, "the painter draws them");
        assert!(!rt.state.scene.contour_labels.is_empty(), "with labels");
        press(&mut rt, "curvas-intervalo-mas");
        assert_eq!(rt.state.terrain_look.contours.interval_m, 2.0);
        assert!(
            !Arc::ptr_eq(rt.state.contour_set.as_ref().unwrap(), &set),
            "another interval"
        );
        assert!(contour_lines(&rt.state) < lines, "fewer lines");
        press(&mut rt, "curvas-maestra-mas");
        assert_eq!(rt.state.terrain_look.contours.index_every, 10);
        press(&mut rt, "curvas-rotulos");
        assert!(rt.state.scene.contour_labels.is_empty());
        press(&mut rt, "curvas-no");
        assert!(rt.state.contour_set.is_none());
        assert_eq!(contour_lines(&rt.state), 0);
    }

    /// F21-04: «Densidad del levantamiento» marks the triangles longer than the user's threshold
    /// in the painter, with a legend and the density in the inspector; the heights stay.
    #[test]
    fn the_terrain_panel_turns_the_density_layer_on() {
        let marked = |s: &State| {
            s.scene
                .prims
                .iter()
                .filter(|p| {
                    matches!(p, api::escena::Prim::Poly { fill, .. }
                        if fill[0] > fill[1] + 0.15 && fill[2] > fill[1] + 0.1)
                })
                .count()
        };
        let mut rt = runtime(State::new());
        let probe = rt.state.project.nodes[0].pos;
        let height = |s: &State| s.project.terrain.as_ref().unwrap().z_at(probe);
        let before = height(&rt.state);
        assert!(rt.find("leyenda-densidad").is_none());
        assert_eq!(marked(&rt.state), 0);
        press(&mut rt, "densidad-si");
        assert!(
            rt.state.terrain_look.density.shown
                && rt.state.project.terrain_look == Some(rt.state.terrain_look)
        );
        let mask = rt.state.sparse_mask.clone().expect("a mask");
        assert_eq!(mask.max_edge_m, api::terreno::calidad::DEFAULT_MAX_EDGE_M);
        assert!(
            rt.find("leyenda-densidad").is_some(),
            "the legend says what is marked"
        );
        assert!(survey_density_row(&rt.state, probe).is_some());
        // The demo is a 10 m grid: at 10 m its diagonals are long, at 50 m nothing is.
        assert_eq!(mask.long_triangles, 0);
        assert_eq!(marked(&rt.state), 0);
        while rt.state.terrain_look.density.max_edge_m > 10.0 {
            press(&mut rt, "densidad-lado-menos");
        }
        let mask = rt.state.sparse_mask.clone().unwrap();
        assert_eq!(mask.max_edge_m, 10.0);
        assert!(mask.long_triangles > 0);
        assert!(marked(&rt.state) > 0, "the painter tints them");
        assert_eq!(height(&rt.state), before, "z_at stays");
        press(&mut rt, "densidad-no");
        assert!(rt.state.sparse_mask.is_none());
        assert_eq!(marked(&rt.state), 0);
        let args: Vec<String> = ["--densidad", "25"].map(String::from).to_vec();
        let look = look_from_args(TerrainLook::default(), &args);
        assert!(look.density.shown && look.density.max_edge_m == 25.0);
    }

    /// F21-05: «Vista suavizada» is off by default; on, it is saved with the look and labelled in
    /// the legend and the panel; the painter says it only shows in the GPU view; heights stay.
    #[test]
    fn the_terrain_panel_labels_the_smoothed_view() {
        let mut rt = runtime(State::new());
        let probe = rt.state.project.nodes[0].pos;
        let height = |s: &State| s.project.terrain.as_ref().unwrap().z_at(probe);
        let before = height(&rt.state);
        assert!(!rt.state.terrain_look.smoothing, "off by default");
        assert!(rt.find("leyenda-suavizado").is_none());
        press(&mut rt, "suavizado-si");
        assert!(
            rt.state.terrain_look.smoothing
                && rt.state.project.terrain_look == Some(rt.state.terrain_look)
        );
        assert!(
            rt.find("leyenda-suavizado").is_some(),
            "labelled in the view"
        );
        assert!(rt.find("suavizado-nota").is_some());
        assert!(
            smoothing_note(&rt.state).starts_with("Solo en la vista GPU"),
            "the painter says it draws the surveyed TIN"
        );
        assert_eq!(height(&rt.state), before, "z_at stays");
        press(&mut rt, "suavizado-no");
        assert!(!rt.state.terrain_look.smoothing);
        assert!(rt.find("leyenda-suavizado").is_none());
        let args: Vec<String> = ["--suavizado"].map(String::from).to_vec();
        assert!(look_from_args(TerrainLook::default(), &args).smoothing);
        assert!(!look_from_args(TerrainLook::default(), &[]).smoothing);
    }

    #[test]
    fn steppers_walk_the_offered_values() {
        let options = api::terreno::curvas::INTERVALS_M;
        assert_eq!(step_through(&options, 1.0, 1.0), 2.0);
        assert_eq!(step_through(&options, 1.0, -1.0), 0.5);
        assert_eq!(step_through(&options, 20.0, 1.0), 20.0);
        assert_eq!(step_through(&options, 0.5, -1.0), 0.5);
        assert_eq!(step_through(&options, 3.0, 1.0), 5.0, "between two values");
        let args: Vec<String> = [
            "--curvas",
            "2",
            "--curvas-maestra",
            "10",
            "--curvas-sin-rotulos",
        ]
        .map(String::from)
        .to_vec();
        let look = look_from_args(TerrainLook::default(), &args);
        assert!(look.contours.shown && !look.contours.labels);
        assert_eq!(
            (look.contours.interval_m, look.contours.index_every),
            (2.0, 10)
        );
        let style = |a: &[&str]| {
            works_style_from_args(
                WorksStyle::default(),
                &a.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            )
        };
        assert_eq!(style(&["--obras-estilo", "hueco"]), WorksStyle::Hole);
        assert_eq!(style(&["--obras-estilo", "x"]), WorksStyle::Translucent);
    }

    /// F21-09: «Obras visibles» opens the terrain around the works in the painter and hands the
    /// same window to the GPU pass; the margin grows it; «No» closes it.
    #[test]
    fn works_visible_opens_the_terrain_around_the_works() {
        let faint = |s: &State| {
            s.scene
                .prims
                .iter()
                .filter(|p| matches!(p, api::escena::Prim::Poly { fill, .. } if fill[3] < 1.0))
                .count()
        };
        let mut rt = runtime(State::new());
        let whole = faint(&rt.state);
        press(&mut rt, "obras-todas");
        let window = rt
            .state
            .works_window
            .clone()
            .expect("a window over the works");
        assert!(
            faint(&rt.state) > whole,
            "the painter draws the ground over the works translucent (F21-09b)"
        );
        press(&mut rt, "obras-hueco");
        assert_eq!(rt.state.works_style, WorksStyle::Hole);
        assert_eq!(faint(&rt.state), whole, "a hole draws none of it");
        press(&mut rt, "obras-translucido");
        assert!(
            rt.state
                .geom
                .lock()
                .unwrap()
                .works_window
                .as_ref()
                .is_some_and(|w| Arc::ptr_eq(w, &window)),
            "the GPU pass gets the same window"
        );
        let cells = |w: &WorksMask| {
            w.cells
                .iter()
                .filter(|c| **c >= api::escena::EDGE_LEVEL)
                .count()
        };
        press(&mut rt, "obras-margen-mas");
        assert_eq!(rt.state.works_margin_m, 1.5);
        let wider = rt.state.works_window.clone().unwrap();
        assert!(cells(&wider) > cells(&window));
        rt.state.cam.orbit(10.0, 0.0);
        rt.state.rebuild();
        assert!(
            Arc::ptr_eq(rt.state.works_window.as_ref().unwrap(), &wider),
            "a camera move does not remake the window"
        );
        press(&mut rt, "obras-no");
        assert!(rt.state.works_window.is_none());
        let closed = faint(&rt.state);
        press(&mut rt, "obras-todas");
        assert!(
            faint(&rt.state) > closed,
            "the same camera, with and without"
        );
    }

    #[test]
    fn the_command_line_sets_the_works_visible() {
        let base = (WorksVisible::None, 1.0);
        assert_eq!(
            super::works_from_args(base, &args(&["--snap", "x.png"])),
            base
        );
        assert_eq!(
            super::works_from_args(
                base,
                &args(&["--obras-visibles", "todas", "--margen-obras", "2.5"])
            ),
            (WorksVisible::All, 2.5)
        );
        assert_eq!(
            super::works_from_args(base, &args(&["--obras-visibles", "seleccion"])).0,
            WorksVisible::AroundSelection
        );
        assert_eq!(
            super::works_from_args(
                base,
                &args(&["--obras-visibles", "x", "--margen-obras", "99"])
            ),
            (WorksVisible::None, api::escena::MAX_MARGIN_M)
        );
    }

    /// F21-01: the «Terreno» section changes what the GPU pass and the painter draw with, and the
    /// ramp's legend is on the view only while there is a ramp.
    #[test]
    fn the_terrain_section_drives_the_look_and_the_legend() {
        use redes_core::api::terreno::Ramp;
        let mut st = waiting_for_the_gpu();
        st.adapter_found(gpu_choice::fake_adapter(wgpu::DeviceType::IntegratedGpu));
        let mut rt = runtime(st);
        assert!(
            rt.find("leyenda-rampa").is_some(),
            "the default ramp has a legend"
        );
        press(&mut rt, "btn-sombreado");
        assert!(!rt.state.terrain_look.shading);
        assert!(!rt.state.geom.lock().unwrap().terrain_look.shading);
        press(&mut rt, "luz-azimut-mas");
        assert_eq!(rt.state.terrain_look.light_azimuth_deg, 330.0);
        press(&mut rt, "rampa-min-mas");
        assert!(rt.state.terrain_look.ramp_min.is_some());
        press(&mut rt, "rampa-auto");
        assert_eq!(rt.state.terrain_look.ramp_min, None);
        press(&mut rt, "rampa-sin");
        assert_eq!(rt.state.terrain_look.ramp, Ramp::None);
        assert!(rt.find("leyenda-rampa").is_none(), "no ramp, no legend");
        assert!(rt.state.dirty, "the look is saved with the project");
    }

    #[test]
    fn a_graphics_card_opens_without_the_warning() {
        let mut st = waiting_for_the_gpu();
        st.adapter_found(gpu_choice::fake_adapter(wgpu::DeviceType::IntegratedGpu));
        assert_eq!(st.no_gpu_warning(), None);
        assert_eq!(
            st.geom.lock().unwrap().detail,
            detail::LEVELS[detail::F21_06_LEVEL]
        );
        let rt = runtime(st);
        assert!(rt.find("aviso-sin-gpu").is_none());
    }

    /// Without an adapter the painter takes over, with the warning: the network is drawn.
    #[test]
    fn without_an_adapter_the_painter_draws() {
        let mut st = waiting_for_the_gpu();
        assert!(
            st.scene
                .prims
                .iter()
                .all(|p| matches!(p, Prim::Line { .. })),
            "waiting: the painter scene is not built"
        );
        assert!(!st.check_adapter(1.0), "still waiting");
        assert!(st.check_adapter(gpu_choice::NO_ADAPTER_AFTER_S + 1.0));
        assert!(!st.draws_on_gpu());
        assert!(
            st.scene
                .prims
                .iter()
                .any(|p| matches!(p, Prim::Poly { .. })),
            "the painter draws the network"
        );
        assert_eq!(st.no_gpu_warning(), Some(gpu_choice::NO_GPU_WARNING));
        assert!(!st.check_adapter(100.0), "only once");
        let rt = runtime(st);
        assert!(rt.find("aviso-sin-gpu").is_some());
    }

    /// Cut, explosion and X-ray are the painter's: with one on, the painter draws even in the GPU
    /// view, and the GPU view comes back when it is off.
    #[test]
    fn painter_only_modes_draw_with_the_painter() {
        let mut st = waiting_for_the_gpu();
        st.adapter_found(gpu_choice::fake_adapter(wgpu::DeviceType::DiscreteGpu));
        assert!(st.draws_on_gpu());
        st.alternar_rayos_x();
        assert!(!st.draws_on_gpu());
        assert!(
            st.scene
                .prims
                .iter()
                .any(|p| matches!(p, Prim::Poly { .. })),
            "the painter draws the X-ray"
        );
        st.alternar_rayos_x();
        assert!(st.draws_on_gpu());
    }

    /// The automatic detail follows the frames the compositor reports; a manual one does not.
    #[test]
    fn slow_frames_lower_the_automatic_detail_only() {
        let mut st = waiting_for_the_gpu();
        st.adapter_found(gpu_choice::fake_adapter(wgpu::DeviceType::IntegratedGpu));
        let start = st.geom.lock().unwrap().detail;
        for _ in 0..40 {
            st.detail_frame(0.050);
        }
        let lowered = st.geom.lock().unwrap().detail;
        assert!(lowered.triangle_budget < start.triangle_budget);
        st.choose_detail(detail::DetailSetting::Medium);
        for _ in 0..200 {
            st.detail_frame(0.050);
        }
        assert_eq!(
            st.geom.lock().unwrap().detail,
            detail::LEVELS[detail::F21_06_LEVEL]
        );
    }
}
