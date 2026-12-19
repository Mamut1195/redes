//! Vista 3D: cámara orbital, proyección en perspectiva y armado de una **escena de primitivas
//! ya proyectadas**, ordenadas de atrás hacia adelante.
//!
//! Este módulo no dibuja: produce datos. Así la app (Rune) y el exportador SVG comparten
//! exactamente la misma vista, y las pruebas pueden verificar la escena sin GPU.

use crate::families::{caps, family};
use crate::family_key::Family;
use crate::geom::P3;
use crate::model::{EstadoObjeto, Project};

mod city_painter;

pub use crate::screen::{Camera, Etiqueta, Prim, Proyector};
use crate::screen::{LABEL_ANCHOR_ABOVE_OBJECT_PX, cross, expand, normalize};
use crate::section_plane::{TrianglePieces, cut_or_whole};

impl Camera {
    /// Encuadra un proyecto: centro en planta, distancia según el tamaño.
    pub fn fit(&mut self, p: &Project) {
        let bb = p.bbox();
        let (z0, z1) = p.z_range();
        let o = p.origin;
        let cx = (bb.xmin + bb.xmax) * 0.5 - o.x;
        let cy = (bb.ymin + bb.ymax) * 0.5 - o.y;
        self.target = [cx, cy, (z0 + z1) * 0.5];
        let diag = ((bb.width().powi(2) + bb.height().powi(2)).sqrt()).max(60.0);
        self.distance = (diag * 1.25).max(120.0);
    }
}

/// Qué capas se dibujan.
#[derive(Clone, Copy, Debug)]
pub struct Layers {
    pub terreno: bool,
    pub alcantarillado: bool,
    pub agua: bool,
    /// The structures both networks share, the `comun.*` families (F18-13).
    pub comunes: bool,
    pub nodos: bool,
    /// Edificios y calles (contexto urbano). Apagarlo deja ver la red bajo la ciudad.
    pub edificios: bool,
    /// The network objects the review filter leaves in the view (F18-01, D74).
    pub filter: ReviewFilter,
}

impl Default for Layers {
    fn default() -> Self {
        Layers {
            terreno: true,
            alcantarillado: true,
            agua: true,
            comunes: true,
            nodos: true,
            edificios: true,
            filter: ReviewFilter::default(),
        }
    }
}

impl Layers {
    /// Whether the network layer of `family` is on.
    pub fn shows_network_of(&self, family: &str) -> bool {
        match NetworkLayer::of(family) {
            NetworkLayer::Water => self.agua,
            NetworkLayer::Sewer => self.alcantarillado,
            NetworkLayer::Shared => self.comunes,
        }
    }
}

/// The network layer an object is drawn on (F18-13): by its family's category in the registry,
/// so the structures both networks share (`comun.*`) have a layer of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NetworkLayer {
    Water,
    Sewer,
    Shared,
}

impl NetworkLayer {
    pub const ALL: [NetworkLayer; 3] = [
        NetworkLayer::Water,
        NetworkLayer::Sewer,
        NetworkLayer::Shared,
    ];

    pub fn of(family: &str) -> NetworkLayer {
        use crate::family_schema::Category;
        match crate::families::family(family).map(|f| f.category) {
            Some(Category::Agua) => NetworkLayer::Water,
            Some(Category::Saneamiento) => NetworkLayer::Sewer,
            _ => NetworkLayer::Shared,
        }
    }

    /// The layer's name in the CLI (`objeto lista --red`, D-1 of Paridad CLI–app): the key of the
    /// family category it stands for, `agua`, `saneamiento` or `comun`.
    pub fn key(self) -> &'static str {
        use crate::family_schema::Category;
        match self {
            NetworkLayer::Water => Category::Agua,
            NetworkLayer::Sewer => Category::Saneamiento,
            NetworkLayer::Shared => Category::Comun,
        }
        .key()
    }

    /// The layer whose [`NetworkLayer::key`] is `key`.
    pub fn from_key(key: &str) -> Option<NetworkLayer> {
        NetworkLayer::ALL.into_iter().find(|n| n.key() == key)
    }

    /// How many live objects of `p` each layer holds, indexed by `NetworkLayer as usize`: what the
    /// app's «Capas» list and `proyecto info` (`capas`) say.
    pub fn counts(p: &Project) -> [usize; 3] {
        let nodes = p.nodes.iter().filter(|n| !n.deleted).map(|n| &n.family);
        let links = p.links.iter().filter(|l| !l.deleted).map(|l| &l.family);
        let mut counts = [0; 3];
        for family in nodes.chain(links) {
            counts[NetworkLayer::of(family) as usize] += 1;
        }
        counts
    }

    pub fn label(self) -> &'static str {
        match self {
            NetworkLayer::Water => "Agua potable",
            NetworkLayer::Sewer => "Alcantarillado",
            NetworkLayer::Shared => "Estructuras comunes",
        }
    }
}

/// Which network objects a view shows by their review state and family (F18-01). Presentation
/// only: the view hides what it leaves out (D74) and the project does not change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReviewFilter {
    pub state: Option<EstadoObjeto>,
    pub family: Option<Family>,
}

impl ReviewFilter {
    pub fn is_active(self) -> bool {
        self.state.is_some() || self.family.is_some()
    }

    /// Whether an object of `family` in `state` stays in the view.
    pub fn admits(self, family: &str, state: EstadoObjeto) -> bool {
        self.state.is_none_or(|s| s == state) && self.family.is_none_or(|f| f.is(family))
    }

    pub fn admits_node(self, n: &crate::model::Node) -> bool {
        self.admits(&n.family, n.estado)
    }

    pub fn admits_link(self, l: &crate::model::Link) -> bool {
        self.admits(&l.family, l.estado)
    }
}

/// Modos de inspección de detalle (fase 2): corte, explosión y foco.
#[derive(Clone, Debug, Default)]
pub struct Opciones {
    /// The vertical section plane, in the local frame (F18-04), or `None`.
    pub section: Option<crate::section_plane::SectionPlane>,
    /// Explosión 0..2.5 aplicada a las piezas del objeto enfocado.
    pub explosion: f32,
    /// Objeto enfocado (explosión y etiqueta destacada).
    pub foco: Option<crate::model::ElementId>,
    /// Rayos X: lo enterrado (solera, fuste, escalera) se dibuja translúcido.
    pub rayos_x: bool,
    /// The terrain's look for this view (F21-01); `None`: the project's.
    pub terrain_look: Option<crate::terrain_look::TerrainLook>,
    /// Where the terrain opens so the works show (F21-09); `None`: nowhere.
    pub works_window: Option<std::sync::Arc<crate::works_window::WorksMask>>,
    /// How the ground shows in that window (F21-09b).
    pub works_style: crate::works_window::WorksStyle,
    /// Contour lines over the terrain (F21-02); `None`: off.
    pub contours: Option<crate::terrain_contours::ContourOverlay>,
    /// The sparse zones the «Densidad» layer marks (F21-04); `None`: off.
    pub density: Option<std::sync::Arc<crate::terrain_quality::SparseMask>>,
    /// The visible surfaces other than the reference (F21-07), as the painter's cut of each.
    pub other_surfaces: Vec<SurfaceOverlay>,
}

/// A surface other than the reference, drawn translucent in its own colour over the ground.
#[derive(Clone, Debug)]
pub struct SurfaceOverlay {
    pub terrain: std::sync::Arc<crate::terrain::Terrain>,
    /// Linear RGB, `surfaces::surface_colour` of its place.
    pub colour: [f32; 3],
}

/// The orthophoto the painter draws (F21-03): its coarse level, when shown and readable.
fn painter_photo(
    p: &Project,
    look: &crate::terrain_look::TerrainLook,
) -> Option<std::sync::Arc<crate::ortho_file::CoarsePhoto>> {
    if !look.photo.shown {
        return None;
    }
    let store = p.ortofoto.as_ref()?.store.as_ref()?;
    store.coarse(crate::orthophoto::PAINTER_SIDE_PX)
}

/// The photo over a triangle of the painter, one colour per face: the mean of its centroid and
/// the midpoints of its sides.
fn photo_on_triangle(
    photo: &crate::ortho_file::CoarsePhoto,
    [a, b, c]: [crate::terrain::SurfacePoint; 3],
) -> [f32; 4] {
    let mid = |p: &crate::terrain::SurfacePoint, q: &crate::terrain::SurfacePoint| {
        ((p.e + q.e) / 2.0, (p.n + q.n) / 2.0)
    };
    let at = [
        ((a.e + b.e + c.e) / 3.0, (a.n + b.n + c.n) / 3.0),
        mid(&a, &b),
        mid(&b, &c),
        mid(&c, &a),
    ];
    let mut sum = [0f32; 4];
    for (e, n) in at {
        let s = photo.sample(e, n);
        for k in 0..4 {
            sum[k] += s[k] * if k < 3 { s[3] } else { 1.0 };
        }
    }
    if sum[3] <= 0.0 {
        return [0.0; 4];
    }
    [
        sum[0] / sum[3],
        sum[1] / sum[3],
        sum[2] / sum[3],
        sum[3] / 4.0,
    ]
}

/// The triangles of a surface other than the reference (F21-07), lit like the ground and
/// translucent in the surface's colour. Returns how many were drawn and how many fell off screen.
fn surface_overlay_prims(
    overlay: &SurfaceOverlay,
    look: &crate::terrain_look::TerrainLook,
    to_local: &dyn Fn(P3) -> [f64; 3],
    pr: &Proyector,
    pantalla: &Pantalla,
    cam: &Camera,
    prims: &mut Vec<Prim>,
) -> (usize, usize) {
    let t = &overlay.terrain;
    let (mut drawn, mut dropped) = (0, 0);
    for tri in &t.tris {
        let corner = |k: usize| {
            let q = t.points[tri[k] as usize];
            to_local(P3::new(q.e, q.n, q.z))
        };
        let (pa, pb, pc) = (corner(0), corner(1), corner(2));
        let mut n = normalize(cross(
            [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]],
            [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]],
        ));
        if n[2] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let Some((pts, depth)) = pr.project_in_front([pa, pb, pc]) else {
            continue;
        };
        if !pantalla.ve(&pts) {
            dropped += 1;
            continue;
        }
        let lit = look.brightness(n) as f32;
        let fog = fog(depth, cam.distance as f32);
        let [r, g, b] = overlay.colour.map(|c| (c * lit).min(1.0));
        prims.push(Prim::Poly {
            pts: pts.to_vec(),
            fill: [
                r * fog + 0.050 * (1.0 - fog),
                g * fog + 0.055 * (1.0 - fog),
                b * fog + 0.066 * (1.0 - fog),
                crate::surfaces::SURFACE_OPACITY,
            ],
            depth,
        });
        drawn += 1;
    }
    (drawn, dropped)
}

#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub prims: Vec<Prim>,
    pub tri_count: usize,
    pub line_count: usize,
    /// Etiquetas ya proyectadas, en orden de dibujo (lejos → cerca).
    pub etiquetas: Vec<Etiqueta>,
    /// Primitivas, tramos y piezas descartados por caer enteros fuera de pantalla: no entran
    /// en el ordenamiento del pintor (F14-07).
    pub descartadas: usize,
    /// Elevations of the index contours, on screen (F21-02).
    pub contour_labels: Vec<Etiqueta>,
}

/// Construye la escena: terreno sombreado, tubos, pozos y resaltado.
pub fn build(p: &Project, cam: &Camera, layers: Layers, selected: Option<&str>) -> Scene {
    let opts = Opciones {
        other_surfaces: other_surface_overlays(p),
        ..Opciones::default()
    };
    build_opts(p, p.terrain.as_ref(), cam, layers, selected, &opts)
}

/// Every surface other than the reference, whole, in its colour (F21-07). The app passes the
/// painter's cut of the visible ones instead.
pub fn other_surface_overlays(p: &Project) -> Vec<SurfaceOverlay> {
    p.other_surfaces
        .iter()
        .enumerate()
        .map(|(k, t)| SurfaceOverlay {
            terrain: std::sync::Arc::new(t.clone()),
            colour: crate::surfaces::surface_colour(k),
        })
        .collect()
}

/// Igual que [`build`] pero dibuja un terreno alternativo (una versión aligerada, por ejemplo).
pub fn build_with(
    p: &Project,
    terrain: Option<&crate::terrain::Terrain>,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
) -> Scene {
    build_opts(p, terrain, cam, layers, selected, &Opciones::default())
}

/// Igual que [`build_with`] con los modos de detalle activos.
/// Encoge un punto al interior de una caja, con un margen de 0,5 m.
///
/// Con una caja menor de 1 m el margen deja `min > max` y `clamp` paniquea (R-10). Aquí los
/// límites se ordenan y, si no queda hueco, se devuelve el centro.
fn recortar_a_bbox(
    q: crate::geom::P2,
    (xmin, xmax, ymin, ymax): (f64, f64, f64, f64),
) -> crate::geom::P2 {
    fn eje(v: f64, min: f64, max: f64) -> f64 {
        let (lo, hi) = (min + 0.5, max - 0.5);
        if lo <= hi {
            v.clamp(lo, hi)
        } else {
            (min + max) * 0.5
        }
    }
    crate::geom::P2::new(eje(q.x, xmin, xmax), eje(q.y, ymin, ymax))
}

pub fn build_opts(
    p: &Project,
    terrain: Option<&crate::terrain::Terrain>,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
    opts: &Opciones,
) -> Scene {
    build_with_models(p, terrain, cam, layers, selected, opts, &ModelPieces::new())
}

/// A library model that replaces the parametric piece of an object (D14): it is drawn instead
/// of it, with the same cut, tint and culling.
#[derive(Clone, Debug)]
pub struct ModelPiece {
    /// The model's triangles in its own frame (Z up, base at z = 0), already shaded.
    pub part: std::sync::Arc<crate::parts::Parte>,
    /// Height of the model's z = 0 above the object's invert (negative when it sits below it,
    /// as a baked manhole does by its base slab).
    pub lift_m: f64,
    pub rotation_deg: f32,
}

/// Model pieces by object.
pub type ModelPieces = std::collections::HashMap<crate::model::ElementId, ModelPiece>;

/// [`build_opts`] with library models replacing the pieces of the objects that have one.
pub fn build_with_models(
    p: &Project,
    terrain: Option<&crate::terrain::Terrain>,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
    opts: &Opciones,
    models: &ModelPieces,
) -> Scene {
    let no_pipes = crate::pipe_layout::PipePieces::default();
    construir(
        p, terrain, cam, layers, selected, opts, true, models, &no_pipes,
    )
}

/// [`build_with_models`] with baked pipes laid along the links that have one (F17-04).
#[allow(clippy::too_many_arguments)]
pub fn build_with_library(
    p: &Project,
    terrain: Option<&crate::terrain::Terrain>,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
    opts: &Opciones,
    models: &ModelPieces,
    pipes: &crate::pipe_layout::PipePieces,
) -> Scene {
    construir(p, terrain, cam, layers, selected, opts, true, models, pipes)
}

/// [`build_opts`] con el recorte por pantalla a elección: las pruebas comparan con y sin él.
#[allow(clippy::too_many_arguments)]
fn construir(
    p: &Project,
    terrain: Option<&crate::terrain::Terrain>,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
    opts: &Opciones,
    recortar: bool,
    models: &ModelPieces,
    pipes: &crate::pipe_layout::PipePieces,
) -> Scene {
    let frame = Frame::new(p, cam, recortar);
    let mut canvas = Canvas {
        right_edge: cam.viewport[0],
        ..Canvas::default()
    };
    if layers.terreno {
        if let Some(t) = terrain {
            paint_terrain(p, t, cam, opts, &frame, &mut canvas);
        }
        paint_other_surfaces(p, cam, opts, &frame, &mut canvas);
    }
    if layers.edificios
        && let Some(ent) = &p.entorno
    {
        city_painter::paint(ent, [terrain, p.terrain.as_ref()], &frame, &mut canvas);
    }
    let cx = Contexto {
        p,
        pr: frame.pr,
        pantalla: frame.pantalla,
        layers,
        selected,
        section: opts.section,
        zr: frame.zr,
        k: frame.k,
        distancia: frame.distance,
        pipes,
        side_pipe_marks: side_pipe_marks(p, layers, pipes),
    };
    paint_links(&cx, &mut canvas);
    canvas.labels.extend(selected_link_label(
        p,
        &frame.pr,
        &|q| frame.to_local(q),
        layers,
        selected,
    ));
    if layers.nodos {
        paint_nodes(&cx, opts, models, &frame, &mut canvas);
    }
    canvas.overlay = selected_piece_frame(p, cam, layers, selected);
    canvas.into_scene()
}

/// What every primitive of a scene is projected with: the camera's projector (computed once per
/// scene, F14-04), the screen cut and the local frame with the vertical exaggeration.
struct Frame {
    pr: Proyector,
    /// Screen cut (F14-07): what falls wholly outside the viewport never enters the lists, so it
    /// is not sorted. Without the cut the screen is infinite.
    pantalla: Pantalla,
    origin: crate::geom::P2,
    zr: f64,
    k: f64,
    distance: f32,
}

impl Frame {
    fn new(p: &Project, cam: &Camera, recortar: bool) -> Frame {
        let pr = cam.proyector();
        let pantalla = if recortar {
            Pantalla::de(&pr)
        } else {
            Pantalla::infinita()
        };
        Frame {
            pr,
            pantalla,
            origin: p.origin,
            zr: cam.target[2],
            k: cam.z_scale,
            distance: cam.distance as f32,
        }
    }

    fn to_local(&self, q: P3) -> [f64; 3] {
        [
            q.x - self.origin.x,
            q.y - self.origin.y,
            (q.z - self.zr) * self.k + self.zr,
        ]
    }

    fn fog(&self, depth: f32) -> f32 {
        fog(depth, self.distance)
    }
}

/// The primitive lists a scene is painted into, in the layers they are stacked in, and its
/// counters.
#[derive(Default)]
struct Canvas {
    ground: Vec<Prim>,
    /// Urban context: the streets (and the contours) go over the terrain.
    roads: Vec<Prim>,
    /// The network is drawn after the terrain (X-ray mode): the pipes are buried and a review has
    /// to see them even when the terrain covers them.
    net: Vec<Prim>,
    /// The buildings go over the streets and the network.
    city: Vec<Prim>,
    tri_count: usize,
    line_count: usize,
    dropped: usize,
    labels: Vec<Etiqueta>,
    contour_labels: Vec<Etiqueta>,
    /// Where the canvas ends on the right: a label that would pass it goes left of its object.
    right_edge: f32,
    /// Drawn over everything, buildings included: the selected piece's frame (RD-I7f).
    overlay: Vec<Prim>,
}

impl Canvas {
    fn into_scene(self) -> Scene {
        let Canvas {
            ground: mut prims,
            mut roads,
            mut net,
            mut city,
            tri_count,
            line_count,
            dropped,
            labels,
            contour_labels,
            right_edge,
            overlay,
        } = self;
        sort_far_first(&mut prims);
        sort_far_first(&mut roads);
        juntar(&mut prims, roads);
        // The network goes over the terrain (X-ray mode) but **under** the buildings: the pipes
        // show through the ground and hide behind a façade, as they should.
        sort_far_first(&mut net);
        // The labels' leader lines enter `net` and are sorted with the rest of the network.
        let etiquetas = ordenar_etiquetas(labels, right_edge, &mut net);
        juntar(&mut prims, net);
        sort_far_first(&mut city);
        juntar(&mut prims, city);
        juntar(&mut prims, overlay);
        Scene {
            prims,
            tri_count,
            line_count,
            etiquetas,
            descartadas: dropped,
            contour_labels,
        }
    }
}

/// A colour faded into the background by the fog factor `f`. Opaque terrain mixes the fog in
/// the colour, not with alpha: with alpha, overlapping triangles would leave bright seams.
fn fogged([r, g, b]: [f32; 3], f: f32, alpha: f32) -> [f32; 4] {
    [
        r * f + 0.050 * (1.0 - f),
        g * f + 0.055 * (1.0 - f),
        b * f + 0.066 * (1.0 - f),
        alpha,
    ]
}

/// The look the terrain and the other surfaces are shaded with.
fn effective_look(p: &Project, opts: &Opciones) -> crate::terrain_look::TerrainLook {
    opts.terrain_look
        .map(crate::terrain_look::TerrainLook::sanitised)
        .unwrap_or_else(|| p.effective_terrain_look())
}

/// The shaded terrain and, over it, its contours.
fn paint_terrain(
    p: &Project,
    t: &crate::terrain::Terrain,
    cam: &Camera,
    opts: &Opciones,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let look = effective_look(p, opts);
    let range = crate::terrain_look::terrain_height_range(p.terrain.as_ref().unwrap_or(t));
    let photo = painter_photo(p, &look);
    for tri in &t.tris {
        let corners = tri.map(|i| t.points[i as usize]);
        let local = corners.map(|c| frame.to_local(P3::new(c.e, c.n, c.z)));
        let colour =
            terrain_triangle_colour(corners, local, &look, range, photo.as_deref(), opts, frame);
        let pieces = match &opts.works_window {
            Some(window) => ground_pieces(window, opts.works_style, local),
            None => vec![(local, 1.0)],
        };
        for (piece, alpha) in pieces {
            let (kept, edge) = cut_or_whole(opts.section.as_ref(), piece);
            for part in kept.iter() {
                paint_ground_piece(*part, colour, alpha, frame, canvas);
            }
            paint_ground_cut_edge(edge, frame, canvas);
        }
    }
    if let Some(overlay) = &opts.contours {
        // Traced on the full TIN, never on the painter's cut of it; drawn over the ground like
        // the streets.
        let lines = crate::terrain_contours::painter_lines(
            overlay,
            p.terrain.as_ref().unwrap_or(t),
            cam,
            frame.origin,
            &frame.pr,
            &|q| frame.to_local(q),
            opts.works_window.as_deref(),
        );
        canvas.line_count += lines.prims.len();
        canvas.roads.extend(lines.prims);
        canvas.contour_labels = lines.labels;
    }
}

/// The colour of a terrain triangle: lit by its normal and its height, over the orthophoto if
/// there is one, tinted where the survey is sparse.
fn terrain_triangle_colour(
    [a, b, c]: [crate::terrain::SurfacePoint; 3],
    [pa, pb, pc]: [[f64; 3]; 3],
    look: &crate::terrain_look::TerrainLook,
    range: (f64, f64),
    photo: Option<&crate::ortho_file::CoarsePhoto>,
    opts: &Opciones,
    frame: &Frame,
) -> [f32; 3] {
    let mut n = normalize(cross(
        [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]],
        [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]],
    ));
    if n[2] < 0.0 {
        // The triangulation may come in either orientation: it is turned upwards instead of
        // dropping the face.
        n = [-n[0], -n[1], -n[2]];
    }
    let z = (a.z + b.z + c.z) / 3.0;
    let mut colour = match photo {
        Some(photo) => look.colour_over_photo(n, z, range, photo_on_triangle(photo, [a, b, c])),
        None => look.colour(n, z, range),
    };
    if let Some(mask) = &opts.density {
        let o = frame.origin;
        let centroid = [(a.e + b.e + c.e) / 3.0 - o.x, (a.n + b.n + c.n) / 3.0 - o.y];
        if mask.is_sparse(centroid) {
            colour = crate::terrain_quality::tint_sparse(colour);
        }
    }
    colour
}

fn paint_ground_piece(
    piece: [[f64; 3]; 3],
    colour: [f32; 3],
    alpha: f32,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let Some((pts, depth)) = frame.pr.project_in_front(piece) else {
        return;
    };
    if !frame.pantalla.ve(&pts) {
        canvas.dropped += 1;
        return;
    }
    canvas.ground.push(Prim::Poly {
        pts: pts.to_vec(),
        fill: fogged(colour, frame.fog(depth), alpha),
        depth,
    });
    canvas.tri_count += 1;
}

/// The ground line a vertical section leaves on the terrain (F18-04): over the ground like the
/// streets, under the network, so a collector reads below the ground it is buried in.
fn paint_ground_cut_edge(edge: Option<([f64; 3], [f64; 3])>, frame: &Frame, canvas: &mut Canvas) {
    let Some((a, b)) = edge else { return };
    let (Some((sa, da)), Some((sb, db))) = (frame.pr.proyectar(a), frame.pr.proyectar(b)) else {
        return;
    };
    if frame.pantalla.ve_linea(sa, sb, GROUND_CUT_WIDTH) {
        canvas.roads.push(Prim::Line {
            a: sa,
            b: sb,
            w: GROUND_CUT_WIDTH,
            color: GROUND_CUT_COLOUR,
            depth: ((da + db) * 0.5) as f32,
        });
        canvas.line_count += 1;
    } else {
        canvas.dropped += 1;
    }
}

/// The ground line of a section: the cut edge's yellow, a little darker, so it reads as the same
/// cut on another material.
const GROUND_CUT_COLOUR: [f32; 4] = [0.86, 0.66, 0.30, 1.0];
const GROUND_CUT_WIDTH: f32 = 2.0;

/// Every surface other than the reference, translucent over the terrain (F21-07).
fn paint_other_surfaces(
    p: &Project,
    cam: &Camera,
    opts: &Opciones,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let look = effective_look(p, opts);
    for overlay in &opts.other_surfaces {
        let (drawn, dropped) = surface_overlay_prims(
            overlay,
            &look,
            &|q| frame.to_local(q),
            &frame.pr,
            &frame.pantalla,
            cam,
            &mut canvas.ground,
        );
        canvas.tri_count += drawn;
        canvas.dropped += dropped;
    }
}

/// The links: a parametric pipe when it looks big, a line otherwise. With many links they are
/// split in blocks among several threads (F14-04): each block yields its primitives in order and
/// they are joined in block order, so the scene is the same as with one thread.
fn paint_links(cx: &Contexto, canvas: &mut Canvas) {
    for b in en_bloques(&cx.p.links, |bloque| dibujar_tramos(bloque, cx)) {
        canvas.net.extend(b.prims);
        canvas.line_count += b.lineas;
        canvas.dropped += b.descartadas;
    }
}

/// The nodes, as the parametric piece of their family or their library model. First, in
/// parallel blocks, what does not depend on the triangle budget: which nodes are drawn, their
/// size on screen and the diamonds of the far ones. Then, in order, the pieces (their level of
/// detail depends on the triangles already emitted).
fn paint_nodes(
    cx: &Contexto,
    opts: &Opciones,
    models: &ModelPieces,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let clases = en_bloques(&cx.p.nodes, |bloque| clasificar_nodos(bloque, cx));
    for clase in clases.into_iter().flatten() {
        match clase {
            Clase::Rombo(prim, label) => {
                canvas.net.push(prim);
                canvas.labels.extend(label);
                canvas.tri_count += 1;
            }
            Clase::Fuera => canvas.dropped += 1,
            Clase::Pieza {
                n,
                top,
                r_px,
                sel,
                tinte,
            } => {
                let shown = ShownNode {
                    n,
                    top,
                    r_px,
                    sel,
                    filtered: cx.layers.filter.is_active(),
                    tinte,
                };
                paint_node_piece(cx.p, &shown, opts, models.get(&n.id), frame, canvas);
            }
        }
    }
}

/// A node whose piece is drawn, with what [`clasificar_nodos`] found out about it.
struct ShownNode<'a> {
    n: &'a crate::model::Node,
    top: [f64; 3],
    r_px: f32,
    sel: bool,
    /// A review filter is on: what it leaves in view is named however small (F18-21b).
    filtered: bool,
    tinte: Option<[f32; 3]>,
}

impl ShownNode<'_> {
    fn label(&self, pr: &Proyector) -> Option<Etiqueta> {
        etiqueta_de(self.n, pr, self.top, self.r_px, self.sel, self.filtered)
    }
}

/// How the parts of a focused object rise apart in the exploded view.
#[derive(Clone, Copy)]
struct Explosion {
    on: bool,
    amount: f32,
    piece_height: f32,
}

impl Explosion {
    fn of(n: &crate::model::Node, opts: &Opciones) -> Explosion {
        Explosion {
            on: opts.explosion > 0.0 && opts.foco == Some(n.id),
            amount: opts.explosion,
            piece_height: (n.z_rim - n.z_invert).max(0.5) as f32,
        }
    }

    fn max_lift(self) -> f64 {
        if self.on {
            (self.amount * self.piece_height * 0.85) as f64
        } else {
            0.0
        }
    }

    /// Proportional share: the whole stack opens ~0.85 of the piece's height.
    fn lift_of_part(self, index: usize, parts: usize) -> f64 {
        if !self.on {
            return 0.0;
        }
        let n = parts.max(2) as f32;
        let t = index as f32 / (n - 1.0);
        (t * self.amount * self.piece_height * 0.85) as f64
    }
}

/// The piece of a node, culled whole when it falls off screen. Its label is worked out either
/// way, as before: how labels are spread does not depend on the cut.
fn paint_node_piece(
    p: &Project,
    shown: &ShownNode,
    opts: &Opciones,
    model: Option<&ModelPiece>,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let n = shown.n;
    let explosion = Explosion::of(n, opts);
    let dz_max = explosion.max_lift();
    let to_local = |q: P3| frame.to_local(q);
    // Manholes are culled before tessellating them, with a sphere known beforehand; the rest,
    // with the sphere of their mesh.
    if model.is_none()
        && let Some((centro, radio)) = esfera_previa(n, dz_max, &to_local, frame.k)
        && !frame.pantalla.ve_esfera(&frame.pr, centro, radio)
    {
        canvas.dropped += 1;
        canvas.labels.extend(shown.label(&frame.pr));
        return;
    }
    // LOD by size on screen, with a global triangle budget.
    let mut lod = if shown.r_px > 14.0 { 2u8 } else { 1u8 };
    if canvas.tri_count > 90_000 {
        lod = 1;
    }
    let parametric;
    let partes: &[crate::parts::Parte] = match model {
        Some(m) => std::slice::from_ref(m.part.as_ref()),
        None => {
            parametric = pieza_partes(n, crate::piece_inputs::connected_pipes(p, n), lod);
            &parametric
        }
    };
    if partes.is_empty() {
        return;
    }
    let colocar = colocador(model);
    if let Some((centro, radio)) = esfera_de_pieza(partes, n, dz_max, &colocar, &to_local, frame.k)
        && !frame.pantalla.ve_esfera(&frame.pr, centro, radio)
    {
        canvas.dropped += 1;
        canvas.labels.extend(shown.label(&frame.pr));
        return;
    }
    for (indice_parte, parte) in partes.iter().enumerate() {
        let dz = explosion.lift_of_part(indice_parte, partes.len());
        let look = PieceLook::of(parte.nombre, shown.sel, model.is_some(), opts);
        for tri in &parte.mesh.tris {
            let tri_local = tri.p.map(|v| {
                let q = colocar(v);
                frame.to_local(P3::new(
                    q[0] + n.pos.x,
                    q[1] + n.pos.y,
                    q[2] + n.z_invert + dz,
                ))
            });
            paint_piece_triangle(tri_local, tri.color, look, shown, opts, frame, canvas);
        }
    }
    canvas.labels.extend(shown.label(&frame.pr));
}

/// Opacity of a translucent part in X-ray mode.
const X_RAY_ALPHA: f32 = 0.35;

/// How the triangles of one part of a piece are painted.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PieceLook {
    alpha: f32,
    /// Drop the triangles that face away from the camera. The painter orders by triangle, so
    /// with both faces of a thin wall the outer face of the far wall beat its inner face over half
    /// of each segment (F18-24). Only a library model qualifies: it is a closed mesh wound
    /// outwards (glTF), while the parametric pieces are open and wound either way; and not under
    /// a section, where the far faces are what fills the cut.
    cull_back_faces: bool,
}

impl PieceLook {
    /// X-ray lightens a manhole's buried parts (base slab, shaft and ladder) and the whole
    /// selected object, whose inside (false floor, media, column) is what a review looks for
    /// (F18-24).
    fn of(part_name: &str, selected: bool, is_model: bool, opts: &Opciones) -> PieceLook {
        let buried = matches!(part_name, "solera" | "fuste" | "escalera");
        let alpha = if opts.rayos_x && (buried || selected) {
            X_RAY_ALPHA
        } else {
            1.0
        };
        PieceLook {
            alpha,
            cull_back_faces: is_model && opts.section.is_none(),
        }
    }
}

/// Whether a projected triangle shows its front: a counter-clockwise triangle seen from outside
/// turns clockwise on the screen, whose y grows downwards. Edge-on it shows nothing.
fn faces_camera([a, b, c]: [[f32; 2]; 3]) -> bool {
    (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]) < 0.0
}

/// One triangle of a piece, cut by the vertical section if there is one.
fn paint_piece_triangle(
    tri_local: [[f64; 3]; 3],
    color: [f32; 4],
    look: PieceLook,
    shown: &ShownNode,
    opts: &Opciones,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    let (trozos, corte) = cut_or_whole(opts.section.as_ref(), tri_local);
    if let Some((a, b)) = corte
        && let (Some((sa, da)), Some((sb, db))) = (frame.pr.proyectar(a), frame.pr.proyectar(b))
    {
        paint_cut_edge(sa, sb, ((da + db) * 0.5) as f32, frame, canvas);
    }
    let base = shown.tinte.unwrap_or([color[0], color[1], color[2]]);
    // A selected or observed object keeps its shading but changes its hue.
    let shaded = if shown.tinte.is_some() {
        let k = (color[0] + color[1] + color[2]) / 2.4;
        [base[0] * k, base[1] * k, base[2] * k]
    } else {
        base
    };
    for q in trozos.iter() {
        let (Some((s0, d0)), Some((s1, d1)), Some((s2, d2))) = (
            frame.pr.proyectar(q[0]),
            frame.pr.proyectar(q[1]),
            frame.pr.proyectar(q[2]),
        ) else {
            continue;
        };
        if look.cull_back_faces && !faces_camera([s0, s1, s2]) {
            continue;
        }
        let pts = expand([s0, s1, s2], 0.3);
        if !frame.pantalla.ve(&pts) {
            canvas.dropped += 1;
            continue;
        }
        let depth = ((d0 + d1 + d2) / 3.0) as f32;
        canvas.net.push(Prim::Poly {
            pts: pts.to_vec(),
            fill: fogged(shaded, frame.fog(depth), look.alpha),
            depth,
        });
        canvas.tri_count += 1;
    }
}

/// The edge a vertical section leaves on a piece, and its poché: the cut face is hatched with
/// short perpendicular strokes so the section reads as a plane and not as a yellow wire.
fn paint_cut_edge(sa: [f32; 2], sb: [f32; 2], depth: f32, frame: &Frame, canvas: &mut Canvas) {
    paint_screen_line(sa, sb, 1.6, [0.98, 0.86, 0.42, 1.0], depth, frame, canvas);
    let (dx, dy) = (sb[0] - sa[0], sb[1] - sa[1]);
    let largo = (dx * dx + dy * dy).sqrt();
    if largo <= 6.0 {
        return;
    }
    let (ux, uy) = (dx / largo, dy / largo);
    let (px, py) = (-uy, ux);
    let paso = 7.0f32;
    let mut s = paso * 0.5;
    while s < largo {
        let (cx, cy) = (sa[0] + ux * s, sa[1] + uy * s);
        let ra = [cx - px * 2.6 + ux * 1.6, cy - py * 2.6 + uy * 1.6];
        let rb = [cx + px * 2.6 - ux * 1.6, cy + py * 2.6 - uy * 1.6];
        paint_screen_line(ra, rb, 1.0, [0.86, 0.74, 0.40, 1.0], depth, frame, canvas);
        s += paso;
    }
}

fn paint_screen_line(
    a: [f32; 2],
    b: [f32; 2],
    w: f32,
    color: [f32; 4],
    depth: f32,
    frame: &Frame,
    canvas: &mut Canvas,
) {
    if frame.pantalla.ve_linea(a, b, w) {
        canvas.net.push(Prim::Line {
            a,
            b,
            w,
            color,
            depth,
        });
        canvas.line_count += 1;
    } else {
        canvas.dropped += 1;
    }
}

/// The pieces of a terrain triangle the painter draws, with their opacity: outside the works
/// window opaque; inside it translucent, or none for a hole (F21-09b, F21-09d). Convex pieces
/// are fanned into triangles.
fn ground_pieces(
    window: &crate::works_window::WorksMask,
    style: crate::works_window::WorksStyle,
    tri: [[f64; 3]; 3],
) -> Vec<([[f64; 3]; 3], f32)> {
    use crate::works_window::{TRANSLUCENT_ALPHA, WorksStyle};
    let split = window.split_polygon(&tri);
    let inside_alpha = match style {
        WorksStyle::Translucent => Some(TRANSLUCENT_ALPHA),
        WorksStyle::Hole => None,
    };
    let mut out = Vec::new();
    let mut fan = |poly: &[[f64; 3]], alpha: f32| {
        for k in 1..poly.len() - 1 {
            out.push(([poly[0], poly[k], poly[k + 1]], alpha));
        }
    };
    for poly in &split.outside {
        fan(poly, 1.0);
    }
    if let Some(alpha) = inside_alpha {
        for poly in &split.inside {
            fan(poly, alpha);
        }
    }
    out
}

/// Objetos por hilo a partir de los cuales la escena reparte tramos y nodos entre hilos.
const OBJETOS_POR_HILO: usize = 2_500;

/// Lo que comparten los tramos de una escena (solo lectura: se reparte entre hilos).
struct Contexto<'a> {
    p: &'a Project,
    pr: Proyector,
    pantalla: Pantalla,
    layers: Layers,
    selected: Option<&'a str>,
    section: Option<crate::section_plane::SectionPlane>,
    zr: f64,
    k: f64,
    distancia: f32,
    pipes: &'a crate::pipe_layout::PipePieces,
    /// Worked out once per drawing, not per pipe (VR-06).
    side_pipe_marks: crate::routing::SidePipeMarks,
}

/// The amber marks of the pipes that come into a valve from the side (VR-06, D150, D154), on the
/// pipes `layers` shows and drawn with the fallback pipe: a baked pipe carries none. The GPU scene
/// and the painter take them from here; the window names them in its tree.
pub fn side_pipe_marks(
    p: &Project,
    layers: Layers,
    pipes: &crate::pipe_layout::PipePieces,
) -> crate::routing::SidePipeMarks {
    crate::routing::SidePipeMarks::of(p, |l| {
        layers.shows_network_of(&l.family)
            && layers.filter.admits_link(l)
            && !pipes.by_link.contains_key(&l.id)
    })
}

impl Contexto<'_> {
    /// UTM → local con la exageración vertical (el origen se resta en `f64`, docs/15).
    fn local(&self, q: P3) -> [f64; 3] {
        exaggerated_local(self.p.origin, self.zr, self.k, q)
    }
}

/// UTM → local, raised by the vertical exaggeration `k` around the height `zr` as the painter
/// draws it (the origin is subtracted in `f64`, docs/15). The selection measures with it too.
pub(crate) fn exaggerated_local(origin: crate::geom::P2, zr: f64, k: f64, q: P3) -> [f64; 3] {
    [q.x - origin.x, q.y - origin.y, (q.z - zr) * k + zr]
}

/// Reparte `items` en bloques consecutivos entre varios hilos si son muchos y devuelve el
/// resultado de cada bloque en orden (F14-04). Con pocos, un solo bloque en este hilo.
fn en_bloques<'a, T: Sync, R: Send>(items: &'a [T], f: impl Fn(&'a [T]) -> R + Sync) -> Vec<R> {
    let hilos = if items.len() >= OBJETOS_POR_HILO * 2 {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .clamp(1, 8)
            .min(items.len() / OBJETOS_POR_HILO)
    } else {
        1
    };
    if hilos <= 1 {
        return vec![f(items)];
    }
    let tam = items.len().div_ceil(hilos);
    let f = &f;
    std::thread::scope(|s| {
        let tareas: Vec<_> = items
            .chunks(tam)
            .map(|bloque| s.spawn(move || f(bloque)))
            .collect();
        tareas
            .into_iter()
            .map(|t| t.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    })
}

/// Half the diagonal of a far node's diamond, in pixels.
pub(crate) const FAR_NODE_PX: f32 = 3.6;
/// A node whose piece is less than this many points around its axis is drawn as that symbol, not
/// as its piece.
pub(crate) const SYMBOL_BELOW_PX: f32 = 3.0;
const SELECTED_FAR_NODE_PX: f32 = 6.0;
/// A node a review filter leaves in view is never smaller than this on screen: at 1.7 km the
/// three observed objects were specks of a few pixels beside their names (F18-21d).
pub const FILTERED_NODE_PX: f32 = 7.0;

fn far_node_size(selected: bool, filtered: bool) -> f32 {
    match (selected, filtered) {
        (_, true) => FILTERED_NODE_PX.max(SELECTED_FAR_NODE_PX),
        (true, false) => SELECTED_FAR_NODE_PX,
        (false, false) => FAR_NODE_PX,
    }
}

fn far_node_diamond(c: [f32; 2], size: f32) -> [[f32; 2]; 4] {
    [
        [c[0] - size, c[1]],
        [c[0], c[1] - size],
        [c[0] + size, c[1]],
        [c[0], c[1] + size],
    ]
}

fn network_colour(n: &crate::model::Node) -> [f32; 3] {
    if n.family.starts_with("agua") {
        [0.33, 0.63, 0.96]
    } else {
        [0.87, 0.60, 0.31]
    }
}

fn review_tint(n: &crate::model::Node, selected: bool) -> Option<[f32; 3]> {
    if selected {
        Some(SELECTION_GREEN)
    } else if n.estado == EstadoObjeto::Observado {
        Some([0.98, 0.45, 0.42])
    } else {
        None
    }
}

/// The node marks the window draws over the 3D image, as [`distant_link_lines`] are: the frame
/// of the selected node's piece ([`selected_piece_frame`], RD-I7f) and the diamonds of the nodes
/// a review filter leaves in view ([`far_filtered_diamonds`]).
pub fn filtered_node_marks(
    p: &Project,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
) -> Vec<Prim> {
    let mut marks = far_filtered_diamonds(p, cam, layers, selected);
    marks.extend(selected_piece_frame(p, cam, layers, selected));
    marks
}

/// The selection green, as the painter tints a selected piece.
const SELECTION_GREEN: [f32; 3] = [0.36, 0.95, 0.56];
/// Room between a selected piece and its frame.
const SELECTION_FRAME_PAD_PX: f32 = 6.0;
/// A frame is never smaller than this across: a fitting far away still reads as framed.
const SELECTION_FRAME_MIN_PX: f32 = 18.0;

/// RD-I7f: the selected node's piece framed on the canvas with green corner brackets over a dark
/// rim. A selected fitting is the DN and colour of the pipes it joins and a tint alone did not set
/// it apart from them; the frame shows where the piece starts and ends. The frame follows the
/// fallback piece's box (the 3D pass draws the baked one, which is that size within a few
/// centimetres). Nothing without a selected node in view.
fn selected_piece_frame(
    p: &Project,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
) -> Vec<Prim> {
    let Some(n) = selected.and_then(|code| p.node_by_code(code)) else {
        return Vec::new();
    };
    if !layers.nodos || !nodo_dibujable(n, layers) {
        return Vec::new();
    }
    let zr = cam.target[2];
    let k = cam.z_scale;
    let pr = cam.proyector();
    let projected = framed_vertices(p, n).into_iter().filter_map(|q| {
        pr.proyectar([q[0], q[1], (q[2] - zr) * k + zr])
            .map(|(c, _)| c)
    });
    projected_bounds(projected)
        .map(|(lo, hi)| selection_frame(lo, hi))
        .unwrap_or_default()
}

/// The vertices of the piece [`selected_piece_frame`] frames, in the local frame (origin
/// subtracted, true heights).
fn framed_vertices(p: &Project, n: &crate::model::Node) -> Vec<[f64; 3]> {
    let o = p.origin;
    pieza_partes(n, crate::piece_inputs::connected_pipes(p, n), 1)
        .iter()
        .flat_map(|part| part.mesh.tris.iter())
        .flat_map(|t| t.p)
        .map(|v| {
            [
                n.pos.x - o.x + f64::from(v[0]),
                n.pos.y - o.y + f64::from(v[1]),
                n.z_invert + f64::from(v[2]),
            ]
        })
        .collect()
}

/// The box, in the local frame, of what the selection frame of node `code` wraps on the canvas:
/// a camera that keeps its eight corners in view keeps the whole frame in view (F18-23b: it is
/// the parametric piece, which can be bigger than the baked one the view draws). `None` for an
/// unknown code or a node without a piece.
pub fn selection_frame_box(p: &Project, code: &str) -> Option<([f64; 3], [f64; 3])> {
    let n = p.node_by_code(code)?;
    framed_vertices(p, n).into_iter().fold(None, |acc, q| {
        let (lo, hi) = acc.unwrap_or((q, q));
        Some((
            [0, 1, 2].map(|k| lo[k].min(q[k])),
            [0, 1, 2].map(|k| hi[k].max(q[k])),
        ))
    })
}

/// The smallest box holding every point, or `None` without any.
fn projected_bounds(points: impl Iterator<Item = [f32; 2]>) -> Option<([f32; 2], [f32; 2])> {
    points.fold(None, |acc, c| {
        let (lo, hi) = acc.unwrap_or((c, c));
        Some((
            [lo[0].min(c[0]), lo[1].min(c[1])],
            [hi[0].max(c[0]), hi[1].max(c[1])],
        ))
    })
}

/// Corner brackets around the box `lo`–`hi`, padded and never smaller than
/// [`SELECTION_FRAME_MIN_PX`]: a dark rim under each green stroke, so it reads on terrain, photo
/// and pipe alike. Drawn over everything (depth 0).
fn selection_frame(lo: [f32; 2], hi: [f32; 2]) -> Vec<Prim> {
    let centre = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
    let half = [0, 1].map(|i| {
        ((hi[i] - lo[i]) * 0.5 + SELECTION_FRAME_PAD_PX).max(SELECTION_FRAME_MIN_PX * 0.5)
    });
    let arm = (half[0].min(half[1]) * 0.7).clamp(6.0, 22.0);
    let mut frame = Vec::with_capacity(16);
    for (width, colour) in [
        (4.5, [0.03, 0.035, 0.045, 0.9]),
        (
            2.0,
            [
                SELECTION_GREEN[0],
                SELECTION_GREEN[1],
                SELECTION_GREEN[2],
                1.0,
            ],
        ),
    ] {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = [centre[0] + sx * half[0], centre[1] + sy * half[1]];
            for along in [[-sx * arm, 0.0], [0.0, -sy * arm]] {
                frame.push(Prim::Line {
                    a: corner,
                    b: [corner[0] + along[0], corner[1] + along[1]],
                    w: width,
                    color: colour,
                    depth: 0.0,
                });
            }
        }
    }
    frame
}

/// The marks of the nodes a review filter leaves in view whose piece the 3D pass would draw
/// smaller than [`FILTERED_NODE_PX`]: a diamond in the review tint (network colour without one)
/// over a dark rim. Without a filter, nothing: the whole network from afar is lines, not a cloud
/// of diamonds.
fn far_filtered_diamonds(
    p: &Project,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
) -> Vec<Prim> {
    if !layers.filter.is_active() || !layers.nodos {
        return Vec::new();
    }
    let o = p.origin;
    let zr = cam.target[2];
    let k = cam.z_scale;
    let to_local = move |q: P3| [q.x - o.x, q.y - o.y, (q.z - zr) * k + zr];
    let pr = cam.proyector();
    let [w, h] = pr.viewport();
    let mut marks = Vec::new();
    for n in p
        .nodes
        .iter()
        .filter(|n| !n.deleted && nodo_dibujable(n, layers))
    {
        let (_, r_px, top_px) = nodo_en_pantalla(n, &pr, &to_local);
        let Some((c, d)) = top_px.filter(|_| r_px < FILTERED_NODE_PX) else {
            continue;
        };
        if !(0.0..=w).contains(&c[0]) || !(0.0..=h).contains(&c[1]) {
            continue;
        }
        let sel = selected == Some(n.code.as_str());
        let [r, g, b] = review_tint(n, sel).unwrap_or(network_colour(n));
        let depth = d as f32;
        marks.push(Prim::Poly {
            pts: far_node_diamond(c, FILTERED_NODE_PX + 1.5).to_vec(),
            fill: [0.05, 0.06, 0.08, 0.9],
            depth,
        });
        marks.push(Prim::Poly {
            pts: far_node_diamond(c, FILTERED_NODE_PX).to_vec(),
            fill: [r, g, b, 1.0],
            depth,
        });
    }
    marks
}

/// Qué hacer con un nodo dibujable.
enum Clase<'a> {
    /// Rombo de un nodo lejano, ya proyectado, con su etiqueta si un filtro de revisión lo deja
    /// a la vista (F18-21b).
    Rombo(Prim, Option<Etiqueta>),
    /// Rombo de un nodo lejano que cae fuera de pantalla.
    Fuera,
    /// Pieza con malla: se tesela después, en orden.
    Pieza {
        n: &'a crate::model::Node,
        top: [f64; 3],
        r_px: f32,
        sel: bool,
        tinte: Option<[f32; 3]>,
    },
}

/// Clasifica los nodos de un bloque, en orden. Los que no se dibujan no aparecen.
fn clasificar_nodos<'a>(nodes: &'a [crate::model::Node], cx: &Contexto) -> Vec<Clase<'a>> {
    let mut out = Vec::new();
    for n in nodes.iter().filter(|n| !n.deleted) {
        if !nodo_dibujable(n, cx.layers) {
            continue;
        }
        let sel = cx.selected.map(|s| s == n.code).unwrap_or(false);
        let tinte = review_tint(n, sel);

        let (top, r_px, top_px) = nodo_en_pantalla(n, &cx.pr, &|q| cx.local(q));

        // Muy lejos: símbolo de tamaño fijo (una ciudad no se llena de cilindros).
        if r_px < SYMBOL_BELOW_PX
            && let Some((c, d)) = top_px
        {
            let filtered = cx.layers.filter.is_active();
            let rombo = far_node_diamond(c, far_node_size(sel, filtered));
            if !cx.pantalla.ve(&rombo) {
                out.push(Clase::Fuera);
                continue;
            }
            let col = tinte.unwrap_or(network_colour(n));
            let label = filtered
                .then(|| etiqueta_de(n, &cx.pr, top, r_px, sel, filtered))
                .flatten();
            out.push(Clase::Rombo(
                Prim::Poly {
                    pts: rombo.to_vec(),
                    fill: [col[0], col[1], col[2], 1.0],
                    depth: d as f32,
                },
                label,
            ));
            continue;
        }
        out.push(Clase::Pieza {
            n,
            top,
            r_px,
            sel,
            tinte,
        });
    }
    out
}

/// Primitivas de un bloque de tramos, en orden, con sus contadores.
#[derive(Default)]
struct Salida {
    prims: Vec<Prim>,
    lineas: usize,
    descartadas: usize,
}

fn dibujar_tramos(links: &[crate::model::Link], cx: &Contexto) -> Salida {
    let mut out = Salida::default();
    // Un solo búfer para el eje de todos los tramos: sin un `Vec` por tramo (F14-04).
    let mut traza: Vec<P3> = Vec::new();
    for l in links.iter().filter(|l| !l.deleted) {
        dibujar_tramo(l, cx, &mut traza, &mut out);
    }
    out
}

/// Tubo paramétrico si se ve grande; si no, línea.
fn dibujar_tramo(l: &crate::model::Link, cx: &Contexto, traza: &mut Vec<P3>, out: &mut Salida) {
    if !cx.layers.shows_network_of(&l.family) || !cx.layers.filter.admits_link(l) {
        return;
    }
    if l.path.len() < 2 {
        return;
    }
    let es_agua = l.family.starts_with("agua");
    let sel = cx.selected.map(|s| s == l.code).unwrap_or(false);
    let (lr, lg, lb): (f32, f32, f32) = if es_agua {
        (0.33, 0.63, 0.96)
    } else {
        (0.87, 0.60, 0.31)
    };
    let mat = if es_agua {
        crate::parts::Material::new(0.34, 0.55, 0.82)
    } else {
        crate::parts::Material::new(0.78, 0.62, 0.44)
    };
    // El tubo se dibuja por su eje (la cota declarada llevada al eje según su referencia, D27)
    // con el diámetro exterior; no atraviesa el pozo: se recorta en su pared (en el ancla de la
    // pieza horneada, si la tiene).
    let d_ext = l.diametro_exterior_m();
    crate::pipe_layout::drawn_axis(cx.p, l, &cx.pipes.node_anchors, traza);
    // Without its reference or diameter, a thin line at the declared heights; without heights, a
    // grey one (F12-03). Never a pipe of an invented diameter or height.
    let sin_dato = l.drawn_as_line();
    let grey = l.drawing() == crate::model::PipeDrawing::WithoutHeights;
    if !sin_dato
        && let Some(seg) = cx.pipes.by_link.get(&l.id)
        && seen_as_tube(traza, d_ext, cx)
    {
        let local: Vec<[f64; 3]> = traza
            .iter()
            .map(|q| [q.x - cx.p.origin.x, q.y - cx.p.origin.y, q.z])
            .collect();
        let pieces = cx.pipes.lay(l.id, &local, seg);
        draw_baked_pipe(seg, &pieces, d_ext, sel, [lr, lg, lb], cx, out);
        return;
    }

    // Los tubos se construyen en coordenadas LOCALES: con UTM en f32 el paso es ~1 m y la
    // sección colapsaría (los tubos se verían como cintas).
    let mut joints = crate::pipe_layout::ball_joint_vertices(traza).peekable();
    // A turn whose joint the stretch coming in left undrawn: the next one draws it (ADV-04-04).
    let mut joint_left: Option<usize> = None;
    let marked = cx.side_pipe_marks.stretches_of(l.id);
    let stretches = traza.len().saturating_sub(1);
    for (i, w) in traza.windows(2).enumerate() {
        // The amber of a pipe that comes into a valve from the side (VR-06); the selection's
        // colour still wins over it.
        let amber = marked.marks(i, stretches);
        let joint_at_start = joint_left.take() == Some(i);
        let ball_joint_at_end = joints.next_if_eq(&(i + 1)).is_some();
        joint_left = ball_joint_at_end.then_some(i + 1);
        let wa = P3::new(w[0].x - cx.p.origin.x, w[0].y - cx.p.origin.y, w[0].z);
        let wb = P3::new(w[1].x - cx.p.origin.x, w[1].y - cx.p.origin.y, w[1].z);
        let a = cx.local(w[0]);
        let b = cx.local(w[1]);
        let (da, db) = (cx.pr.depth(a), cx.pr.depth(b));
        let Some((sa, sb)) = cx.pr.segmento(a, b, da, db) else {
            continue;
        };
        let depth = ((da + db) * 0.5) as f32;
        let r_px = pipe_px(d_ext, depth, cx.pr.focal());

        if r_px < PIPE_LINE_PX || sin_dato {
            // A lo lejos, la tubería es una línea: mismo color, mucho menos coste.
            let width = if sel {
                4.5
            } else if sin_dato {
                1.4
            } else {
                (r_px * 2.0).clamp(1.2, 6.0)
            };
            if !cx.pantalla.ve_linea(sa, sb, width) {
                out.descartadas += 1;
                continue;
            }
            let fog = fog(depth, cx.distancia);
            // The mark is drawn as on the GPU, which has no grey: over the grey of a pipe without
            // heights too.
            let base = if amber {
                crate::routing::SIDE_PIPE_AMBER
            } else if grey {
                COLOR_SIN_DATO
            } else {
                [lr, lg, lb]
            };
            let [cr, cg, cb] = selected_line_colour(sel, base);
            out.prims.push(Prim::Line {
                a: sa,
                b: sb,
                w: width,
                color: [cr, cg, cb, fog],
                depth,
            });
            out.lineas += 1;
            continue;
        }

        // Un tramo entero fuera de pantalla no se tesela: la junta más gruesa cabe en una
        // esfera de 1,1·DE alrededor del eje (estirada por la exageración vertical).
        let radio = d_ext * 1.1 * cx.k.max(1.0);
        if !cx.pantalla.ve_tubo(&cx.pr, (sa, da), (sb, db), radio) {
            out.descartadas += 1;
            continue;
        }
        // A run that reaches behind the camera is meshed only in front of it: its long triangles
        // would otherwise lose a corner and be dropped whole, and the pipe vanished in close views
        // (F20-04, TB-401). Depth is linear along the run, exaggerated or not.
        let Some((t0, t1)) = in_front_range(da, db, NEAR_PIECE_M + radio) else {
            out.descartadas += 1;
            continue;
        };
        let (wa, wb) = (wa.lerp(wb, t0), wa.lerp(wb, t1));

        // De cerca, tubo con juntas.
        let lod = if r_px > 6.0 { 2 } else { 1 };
        let link_material = l.get("material").and_then(|v| v.as_str()).unwrap_or("");
        let mat = if amber {
            let [r, g, b] = crate::routing::SIDE_PIPE_AMBER;
            crate::parts::Material::new(r, g, b)
        } else {
            mat
        };
        let mut malla =
            crate::parts::tuberia_de_material(wa, wb, d_ext as f32, lod, mat, link_material);
        // The joint caps the mitre at a turn in front (VR-05), on its first stretch drawn as a tube.
        if joint_at_start && t0 <= 0.0 {
            malla.extend(crate::parts::ball_joint(wa, d_ext as f32, lod, mat));
        }
        if ball_joint_at_end && t1 >= 1.0 {
            malla.extend(crate::parts::ball_joint(wb, d_ext as f32, lod, mat));
            joint_left = None;
        }
        push_pipe_mesh(&malla, sel, cx, out);
    }
}

/// The triangles of a fallback pipe's tube, raised by the vertical exaggeration, cut by the
/// section and projected; the selection's colour wins over theirs.
fn push_pipe_mesh(malla: &crate::parts::Mesh, sel: bool, cx: &Contexto, out: &mut Salida) {
    for tri in &malla.tris {
        // La malla ya está en local: se aplica solo la exageración vertical.
        let verts = [
            [
                tri.p[0][0] as f64,
                tri.p[0][1] as f64,
                (tri.p[0][2] as f64 - cx.zr) * cx.k + cx.zr,
            ],
            [
                tri.p[1][0] as f64,
                tri.p[1][1] as f64,
                (tri.p[1][2] as f64 - cx.zr) * cx.k + cx.zr,
            ],
            [
                tri.p[2][0] as f64,
                tri.p[2][1] as f64,
                (tri.p[2][2] as f64 - cx.zr) * cx.k + cx.zr,
            ],
        ];
        // El corte secciona también las tuberías.
        let (trozos, arista) = cut_or_whole(cx.section.as_ref(), verts);
        push_cut_edge(arista, cx, out);
        push_pipe_pieces(
            &trozos,
            [tri.color[0], tri.color[1], tri.color[2]],
            sel,
            cx,
            out,
        );
    }
}

/// The stretch of a run from depth `da` to `db` that lies at least `near` in front of the camera,
/// as parameters on the run; `None` when all of it is closer or behind.
fn in_front_range(da: f64, db: f64, near: f64) -> Option<(f64, f64)> {
    match (da >= near, db >= near) {
        (true, true) => Some((0.0, 1.0)),
        (false, false) => None,
        (a_in_front, _) => {
            let t = (near - da) / (db - da);
            Some(if a_in_front { (0.0, t) } else { (t, 1.0) })
        }
    }
}

/// Selected pipes are drawn in this colour, parametric or baked.
const SELECTED_PIPE: [f32; 3] = [0.36, 0.95, 0.56];
/// A selected pipe drawn as a line takes the selection's colour, as its tube does (F18-18e): in
/// the network's orange it read as the amber of the failing pipes around it.
fn selected_line_colour(sel: bool, colour: [f32; 3]) -> [f32; 3] {
    if sel { SELECTED_PIPE } else { colour }
}
/// Below this on-screen radius (points) a pipe is a line.
const PIPE_LINE_PX: f32 = 2.2;
/// From this on-screen radius (points) a baked pipe shows its bells; below, its plain barrel.
const PIPE_BELLS_PX: f32 = 6.0;
/// A laid pipe piece is cut this far in front of the camera (plus its radius): every corner of
/// its triangles must project.
const NEAR_PIECE_M: f64 = 0.06;

/// The pieces of a cut pipe triangle, projected, fogged and tinted if selected.
fn push_pipe_pieces(
    trozos: &TrianglePieces,
    color: [f32; 3],
    sel: bool,
    cx: &Contexto,
    out: &mut Salida,
) {
    for trozo in trozos.iter() {
        let (Some((s0, d0)), Some((s1, d1)), Some((s2, d2))) = (
            cx.pr.proyectar(trozo[0]),
            cx.pr.proyectar(trozo[1]),
            cx.pr.proyectar(trozo[2]),
        ) else {
            continue;
        };
        let pts = expand([s0, s1, s2], 0.35);
        if !cx.pantalla.ve(&pts) {
            out.descartadas += 1;
            continue;
        }
        let depth_t = ((d0 + d1 + d2) / 3.0) as f32;
        let f = fog(depth_t, cx.distancia);
        let c = if sel { SELECTED_PIPE } else { color };
        out.prims.push(Prim::Poly {
            pts: pts.to_vec(),
            fill: [
                c[0] * f + 0.050 * (1.0 - f),
                c[1] * f + 0.055 * (1.0 - f),
                c[2] * f + 0.066 * (1.0 - f),
                1.0,
            ],
            depth: depth_t,
        });
        out.lineas += 1;
    }
}

/// The yellow edge a vertical cut leaves on a pipe triangle.
fn push_cut_edge(edge: Option<([f64; 3], [f64; 3])>, cx: &Contexto, out: &mut Salida) {
    let Some((ca, cb)) = edge else { return };
    let (Some((sa, da)), Some((sb, db))) = (cx.pr.proyectar(ca), cx.pr.proyectar(cb)) else {
        return;
    };
    if cx.pantalla.ve_linea(sa, sb, 1.4) {
        out.prims.push(Prim::Line {
            a: sa,
            b: sb,
            w: 1.4,
            color: [0.98, 0.86, 0.42, 1.0],
            depth: ((da + db) * 0.5) as f32,
        });
        out.lineas += 1;
    } else {
        out.descartadas += 1;
    }
}

/// Whether any run of the drawn axis is big enough on screen to be a tube, not a line.
fn seen_as_tube(axis: &[P3], d_ext: f64, cx: &Contexto) -> bool {
    axis.windows(2).any(|w| {
        let (a, b) = (cx.local(w[0]), cx.local(w[1]));
        let (da, db) = (cx.pr.depth(a), cx.pr.depth(b));
        cx.pr.segmento(a, b, da, db).is_some()
            && pipe_px(d_ext, ((da + db) * 0.5) as f32, cx.pr.focal()) >= PIPE_LINE_PX
    })
}

/// How many points a pipe of outer diameter `d_ext` is drawn around its axis at `depth`, never
/// nearer than 1 m; `focal` is the projector's. The selection sizes a pipe's reach with it.
pub(crate) fn pipe_px(d_ext: f64, depth: f32, focal: f64) -> f32 {
    (d_ext * 0.5 * focal / depth.max(1.0) as f64) as f32
}

/// A link drawn with its baked segment (F17-04): whole segments with their bells up close, the
/// plain barrel a little farther and a line from afar, segment by segment.
fn draw_baked_pipe(
    seg: &crate::pipe_layout::PipeSegment,
    pieces: &[crate::pipe_layout::LaidPiece],
    d_ext: f64,
    sel: bool,
    line_colour: [f32; 3],
    cx: &Contexto,
    out: &mut Salida,
) {
    use crate::pipe_layout::PieceKind;
    let exaggerate = |q: [f64; 3]| [q[0], q[1], (q[2] - cx.zr) * cx.k + cx.zr];
    let mut shading = crate::parts::Mesh::default();
    for piece in pieces {
        let (a, b) = (exaggerate(piece.start), exaggerate(piece.end()));
        let (da, db) = (cx.pr.depth(a), cx.pr.depth(b));
        let Some((sa, sb)) = cx.pr.segmento(a, b, da, db) else {
            continue;
        };
        let depth = ((da + db) * 0.5) as f32;
        let r_px = pipe_px(d_ext, depth, cx.pr.focal());
        if r_px < PIPE_LINE_PX {
            let width = if sel {
                4.5
            } else {
                (r_px * 2.0).clamp(1.2, 6.0)
            };
            if !cx.pantalla.ve_linea(sa, sb, width) {
                out.descartadas += 1;
                continue;
            }
            let [cr, cg, cb] = selected_line_colour(sel, line_colour);
            out.prims.push(Prim::Line {
                a: sa,
                b: sb,
                w: width,
                color: [cr, cg, cb, fog(depth, cx.distancia)],
                depth,
            });
            out.lineas += 1;
            continue;
        }
        let radio = seg.radius_m * 2.2 * cx.k.max(1.0);
        if !cx.pantalla.ve_tubo(&cx.pr, (sa, da), (sb, db), radio) {
            out.descartadas += 1;
            continue;
        }
        let near = NEAR_PIECE_M + radio;
        let Some(piece) = piece.in_front(da, db, near, seg) else {
            out.descartadas += 1;
            continue;
        };
        let (piece, mesh) = match (piece.kind, r_px >= PIPE_BELLS_PX) {
            (PieceKind::Full, true) => (piece, &seg.full),
            _ => (piece.as_barrel(seg), &seg.barrel),
        };
        for tri in mesh.chunks_exact(3) {
            let placed = [0, 1, 2].map(|k| piece.place(tri[k].pos));
            // Lit in the world frame (a pipe going north is lit unlike one going east), from
            // edges relative to the first corner: f32 at a 2500 m elevation would blur the normal.
            let edge = |k: usize| [0, 1, 2].map(|i| (placed[k][i] - placed[0][i]) as f32);
            // The selection shades the tint, not a flat fill: a flat one turned the pipe into a
            // ribbon in the approval captures of F20-14.
            let [r, g, b] = if sel { SELECTED_PIPE } else { tri[0].color };
            shading.tris.clear();
            shading.tri(
                [0.0; 3],
                edge(1),
                edge(2),
                crate::parts::Material::new(r, g, b),
            );
            let lit = shading.tris[0].color;
            let verts = placed.map(exaggerate);
            let (trozos, arista) = cut_or_whole(cx.section.as_ref(), verts);
            push_cut_edge(arista, cx, out);
            push_pipe_pieces(&trozos, [lit[0], lit[1], lit[2]], false, cx, out);
        }
    }
}

/// Solo las etiquetas de la escena, sin proyectar ni teselar geometría (F14-02).
///
/// El pase 3D (`--gpu3d`) dibuja la malla en la GPU y solo necesita el texto encima: mover la
/// cámara recalcula esto y la matriz, no la escena del pintor. Sigue las mismas reglas que
/// [`build_opts`]: misma capa, mismo umbral de tamaño en pantalla y mismo reparto en carriles.
pub fn etiquetas(
    p: &Project,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
) -> Vec<Etiqueta> {
    if !layers.nodos {
        return Vec::new();
    }
    let o = p.origin;
    let zr = cam.target[2];
    let k = cam.z_scale;
    let to_local = move |q: P3| [q.x - o.x, q.y - o.y, (q.z - zr) * k + zr];
    let pr = cam.proyector();
    let mut etiquetas = Vec::new();
    let filtered = layers.filter.is_active();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if !nodo_dibujable(n, layers) {
            continue;
        }
        let sel = selected.map(|s| s == n.code).unwrap_or(false);
        let (top, r_px, top_px) = nodo_en_pantalla(n, &pr, &to_local);
        // Same as the scene: far off a node is a symbol without a label, unless a filter left it.
        if r_px < SYMBOL_BELOW_PX && top_px.is_some() && !filtered {
            continue;
        }
        let Some(e) = etiqueta_de(n, &pr, top, r_px, sel, filtered) else {
            continue;
        };
        if pieza_partes(n, crate::piece_inputs::connected_pipes(p, n), 1).is_empty() {
            continue;
        }
        etiquetas.push(e);
    }
    etiquetas.extend(selected_link_label(p, &pr, &to_local, layers, selected));
    // Las líneas guía no se usan: en el pase 3D no hay pintor que las dibuje.
    ordenar_etiquetas(etiquetas, cam.viewport[0], &mut Vec::new())
}

/// Plan samples per segment of a link's axis where its label may go.
const LINK_LABEL_SAMPLES: usize = 32;

/// The label of the selected link (F18-22b): on its drawn axis, at the sample on the canvas that
/// comes nearest its middle. Without it the review view of a link named only its end nodes.
fn selected_link_label(
    p: &Project,
    pr: &Proyector,
    to_local: &impl Fn(P3) -> [f64; 3],
    layers: Layers,
    selected: Option<&str>,
) -> Option<Etiqueta> {
    let code = selected?;
    let l = p.links.iter().find(|l| !l.deleted && l.code == code)?;
    if !layers.shows_network_of(&l.family) || !layers.filter.admits_link(l) {
        return None;
    }
    let mut axis = Vec::new();
    crate::pipe_layout::drawn_axis(p, l, &Default::default(), &mut axis);
    let [w, h] = pr.viewport();
    let middle = [w * 0.5, h * 0.5];
    let shadows: Vec<NodeShadow> = [l.from, l.to]
        .into_iter()
        .filter_map(|id| p.node(id))
        .filter_map(|n| NodeShadow::of(n, pr, to_local))
        .collect();
    let samples = axis.windows(2).flat_map(|s| {
        (0..=LINK_LABEL_SAMPLES).map(move |i| {
            let t = i as f64 / LINK_LABEL_SAMPLES as f64;
            P3::new(
                s[0].x + (s[1].x - s[0].x) * t,
                s[0].y + (s[1].y - s[0].y) * t,
                s[0].z + (s[1].z - s[0].z) * t,
            )
        })
    });
    let on_canvas: Vec<EnPantalla> = samples
        .filter_map(|q| pr.proyectar(to_local(q)))
        .filter(|(c, _)| (0.0..=w).contains(&c[0]) && (0.0..=h).contains(&c[1]))
        .collect();
    let nearest_middle = |candidates: &mut dyn Iterator<Item = &EnPantalla>| {
        candidates.copied().min_by(|(a, _), (b, _)| {
            let off = |c: &[f32; 2]| (c[0] - middle[0]).hypot(c[1] - middle[1]);
            off(a).total_cmp(&off(b))
        })
    };
    // F18-22c: the axis behind an end node is hidden by it; the label goes on the pipe in view
    // unless the nodes hide all of it.
    let (at, depth) = nearest_middle(
        &mut on_canvas
            .iter()
            .filter(|s| !shadows.iter().any(|n| n.hides(**s))),
    )
    .or_else(|| nearest_middle(&mut on_canvas.iter()))?;
    Some(Etiqueta {
        pos: [at[0], at[1] - LABEL_ANCHOR_ABOVE_OBJECT_PX],
        texto: format!("{} · {}", l.code, l.ty.replace('_', " ")),
        seleccion: true,
        depth: depth as f32,
    })
}

/// What a node's piece covers on the canvas: the rectangle its upright box projects to, from its
/// invert to its rim over its drawing diameter, and the depth of its nearest corner.
struct NodeShadow {
    lo: [f32; 2],
    hi: [f32; 2],
    depth: f64,
}

impl NodeShadow {
    fn of(
        n: &crate::model::Node,
        pr: &Proyector,
        to_local: &impl Fn(P3) -> [f64; 3],
    ) -> Option<NodeShadow> {
        let r = n.drawing_diameter_m() * 0.5;
        let levels = [n.z_invert, n.z_rim];
        if !r.is_finite() || r <= 0.0 || levels.iter().any(|z| !z.is_finite()) {
            return None;
        }
        let mut shadow = NodeShadow {
            lo: [f32::MAX; 2],
            hi: [f32::MIN; 2],
            depth: f64::MAX,
        };
        for (dx, dy, z) in [-r, r]
            .into_iter()
            .flat_map(|dx| [-r, r].into_iter().map(move |dy| (dx, dy)))
            .flat_map(|(dx, dy)| levels.map(|z| (dx, dy, z)))
        {
            let (c, d) = pr.proyectar(to_local(P3::new(n.pos.x + dx, n.pos.y + dy, z)))?;
            shadow.lo = [shadow.lo[0].min(c[0]), shadow.lo[1].min(c[1])];
            shadow.hi = [shadow.hi[0].max(c[0]), shadow.hi[1].max(c[1])];
            shadow.depth = shadow.depth.min(d);
        }
        Some(shadow)
    }

    fn hides(&self, (c, depth): EnPantalla) -> bool {
        depth > self.depth
            && (self.lo[0]..=self.hi[0]).contains(&c[0])
            && (self.lo[1]..=self.hi[1]).contains(&c[1])
    }
}

/// The links the 3D pass would draw thinner than [`PIPE_LINE_PX`], as the painter draws them
/// from afar: one line per run, in the network colour (grey without data). The 3D pass draws
/// them over its image: a buried or sub-pixel pipe was invisible in the whole-chain view
/// (F17-14). They are not hidden by the ground; up close the tube takes over.
pub fn distant_link_lines(
    p: &Project,
    cam: &Camera,
    layers: Layers,
    selected: Option<&str>,
) -> Vec<Prim> {
    let o = p.origin;
    let zr = cam.target[2];
    let k = cam.z_scale;
    let to_local = |q: &P3| [q.x - o.x, q.y - o.y, (q.z - zr) * k + zr];
    let pr = cam.proyector();
    let mut lines = Vec::new();
    for l in p.links.iter().filter(|l| !l.deleted && l.path.len() >= 2) {
        if !layers.shows_network_of(&l.family) || !layers.filter.admits_link(l) {
            continue;
        }
        let sel = selected == Some(l.code.as_str());
        let without_data = l.drawn_as_line();
        let colour = if l.drawing() == crate::model::PipeDrawing::WithoutHeights {
            COLOR_SIN_DATO
        } else if l.family.starts_with("agua") {
            [0.33, 0.63, 0.96]
        } else {
            [0.87, 0.60, 0.31]
        };
        let d_ext = l.diametro_exterior_m();
        for w in l.path.windows(2) {
            let (a, b) = (to_local(&w[0]), to_local(&w[1]));
            let (da, db) = (pr.depth(a), pr.depth(b));
            let Some((sa, sb)) = pr.segmento(a, b, da, db) else {
                continue;
            };
            let depth = ((da + db) * 0.5) as f32;
            let r_px = (d_ext * 0.5 * pr.focal() / depth.max(1.0) as f64) as f32;
            if r_px >= PIPE_LINE_PX && !without_data {
                continue;
            }
            let width = if sel {
                4.5
            } else if without_data {
                1.4
            } else {
                (r_px * 2.0).clamp(1.2, 6.0)
            };
            lines.push(Prim::Line {
                a: sa,
                b: sb,
                w: width,
                color: {
                    let [r, g, b] = selected_line_colour(sel, colour);
                    [r, g, b, 1.0]
                },
                depth,
            });
        }
    }
    lines
}

/// ¿El nodo tiene forma que dibujar con estas capas y pasa el filtro de revisión?
fn nodo_dibujable(n: &crate::model::Node, layers: Layers) -> bool {
    if !layers.filter.admits_node(n) {
        return false;
    }
    let Some(def) = family(&n.family) else {
        return false;
    };
    // Se dibuja lo que tiene forma: nodos hidráulicos, acometidas y también el resto de
    // familias con geometría propia (accesorios, tapas, hitos, cruces…).
    if !def.can(caps::HYDRAULIC_NODE)
        && !def.can(caps::ATTACHABLE)
        && !def.can(caps::REPORTABLE)
        && !def.can(caps::STRUCTURAL)
    {
        return false;
    }
    layers.shows_network_of(&n.family)
}

/// Punto proyectado en pantalla con su profundidad.
type EnPantalla = ([f32; 2], f64);

/// Punto superior del nodo (local, con exageración), su radio en pantalla y su proyección con
/// profundidad (`None` si queda detrás de la cámara).
pub(crate) fn nodo_en_pantalla(
    n: &crate::model::Node,
    pr: &Proyector,
    to_local: &impl Fn(P3) -> [f64; 3],
) -> ([f64; 3], f32, Option<EnPantalla>) {
    let top = to_local(P3::new(n.pos.x, n.pos.y, n.z_rim));
    let top_px = pr.proyectar(top);
    (top, node_radius_px(n, n.z_rim, pr, to_local), top_px)
}

/// How many points the piece of `n` measures from its axis on screen at the height `z` (0 behind
/// the camera), as the painter sizes it.
pub(crate) fn node_radius_px(
    n: &crate::model::Node,
    z: f64,
    pr: &Proyector,
    to_local: &impl Fn(P3) -> [f64; 3],
) -> f32 {
    let r = n.drawing_diameter_m() * 0.5;
    let centre = to_local(P3::new(n.pos.x, n.pos.y, z));
    let edge = to_local(P3::new(n.pos.x + r, n.pos.y, z));
    match (pr.project(centre), pr.project(edge)) {
        (Some(a), Some(b)) => ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt(),
        _ => 0.0,
    }
}

/// The node's label: only when its piece already reads, it is selected or a review filter left it
/// in view (F18-21b: three observed objects far apart were pixels without a name).
fn etiqueta_de(
    n: &crate::model::Node,
    pr: &Proyector,
    top: [f64; 3],
    r_px: f32,
    sel: bool,
    filtered: bool,
) -> Option<Etiqueta> {
    if (r_px > 9.0 || sel || filtered)
        && let Some((c, d)) = pr.proyectar(top)
    {
        return Some(Etiqueta {
            pos: [c[0], c[1] - LABEL_ANCHOR_ABOVE_OBJECT_PX],
            texto: format!("{} · {}", n.code, n.ty.replace('_', " ")),
            seleccion: sel,
            depth: d as f32,
        });
    }
    None
}

/// Reparte las etiquetas en carriles, conserva las más cercanas y deja la seleccionada al final.
fn ordenar_etiquetas(
    etiquetas: Vec<Etiqueta>,
    right_edge: f32,
    net: &mut Vec<Prim>,
) -> Vec<Etiqueta> {
    // Las etiquetas se reparten en carriles para que no se pisen; si una no cabe, se calla.
    let mut etiquetas = acomodar_etiquetas(etiquetas, right_edge, net);
    // Se conservan las etiquetas más cercanas (las que el usuario está mirando) y la del
    // objeto seleccionado se dibuja al final, para que nunca la tape otra.
    let seleccionada = etiquetas.iter().position(|e| e.seleccion);
    let mut elegida = seleccionada.map(|i| etiquetas.remove(i));
    etiquetas.sort_by(|a, b| {
        a.depth
            .partial_cmp(&b.depth)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    etiquetas.truncate(24);
    if let Some(e) = elegida.take() {
        etiquetas.push(e);
    }
    etiquetas
}

/// Half the side of the square kept clear around each named object: its far diamond with its rim.
const OBJECT_MARK_HALF_PX: f32 = FILTERED_NODE_PX + 1.5;

/// The square around a named object's mark that no other label may cover (F18-21e).
fn object_mark_box(e: &Etiqueta) -> [f32; 4] {
    let [x, y] = e.object_point();
    let h = OBJECT_MARK_HALF_PX;
    [x - h, y - h, x + h, y + h]
}

fn boxes_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

/// Coloca las etiquetas en carriles sin solaparse y, si hay que moverlas, dibuja la línea guía.
///
/// Sin esto, en una escena con 40 pozos juntos las etiquetas se apilaban y no se leía ninguna.
/// Each label is tried with the box the window draws it in ([`Etiqueta::drawn_box`]) and keeps
/// clear of the other named objects' marks (F18-21e: a centred box let «JD-01» land on «AB-01» and
/// a label cover PZ-302's diamond).
fn acomodar_etiquetas(
    mut etiquetas: Vec<Etiqueta>,
    right_edge: f32,
    net: &mut Vec<Prim>,
) -> Vec<Etiqueta> {
    const ALTO: f32 = crate::screen::LABEL_HEIGHT_PX;
    // Carriles: primero el sitio natural, luego por encima y por debajo en saltos de un renglón.
    const CARRILES: [f32; 7] = [
        0.0,
        -ALTO,
        ALTO,
        -2.0 * ALTO,
        2.0 * ALTO,
        -3.0 * ALTO,
        3.0 * ALTO,
    ];
    // The selected object's label is placed first so no other takes its lane (F18-22b); then the
    // nearest ones, which are those the user is looking at.
    etiquetas.sort_by(|a, b| {
        b.seleccion
            .cmp(&a.seleccion)
            .then(a.depth.total_cmp(&b.depth))
    });
    let marks: Vec<[f32; 4]> = etiquetas.iter().map(object_mark_box).collect();
    let mut ocupados: Vec<[f32; 4]> = Vec::new();
    let mut salida: Vec<Etiqueta> = Vec::new();
    for (index, mut e) in etiquetas.into_iter().enumerate() {
        let ancla = e.pos;
        if e.seleccion {
            // Placed first, the selected object is always named in its natural place.
            ocupados.push(e.drawn_box(right_edge));
            salida.push(e);
            continue;
        }
        // No cabe en ningún carril: se omite en vez de superponer.
        for dy in CARRILES {
            e.pos = [ancla[0], ancla[1] + dy];
            let caja = e.drawn_box(right_edge);
            let covers_a_mark = marks
                .iter()
                .enumerate()
                .any(|(other, m)| other != index && boxes_overlap(caja, *m));
            if covers_a_mark || ocupados.iter().any(|o| boxes_overlap(caja, *o)) {
                continue;
            }
            ocupados.push(caja);
            if dy.abs() > 1.0 {
                // Línea guía desde el objeto hasta la etiqueta desplazada.
                net.push(Prim::Line {
                    a: [ancla[0], ancla[1] - 4.0],
                    b: [ancla[0], ancla[1] + dy - 4.0],
                    w: 0.8,
                    color: [0.62, 0.66, 0.74, 0.85],
                    depth: e.depth,
                });
            }
            salida.push(e);
            break;
        }
    }
    // Se devuelven de lejos a cerca, que es el orden de dibujo.
    salida.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    salida
}

/// Ordena de mas lejano a mas cercano (algoritmo del pintor).
///
/// Ordena claves enteras de la profundidad y luego coloca las primitivas una vez
/// (`sort_by_cached_key`): mover primitivas enteras y comparar flotantes en cada paso costaba
/// más que todo lo demás de la escena (F14-04). Es estable, como antes: a igual profundidad se
/// respeta el orden de llegada.
fn sort_far_first(list: &mut [Prim]) {
    // Clave de 64 bits: profundidad descendente arriba y posición de llegada abajo. Ordenar
    // enteros sin estabilidad con la posición dentro equivale al ordenamiento estable de antes.
    let mut claves: Vec<u64> = list
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let d = match p {
                Prim::Poly { depth, .. } => *depth,
                Prim::Line { depth, .. } => *depth,
            };
            let ascendente = (clave_de_orden(d) as u32) ^ 0x8000_0000;
            ((!ascendente as u64) << 32) | i as u64
        })
        .collect();
    claves.sort_unstable();
    // `origen[j]`: qué primitiva va en el puesto `j`. Se aplica en su sitio, ciclo a ciclo.
    let mut origen: Vec<u32> = claves.iter().map(|c| *c as u32).collect();
    for i in 0..origen.len() {
        let mut j = i;
        while origen[j] as usize != i {
            let k = origen[j] as usize;
            list.swap(j, k);
            origen[j] = j as u32;
            j = k;
        }
        origen[j] = j as u32;
    }
}

/// Añade `mas` al final de `lista`; si `lista` está vacía, la sustituye sin copiar.
fn juntar(lista: &mut Vec<Prim>, mas: Vec<Prim>) {
    if lista.is_empty() {
        *lista = mas;
    } else {
        lista.extend(mas);
    }
}

/// Entero que ordena como la profundidad: los flotantes positivos ordenan como sus bits y los
/// negativos al revés. `-0,0` y `0,0` dan la misma clave (son iguales para el pintor).
fn clave_de_orden(d: f32) -> i32 {
    let b = (d + 0.0).to_bits() as i32;
    b ^ (((b >> 31) as u32) >> 1) as i32
}

/// Rectángulo visible del viewport, en puntos, con un margen para el antialias (F14-07).
///
/// Lo que cae entero fuera no se dibuja, así que no entra en las listas que se ordenan. El
/// recorte es exacto (por caja de la primitiva ya proyectada) o conservador (por esfera o cápsula
/// de una pieza o un tramo entero, antes de teselarlo): nunca quita nada que se vería.
#[derive(Clone, Copy, Debug)]
struct Pantalla {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Pantalla {
    /// Margen en puntos: antialias y anchos de línea redondeados.
    const MARGEN: f32 = 2.0;
    /// Margen extra de una pieza entera: la trama del corte sobresale ~3,6 px de la arista.
    const MARGEN_PIEZA: f32 = 6.0;

    fn de(pr: &Proyector) -> Pantalla {
        let [w, h] = pr.viewport();
        Pantalla {
            x0: -Self::MARGEN,
            y0: -Self::MARGEN,
            x1: w + Self::MARGEN,
            y1: h + Self::MARGEN,
        }
    }

    /// Sin recorte: todo se ve.
    fn infinita() -> Pantalla {
        Pantalla {
            x0: f32::NEG_INFINITY,
            y0: f32::NEG_INFINITY,
            x1: f32::INFINITY,
            y1: f32::INFINITY,
        }
    }

    fn ve_caja(&self, min: [f32; 2], max: [f32; 2]) -> bool {
        !(max[0] < self.x0 || min[0] > self.x1 || max[1] < self.y0 || min[1] > self.y1)
    }

    /// ¿El polígono toca la pantalla? (por su caja: exacto para decidir que no se ve).
    fn ve(&self, pts: &[[f32; 2]]) -> bool {
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for p in pts {
            min = [min[0].min(p[0]), min[1].min(p[1])];
            max = [max[0].max(p[0]), max[1].max(p[1])];
        }
        self.ve_caja(min, max)
    }

    fn ve_linea(&self, a: [f32; 2], b: [f32; 2], w: f32) -> bool {
        let m = w * 0.5;
        self.ve_caja(
            [a[0].min(b[0]) - m, a[1].min(b[1]) - m],
            [a[0].max(b[0]) + m, a[1].max(b[1]) + m],
        )
    }

    /// ¿Puede verse algo de una cápsula de radio `radio` (m) alrededor del segmento `a`–`b`?
    /// Recibe los extremos ya proyectados con su profundidad.
    ///
    /// Un punto a `radio` del eje se proyecta a menos de `focal·radio·(1 + t)/(d − radio)` de
    /// la proyección del eje, con `d` la profundidad mínima de los extremos y `t` la mayor
    /// pendiente de visión de los extremos (|x|/z, |y|/z). Si la cápsula toca el plano cercano no
    /// se acota: se dibuja y el recorte por triángulo decide.
    fn ve_tubo(
        &self,
        pr: &Proyector,
        (sa, da): ([f32; 2], f64),
        (sb, db): ([f32; 2], f64),
        radio: f64,
    ) -> bool {
        let d = da.min(db) - radio;
        if d <= 0.05 {
            return true;
        }
        let [w, h] = pr.viewport();
        let (cx, cy) = (w as f64 * 0.5, h as f64 * 0.5);
        let t = [sa, sb]
            .iter()
            .map(|s| ((s[0] as f64 - cx).abs()).max((s[1] as f64 - cy).abs()))
            .fold(0.0f64, f64::max)
            / pr.focal();
        let m = (pr.focal() * radio * (1.0 + t) / d) as f32 + Self::MARGEN_PIEZA;
        self.ve_caja(
            [sa[0].min(sb[0]) - m, sa[1].min(sb[1]) - m],
            [sa[0].max(sb[0]) + m, sa[1].max(sb[1]) + m],
        )
    }

    /// ¿Puede verse algo de una esfera (centro local, radio en m)?
    fn ve_esfera(&self, pr: &Proyector, centro: [f64; 3], radio: f64) -> bool {
        let d = pr.depth(centro);
        if d + radio <= 0.05 {
            // Entera detrás del plano cercano: ningún vértice se proyecta.
            return false;
        }
        match pr.proyectar(centro) {
            Some((s, dc)) => self.ve_tubo(pr, (s, dc), (s, dc), radio),
            None => true,
        }
    }
}

/// Holgura horizontal de la esfera previa de un pozo sobre su radio: cubre la solera ensanchada,
/// el marco de la tapa y la bajante exterior de los pozos de caída (prueba
/// `la_esfera_previa_del_pozo_envuelve_su_malla`).
const HOLGURA_POZO: f64 = 1.5;

/// Esfera que envuelve un pozo o una cámara de bombeo **sin teselarlo** (F14-07): su malla cabe
/// en un cilindro de radio `D/2 + 1,5 m` y de `−0,5 m` a la altura más `0,5 m`. Así un pozo fuera
/// de pantalla no cuesta su malla. `None` para el resto de familias (o sin altura finita).
fn esfera_previa(
    n: &crate::model::Node,
    dz_max: f64,
    to_local: &impl Fn(P3) -> [f64; 3],
    k: f64,
) -> Option<([f64; 3], f64)> {
    if !matches!(geometry_of(n), Some(Geometry::Manhole)) {
        return None;
    }
    let d = crate::piece_inputs::manhole_outer_diameter_m(n);
    let h = n.z_rim - n.z_invert;
    if !h.is_finite() || !d.is_finite() || !n.z_invert.is_finite() {
        return None;
    }
    let r = (d * 0.5).max(0.3) + HOLGURA_POZO;
    let (z0, z1) = (-0.5, h.max(0.8) + 0.5 + dz_max);
    let centro = to_local(P3::new(n.pos.x, n.pos.y, n.z_invert + (z0 + z1) * 0.5));
    let hz = (z1 - z0) * 0.5 * k.abs();
    Some((centro, (2.0 * r * r + hz * hz).sqrt()))
}

/// Esfera que envuelve la pieza ya colocada (centro local con exageración, radio en m), para
/// descartarla entera antes de proyectar sus triángulos. `None` si no tiene triángulos.
fn esfera_de_pieza(
    partes: &[crate::parts::Parte],
    n: &crate::model::Node,
    dz_max: f64,
    colocar: &impl Fn([f32; 3]) -> [f64; 3],
    to_local: &impl Fn(P3) -> [f64; 3],
    k: f64,
) -> Option<([f64; 3], f64)> {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for v in partes
        .iter()
        .flat_map(|p| p.mesh.tris.iter().flat_map(|t| t.p))
    {
        let v = colocar(v);
        for i in 0..3 {
            min[i] = min[i].min(v[i]);
            max[i] = max[i].max(v[i]);
        }
    }
    if min[0] > max[0] {
        return None;
    }
    // La explosión sube las partes hasta `dz_max`: la caja crece por arriba.
    let max = [max[0], max[1], max[2] + dz_max];
    let c = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];
    let centro = to_local(P3::new(c[0] + n.pos.x, c[1] + n.pos.y, c[2] + n.z_invert));
    let (hx, hy, hz) = (
        (max[0] - min[0]) * 0.5,
        (max[1] - min[1]) * 0.5,
        (max[2] - min[2]) * 0.5 * k.abs(),
    );
    // Holgura relativa por el redondeo de los vértices en `f32`.
    let radio = (hx * hx + hy * hy + hz * hz).sqrt() * 1.001 + 0.01;
    Some((centro, radio))
}

/// Offset of a piece vertex from the object (plan position and invert): a parametric piece is
/// already in that frame; a model turns by its rotation and rises by its lift.
fn colocador(model: Option<&ModelPiece>) -> impl Fn([f32; 3]) -> [f64; 3] {
    let (lift, rotation) = model.map_or((0.0, 0.0f32), |m| (m.lift_m, m.rotation_deg));
    let (sin, cos) = (rotation as f64).to_radians().sin_cos();
    move |v: [f32; 3]| {
        let (x, y) = (v[0] as f64, v[1] as f64);
        [x * cos - y * sin, x * sin + y * cos, v[2] as f64 + lift]
    }
}

fn fog(depth: f32, distance: f32) -> f32 {
    let t = (depth / (distance * 2.2).max(1.0)).clamp(0.0, 0.55);
    1.0 - t
}

/// Malla completa de una pieza para exportadores (glTF, DXF de sólidos).
///
/// Usa siempre el nivel de detalle alto: lo exportado se mira en otra aplicación.
pub fn pieza_para_exportar(p: &Project, n: &crate::model::Node) -> crate::parts::Mesh {
    pieza_con_detalle(p, n, 2)
}

/// Malla de una pieza con el nivel de detalle pedido (1 simple, 2 completo), para la caché de
/// mallas del pase 3D (F14-06). The project gives the pipes that reach it (RD-I7).
pub fn pieza_con_detalle(p: &Project, n: &crate::model::Node, lod: u8) -> crate::parts::Mesh {
    piece_mesh(n, crate::piece_inputs::connected_pipes(p, n), lod)
}

/// [`pieza_con_detalle`] with the connected pipes already read: the mesh cache keys on them.
/// Its parts are those of [`pieza_partes`], so the painter, the 3D pass and the exports draw the
/// same piece; the local origin is the centre of the base.
pub fn piece_mesh(
    n: &crate::model::Node,
    pipes: crate::piece_inputs::ConnectedPipes,
    lod: u8,
) -> crate::parts::Mesh {
    merge_parts(pieza_partes(n, pipes, lod.min(2)))
}

/// Gris de lo que se dibuja sin dato: no es un material, es un aviso.
pub const COLOR_SIN_DATO: [f32; 3] = [0.56, 0.56, 0.58];

/// The flat «sin dato» symbol: a grey disc of [`crate::piece_inputs::symbol_diameter_m`] at the
/// height that is known, centred on the axis `lift_m` up for an in-line piece. It does not
/// suggest a depth (F12-03) nor hide the junction it marks (RD-I7c).
fn sin_dato_symbol(
    n: &crate::model::Node,
    pipes: crate::piece_inputs::ConnectedPipes,
    lift_m: f32,
) -> Vec<crate::parts::Parte> {
    use crate::piece_inputs as inputs;
    let [r, g, b] = COLOR_SIN_DATO;
    let thickness = inputs::SYMBOL_THICKNESS_M as f32;
    let centred = if lift_m == 0.0 { 0.0 } else { thickness * 0.5 };
    vec![crate::parts::Parte {
        nombre: "sin_dato",
        mesh: crate::parts::cilindro(
            (inputs::symbol_diameter_m(n, pipes) * 0.5) as f32,
            thickness,
            20,
            crate::parts::Material::new(r, g, b),
        )
        .mover([0.0, 0.0, lift_m - centred]),
    }]
}

/// How a family with its own parametric piece is built: adding a geometric family is a row of
/// [`GEOMETRY`] (F15-04). A family without a row is drawn from its declared plan, if it has one,
/// or as a cylinder; the fittings and valves in a pipe are built by [`in_line_parts`].
#[derive(Clone, Copy)]
enum Geometry {
    /// A unit of the raw-water chain (docs/20), split into its parts before any DN is read.
    Unit(fn(&crate::model::Node, u8) -> Vec<crate::parts::Parte>),
    /// A manhole or a pumping well, with the accessory of its subtype ([`manhole_kind`]).
    Manhole,
    /// One mesh from the node and its drawing DN, named for the explosion; `None` draws the
    /// «sin dato» symbol.
    Single(
        &'static str,
        fn(&crate::model::Node, u32, u8) -> Option<crate::parts::Mesh>,
    ),
}

const GEOMETRY: &[(Family, Geometry)] = {
    use crate::parts as pt;
    use crate::parts_cadena as chain;
    use Geometry::{Manhole, Single, Unit};
    &[
        (Family::Intake, Unit(chain::bocatoma)),
        (Family::ConductionChamber, Unit(chain::camara_conduccion)),
        (Family::RapidMix, Unit(chain::rapid_mix)),
        (Family::Flocculator, Unit(chain::flocculator)),
        (Family::WaterSettler, Unit(chain::water_settler)),
        (Family::Filter, Unit(chain::filtro)),
        (Family::Disinfection, Unit(chain::desinfeccion)),
        (Family::WaterPumping, Unit(chain::bombeo)),
        (Family::GritChamber, Unit(chain::grit_chamber)),
        (Family::Screen, Unit(chain::reja)),
        (Family::Gate, Unit(chain::compuerta)),
        (Family::FlowGauge, Unit(chain::aforador)),
        (Family::DryingBed, Unit(chain::lecho_secado)),
        (Family::Shed, Unit(chain::caseta)),
        (Family::SewageSettler, Unit(chain::sewage_settler)),
        (Family::Reactor, Unit(chain::reactor)),
        (Family::Lagoon, Unit(chain::laguna)),
        (Family::Manhole, Manhole),
        (Family::SewerPumping, Manhole),
        (
            Family::Cock,
            Single("hidrante", |_, dn, _| Some(pt::hidrante(dn))),
        ),
        (
            Family::Hydrant,
            Single("hidrante", |_, dn, _| Some(pt::hidrante(dn))),
        ),
        (Family::Cover, Single("pieza", |n, _, _| cover_piece(n))),
        (Family::Ladder, Single("pieza", |n, _, _| ladder_piece(n))),
        (
            Family::ThrustBlock,
            Single("pieza", |n, _, _| {
                let (length, width, height) = crate::piece_inputs::thrust_block_m(n)?;
                Some(pt::caja(
                    length as f32,
                    width as f32,
                    height as f32,
                    pt::HORMIGON_OSCURO,
                ))
            }),
        ),
        (
            Family::TreatmentPlant,
            Single("pieza", |n, _, _| plant_piece(n)),
        ),
        (
            Family::Catchment,
            Single("pieza", |n, _, lod| {
                use crate::piece_inputs as inputs;
                let (plan, height) = inputs::catchment(n)?;
                Some(pt::closed_chamber(
                    chamber_shape(plan),
                    height as f32,
                    inputs::drawing_wall_m(n) as f32,
                    lod,
                ))
            }),
        ),
        (
            Family::Benchmark,
            Single("pieza", |n, _, _| {
                use crate::piece_inputs as inputs;
                Some(pt::hito(
                    inputs::benchmark_height_m(n)? as f32,
                    inputs::PRESENTATION_BENCHMARK_SHAFT_M as f32,
                    inputs::benchmark_plate_m(n).map(|s| s as f32),
                ))
            }),
        ),
        (
            Family::ReceivingBody,
            Single("pieza", |n, _, _| {
                use crate::piece_inputs as inputs;
                Some(pt::cuerpo_receptor(
                    inputs::receiving_body_width_m(n)? as f32,
                    inputs::PRESENTATION_STRETCH_M as f32,
                ))
            }),
        ),
        (
            Family::Crossing,
            Single("pieza", |n, _, _| crossing_piece(n)),
        ),
        (
            Family::WaterTank,
            Single("tanque", |n, _, lod| water_tank_piece(n, lod)),
        ),
        (
            Family::Meter,
            Single("pieza", |_, dn, _| Some(pt::medidor(dn))),
        ),
        (
            Family::Outfall,
            Single("descarga", |n, dn, _| Some(outfall_piece(n, dn))),
        ),
        (
            Family::StormInlet,
            Single("sumidero", |n, _, _| {
                use crate::piece_inputs as inputs;
                let (length, width) = inputs::storm_inlet_plan_m(n)?;
                Some(pt::sumidero(
                    length as f32,
                    width as f32,
                    n.altura_dato()? as f32,
                    inputs::storm_inlet_bars(n),
                ))
            }),
        ),
    ]
};

fn geometry_of(n: &crate::model::Node) -> Option<Geometry> {
    let family = Family::of(&n.family)?;
    GEOMETRY
        .iter()
        .find(|(row, _)| *row == family)
        .map(|(_, geometry)| *geometry)
}

/// Construye las partes nombradas de una pieza (pozos y válvulas se despiezan; el resto es una).
fn pieza_partes(
    n: &crate::model::Node,
    pipes: crate::piece_inputs::ConnectedPipes,
    lod: u8,
) -> Vec<crate::parts::Parte> {
    use crate::parts as pt;
    use crate::piece_inputs as inputs;
    if inputs::is_in_line(n) {
        return in_line_parts(n, pipes, lod);
    }
    if n.sin_altura() {
        return sin_dato_symbol(n, pipes, 0.0);
    }
    let geometry = geometry_of(n);
    if let Some(Geometry::Unit(build)) = geometry {
        // Only a screen's channel turns with its pipes (VR-07): the other units have no turn.
        return build(n, lod)
            .into_iter()
            .map(|part| pt::Parte {
                nombre: part.nombre,
                mesh: turned(part.mesh, pipes.turn),
            })
            .collect();
    }
    let dn = inputs::drawing_dn(n, pipes).map(|(dn, _)| dn);
    if inputs::is_dn_sized(&n.family) && dn.is_none() {
        return sin_dato_symbol(n, pipes, 0.0);
    }
    let dn = dn.unwrap_or_default();
    let (nombre, piece) = match geometry {
        Some(Geometry::Manhole) => {
            return pt::pozo_partes(pt::PozoParams {
                inner_diameter: inputs::manhole_inner_diameter_m(n) as f32,
                wall: inputs::drawing_wall_m(n) as f32,
                rim: (n.z_rim - n.z_invert) as f32,
                invert: 0.0,
                kind: manhole_kind(n),
                lod,
            });
        }
        Some(Geometry::Single(nombre, build)) => (nombre, build(n, dn, lod)),
        _ => (
            if Family::Chamber.is(&n.family) {
                "camara"
            } else {
                "pieza"
            },
            fallback_piece(n, lod),
        ),
    };
    match piece {
        None => sin_dato_symbol(n, pipes, 0.0),
        Some(malla) if malla.is_empty() => Vec::new(),
        Some(malla) => vec![pt::Parte {
            nombre,
            mesh: malla,
        }],
    }
}

/// A fitting or valve in the pipe (D45): its DN and, for a bend, its angle, built centred on
/// the axis it sits on and turned along its pipes; the «sin dato» symbol on that axis when a
/// size is missing, and at the known height when the axis is.
fn in_line_parts(
    n: &crate::model::Node,
    pipes: crate::piece_inputs::ConnectedPipes,
    lod: u8,
) -> Vec<crate::parts::Parte> {
    use crate::parts as pt;
    use crate::piece_inputs as inputs;
    let Some(lift_mm) = inputs::axis_lift_mm(n, pipes) else {
        return sin_dato_symbol(n, pipes, 0.0);
    };
    let lift_m = lift_mm as f32 / 1000.0;
    let Some((dn, _)) = inputs::drawing_dn(n, pipes) else {
        return sin_dato_symbol(n, pipes, lift_m);
    };
    if inputs::missing_bend_angle(n, pipes) {
        return sin_dato_symbol(n, pipes, lift_m);
    }
    if inputs::is_flanged_fitting(n) {
        let Some(fitting) = inputs::flanged_fitting(n) else {
            return sin_dato_symbol(n, pipes, lift_m);
        };
        let mesh = pt::junta_bridada(
            fitting.length_m as f32,
            fitting.flange_diameter_m as f32,
            fitting.flange_thickness_m as f32,
            dn,
            fitting.one_flange,
            lod,
        );
        return vec![pt::Parte {
            nombre: "pieza",
            mesh: turned(mesh, pipes.turn).mover([0.0, 0.0, lift_m]),
        }];
    }
    let branches = inputs::bend_branches_angle_deg(n, pipes).unwrap_or_default();
    let parts = match Family::of(&n.family) {
        Some(Family::Valve) => pt::valvula_partes(dn, &n.ty, lod),
        Some(Family::Cock) => pt::valvula_partes(dn, "compuerta", lod),
        _ => vec![pt::Parte {
            nombre: "pieza",
            mesh: pt::accesorio(
                &n.ty,
                dn,
                branches as f32,
                inputs::declared_bend_radius_m(n),
                pipes.widest_drawn_pipe_m(),
                lod,
            ),
        }],
    };
    parts
        .into_iter()
        .map(|part| pt::Parte {
            nombre: part.nombre,
            mesh: turned(part.mesh, pipes.turn).mover([0.0, 0.0, lift_m]),
        })
        .collect()
}

fn turned(
    mesh: crate::parts::Mesh,
    turn: Option<crate::piece_inputs::PlanTurn>,
) -> crate::parts::Mesh {
    let Some(turn) = turn else {
        return mesh;
    };
    let mesh = if turn.mirrored { mesh.mirror_y() } else { mesh };
    mesh.girar(turn.heading_rad() as f32)
}

/// The accessory a manhole or pumping well carries, by subtype (see [`crate::parts::PozoParams`]).
fn manhole_kind(n: &crate::model::Node) -> crate::parts::ManholeKind {
    use crate::parts::ManholeKind;
    if Family::SewerPumping.is(&n.family) || n.ty == "bombeo" {
        ManholeKind::Pumping
    } else if n.ty.starts_with("caida") {
        ManholeKind::Drop
    } else if n.ty == "resalto" {
        ManholeKind::Step
    } else if n.ty == "ciego" {
        ManholeKind::Blind
    } else if n.ty.starts_with("caja") || n.ty == "limpieza" {
        ManholeKind::SquareCover
    } else if n.ty == "con_arenero" {
        ManholeKind::GritPit
    } else if n.ty == "disipador" {
        ManholeKind::Dissipator
    } else {
        ManholeKind::Inspection
    }
}

fn merge_parts(parts: Vec<crate::parts::Parte>) -> crate::parts::Mesh {
    let mut mesh = crate::parts::Mesh::default();
    for part in parts {
        mesh.extend(part.mesh);
    }
    mesh
}

/// The piece of a family without a row in [`GEOMETRY`]: its declared plan if it is drawn from
/// one, else a cylinder of its drawing diameter; `None` draws the «sin dato» symbol.
fn fallback_piece(n: &crate::model::Node, lod: u8) -> Option<crate::parts::Mesh> {
    use crate::parts as pt;
    use crate::piece_inputs as inputs;
    if inputs::is_plan_sized(n) {
        return Some(pt::closed_chamber(
            chamber_shape(inputs::declared_plan(n)?),
            n.altura_dato()? as f32,
            inputs::drawing_wall_m(n) as f32,
            lod,
        ));
    }
    Some(pt::cilindro(
        n.drawing_diameter_m() as f32 * 0.5,
        ((n.z_rim - n.z_invert) as f32).max(0.5),
        10,
        pt::HIERRO,
    ))
}

/// A cover of its declared clear opening, round or rectangular (RD-M10b).
fn cover_piece(n: &crate::model::Node) -> Option<crate::parts::Mesh> {
    use crate::parts as pt;
    use crate::piece_inputs::CoverShape;
    Some(match crate::piece_inputs::cover_shape(n)? {
        CoverShape::Round { diameter_m } => {
            pt::cilindro(diameter_m as f32 * 0.5, 0.05, 16, pt::HIERRO)
        }
        CoverShape::Rectangle { length_m, width_m } => {
            pt::caja(length_m as f32, width_m as f32, 0.05, pt::HIERRO)
        }
    })
}

/// A ladder of its declared height, with its rungs at the declared step from the bottom and of
/// its declared width, or of presentation (RD-M10b).
fn ladder_piece(n: &crate::model::Node) -> Option<crate::parts::Mesh> {
    use crate::parts as pt;
    use crate::piece_inputs as inputs;
    let height = inputs::ladder_height_m(n)? as f32;
    let step = inputs::ladder_step_m(n).unwrap_or(inputs::PRESENTATION_LADDER_STEP_M) as f32;
    let half =
        inputs::ladder_width_m(n).unwrap_or(inputs::PRESENTATION_LADDER_WIDTH_M) as f32 * 0.5;
    let mut m = pt::Mesh::default();
    for x in [-half, half] {
        m.extend(pt::barra(
            [x, 0.0, 0.0],
            [x, 0.0, height],
            0.022,
            5,
            pt::HIERRO,
        ));
    }
    let rungs = (height / step).floor() as u32;
    for k in 1..=rungs {
        let z = k as f32 * step;
        m.extend(pt::barra(
            [-half, 0.0, z],
            [half, 0.0, z],
            0.018,
            5,
            pt::HIERRO,
        ));
    }
    Some(m)
}

/// A crossing over its declared length: its sleeve, or a line without one (RD-M10b).
fn crossing_piece(n: &crate::model::Node) -> Option<crate::parts::Mesh> {
    use crate::piece_inputs as inputs;
    if inputs::is_road_culvert(n) {
        return culvert_piece(n);
    }
    let length = inputs::crossing_length_m(n)?;
    let radius = inputs::crossing_sleeve_m(n).map_or(inputs::SYMBOL_THICKNESS_M, |d| d) * 0.5;
    Some(crate::parts::cruce(length as f32, radius as f32))
}

/// A road culvert along its declared axis, east without one, with its declared headwalls (RD-M9).
fn culvert_piece(n: &crate::model::Node) -> Option<crate::parts::Mesh> {
    let culvert = crate::piece_inputs::road_culvert(n)?;
    let mesh = crate::parts::alcantarilla(
        culvert.length_m as f32,
        culvert.outer_diameter_m as f32,
        culvert
            .headwall
            .map(|w| (w.width_m as f32, w.height_m as f32, w.thickness_m as f32)),
    );
    Some(match culvert.heading_rad {
        Some(heading) => mesh.girar(heading as f32),
        None => mesh,
    })
}
/// An outfall's headwall of its declared or presentation measures and its declared apron.
fn outfall_piece(n: &crate::model::Node, dn: u32) -> crate::parts::Mesh {
    use crate::piece_inputs as inputs;
    let wall = inputs::outfall_headwall(n, dn);
    crate::parts::descarga(
        wall.width_m as f32,
        wall.height_m as f32,
        wall.thickness_m as f32,
        inputs::outfall_apron_m(n).map(|(l, t)| (l as f32, t as f32)),
    )
}

/// A treatment plant at its declared footprint; `None` draws the «sin dato» symbol.
fn plant_piece(n: &crate::model::Node) -> Option<crate::parts::Mesh> {
    use crate::piece_inputs as inputs;
    let (length, width) = inputs::plant_footprint_m(n)?;
    Some(crate::parts::planta(
        length as f32,
        width as f32,
        inputs::plant_height_m(n) as f32,
    ))
}

fn chamber_shape(plan: crate::piece_inputs::TankPlan) -> crate::parts::TankShape {
    use crate::parts::TankShape;
    use crate::piece_inputs::TankPlan;
    match plan {
        TankPlan::Rectangle { length_m, width_m } => TankShape::Rectangle {
            length: length_m as f32,
            width: width_m as f32,
        },
        TankPlan::Circle { inner_diameter_m } => TankShape::Circle {
            inner_diameter: inner_diameter_m as f32,
        },
    }
}

/// A water tank at its declared size and height (RD-M10); `None` draws the «sin dato» symbol.
fn water_tank_piece(n: &crate::model::Node, lod: u8) -> Option<crate::parts::Mesh> {
    use crate::parts as pt;
    use crate::piece_inputs::{self as inputs, WaterTank};
    let wall = inputs::drawing_wall_m(n) as f32;
    Some(match inputs::water_tank(n)? {
        WaterTank::Elevated {
            bowl_diameter_m,
            shaft_height_m,
            bowl_height_m,
        } => pt::tanque_elevado(
            bowl_diameter_m as f32,
            shaft_height_m as f32,
            bowl_height_m as f32,
            inputs::tank_shaft_diameter_m(n).map(|d| d as f32),
            inputs::roof_thickness_m(n) as f32,
        ),
        WaterTank::Round { inner_diameter_m } => pt::tanque(
            inner_diameter_m as f32,
            wall,
            n.altura_dato()? as f32,
            inputs::roof_thickness_m(n) as f32,
            inputs::tank_has_ladder(n),
        ),
        WaterTank::Rectangular { length_m, width_m } => pt::closed_chamber(
            pt::TankShape::Rectangle {
                length: length_m as f32,
                width: width_m as f32,
            },
            n.altura_dato()? as f32,
            wall,
            lod,
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paridad CLI–app (ticket 02, D-1 (a)): the app's three layers with the CLI's names.
    #[test]
    fn a_network_layer_is_named_like_the_cli_names_the_networks() {
        let names: Vec<&str> = NetworkLayer::ALL.iter().map(|n| n.key()).collect();
        assert_eq!(names, ["agua", "saneamiento", "comun"]);
        for n in NetworkLayer::ALL {
            assert_eq!(NetworkLayer::from_key(n.key()), Some(n));
        }
        assert_eq!(NetworkLayer::from_key("alcantarillado"), None);
        let p = crate::demo_cadena::cadena().unwrap();
        let flume = p.node_by_code("AF-001").unwrap();
        assert_eq!(NetworkLayer::of(&flume.family).key(), "comun");
    }

    /// F18-13: the structures both networks share have their own layer; turning it off leaves
    /// water and sewer drawn, and turning sewer off no longer hides them.
    #[test]
    fn the_shared_structures_have_a_layer_of_their_own() {
        let p = crate::demo_cadena::cadena().unwrap();
        // Close to the screen of the sewer collector, where shared and sewer objects meet.
        let screen = p.node_by_code("RJ-002").unwrap();
        let mut cam = Camera {
            viewport: [1400.0, 900.0],
            target: [
                screen.pos.x - p.origin.x,
                screen.pos.y - p.origin.y,
                screen.z_rim,
            ],
            distance: 60.0,
            ..Camera::default()
        };
        cam.z_scale = 1.0;
        let codes_of = |network: NetworkLayer| -> Vec<String> {
            p.nodes
                .iter()
                .filter(|n| !n.deleted && NetworkLayer::of(&n.family) == network)
                .map(|n| n.code.clone())
                .collect()
        };
        let labelled = |layers: Layers, codes: &[String]| {
            build(&p, &cam, layers, None)
                .etiquetas
                .iter()
                .filter(|e| codes.iter().any(|c| e.texto.starts_with(c.as_str())))
                .count()
        };
        let (shared, sewer) = (
            codes_of(NetworkLayer::Shared),
            codes_of(NetworkLayer::Sewer),
        );
        let all = Layers::default();
        assert!(labelled(all, &shared) > 0, "{shared:?}");
        let no_shared = Layers {
            comunes: false,
            ..all
        };
        assert_eq!(labelled(no_shared, &shared), 0);
        assert!(labelled(no_shared, &sewer) > 0);
        let no_sewer = Layers {
            alcantarillado: false,
            ..all
        };
        assert!(
            labelled(no_sewer, &shared) > 0,
            "sewer no longer hides them"
        );
        assert!(!crate::scene3d::family_visible("comun.tapa", no_shared));
        let no_context = Layers {
            edificios: false,
            ..all
        };
        assert!(crate::scene3d::family_visible("comun.tapa", no_context));
    }

    fn demo_cam() -> Camera {
        let p = crate::demo::project().unwrap();
        let mut c = Camera::default();
        c.fit(&p);
        c
    }

    /// From afar every pipe of the chain is a line over the 3D pass; up close to one pipe, that
    /// pipe is a tube again and has no line.
    #[test]
    fn distant_pipes_are_lines_and_near_ones_are_not() {
        let p = crate::demo_cadena::cadena().unwrap();
        let mut cam = Camera {
            viewport: [742.0, 714.0],
            ..Camera::default()
        };
        cam.fit(&p);
        let far = distant_link_lines(&p, &cam, Layers::default(), None);
        let runs: usize = p
            .links
            .iter()
            .filter(|l| !l.deleted)
            .map(|l| l.path.len().saturating_sub(1))
            .sum();
        assert!(
            far.len() * 10 >= runs * 9,
            "{} lines of {runs} runs",
            far.len()
        );

        let l = p
            .links
            .iter()
            .find(|l| !l.deleted && !l.drawn_as_line())
            .unwrap();
        let mid = l.path[0];
        cam.target = [mid.x - p.origin.x, mid.y - p.origin.y, mid.z];
        cam.distance = 3.0;
        cam.z_scale = 1.0;
        let near = distant_link_lines(&p, &cam, Layers::default(), None);
        assert!(near.len() < far.len());
        assert!(
            near.iter().all(|prim| match prim {
                Prim::Line { w, .. } => *w <= 6.0,
                _ => false,
            }),
            "only lines"
        );
    }

    /// F18-18e: from afar the selected pipe is a line in the selection's colour, as its tube is,
    /// and not in the network's orange the failing pipes' amber drowned.
    #[test]
    fn a_distant_selected_pipe_is_a_line_in_the_selection_s_colour() {
        let p = crate::demo_cadena::cadena().unwrap();
        let mut cam = Camera {
            viewport: [742.0, 714.0],
            ..Camera::default()
        };
        cam.fit(&p);
        let in_selection_colour = |selected: Option<&str>| -> usize {
            distant_link_lines(&p, &cam, Layers::default(), selected)
                .into_iter()
                .filter(|prim| match prim {
                    Prim::Line { color, w, .. } => {
                        [color[0], color[1], color[2]] == SELECTED_PIPE && *w == 4.5
                    }
                    _ => false,
                })
                .count()
        };
        assert_eq!(in_selection_colour(None), 0);
        let runs = p.link_by_code("CL-307").unwrap().path.len() - 1;
        assert_eq!(in_selection_colour(Some("CL-307")), runs);
    }

    /// Close to the ground, the terrain triangle under the camera reaches behind it: it is cut at
    /// the near plane and still covers the middle of the view, not left out as an empty band.
    /// F21-07: a surface other than the reference is drawn over the ground, translucent in its
    /// colour; with the terrain layer off it goes too.
    #[test]
    fn another_surface_is_drawn_translucent_in_its_colour() {
        let mut p = crate::demo_cadena::cadena().unwrap();
        crate::demo_surface::add_proposed_surface(&mut p).unwrap();
        let mut cam = Camera {
            viewport: [900.0, 600.0],
            ..Camera::default()
        };
        cam.fit(&p);
        let only_terrain = Layers {
            terreno: true,
            alcantarillado: false,
            comunes: false,
            agua: false,
            nodos: false,
            edificios: false,
            filter: Default::default(),
        };
        let translucent = |scene: &Scene| {
            scene
                .prims
                .iter()
                .filter(|q| {
                    matches!(q, Prim::Poly { fill, .. }
                        if fill[3] == crate::surfaces::SURFACE_OPACITY && fill[0] > fill[1])
                })
                .count()
        };
        let with = build(&p, &cam, only_terrain, None);
        assert!(translucent(&with) > 100, "{}", translucent(&with));
        let hidden = Layers {
            terreno: false,
            ..only_terrain
        };
        assert_eq!(translucent(&build(&p, &cam, hidden, None)), 0);
        p.other_surfaces.clear();
        assert_eq!(translucent(&build(&p, &cam, only_terrain, None)), 0);
    }

    #[test]
    fn close_to_the_ground_the_terrain_still_covers_the_view() {
        let p = crate::demo_cadena::cadena().unwrap();
        let t = p.terrain.as_ref().unwrap();
        let at = p.links.iter().find(|l| !l.deleted).unwrap().path[0];
        let ground = t.z_at(crate::geom::P2::new(at.x, at.y)).unwrap();
        let mut cam = Camera {
            viewport: [900.0, 600.0],
            ..Camera::default()
        };
        cam.target = [at.x - p.origin.x, at.y - p.origin.y, ground];
        cam.distance = 2.5;
        cam.elevation = 35.0;
        cam.z_scale = 1.0;
        let only_terrain = Layers {
            terreno: true,
            alcantarillado: false,
            comunes: false,
            agua: false,
            nodos: false,
            edificios: false,
            filter: Default::default(),
        };
        let scene = build(&p, &cam, only_terrain, None);
        let centre = [450.0f32, 300.0];
        let covers = |pts: &[[f32; 2]]| {
            let side = |a: [f32; 2], b: [f32; 2]| {
                (b[0] - a[0]) * (centre[1] - a[1]) - (b[1] - a[1]) * (centre[0] - a[0])
            };
            let sides: Vec<f32> = (0..pts.len())
                .map(|i| side(pts[i], pts[(i + 1) % pts.len()]))
                .collect();
            sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
        };
        assert!(
            scene.prims.iter().any(|prim| match prim {
                Prim::Poly { pts, .. } => covers(pts),
                _ => false,
            }),
            "no terrain under the middle of the view"
        );
    }

    /// Mean luminance of the terrain triangles in each quadrant of the screen, and of them all.
    fn quadrant_luminance(scene: &Scene, centre: [f32; 2]) -> ([f32; 4], Vec<f32>) {
        let mut sums = [0f32; 4];
        let mut counts = [0f32; 4];
        let mut all = Vec::new();
        for prim in &scene.prims {
            let Prim::Poly { pts, fill, .. } = prim else {
                continue;
            };
            let c = pts
                .iter()
                .fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
            let c = [c[0] / pts.len() as f32, c[1] / pts.len() as f32];
            let q = usize::from(c[0] > centre[0]) + 2 * usize::from(c[1] > centre[1]);
            let lum = 0.2126 * fill[0] + 0.7152 * fill[1] + 0.0722 * fill[2];
            sums[q] += lum;
            counts[q] += 1.0;
            all.push(lum);
        }
        ([0, 1, 2, 3].map(|q| sums[q] / counts[q].max(1.0)), all)
    }

    /// F21-01: the painter lights the ground from the north-west at 45°: on a four-sided hill
    /// seen in plan the NW quarter is the brightest and the SE one the darkest; with shading off
    /// and no ramp every triangle has one colour.
    #[test]
    fn the_painter_shades_the_terrain_by_the_light() {
        use crate::terrain_look::{Ramp, TerrainLook};
        let mut p = Project::new("colina", "EPSG:32717");
        let points = (0..41)
            .flat_map(|j| {
                (0..41).map(move |i| {
                    let (x, y) = (i as f64 * 5.0, j as f64 * 5.0);
                    let d = (x - 100.0).abs().max((y - 100.0).abs());
                    crate::terrain::SurfacePoint::new(x, y, 140.0 - d * 0.4)
                })
            })
            .collect();
        p.terrain = Some(crate::terrain::Terrain::build("colina", points));
        let cam = Camera {
            target: [100.0, 100.0, 120.0],
            azimuth: -90.0,
            elevation: 89.0,
            distance: 500.0,
            viewport: [800.0, 800.0],
            z_scale: 1.0,
            ..Camera::default()
        };
        let only_terrain = Layers {
            terreno: true,
            alcantarillado: false,
            comunes: false,
            agua: false,
            nodos: false,
            edificios: false,
            filter: Default::default(),
        };
        let scene = build(&p, &cam, only_terrain, None);
        let ([nw, ne, sw, se], all) = quadrant_luminance(&scene, [400.0, 400.0]);
        assert!(all.len() > 1_000, "{} triangles", all.len());
        assert!(
            nw > ne && nw > sw && ne > se && sw > se,
            "{nw} {ne} {sw} {se}"
        );
        assert!(nw - se > 0.04, "the light reads: {nw} vs {se}");

        let flat = Opciones {
            terrain_look: Some(TerrainLook {
                shading: false,
                ramp: Ramp::None,
                ..TerrainLook::default()
            }),
            ..Opciones::default()
        };
        let unshaded = build_opts(&p, p.terrain.as_ref(), &cam, only_terrain, None, &flat);
        let spread = |lum: &[f32]| {
            lum.iter().cloned().fold(f32::MIN, f32::max)
                - lum.iter().cloned().fold(f32::MAX, f32::min)
        };
        let (_, flat_lum) = quadrant_luminance(&unshaded, [400.0, 400.0]);
        assert!(
            spread(&flat_lum) < spread(&all) / 4.0,
            "only the fog changes the colour without shading or ramp: {} vs {}",
            spread(&flat_lum),
            spread(&all)
        );
    }

    /// F20-04 (TB-401): up close to one end of a parametric pipe whose other end is behind the
    /// camera, the pipe is still drawn as a tube in front of it, not dropped whole.
    #[test]
    fn a_pipe_that_reaches_behind_the_camera_is_still_a_tube_in_front_of_it() {
        let p = crate::demo_cadena::cadena().unwrap();
        let (a, b) = p
            .links
            .iter()
            .filter(|l| !l.deleted && !l.drawn_as_line() && l.family.starts_with("agua"))
            .flat_map(|l| l.path.windows(2).map(|w| (w[0], w[1])))
            .find(|(a, b)| ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt() > 10.0)
            .expect("a long water run");
        let toward_b = (b.y - a.y).atan2(b.x - a.x).to_degrees();
        let cam = Camera {
            viewport: [900.0, 600.0],
            target: [a.x - p.origin.x, a.y - p.origin.y, a.z],
            distance: 3.0,
            elevation: 20.0,
            azimuth: toward_b as f32,
            z_scale: 1.0,
            ..Camera::default()
        };
        assert!(cam.depth([b.x - p.origin.x, b.y - p.origin.y, b.z]) < 0.0);
        let only_water = Layers {
            terreno: false,
            alcantarillado: false,
            comunes: false,
            agua: true,
            nodos: false,
            edificios: false,
            filter: Default::default(),
        };
        let scene = build(&p, &cam, only_water, None);
        let tube_faces = scene
            .prims
            .iter()
            .filter(|prim| matches!(prim, Prim::Poly { .. }))
            .count();
        assert!(tube_faces > 0, "the pipe vanished up close");
    }

    /// The triangles of the level-2 ball joint at the inner vertex `i` of `code`'s drawn axis that
    /// the painter paints where they project, seen from 3 m at `azimuth`; and how many it has.
    fn painted_joint_triangles(p: &Project, code: &str, i: usize, azimuth: f32) -> (usize, usize) {
        let l = p.link_by_code(code).unwrap();
        let mut axis = Vec::new();
        crate::pipe_layout::drawn_axis(p, l, &Default::default(), &mut axis);
        let at = P3::new(axis[i].x - p.origin.x, axis[i].y - p.origin.y, axis[i].z);
        let cam = Camera {
            viewport: [742.0, 714.0],
            target: [at.x, at.y, at.z],
            distance: 3.0,
            elevation: 30.0,
            azimuth,
            z_scale: 1.0,
            ..Camera::default()
        };
        let only_water = Layers {
            terreno: false,
            alcantarillado: false,
            comunes: false,
            agua: true,
            nodos: false,
            edificios: false,
            filter: Default::default(),
        };
        let scene = build(p, &cam, only_water, None);
        let polys: Vec<&Vec<[f32; 2]>> = scene
            .prims
            .iter()
            .filter_map(|prim| match prim {
                Prim::Poly { pts, .. } => Some(pts),
                _ => None,
            })
            .collect();
        let pr = cam.proyector();
        let gray = crate::parts::Material::new(0.5, 0.5, 0.5);
        let joint = crate::parts::ball_joint(at, l.diametro_exterior_m() as f32, 2, gray);
        assert!(!joint.is_empty(), "no joint to look for");
        let painted = joint
            .tris
            .iter()
            .filter(|t| {
                let corners = t.p.map(|v| pr.proyectar(v.map(f64::from)).map(|(s, _)| s));
                let [Some(a), Some(b), Some(c)] = corners else {
                    return false;
                };
                let want = expand([a, b, c], 0.35);
                polys.iter().any(|pts| {
                    pts.len() == 3
                        && (0..3).all(|k| {
                            (pts[k][0] - want[k][0]).abs() < 0.01
                                && (pts[k][1] - want[k][1]).abs() < 0.01
                        })
                })
            })
            .count();
        (painted, joint.len())
    }

    /// CA-07: up close, the painter caps the turn of TB-003 with the ball joint of its outer
    /// diameter centred on the vertex: every triangle of the joint is painted where it projects.
    #[test]
    fn the_painter_caps_the_turn_of_a_pipe_with_its_ball_joint() {
        let p = crate::demo_cadena::cadena().unwrap();
        let l = p.link_by_code("TB-003").unwrap();
        let mut axis = Vec::new();
        crate::pipe_layout::drawn_axis(&p, l, &Default::default(), &mut axis);
        let i = crate::pipe_layout::ball_joint_vertices(&axis)
            .next()
            .expect("a turn");
        let (painted, joint) = painted_joint_triangles(&p, "TB-003", i, Camera::default().azimuth);
        assert_eq!(painted, joint, "joint triangles painted");
    }

    /// ADV-04-04: the ball joint is painted whichever of the two stretches at the turn is drawn as
    /// a tube: here the one coming in is 300 m long and, seen from 3 m off its end, a line.
    #[test]
    fn the_painter_caps_a_turn_reached_by_a_stretch_drawn_as_a_line() {
        let mut p = crate::demo_cadena::cadena().unwrap();
        let l = p
            .links
            .iter_mut()
            .find(|l| l.code == "TB-003")
            .expect("TB-003");
        let start = l.path[0];
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let long = P3::new(start.x + 300.0, start.y, start.z);
        let bent = P3::new(long.x + 6.0 * c, long.y + 6.0 * s, start.z);
        l.path = vec![start, long, bent, P3::new(bent.x + 6.0, bent.y, start.z)];
        for azimuth in [30.0, 120.0, 210.0, 300.0] {
            let (painted, joint) = painted_joint_triangles(&p, "TB-003", 1, azimuth);
            assert_eq!(painted, joint, "azimuth {azimuth}: joint triangles painted");
        }
    }

    /// Council of 01/12 on F20-06: the exact stretch kept in front of the near plane, for both
    /// mixed orientations and the two whole cases.
    #[test]
    fn the_in_front_range_keeps_exactly_the_stretch_beyond_the_near_plane() {
        assert_eq!(in_front_range(9.0, -1.0, 1.0), Some((0.0, 0.8)));
        assert_eq!(in_front_range(-1.0, 9.0, 1.0), Some((0.2, 1.0)));
        assert_eq!(in_front_range(2.0, 5.0, 1.0), Some((0.0, 1.0)));
        assert_eq!(in_front_range(0.5, -3.0, 1.0), None);
    }

    /// A selected baked pipe keeps its shading in the selection tint: its faces are not one flat
    /// colour (fog aside), so it reads as a round pipe and not as a ribbon (F20-14).
    #[test]
    fn a_selected_baked_pipe_is_shaded_not_flat() {
        use crate::gltf::Vertice;
        use crate::pipe_layout::{PipePieces, PipeSegment};
        let p = crate::demo_cadena::cadena().unwrap();
        let link = p
            .links
            .iter()
            .find(|l| !l.deleted && !l.drawn_as_line() && l.family.starts_with("agua"))
            .unwrap();
        let (length, radius, sides) = (2.0f32, 0.06f32, 8);
        let ring = |k: usize| {
            let a = std::f32::consts::TAU * k as f32 / sides as f32;
            [radius * a.cos(), radius * a.sin()]
        };
        let grey = |pos: [f32; 3]| Vertice {
            pos,
            normal: [0.0, 0.0, 1.0],
            color: [0.5, 0.5, 0.5],
        };
        let barrel: Vec<Vertice> = (0..sides)
            .flat_map(|k| {
                let (a, b) = (ring(k), ring(k + 1));
                [
                    [0.0, a[0], a[1]],
                    [length, a[0], a[1]],
                    [length, b[0], b[1]],
                    [0.0, a[0], a[1]],
                    [length, b[0], b[1]],
                    [0.0, b[0], b[1]],
                ]
            })
            .map(grey)
            .collect();
        let barrel = std::sync::Arc::new(barrel);
        let seg = std::sync::Arc::new(PipeSegment {
            full: barrel.clone(),
            barrel,
            laying_length_m: length as f64,
            barrel_end_m: length as f64,
            radius_m: radius as f64,
            span_m: (0.0, length as f64),
        });
        let pipes = PipePieces {
            by_link: [(link.id, seg)].into(),
            ..Default::default()
        };
        let (a, b) = (link.path[0], link.path[1]);
        let mut cam = Camera {
            viewport: [900.0, 600.0],
            ..Camera::default()
        };
        cam.target = [
            (a.x + b.x) * 0.5 - p.origin.x,
            (a.y + b.y) * 0.5 - p.origin.y,
            (a.z + b.z) * 0.5,
        ];
        cam.distance = 3.0;
        cam.elevation = 30.0;
        cam.z_scale = 1.0;
        let layers = Layers {
            terreno: false,
            alcantarillado: false,
            comunes: false,
            nodos: false,
            edificios: false,
            ..Layers::default()
        };
        let scene = build_with_library(
            &p,
            None,
            &cam,
            layers,
            Some(&link.code),
            &Opciones::default(),
            &ModelPieces::new(),
            &pipes,
        );
        let flat_fill = |depth: f32| {
            let f = fog(depth, cam.distance as f32);
            [
                SELECTED_PIPE[0] * f + 0.050 * (1.0 - f),
                SELECTED_PIPE[1] * f + 0.055 * (1.0 - f),
            ]
        };
        let selected: Vec<_> = scene
            .prims
            .iter()
            .filter_map(|prim| match prim {
                Prim::Poly { fill, depth, .. } if fill[1] > fill[0] + 0.2 && fill[1] > fill[2] => {
                    Some((fill, *depth))
                }
                _ => None,
            })
            .collect();
        assert!(selected.len() > 8, "{} selected faces", selected.len());
        let shaded = selected.iter().any(|(fill, depth)| {
            let flat = flat_fill(*depth);
            (fill[0] - flat[0]).abs() > 0.05 || (fill[1] - flat[1]).abs() > 0.05
        });
        assert!(shaded, "every face of the selected pipe is one flat colour");
    }

    /// The 3D pass and the exports take the piece from [`pieza_con_detalle`]; the painter, from
    /// [`pieza_partes`]. The sheds, screen and other chain units without a recipe were boxes in
    /// one and iron cylinders in the other (F17-14).
    #[test]
    fn the_3d_pass_draws_the_same_fallback_pieces_as_the_painter() {
        let p = crate::demo_cadena::cadena().unwrap();
        for n in p.nodes.iter().filter(|n| !n.deleted) {
            for lod in [1, 2] {
                let painter: Vec<_> =
                    pieza_partes(n, crate::piece_inputs::connected_pipes(&p, n), lod)
                        .into_iter()
                        .flat_map(|part| part.mesh.tris)
                        .map(|t| t.p)
                        .collect();
                let gpu: Vec<_> = pieza_con_detalle(&p, n, lod)
                    .tris
                    .into_iter()
                    .map(|t| t.p)
                    .collect();
                assert_eq!(painter, gpu, "{} ({}) at LOD {lod}", n.code, n.family);
            }
        }
    }

    #[test]
    fn a_family_has_at_most_one_geometry_row() {
        for (i, (family, _)) in GEOMETRY.iter().enumerate() {
            assert!(
                GEOMETRY[i + 1..].iter().all(|(other, _)| other != family),
                "{family:?} has two rows: the second one would never be read"
            );
        }
    }

    #[test]
    fn the_chain_units_are_built_by_their_own_parts() {
        let p = crate::demo_cadena::cadena().unwrap();
        for family in [Family::Intake, Family::Reactor, Family::Lagoon] {
            let n = p.nodes.iter().find(|n| family.is(&n.family)).unwrap();
            let parts = pieza_partes(n, crate::piece_inputs::connected_pipes(&p, n), 2);
            assert!(!parts.is_empty(), "{family:?} without parts");
            assert!(
                parts.iter().all(|part| part.nombre != "pieza"),
                "{family:?} drawn as a fallback piece"
            );
        }
    }

    #[test]
    fn a_pumping_well_carries_its_pumps() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let well = p
            .nodes
            .iter()
            .find(|n| Family::SewerPumping.is(&n.family) && !n.sin_altura())
            .unwrap();
        assert_eq!(manhole_kind(well), crate::parts::ManholeKind::Pumping);
        let parts = pieza_partes(well, crate::piece_inputs::connected_pipes(&p, well), 2);
        assert!(parts.iter().any(|part| part.nombre == "accesorio"));
    }

    #[test]
    fn a_model_piece_is_drawn_instead_of_the_parametric_one() {
        let p = crate::demo::project().unwrap();
        let n = p
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo")
            .unwrap();
        let cam = Camera {
            target: [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_invert],
            distance: 6.0,
            z_scale: 1.0,
            ..Camera::default()
        };
        let draw = |mesh: crate::parts::Mesh| {
            let models = ModelPieces::from([(
                n.id,
                ModelPiece {
                    part: std::sync::Arc::new(crate::parts::Parte {
                        nombre: "modelo",
                        mesh,
                    }),
                    lift_m: -0.2,
                    rotation_deg: 30.0,
                },
            )]);
            build_with_models(
                &p,
                None,
                &cam,
                Layers::default(),
                None,
                &Opciones::default(),
                &models,
            )
            .tri_count
        };
        let parametric = build_opts(
            &p,
            None,
            &cam,
            Layers::default(),
            None,
            &Opciones::default(),
        )
        .tri_count;
        let mut one = crate::parts::Mesh::default();
        one.tri(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            crate::parts::HORMIGON,
        );
        let empty = draw(crate::parts::Mesh::default());
        assert!(
            empty + 50 < parametric,
            "the manhole piece is gone: {empty} vs {parametric}"
        );
        assert_eq!(
            draw(one),
            empty + 1,
            "and the model triangle drawn in its place"
        );
    }

    /// The demo manhole with a one-triangle library model and a camera above it.
    fn manhole_with_model(
        tri: [[f32; 3]; 3],
    ) -> (crate::model::Project, String, Camera, ModelPieces) {
        let p = crate::demo::project().unwrap();
        let n = p
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo")
            .unwrap();
        let cam = Camera {
            target: [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_invert],
            distance: 6.0,
            z_scale: 1.0,
            ..Camera::default()
        };
        let mut mesh = crate::parts::Mesh::default();
        mesh.tri(tri[0], tri[1], tri[2], crate::parts::HORMIGON);
        let models = ModelPieces::from([(
            n.id,
            ModelPiece {
                part: std::sync::Arc::new(crate::parts::Parte {
                    nombre: "modelo",
                    mesh,
                }),
                lift_m: 0.0,
                rotation_deg: 0.0,
            },
        )]);
        let code = n.code.clone();
        (p, code, cam, models)
    }

    const FACING_UP: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    const FACING_DOWN: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];

    /// F18-24: the painter orders by triangle, so the outer face of a filter's far wall beat its
    /// inner face over half of each segment. A model's faces turned away are not painted.
    #[test]
    fn a_model_face_turned_away_from_the_camera_is_not_painted() {
        let count = |tri, opts: &Opciones| {
            let (p, _, cam, models) = manhole_with_model(tri);
            build_with_models(&p, None, &cam, Layers::default(), None, opts, &models).tri_count
        };
        let plain = Opciones::default();
        assert_eq!(count(FACING_UP, &plain), count(FACING_DOWN, &plain) + 1);
        let cut = Opciones {
            section: Some(crate::section_plane::SectionPlane::across_east([
                1.0e9, 0.0,
            ])),
            ..Opciones::default()
        };
        assert_eq!(count(FACING_UP, &cut), count(FACING_UP, &plain));
        assert_eq!(
            count(FACING_DOWN, &cut),
            count(FACING_UP, &cut),
            "under a section the far faces fill the cut"
        );
    }

    /// F18-24: with X-ray the selected object is translucent, so its inside shows.
    #[test]
    fn x_ray_makes_the_selected_object_translucent() {
        let (p, code, cam, models) = manhole_with_model(FACING_UP);
        let translucent = |selected: Option<&str>, rayos_x: bool| {
            let opts = Opciones {
                rayos_x,
                ..Opciones::default()
            };
            build_with_models(&p, None, &cam, Layers::default(), selected, &opts, &models)
                .prims
                .iter()
                .filter(|prim| matches!(prim, Prim::Poly { fill, .. } if fill[3] == X_RAY_ALPHA))
                .count()
        };
        assert_eq!(translucent(Some(&code), true), translucent(None, true) + 1);
        assert_eq!(translucent(Some(&code), false), 0);
    }

    #[test]
    fn x_ray_lightens_a_manholes_buried_parts_only() {
        let xray = Opciones {
            rayos_x: true,
            ..Opciones::default()
        };
        for part in ["solera", "fuste", "escalera"] {
            assert_eq!(PieceLook::of(part, false, false, &xray).alpha, X_RAY_ALPHA);
        }
        assert_eq!(PieceLook::of("cono", false, false, &xray).alpha, 1.0);
        assert_eq!(
            PieceLook::of("solera", true, false, &Opciones::default()).alpha,
            1.0
        );
    }

    /// F12-10: de cerca, el tubo lleva las juntas de su material (hormigón más que PVC).
    #[test]
    fn el_hormigon_muestra_mas_juntas_que_el_pvc() {
        let tris = |material: &str| {
            let mut p = crate::demo::project().unwrap();
            for l in &mut p.links {
                l.attrs.insert(
                    "material".into(),
                    crate::families::Value::Text(material.into()),
                );
            }
            let l = p.links.iter().find(|l| l.length_2d() > 10.0).unwrap();
            let m = l.path[l.path.len() / 2];
            let mut c = Camera::default();
            c.fit(&p);
            c.target = [m.x - p.origin.x, m.y - p.origin.y, m.z];
            c.distance = 6.0;
            build(&p, &c, Layers::default(), None).prims.len()
        };
        let (h, v) = (tris("Hormigón"), tris("PVC"));
        assert!(h > v, "{h} vs {v}");
    }

    #[test]
    fn la_camara_encuadra_el_proyecto() {
        let p = crate::demo::project().unwrap();
        let mut c = Camera::default();
        c.fit(&p);
        assert!(c.distance > 100.0);
        let s = build(&p, &c, Layers::default(), None);
        assert!(s.tri_count > 500, "triángulos {}", s.tri_count);
        assert!(s.line_count > 10);
    }

    #[test]
    fn apagar_capas_quita_primitivas() {
        let p = crate::demo::project().unwrap();
        let c = demo_cam();
        let todo = build(&p, &c, Layers::default(), None);
        let sin_terreno = build(
            &p,
            &c,
            Layers {
                terreno: false,
                ..Layers::default()
            },
            None,
        );
        assert!(sin_terreno.prims.len() < todo.prims.len());
    }

    #[test]
    fn la_proyeccion_pone_el_objetivo_en_el_centro() {
        let c = demo_cam();
        let s = c.project(c.target).unwrap();
        assert!((s[0] - c.viewport[0] * 0.5).abs() < 1.0);
        assert!((s[1] - c.viewport[1] * 0.5).abs() < 1.0);
    }

    /// Fase 1 del catálogo: las 29 familias deben dibujar algo con sus parámetros.
    #[test]
    fn todas_las_familias_dibujan() {
        use crate::families::{self, TopoRole};
        use crate::model::{ElementId, Node};
        use std::collections::BTreeMap;

        let mut sin_dibujo = Vec::new();
        for f in families::families() {
            let tipo = f.types.first().map(|t| t.key).unwrap_or("inspeccion");
            let nodo = Node {
                id: ElementId::new(1, 1),
                family: f.key.to_string(),
                ty: tipo.to_string(),
                code: "X-001".into(),
                pos: crate::geom::P2::new(0.0, 0.0),
                z_terrain: 10.0,
                z_rim: 10.0,
                z_invert: 7.0,
                attrs: BTreeMap::from([
                    (
                        "diametro_interior".to_string(),
                        crate::families::Value::Num(1.2),
                    ),
                    (
                        "diametro_nominal".to_string(),
                        crate::families::Value::Int(200),
                    ),
                    (
                        "volumen_util".to_string(),
                        crate::families::Value::Num(300.0),
                    ),
                    (
                        "caudal_diseno".to_string(),
                        crate::families::Value::Num(20.0),
                    ),
                    ("altura".to_string(), crate::families::Value::Num(3.0)),
                ]),
                datos: BTreeMap::new(),
                estado: crate::model::EstadoObjeto::Pendiente,
                observaciones: Vec::new(),
                modelo: None,
                elemento: None,
                deleted: false,
                sin_dato: Vec::new(),
            };
            let malla = piece_mesh(&nodo, Default::default(), 2);
            let dibuja = if malla.is_empty() {
                // Las familias de arco se dibujan como tubo, no como pieza de nodo.
                if f.topo == TopoRole::Link {
                    !crate::parts::tuberia(
                        crate::geom::P3::new(0.0, 0.0, 7.0),
                        crate::geom::P3::new(10.0, 0.0, 7.0),
                        0.25,
                        2,
                        crate::parts::PVC,
                    )
                    .is_empty()
                } else {
                    false
                }
            } else {
                true
            };
            if !dibuja {
                sin_dibujo.push(f.key);
            }
        }
        assert!(sin_dibujo.is_empty(), "familias sin dibujo: {sin_dibujo:?}");
    }

    #[test]
    fn el_corte_reduce_la_geometria_dibujada() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let mut cam = Camera::default();
        cam.viewport = [900.0, 600.0];
        cam.fit(&p);
        let completo = build_opts(
            &p,
            None,
            &cam,
            Layers::default(),
            None,
            &Opciones::default(),
        );
        let cortado = build_opts(
            &p,
            None,
            &cam,
            Layers::default(),
            None,
            &Opciones {
                section: Some(crate::section_plane::SectionPlane::across_east([32.0, 0.0])),
                ..Opciones::default()
            },
        );
        assert!(
            cortado.tri_count < completo.tri_count,
            "corte {} vs completo {}",
            cortado.tri_count,
            completo.tri_count
        );
    }

    #[test]
    fn la_explosion_separa_las_partes_del_objeto_enfocado() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let mut cam = Camera::default();
        cam.viewport = [900.0, 600.0];
        cam.fit(&p);
        // Un plano cercano y una pieza grande: así la explosión se nota en pantalla.
        cam.distance = 9.0;
        let n = p
            .nodes
            .iter()
            .find(|n| !n.deleted && n.family == "saneamiento.pozo")
            .unwrap();
        // La cámara mira al pozo: fuera de pantalla no se dibujaría y no habría nada que mover
        // (F14-07).
        cam.target = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_rim];
        let code = n.code.clone();
        let id = n.id;
        let normal = build_opts(
            &p,
            None,
            &cam,
            Layers::default(),
            Some(&code),
            &Opciones::default(),
        );
        let explotado = build_opts(
            &p,
            None,
            &cam,
            Layers::default(),
            Some(&code),
            &Opciones {
                foco: Some(id),
                explosion: 1.0,
                ..Opciones::default()
            },
        );
        // El mismo número de triángulos, pero desplazados: la escena cambia.
        assert_eq!(normal.tri_count, explotado.tri_count);
        let a: Vec<[f32; 2]> = normal
            .prims
            .iter()
            .filter_map(|p| match p {
                Prim::Poly { pts, .. } => pts.first().copied(),
                _ => None,
            })
            .collect();
        let b: Vec<[f32; 2]> = explotado
            .prims
            .iter()
            .filter_map(|p| match p {
                Prim::Poly { pts, .. } => pts.first().copied(),
                _ => None,
            })
            .collect();
        assert_ne!(a, b, "la explosión debe mover la geometría");
    }

    /// El render (no `pieza_local`) debe dibujar familias que no son nodo hidráulico, como un
    /// hito o una tapa. Si vuelve el filtro que las ocultaba, esta prueba falla.
    /// Cobertura total: **cada** familia del registro debe producir geometría en el render.
    /// Recorre el catálogo completo y, si alguna no dibuja, falla con la lista.
    #[test]
    fn cada_familia_del_registro_dibuja() {
        let p = crate::demo_catalog::catalogo_completo().unwrap();
        let mut cam = Camera::default();
        cam.viewport = [1200.0, 900.0];
        cam.fit(&p);
        let escena = build_opts(
            &p,
            None,
            &cam,
            Layers::default(),
            None,
            &Opciones::default(),
        );
        assert!(escena.tri_count > 0, "el catálogo completo no dibujó nada");
        // El proyecto debe tener una muestra por familia (nodo o arco).
        let familias = crate::families::families().len();
        assert!(
            p.count() >= familias,
            "faltan muestras: {} objetos para {familias} familias",
            p.count()
        );
    }

    /// Cada familia, por separado, debe dibujar al menos una primitiva.
    #[test]
    fn ninguna_familia_queda_en_blanco() {
        use crate::model::{ElementId, Node, Project};
        let mut en_blanco = Vec::new();
        for f in crate::families::families() {
            let Some(ty) = f.types.first() else { continue };
            let mut p = Project::new("una", "EPSG:32717");
            let ok = p
                .add_node(Node {
                    id: ElementId::new(1, 1),
                    family: f.key.to_string(),
                    ty: ty.key.to_string(),
                    code: format!("{}-1", f.code_prefix),
                    pos: crate::geom::P2::new(0.0, 0.0),
                    z_terrain: 0.0,
                    z_rim: 0.0,
                    z_invert: -1.5,
                    attrs: Default::default(),
                    datos: Default::default(),
                    estado: crate::model::EstadoObjeto::Pendiente,
                    observaciones: Vec::new(),
                    modelo: None,
                    elemento: None,
                    deleted: false,
                    sin_dato: Vec::new(),
                })
                .is_ok();
            if !ok {
                en_blanco.push(format!("{} (no se pudo crear)", f.key));
                continue;
            }
            let mut cam = Camera::default();
            cam.viewport = [900.0, 600.0];
            cam.fit(&p);
            cam.distance = 8.0;
            let s = build_opts(
                &p,
                None,
                &cam,
                Layers::default(),
                None,
                &Opciones::default(),
            );
            if s.tri_count == 0 {
                en_blanco.push(f.key.to_string());
            }
        }
        assert!(
            en_blanco.is_empty(),
            "familias sin geometría: {en_blanco:?}"
        );
    }

    #[test]
    fn el_render_dibuja_familias_no_hidraulicas() {
        use crate::model::{ElementId, Node, Project};
        use std::collections::BTreeMap;

        let mut p = Project::new("filtro", "EPSG:32717");
        for (familia, ty) in [
            ("comun.hito", "bm"),
            ("comun.tapa", "ciega_circular"),
            ("comun.escalera", "peldano"),
        ] {
            p.add_node(Node {
                id: ElementId::new(0, 0),
                family: familia.into(),
                ty: ty.into(),
                code: String::new(),
                pos: crate::geom::P2::new(0.0, 0.0),
                z_terrain: 0.0,
                z_rim: 0.0,
                z_invert: -1.0,
                attrs: BTreeMap::new(),
                datos: BTreeMap::new(),
                estado: crate::model::EstadoObjeto::Pendiente,
                observaciones: Vec::new(),
                modelo: None,
                elemento: None,
                deleted: false,
                sin_dato: Vec::new(),
            })
            .expect("nodo");
        }
        let mut cam = Camera::default();
        cam.viewport = [900.0, 600.0];
        cam.fit(&p);
        cam.distance = 12.0;
        let s = build_opts(
            &p,
            None,
            &cam,
            Layers::default(),
            None,
            &Opciones::default(),
        );
        assert!(
            s.tri_count > 0,
            "el render no dibujó las familias no hidráulicas"
        );
    }

    /// Con la cámara cerca debe haber al menos una etiqueta; si dejan de generarse, esto falla.
    #[test]
    fn las_etiquetas_aparecen_al_acercarse() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let mut cam = Camera::default();
        cam.viewport = [900.0, 600.0];
        cam.fit(&p);
        cam.distance = 12.0;
        cam.target = [10.0, 36.0, 2500.0];
        let s = build_opts(
            &p,
            None,
            &cam,
            Layers::default(),
            None,
            &Opciones::default(),
        );
        assert!(!s.etiquetas.is_empty(), "no se generó ninguna etiqueta");
        for e in &s.etiquetas {
            assert!(!e.texto.is_empty());
        }
    }

    /// El pase 3D pide solo las etiquetas (F14-02): deben ser las mismas que las de la escena
    /// completa, en el mismo orden y sitio, con y sin selección y al apagar una capa.
    #[test]
    fn las_etiquetas_sueltas_son_las_de_la_escena() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let cam = Camera {
            viewport: [900.0, 600.0],
            distance: 12.0,
            target: [10.0, 36.0, 2500.0],
            ..Default::default()
        };
        let lejos = p
            .nodes
            .iter()
            .rev()
            .find(|n| !n.deleted)
            .map(|n| n.code.clone());
        let sin_agua = Layers {
            agua: false,
            ..Layers::default()
        };
        let mut casos = 0;
        for capas in [Layers::default(), sin_agua] {
            for sel in [None, lejos.as_deref()] {
                let escena = build_opts(&p, None, &cam, capas, sel, &Opciones::default());
                let sueltas = etiquetas(&p, &cam, capas, sel);
                let clave = |v: &[Etiqueta]| -> Vec<(String, [i32; 2], bool)> {
                    v.iter()
                        .map(|e| {
                            let pos = [(e.pos[0] * 10.0) as i32, (e.pos[1] * 10.0) as i32];
                            (e.texto.clone(), pos, e.seleccion)
                        })
                        .collect()
                };
                assert_eq!(clave(&sueltas), clave(&escena.etiquetas));
                casos += escena.etiquetas.len();
            }
        }
        assert!(casos > 0, "la prueba debe comparar etiquetas reales");
    }

    /// F18-01: the review filter takes out of the painter's scene, its labels and its distant
    /// lines every object it does not admit; with it off, nothing changes.
    #[test]
    fn the_review_filter_hides_what_it_leaves_out() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        let observed = p.nodes.iter().position(|n| !n.deleted).unwrap();
        p.nodes[observed].estado = EstadoObjeto::Observado;
        let code = p.nodes[observed].code.clone();
        let mut cam = Camera {
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        cam.fit(&p);
        let only_observed = Layers {
            terreno: false,
            filter: ReviewFilter {
                state: Some(EstadoObjeto::Observado),
                family: None,
            },
            ..Layers::default()
        };
        let all = Layers {
            filter: ReviewFilter::default(),
            ..only_observed
        };
        let whole = build_opts(&p, None, &cam, all, None, &Opciones::default());
        let filtered = build_opts(&p, None, &cam, only_observed, None, &Opciones::default());
        assert!(filtered.prims.len() < whole.prims.len());
        let named = |e: &Etiqueta| e.texto.starts_with(&format!("{code} "));
        assert!(
            !filtered.etiquetas.is_empty(),
            "what the filter leaves is named (F18-21b)"
        );
        assert!(filtered.etiquetas.iter().all(named));
        assert!(distant_link_lines(&p, &cam, only_observed, None).is_empty());
        assert!(!distant_link_lines(&p, &cam, all, None).is_empty());
        let family_only = ReviewFilter {
            state: None,
            family: Some(Family::Manhole),
        };
        assert!(family_only.admits(Family::Manhole.key(), EstadoObjeto::Aprobado));
        assert!(!family_only.admits(Family::Valve.key(), EstadoObjeto::Aprobado));
        assert!(!ReviewFilter::default().is_active());
    }

    fn diamond_half_width(prim: &Prim) -> f32 {
        match prim {
            Prim::Poly { pts, .. } => {
                let xs = pts.iter().map(|q| q[0]);
                (xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min)) * 0.5
            }
            Prim::Line { .. } => 0.0,
        }
    }

    fn green_strokes(prims: &[Prim]) -> Vec<([f32; 2], [f32; 2])> {
        prims
            .iter()
            .filter_map(|q| match q {
                Prim::Line { a, b, color, .. }
                    if color[..3] == SELECTION_GREEN[..] && color[3] == 1.0 =>
                {
                    Some((*a, *b))
                }
                _ => None,
            })
            .collect()
    }

    /// RD-I7f: a selected fitting is framed apart from the pipes it joins, over the 3D pass and
    /// in the painter: green corner brackets around where its piece is on the canvas. Nothing
    /// is framed without a selection.
    #[test]
    fn the_selected_fitting_is_framed_apart_from_its_pipes() {
        let p = crate::demo_cadena::cadena().unwrap();
        let elbow = p
            .nodes
            .iter()
            .find(|n| !n.deleted && Family::Fitting.is(&n.family) && n.ty == "codo")
            .unwrap();
        let cam = Camera {
            target: [
                elbow.pos.x - p.origin.x,
                elbow.pos.y - p.origin.y,
                elbow.z_invert,
            ],
            distance: 4.0,
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        let layers = Layers {
            terreno: false,
            ..Layers::default()
        };
        let over_3d = filtered_node_marks(&p, &cam, layers, Some(&elbow.code));
        let strokes = green_strokes(&over_3d);
        assert_eq!(strokes.len(), 8, "two strokes per corner: {over_3d:?}");
        let (lo, hi) = projected_bounds(strokes.iter().flat_map(|(a, b)| [*a, *b])).unwrap();
        // The elbow's piece sits on the axis of its pipes, above the declared invert.
        let parts = pieza_partes(elbow, crate::piece_inputs::connected_pipes(&p, elbow), 1);
        let heights: Vec<f32> = parts
            .iter()
            .flat_map(|part| part.mesh.tris.iter())
            .flat_map(|t| t.p.map(|v| v[2]))
            .collect();
        let mid = (heights.iter().copied().fold(f32::MAX, f32::min)
            + heights.iter().copied().fold(f32::MIN, f32::max))
            * 0.5;
        let (centre, _) = cam
            .proyector()
            .proyectar([
                elbow.pos.x - p.origin.x,
                elbow.pos.y - p.origin.y,
                elbow.z_invert + mid as f64,
            ])
            .unwrap();
        assert!(
            lo[0] < centre[0] && hi[0] > centre[0] && lo[1] < centre[1] && hi[1] > centre[1],
            "the frame holds the elbow at {centre:?}: {lo:?}..{hi:?}"
        );
        assert!(
            hi[0] - lo[0] < 600.0,
            "the frame hugs the piece, not the view"
        );
        assert!(green_strokes(&filtered_node_marks(&p, &cam, layers, None)).is_empty());
        let painter = build_opts(
            &p,
            None,
            &cam,
            layers,
            Some(&elbow.code),
            &Opciones::default(),
        );
        assert_eq!(green_strokes(&painter.prims).len(), 8);
        assert!(
            matches!(painter.prims.last(), Some(Prim::Line { color, .. }) if color[..3] == SELECTION_GREEN[..]),
            "the frame is drawn last, over everything"
        );
    }

    /// F18-21d: from afar, what a review filter leaves is a diamond of [`FILTERED_NODE_PX`] in
    /// its tint, in the painter and over the 3D pass, not a speck; without a filter, no marks.
    #[test]
    fn what_a_filter_leaves_far_away_is_a_legible_mark() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        let observed = p.nodes.iter().position(|n| !n.deleted).unwrap();
        p.nodes[observed].estado = EstadoObjeto::Observado;
        let mut cam = Camera {
            viewport: [900.0, 600.0],
            ..Default::default()
        };
        cam.fit(&p);
        cam.distance *= 40.0;
        let only_observed = Layers {
            terreno: false,
            filter: ReviewFilter {
                state: Some(EstadoObjeto::Observado),
                family: None,
            },
            ..Layers::default()
        };
        let all = Layers {
            filter: ReviewFilter::default(),
            ..only_observed
        };
        let marks = filtered_node_marks(&p, &cam, only_observed, None);
        assert_eq!(marks.len(), 2, "a rim and a fill for the one observed node");
        assert_eq!(diamond_half_width(&marks[1]), FILTERED_NODE_PX);
        assert!(diamond_half_width(&marks[0]) > FILTERED_NODE_PX);
        assert!(matches!(&marks[1], Prim::Poly { fill, .. } if fill[0] > 0.9 && fill[1] < 0.5));
        assert!(filtered_node_marks(&p, &cam, all, None).is_empty());
        let painter = build_opts(&p, None, &cam, only_observed, None, &Opciones::default());
        let widest = painter
            .prims
            .iter()
            .map(diamond_half_width)
            .fold(0.0, f32::max);
        assert_eq!(widest, FILTERED_NODE_PX);
        let unfiltered = build_opts(&p, None, &cam, all, None, &Opciones::default());
        assert!(
            unfiltered
                .prims
                .iter()
                .all(|q| diamond_half_width(q) < FILTERED_NODE_PX)
        );
    }

    /// El corte debe seccionar también las tuberías. Se aísla la red (sin piezas de nodo) y se
    /// cuentan las aristas de corte (amarillas): sin corte no debe haber ninguna.
    #[test]
    fn el_corte_secciona_las_tuberias() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let mut cam = Camera::default();
        cam.viewport = [900.0, 600.0];
        cam.fit(&p);
        // De cerca: a lo lejos las tuberías se dibujan como líneas y no se pueden seccionar.
        cam.distance = 18.0;
        cam.target = [30.0, 36.0, 2501.0];
        cam.elevation = 20.0;
        let solo_red = Layers {
            terreno: false,
            alcantarillado: true,
            comunes: true,
            agua: true,
            nodos: false,
            edificios: false,
            filter: Default::default(),
        };

        let contar_cortes = |s: &Scene| -> usize {
            s.prims
                .iter()
                .filter(|p| match p {
                    Prim::Line { color, .. } => {
                        (color[0] - 0.98).abs() < 0.02 && (color[1] - 0.86).abs() < 0.02
                    }
                    _ => false,
                })
                .count()
        };

        let sin = build_opts(&p, None, &cam, solo_red, None, &Opciones::default());
        let con = build_opts(
            &p,
            None,
            &cam,
            solo_red,
            None,
            &Opciones {
                section: Some(crate::section_plane::SectionPlane::across_east([30.0, 0.0])),
                ..Opciones::default()
            },
        );
        assert_eq!(
            contar_cortes(&sin),
            0,
            "sin corte no debe haber aristas de corte"
        );
        assert!(
            contar_cortes(&con) > 0,
            "el corte no seccionó ninguna tubería"
        );
    }

    /// A section cuts the terrain too and leaves its ground line, so a buried collector reads
    /// under the ground it lies in (F18-04); without a section there is no ground line.
    #[test]
    fn the_section_cuts_the_terrain_and_draws_the_ground_line() {
        let p = crate::demo::project().unwrap();
        let t = p.terrain.as_ref().expect("the demo has terrain");
        let cam = demo_cam();
        let ground_lines = |s: &Scene| {
            s.prims
                .iter()
                .filter(|p| matches!(p, Prim::Line { color, .. } if *color == GROUND_CUT_COLOUR))
                .count()
        };
        let only_ground = Layers {
            terreno: true,
            alcantarillado: false,
            comunes: false,
            agua: false,
            nodos: false,
            edificios: false,
            filter: Default::default(),
        };
        let whole = build_opts(&p, Some(t), &cam, only_ground, None, &Opciones::default());
        let section = crate::section_plane::SectionPlane::new([cam.target[0], cam.target[1]], 30.0);
        let cut = build_opts(
            &p,
            Some(t),
            &cam,
            only_ground,
            None,
            &Opciones {
                section: Some(section),
                ..Opciones::default()
            },
        );
        assert_eq!(ground_lines(&whole), 0);
        assert!(ground_lines(&cut) > 0, "the section left no ground line");
        assert!(
            cut.tri_count < whole.tri_count,
            "half of the ground is gone"
        );
    }

    /// La matriz del pase 3D y `project()` deben llevar un mismo punto al mismo píxel del lienzo.
    /// Si divergen, el modelo 3D se dibuja desplazado o estirado respecto al pintor.
    /// Con una caja de terreno menor de 1 m, el margen de 0,5 m dejaba `min > max` y `clamp`
    /// paniqueaba (R-10).
    #[test]
    fn el_recorte_a_la_caja_no_panica_con_una_caja_minuscula() {
        use crate::geom::P2;
        let caja = (0.0, 0.4, 0.0, 0.4);
        for q in [
            P2::new(0.0, 0.0),
            P2::new(0.4, 0.4),
            P2::new(-5.0, 9.0),
            P2::new(f64::MAX, f64::MIN),
        ] {
            let r = super::recortar_a_bbox(q, caja);
            assert!(r.x.is_finite() && r.y.is_finite(), "{q:?} -> {r:?}");
            assert!(r.x >= 0.0 && r.x <= 0.4, "{q:?} -> {r:?}");
            assert!(r.y >= 0.0 && r.y <= 0.4, "{q:?} -> {r:?}");
        }
        // Caja normal: el punto se recorta al interior con el margen.
        let normal = (0.0, 100.0, 0.0, 50.0);
        let r = super::recortar_a_bbox(P2::new(-10.0, 80.0), normal);
        assert!(
            (r.x - 0.5).abs() < 1e-9 && (r.y - 49.5).abs() < 1e-9,
            "{r:?}"
        );
    }

    /// La vista de planta debe mirar desde el sur: norte arriba, este a la derecha.
    #[test]
    fn la_planta_pone_el_norte_arriba() {
        let mut cam = Camera::default();
        cam.viewport = [742.0, 714.0];
        cam.target = [0.0, 0.0, 0.0];
        cam.azimuth = -90.0;
        cam.elevation = 88.0;
        cam.distance = 100.0;
        let centro = cam.project([0.0, 0.0, 0.0]).expect("centro visible");
        let norte = cam.project([0.0, 20.0, 0.0]).expect("norte visible");
        let este = cam.project([20.0, 0.0, 0.0]).expect("este visible");
        assert!(
            norte[1] < centro[1] - 5.0,
            "el norte debe quedar arriba: {:?} vs {:?}",
            norte,
            centro
        );
        assert!(
            este[0] > centro[0] + 5.0,
            "el este debe quedar a la derecha: {:?} vs {:?}",
            este,
            centro
        );
    }

    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn la_matriz_3d_coincide_con_la_proyeccion_2d() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let mut cam = Camera::default();
        cam.viewport = [742.0, 714.0];
        cam.fit(&p);
        cam.azimuth = -58.0;
        cam.elevation = 34.0;
        let (w, h) = (cam.viewport[0], cam.viewport[1]);
        let m = cam.matriz(w / h, 1.0);

        let puntos = [
            [0.0, 0.0, 2500.0],
            [60.0, 24.0, 2502.0],
            [-40.0, 30.0, 2510.0],
            [110.0, 45.0, 2505.0],
        ];
        for q in puntos {
            let esperado = cam.project(q).expect("delante de la cámara");
            // NDC a partir de la matriz (columna mayor).
            let x = m[0] * q[0] as f32 + m[4] * q[1] as f32 + m[8] * q[2] as f32 + m[12];
            let y = m[1] * q[0] as f32 + m[5] * q[1] as f32 + m[9] * q[2] as f32 + m[13];
            let wc = m[3] * q[0] as f32 + m[7] * q[1] as f32 + m[11] * q[2] as f32 + m[15];
            let (ndc_x, ndc_y) = (x / wc, y / wc);
            let pantalla = [(ndc_x + 1.0) * 0.5 * w, (1.0 - ndc_y) * 0.5 * h];
            assert!(
                (pantalla[0] - esperado[0]).abs() < 1.0 && (pantalla[1] - esperado[1]).abs() < 1.0,
                "punto {q:?}: matriz {:?} vs proyecto {:?}",
                pantalla,
                esperado
            );
        }
    }

    /// Con muchos objetos juntos, las etiquetas se reparten y no se pisan (F10-03).
    #[test]
    fn las_etiquetas_no_se_solapan() {
        let p = crate::demo_city::ciudad().unwrap();
        let mut cam = Camera::default();
        cam.viewport = [900.0, 600.0];
        cam.fit(&p);
        cam.distance = 120.0;
        let s = build_opts(
            &p,
            p.terrain.as_ref(),
            &cam,
            Layers::default(),
            None,
            &Opciones::default(),
        );
        assert!(
            s.etiquetas.len() >= 4,
            "hay etiquetas: {}",
            s.etiquetas.len()
        );
        // The box the window draws each label in (F18-21e), not one centred on the object.
        let caja = |e: &Etiqueta| e.drawn_box(cam.viewport[0]);
        for i in 0..s.etiquetas.len() {
            for j in (i + 1)..s.etiquetas.len() {
                let (a, b) = (caja(&s.etiquetas[i]), caja(&s.etiquetas[j]));
                // Se permite un roce mínimo de 2 px, como en el criterio de aceptación.
                let solapa = a[0] < b[2] - 2.0
                    && a[2] > b[0] + 2.0
                    && a[1] < b[3] - 2.0
                    && a[3] > b[1] + 2.0;
                assert!(
                    !solapa,
                    "se pisan «{}» y «{}»: {:?} vs {:?}",
                    s.etiquetas[i].texto, s.etiquetas[j].texto, a, b
                );
            }
        }
    }

    fn label_at(texto: &str, pos: [f32; 2], depth: f32) -> Etiqueta {
        Etiqueta {
            pos,
            texto: texto.to_string(),
            seleccion: false,
            depth,
        }
    }

    /// F18-21e: two labels whose centred boxes miss each other overlap as drawn, right of their
    /// objects; they are spread with the drawn box.
    #[test]
    fn labels_are_spread_with_the_box_they_are_drawn_in() {
        let long = label_at("JD-01 · junta desmontaje", [100.0, 200.0], 1.0);
        let half = long.width_px() * 0.5;
        let short = label_at("AB-01 · x", [100.0 + half + 50.0, 200.0], 2.0);
        let placed = acomodar_etiquetas(vec![long, short], 2000.0, &mut Vec::new());
        assert_eq!(placed.len(), 2);
        let (a, b) = (placed[0].drawn_box(2000.0), placed[1].drawn_box(2000.0));
        assert!(!boxes_overlap(a, b), "{a:?} over {b:?}");
    }

    /// F18-21e: a label does not cover another named object's diamond; it takes another lane.
    #[test]
    fn a_label_keeps_clear_of_the_other_named_objects() {
        let near = label_at("PZ-301 · inspeccion", [100.0, 100.0], 1.0);
        // PZ-302 sits right of PZ-301, where PZ-301's label starts.
        let other = label_at("PZ-302 · inspeccion", [135.0, 88.0], 2.0);
        let mark = object_mark_box(&other);
        let placed = acomodar_etiquetas(vec![near, other], 2000.0, &mut Vec::new());
        let pz301 = placed
            .iter()
            .find(|e| e.texto.starts_with("PZ-301"))
            .expect("PZ-301 is named");
        let drawn = pz301.drawn_box(2000.0);
        assert!(
            !boxes_overlap(drawn, mark),
            "PZ-301's label covers PZ-302: {drawn:?} vs {mark:?}"
        );
    }

    /// F18-21e: by the right edge a label is drawn left of its object, and spread there.
    #[test]
    fn a_label_by_the_right_edge_is_spread_on_the_left() {
        let edge = label_at("TQ-001 · apoyado", [590.0, 100.0], 1.0);
        let drawn = edge.drawn_box(600.0);
        assert!(drawn[2] < 590.0, "{drawn:?}");
        let left_of_it = label_at("PZ-1 · x", [590.0 - edge.width_px() * 0.6, 100.0], 2.0);
        let placed = acomodar_etiquetas(vec![edge, left_of_it], 600.0, &mut Vec::new());
        assert_eq!(placed.len(), 2);
        let (a, b) = (placed[0].drawn_box(600.0), placed[1].drawn_box(600.0));
        assert!(!boxes_overlap(a, b), "{a:?} over {b:?}");
    }

    #[test]
    fn el_terreno_queda_ordenado_de_lejos_a_cerca() {
        let p = crate::demo::project().unwrap();
        let c = demo_cam();
        let s = build(&p, &c, Layers::default(), None);
        // El terreno abre la escena y esta ordenado por profundidad; la red se pinta despues.
        let terreno = p.terrain.as_ref().map(|t| t.tris.len()).unwrap_or(0);
        assert!(terreno > 0);
        let depths: Vec<f32> = s
            .prims
            .iter()
            .take(terreno)
            .map(|x| match x {
                Prim::Poly { depth, .. } => *depth,
                Prim::Line { depth, .. } => *depth,
            })
            .collect();
        assert!(depths.len() >= terreno);
        assert!(depths.windows(2).all(|w| w[0] >= w[1] - 1e-3));
        // Si la profundidad fuera constante (mutación que la suite no detectaba) esta resta da 0.
        let (lejos, cerca) = (depths[0], *depths.last().unwrap());
        assert!(
            lejos - cerca > 1.0,
            "el terreno debe abarcar profundidad real: {lejos} -> {cerca}"
        );
        // Y el orden tiene que depender de la cámara: mirando desde el otro lado cambia.
        let mut al_revés = c;
        al_revés.azimuth += 180.0;
        let otro = build(&p, &al_revés, Layers::default(), None);
        let primer_vertice = |escena: &Scene| -> Option<[f32; 2]> {
            escena.prims.first().and_then(|x| match x {
                Prim::Poly { pts, .. } => pts.first().copied(),
                Prim::Line { .. } => None,
            })
        };
        assert_ne!(
            primer_vertice(&s),
            primer_vertice(&otro),
            "el orden del terreno no depende de la cámara"
        );
    }

    fn profundidad(p: &Prim) -> f32 {
        match p {
            Prim::Poly { depth, .. } | Prim::Line { depth, .. } => *depth,
        }
    }

    /// ¿Toca la primitiva el viewport (con 2 pt de margen)? Cuenta propia, sin `Pantalla`: si
    /// el recorte se equivoca de rectángulo, esta prueba no se equivoca con él.
    fn se_ve(viewport: [f32; 2], p: &Prim) -> bool {
        let (mut min, mut max) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        let mut caja = |q: [f32; 2], m: f32| {
            min = [min[0].min(q[0] - m), min[1].min(q[1] - m)];
            max = [max[0].max(q[0] + m), max[1].max(q[1] + m)];
        };
        match p {
            Prim::Poly { pts, .. } => pts.iter().for_each(|q| caja(*q, 0.0)),
            Prim::Line { a, b, w, .. } => {
                caja(*a, w * 0.5);
                caja(*b, w * 0.5);
            }
        }
        max[0] >= -2.0
            && min[0] <= viewport[0] + 2.0
            && max[1] >= -2.0
            && min[1] <= viewport[1] + 2.0
    }

    /// Cámara cerca de un pozo de la demo: piezas con malla y casi toda la red fuera.
    fn de_cerca(p: &Project) -> Camera {
        let mut c = demo_cam();
        let n = p
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo")
            .unwrap();
        c.target = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_rim];
        c.distance = 25.0;
        c.azimuth = 35.0;
        c
    }

    /// F14-07: el recorte por pantalla solo quita lo que no se ve. La escena recortada es la
    /// completa sin las primitivas que caen enteras fuera del viewport, en el mismo orden.
    #[test]
    fn el_recorte_solo_quita_lo_que_no_se_ve() {
        let mut casos = 0;
        for p in [
            crate::demo::project().unwrap(),
            crate::demo_city::ciudad().unwrap(),
        ] {
            let cerca = de_cerca(&p);
            let mut con_corte = cerca.clone();
            con_corte.distance = 12.0;
            let xc = con_corte.target[0];
            for (cam, opts) in [
                (demo_cam(), Opciones::default()),
                (cerca, Opciones::default()),
                (
                    con_corte,
                    Opciones {
                        section: Some(crate::section_plane::SectionPlane::across_east([xc, 0.0])),
                        ..Opciones::default()
                    },
                ),
            ] {
                let t = p.terrain.as_ref();
                let sin_modelos = ModelPieces::new();
                let todo = construir(
                    &p,
                    t,
                    &cam,
                    Layers::default(),
                    None,
                    &opts,
                    false,
                    &sin_modelos,
                    &Default::default(),
                );
                let recortada = construir(
                    &p,
                    t,
                    &cam,
                    Layers::default(),
                    None,
                    &opts,
                    true,
                    &sin_modelos,
                    &Default::default(),
                );
                // Sin recorte solo se descarta lo que queda entero detrás de la cámara.
                assert!(recortada.descartadas >= todo.descartadas);
                let mut i = 0;
                for prim in &todo.prims {
                    if recortada.prims.get(i) == Some(prim) {
                        i += 1;
                    } else {
                        assert!(
                            !se_ve(cam.viewport, prim),
                            "el recorte quitó algo visible: {prim:?}"
                        );
                    }
                }
                assert_eq!(
                    i,
                    recortada.prims.len(),
                    "la escena recortada no es una sub-lista"
                );
                casos += (recortada.descartadas > todo.descartadas) as usize;
            }
        }
        assert!(casos >= 2, "de cerca el recorte debe descartar algo");
    }

    /// F14-04: el orden por claves enteras es el mismo que el ordenamiento estable por
    /// profundidad de antes, con empates, negativos y ceros con signo.
    #[test]
    fn el_orden_del_pintor_es_el_estable_de_antes() {
        let mut lista: Vec<Prim> = (0..500u32)
            .map(|i| {
                let d = match i % 7 {
                    0 => 0.0,
                    1 => -0.0,
                    2 => -((i % 13) as f32) * 0.5,
                    _ => ((i * 7919) % 101) as f32 * 0.25,
                };
                Prim::Line {
                    a: [i as f32, 0.0],
                    b: [0.0, 0.0],
                    w: 1.0,
                    color: [0.0; 4],
                    depth: d,
                }
            })
            .collect();
        let mut antes = lista.clone();
        antes.sort_by(|a, b| {
            profundidad(b)
                .partial_cmp(&profundidad(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        sort_far_first(&mut lista);
        assert_eq!(lista, antes);
    }

    /// F14-04: los bloques entre hilos devuelven los resultados en el orden de la lista.
    #[test]
    fn los_bloques_conservan_el_orden() {
        let items: Vec<u32> = (0..(OBJETOS_POR_HILO as u32 * 6 + 17)).collect();
        let bloques = en_bloques(&items, |b| b.to_vec());
        if std::thread::available_parallelism().map_or(1, |n| n.get()) > 1 {
            assert!(bloques.len() > 1, "con muchos objetos se reparten");
        }
        assert_eq!(bloques.concat(), items);
        assert_eq!(en_bloques(&items[..10], |b| b.len()), vec![10]);
    }

    /// F14-07: la esfera previa de un pozo (sin teselarlo) envuelve su malla, con explosión
    /// y exageración vertical, para todos los subtipos de pozo y de bombeo.
    #[test]
    fn la_esfera_previa_del_pozo_envuelve_su_malla() {
        let base = crate::demo::project().unwrap();
        let pozo = base
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo")
            .unwrap()
            .clone();
        let o = base.origin;
        let mut probados = 0;
        for familia in ["saneamiento.pozo", "saneamiento.bombeo"] {
            for ty in &family(familia).unwrap().types {
                for (diametro, k, dz) in [(1.2, 1.0, 0.0), (1.8, 2.6, 1.5), (0.6, 2.0, 0.0)] {
                    let mut n = pozo.clone();
                    n.family = familia.to_string();
                    n.ty = ty.key.to_string();
                    n.attrs.insert(
                        "diametro_interior".into(),
                        crate::families::Value::Num(diametro),
                    );
                    let zr = n.z_invert + 1.0;
                    let to_local = |q: P3| [q.x - o.x, q.y - o.y, (q.z - zr) * k + zr];
                    let (centro, radio) = esfera_previa(&n, dz, &to_local, k).unwrap();
                    for parte in pieza_partes(&n, Default::default(), 2) {
                        for v in parte.mesh.tris.iter().flat_map(|t| t.p) {
                            for sube in [0.0, dz] {
                                let q = to_local(P3::new(
                                    n.pos.x + v[0] as f64,
                                    n.pos.y + v[1] as f64,
                                    n.z_invert + v[2] as f64 + sube,
                                ));
                                let d = ((q[0] - centro[0]).powi(2)
                                    + (q[1] - centro[1]).powi(2)
                                    + (q[2] - centro[2]).powi(2))
                                .sqrt();
                                assert!(
                                    d <= radio + 1e-6,
                                    "{familia}/{} D={diametro}: vértice a {d:.3} m, radio {radio:.3}",
                                    ty.key
                                );
                            }
                        }
                    }
                    probados += 1;
                }
            }
        }
        assert!(probados >= 6);
    }

    /// Paridad CLI–app (ticket 08): the layers count the live objects of the chain, each under
    /// its family's category, and a deleted object leaves its layer.
    #[test]
    fn the_layers_count_only_the_live_objects() {
        let mut p = crate::demo_cadena::cadena().unwrap();
        let counts = NetworkLayer::counts(&p);
        assert_eq!(counts.iter().sum::<usize>(), p.count());
        assert!(counts.iter().all(|c| *c > 0), "{counts:?}");
        let pipe = p
            .links
            .iter()
            .position(|l| l.family == "agua.tuberia")
            .unwrap();
        p.links[pipe].deleted = true;
        let manhole = p
            .nodes
            .iter()
            .position(|n| n.family == "saneamiento.pozo")
            .unwrap();
        p.nodes[manhole].deleted = true;
        let water = NetworkLayer::Water as usize;
        let sewer = NetworkLayer::Sewer as usize;
        let after = NetworkLayer::counts(&p);
        assert_eq!(after[water], counts[water] - 1);
        assert_eq!(after[sewer], counts[sewer] - 1);
        assert_eq!(
            after[NetworkLayer::Shared as usize],
            counts[NetworkLayer::Shared as usize]
        );
    }
}
