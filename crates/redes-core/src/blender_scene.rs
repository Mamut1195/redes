//! The project as a Blender scene (F19-01, D75): the core writes what the scene holds as JSON
//! text and `tools/blender/build_scene.py` turns it into a `.blend` with Blender without a window.
//!
//! Nothing is computed or filled in here: every object carries the attributes and data it
//! declares with their source, the baked pieces go where the viewer puts them
//! ([`model_placement`], the laid pipe segments of [`crate::pipe_layout`]) and an object without
//! a baked piece is drawn with its parametric fallback, saying why. Coordinates are local: the
//! origin is subtracted in `f64` (docs/15) and kept as a property of the scene. The Blender scene
//! subtracts a height origin too, the whole metre under the network, so it sits near Z = 0 where
//! Blender's view and clipping work (F19-01c, D95); the `redes_*` properties keep the true heights
//! and the scene says so where the user looks. The IFC's scene keeps absolute heights (D77).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use serde::Serialize;

use crate::bake::{model_placement, piece_anchors};
use crate::base::catalogue::Network;
use crate::biblioteca::{Biblioteca, Entrada};
use crate::error::RedesError;
use crate::export::{ExportScope, PlanSymbol};
use crate::geom::P3;
use crate::mallas::CachePiezas;
use crate::model::{Link, Node, Project};
use crate::object_sheet::{
    SheetRow, imported_data, link_attributes, link_fields, link_lengths, node_attributes,
    provenance_rows,
};
use crate::pipe_layout::{
    BARREL_PART, LaidPiece, NodeAnchors, PieceKind, PipePieces, PipeSegment, drawn_axis_local,
};
use crate::redes_err;
use crate::storage::Storage;

mod local_view;
use local_view::Viewport;
pub use local_view::{LOCAL_HEIGHTS_WARNING, LocalCoordinates};

/// Schema of the scene text `build_scene.py` reads.
pub const BLENDER_SCENE_SCHEMA: &str = "redes.escena_blender/1";
/// The recipe that builds the `.blend`, next to the piece recipes in `tools/blender/`.
pub const SCENE_SCRIPT: &str = "build_scene.py";
/// Its contract. Not a `.receta.json`: every one of those in `tools/blender/` is a piece recipe
/// that `hornear --catalogo`, the package and the piece table read (D75).
pub const SCENE_CONTRACT: &str = "build_scene.escena.json";
/// Material of an object that declares none: no material is assumed.
pub const NO_MATERIAL: &str = "sin_material";
/// Collection of an object whose family belongs to no network, or to both (D67).
pub const COMMON_NETWORK: &str = "comun";

const NO_MODEL: &str = "sin pieza horneada asignada: se dibuja la pieza paramétrica (D14)";
const FALLBACK_DRAWING: &str = "respaldo paramétrico";
const PIPE_LOD: u8 = 2;
const PIECE_LOD: u8 = 2;
/// The render the scene opens with: modest, so it renders without touching anything.
const RENDER_SIZE: [u32; 2] = [1280, 720];
const RENDER_ENGINE: &str = "eevee";
const TERRAIN_COLOUR: [f64; 3] = [0.30, 0.40, 0.22];
/// The terrain lets the buried network show through in the render, as the viewer draws it.
const TERRAIN_OPACITY: f64 = 0.8;
/// Colour management of the render: `Standard` keeps the declared material colours.
const RENDER_VIEW: &str = "Standard";
const WORLD_COLOUR: [f64; 3] = [0.30, 0.34, 0.40];
/// Where the iso and focus cameras look from: south-west and above, as the viewer's iso view.
const ISO_DIRECTION: [f64; 3] = [-0.55, -0.75, 0.62];
const SUN_ROTATION_DEG: [f64; 3] = [50.0, 0.0, 135.0];
const SUN_ENERGY: f64 = 2.5;
const ISO_LENS_MM: f64 = 35.0;
const FOCUS_LENS_MM: f64 = 50.0;
/// Blender's default sensor, fitted to the width of the render: the scene says it so the framing
/// the core computes is the one Blender renders.
const SENSOR_WIDTH_MM: f64 = 36.0;
/// A focus camera never comes closer than this, so a small fitting still shows its pipes.
const FOCUS_MIN_DISTANCE_M: f64 = 6.0;
const FOCUS_SIZE_FALLBACK_M: f64 = 2.5;
const FOCUS_DISTANCE_PER_SIZE: f64 = 3.5;
const FRAME_MARGIN: f64 = 1.15;
const MIN_EXTENT_M: f64 = 10.0;
/// The terrain is cut to the network's box plus this share of its extent (D76): the render looks
/// at the network, not at the whole survey.
const TERRAIN_MARGIN_SHARE: f64 = 0.25;
const TERRAIN_MARGIN_MIN_M: f64 = 50.0;
/// Review lines along each link (D76): this many pixels wide in every camera, emissive, coloured
/// by network. Presentation only: the pipes keep their true geometry.
const REVIEW_LINES: &str = "ejes de revisión";
const REVIEW_LINE_PIXELS: f64 = 4.0;
const REVIEW_LINE_EMISSION: f64 = 1.5;
const WATER_LINE_COLOUR: [f64; 3] = [0.05, 0.45, 1.0];
const SEWER_LINE_COLOUR: [f64; 3] = [1.0, 0.40, 0.05];
const COMMON_LINE_COLOUR: [f64; 3] = [0.9, 0.9, 0.9];
const REVIEW_LINE_NOTE: &str = "solo para el render (D76): el eje dibujado del tramo con un grosor \
     de pantalla fijo por cámara; la geometría verdadera es la del tramo";
const WORKS_CAMERA_PREFIX: &str = "obra · ";

/// What the scene is built from, besides the project.
#[derive(Clone, Copy, Default)]
pub struct BlenderSceneRequest<'a> {
    /// The project's library manifest and the folder its files are relative to.
    pub library: Option<(&'a Biblioteca, &'a Path)>,
    /// Code of the object the «foco» camera looks at; `None`: the first node drawn by a baked
    /// piece, else the first node.
    pub focus: Option<&'a str>,
}

/// The scene text and what it holds.
pub struct BlenderScene {
    pub text: String,
    pub summary: SceneSummary,
    /// The local coordinates of the Blender scene (D95); `None` for the IFC's, which keeps its
    /// absolute heights.
    pub local: Option<LocalCoordinates>,
}

/// How many objects the scene holds and how each one is drawn.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SceneSummary {
    pub objetos: usize,
    pub horneados: usize,
    pub respaldo: usize,
    pub segmentos_tendidos: usize,
    pub piezas_distintas: usize,
    pub triangulos_terreno: usize,
    pub foco: Option<String>,
}

#[derive(Serialize)]
struct SceneDoc {
    schema: &'static str,
    propiedades: BTreeMap<String, String>,
    origen: [f64; 2],
    materiales: BTreeSet<String>,
    colecciones: Collections,
    piezas: BTreeMap<String, Template>,
    terreno: Option<TerrainMesh>,
    objetos: Vec<SceneObject>,
    revision: ReviewLines,
    camaras: Vec<SceneCamera>,
    luz: Light,
    mundo: [f64; 3],
    render: Render,
    #[serde(skip_serializing_if = "Option::is_none")]
    coordenadas_locales: Option<LocalCoordinates>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vista: Option<Viewport>,
}

#[derive(Default, Serialize)]
struct Collections {
    red: BTreeSet<String>,
    familia: BTreeSet<String>,
    estado: BTreeSet<String>,
}

/// A `.glb` of the library the script imports once and copies for every object that uses it.
#[derive(Serialize)]
struct Template {
    glb: String,
    /// The part of a pipe segment drawn alone at the cut end of a link.
    parte_cuerpo: &'static str,
}

#[derive(Serialize)]
struct TerrainMesh {
    nombre: String,
    color: [f64; 3],
    opacidad: f64,
    vertices: Vec<f64>,
    triangulos: Vec<u32>,
    propiedades: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct SceneObject {
    nombre: String,
    red: String,
    familia: String,
    estado: &'static str,
    material: String,
    ubicacion: [f64; 3],
    giro_deg: f64,
    dibujo: Drawing,
    propiedades: BTreeMap<String, String>,
}

/// How an object is drawn; every position is relative to its `ubicacion`.
#[derive(Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
enum Drawing {
    /// A baked piece of the library, placed and turned like the viewer places it.
    Pieza { pieza: String },
    /// A baked pipe segment laid along the link, one placement per commercial segment.
    Segmentos {
        pieza: String,
        colocados: Vec<LaidJson>,
    },
    /// The parametric fallback, as a triangle soup (nine numbers per triangle).
    Malla { vertices: Vec<f64> },
    /// Nothing to draw: the fallback has no geometry for this object.
    Ninguno,
}

#[derive(Serialize)]
struct LaidJson {
    inicio: [f64; 3],
    escala_x: f64,
    giro_deg: f64,
    inclinacion_deg: f64,
    solo_cuerpo: bool,
}

/// The review lines of the render (D76): what a reviewer reads at the scale of the network.
#[derive(Serialize)]
struct ReviewLines {
    coleccion: &'static str,
    pixeles: f64,
    emision: f64,
    colores: BTreeMap<String, [f64; 3]>,
    nota: &'static str,
    ejes: Vec<ReviewLine>,
}

/// The drawn axis of one link, in local coordinates.
#[derive(Serialize)]
struct ReviewLine {
    codigo: String,
    red: String,
    puntos: Vec<[f64; 3]>,
}

#[derive(Serialize)]
struct SceneCamera {
    nombre: String,
    posicion: [f64; 3],
    objetivo: [f64; 3],
    ortografica: bool,
    lente_mm: f64,
    sensor_mm: f64,
    escala_orto: f64,
    recorte_fin: f64,
    /// The frame this camera renders: a marker binds it, so `-a` renders every camera.
    fotograma: u32,
    /// Radius of the review lines at this camera: [`REVIEW_LINE_PIXELS`] wide at its target.
    radio_eje_m: f64,
}

#[derive(Serialize)]
struct Light {
    tipo: &'static str,
    rotacion_deg: [f64; 3],
    energia: f64,
}

#[derive(Serialize)]
struct Render {
    motor: &'static str,
    resolucion: [u32; 2],
    camara: &'static str,
    vista: &'static str,
    fotogramas: u32,
}

/// How much of the reference surface the scene carries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TerrainExtent {
    /// The triangles around the network: what the render looks at (D76).
    AroundNetwork,
    /// The whole surface: a model handed on (the IFC, D77) keeps the survey it was given.
    Whole,
}

/// The scene of the project as `build_scene.py` reads it, with the terrain cut around the network
/// (D76). The same project and library give the same text byte for byte. A `focus` that names no
/// object is `E_ARG_INVALID`.
pub fn blender_scene(
    p: &Project,
    req: &BlenderSceneRequest,
    storage: &dyn Storage,
) -> Result<BlenderScene, RedesError> {
    scene_with_terrain(p, req, storage, TerrainExtent::AroundNetwork)
}

/// The same scene with the whole reference surface, for a model that leaves Redes (the IFC).
pub fn blender_scene_whole_terrain(
    p: &Project,
    req: &BlenderSceneRequest,
    storage: &dyn Storage,
) -> Result<BlenderScene, RedesError> {
    scene_with_terrain(p, req, storage, TerrainExtent::Whole)
}

fn scene_with_terrain(
    p: &Project,
    req: &BlenderSceneRequest,
    storage: &dyn Storage,
    extent: TerrainExtent,
) -> Result<BlenderScene, RedesError> {
    let mut b = SceneBuilder::new(p, *req, storage);
    b.add_nodes();
    b.add_links();
    let frame = Frame::of(p, &b.objects, &b.lines);
    let focus = b.focus_target(req.focus)?;
    let works = b.works_targets();
    let summary = b.summary(focus.as_ref().map(|f| f.code.clone()));
    let camaras = cameras(&frame, focus.as_ref(), &works);
    let local = match extent {
        TerrainExtent::AroundNetwork => Some(LocalCoordinates::of(p, &frame)),
        TerrainExtent::Whole => None,
    };
    let mut doc = SceneDoc {
        schema: BLENDER_SCENE_SCHEMA,
        propiedades: scene_properties(p, local.as_ref()),
        origen: [p.origin.x, p.origin.y],
        materiales: b.materials,
        colecciones: b.collections,
        piezas: b.templates,
        terreno: terrain_mesh(p, &frame, extent),
        revision: review_lines(b.lines),
        render: Render {
            motor: RENDER_ENGINE,
            resolucion: RENDER_SIZE,
            camara: "iso",
            vista: RENDER_VIEW,
            fotogramas: camaras.len() as u32,
        },
        camaras,
        objetos: b.objects,
        luz: Light {
            tipo: "sol",
            rotacion_deg: SUN_ROTATION_DEG,
            energia: SUN_ENERGY,
        },
        mundo: WORLD_COLOUR,
        vista: local.as_ref().map(|_| Viewport::of(&frame)),
        coordenadas_locales: local.clone(),
    };
    if let Some(l) = &local {
        doc.lower_heights(l.height_origin());
    }
    let mut summary = summary;
    summary.triangulos_terreno = doc.terreno.as_ref().map_or(0, |t| t.triangulos.len() / 3);
    let text = serde_json::to_string(&doc).map_err(|e| redes_err!(Internal, "escena: {e}"))?;
    Ok(BlenderScene {
        text,
        summary,
        local,
    })
}

/// Collects the objects, the templates they use and the collections they go to.
struct SceneBuilder<'a> {
    p: &'a Project,
    req: BlenderSceneRequest<'a>,
    storage: &'a dyn Storage,
    pieces: CachePiezas,
    anchors: NodeAnchors,
    objects: Vec<SceneObject>,
    lines: Vec<ReviewLine>,
    templates: BTreeMap<String, Template>,
    materials: BTreeSet<String>,
    collections: Collections,
    baked: usize,
    laid: usize,
}

/// A library piece an object can use, or why it cannot.
type PieceLookup<'a> = Result<(&'a Entrada, String), String>;

impl<'a> SceneBuilder<'a> {
    fn new(p: &'a Project, req: BlenderSceneRequest<'a>, storage: &'a dyn Storage) -> Self {
        SceneBuilder {
            p,
            req,
            storage,
            pieces: CachePiezas::default(),
            anchors: NodeAnchors::default(),
            objects: Vec::new(),
            lines: Vec::new(),
            templates: BTreeMap::new(),
            materials: BTreeSet::new(),
            collections: Collections::default(),
            baked: 0,
            laid: 0,
        }
    }

    /// The manifest entry of a piece and the path of its `.glb`, if the file is there.
    fn piece(&self, id: &str) -> PieceLookup<'a> {
        let Some((library, folder)) = self.req.library else {
            return Err(format!(
                "el proyecto no tiene biblioteca: la pieza {id} no se puede leer"
            ));
        };
        let Some(entry) = library.piezas.iter().find(|e| e.id == id) else {
            return Err(format!(
                "la pieza {id} no está en la biblioteca del proyecto"
            ));
        };
        let path = folder.join(&entry.archivo);
        if !self.storage.is_file(&path) {
            return Err(format!(
                "falta el archivo {} de la pieza {id}",
                entry.archivo
            ));
        }
        Ok((entry, path.display().to_string()))
    }

    fn use_template(&mut self, entry: &Entrada, glb: String) {
        self.templates.entry(entry.id.clone()).or_insert(Template {
            glb,
            parte_cuerpo: BARREL_PART,
        });
    }

    fn add_nodes(&mut self) {
        let p = self.p;
        for n in p.nodes.iter().filter(|n| !n.deleted) {
            let lookup = n.modelo.as_deref().map(|id| self.piece(id));
            let object = match lookup {
                Some(Ok((entry, glb))) => self.baked_node(n, entry, glb),
                Some(Err(why)) => self.fallback_node(n, why),
                None => self.fallback_node(n, NO_MODEL.to_string()),
            };
            self.push(object);
        }
    }

    fn baked_node(&mut self, n: &Node, entry: &'a Entrada, glb: String) -> SceneObject {
        let p = self.p;
        self.use_template(entry, glb);
        if !entry.anclas.is_empty() {
            self.anchors.insert(n.id, piece_anchors(p, n, entry));
        }
        self.baked += 1;
        let at = model_placement(p, n, entry);
        let mut object = node_object(
            p,
            n,
            at.base_m,
            Drawing::Pieza {
                pieza: entry.id.clone(),
            },
        );
        object.giro_deg = round_to(at.rotation_deg, 1e6);
        object.propiedades.insert(
            "redes_dibujo".into(),
            format!("pieza horneada {}", entry.id),
        );
        object
    }

    fn fallback_node(&mut self, n: &Node, why: String) -> SceneObject {
        let mesh = self.pieces.pieza(self.p, n, PIECE_LOD);
        let vertices: Vec<f64> = mesh
            .tris
            .iter()
            .flat_map(|t| t.p.iter().flatten().map(|v| round_to(*v as f64, 1e4)))
            .collect();
        let drawing = if vertices.is_empty() {
            Drawing::Ninguno
        } else {
            Drawing::Malla { vertices }
        };
        let mut object = node_object(self.p, n, n.z_invert, drawing);
        mark_fallback(&mut object, why);
        object
    }

    fn add_links(&mut self) {
        let p = self.p;
        for l in p.links.iter().filter(|l| !l.deleted) {
            let axis = drawn_axis_local(p, l, &self.anchors);
            let Some(first) = axis.first().copied() else {
                continue;
            };
            let segment = l.modelo.as_deref().map(|id| self.segment(id));
            let object = match segment {
                Some(Ok((entry, glb, seg))) => self.baked_link(l, &axis, first, entry, glb, &seg),
                Some(Err(why)) => fallback_link(p, l, &axis, first, why),
                None => fallback_link(p, l, &axis, first, NO_MODEL.to_string()),
            };
            if axis.len() >= 2 {
                self.lines.push(ReviewLine {
                    codigo: l.code.clone(),
                    red: object.red.clone(),
                    puntos: axis.iter().map(|q| q.map(|v| round_to(v, 1e4))).collect(),
                });
            }
            self.push(object);
        }
    }

    /// The pipe segment of a piece, read through the storage.
    fn segment(&self, id: &str) -> Result<(&'a Entrada, String, PipeSegment), String> {
        let (entry, glb) = self.piece(id)?;
        let bytes = self
            .storage
            .read(Path::new(&glb))
            .map_err(|e| format!("no se pudo leer {}: {e}", entry.archivo))?;
        let seg = PipeSegment::from_glb(&bytes)
            .map_err(|e| format!("la pieza {id} no se puede tender como tubo: {e}"))?;
        Ok((entry, glb, seg))
    }

    fn baked_link(
        &mut self,
        l: &Link,
        axis: &[[f64; 3]],
        first: [f64; 3],
        entry: &Entrada,
        glb: String,
        seg: &PipeSegment,
    ) -> SceneObject {
        let mut pipes = PipePieces::default();
        pipes.insert(self.p, l, Arc::new(seg.clone()));
        let laid: Vec<LaidJson> = pipes
            .lay(l.id, axis, seg)
            .iter()
            .map(|piece| laid_json(piece, first))
            .collect();
        self.use_template(entry, glb);
        self.baked += 1;
        self.laid += laid.len();
        let drawing = Drawing::Segmentos {
            pieza: entry.id.clone(),
            colocados: laid,
        };
        let mut object = link_object(self.p, l, first, drawing);
        object.propiedades.insert(
            "redes_dibujo".into(),
            format!("pieza horneada {}", entry.id),
        );
        object
    }

    fn push(&mut self, object: SceneObject) {
        self.materials.insert(object.material.clone());
        self.collections.red.insert(object.red.clone());
        self.collections.familia.insert(object.familia.clone());
        self.collections.estado.insert(object.estado.to_string());
        self.objects.push(object);
    }

    /// Where the «foco» camera looks: the object asked for, else the first node drawn by a baked
    /// piece, else the first node.
    fn focus_target(&self, code: Option<&str>) -> Result<Option<Focus>, RedesError> {
        let found = match code {
            Some(code) => Some(self.objects.iter().find(|o| o.nombre == code).ok_or_else(
                || {
                    redes_err!(
                        ArgInvalid,
                        "--foco: no hay ningún objeto con el código {code}"
                    )
                },
            )?),
            None => self
                .objects
                .iter()
                .find(|o| matches!(o.dibujo, Drawing::Pieza { .. }))
                .or_else(|| self.objects.first()),
        };
        Ok(found.map(|o| self.focus_of(o)))
    }

    /// One camera per treatment unit, intake and structure with a footprint: the nodes the plan
    /// draws as a unit ([`PlanSymbol::PlantUnit`]), in the order of the project.
    fn works_targets(&self) -> Vec<Focus> {
        let p = self.p;
        let works: BTreeSet<&str> = p
            .nodes
            .iter()
            .filter(|n| !n.deleted && PlanSymbol::of(&n.family) == PlanSymbol::PlantUnit)
            .map(|n| n.code.as_str())
            .collect();
        self.objects
            .iter()
            .filter(|o| works.contains(o.nombre.as_str()))
            .map(|o| self.focus_of(o))
            .collect()
    }

    fn focus_of(&self, o: &SceneObject) -> Focus {
        let size = match &o.dibujo {
            Drawing::Pieza { pieza } => self
                .req
                .library
                .and_then(|(lib, _)| lib.piezas.iter().find(|e| &e.id == pieza))
                .map(|e| e.dimensiones_m.iter().copied().fold(0.0, f64::max)),
            Drawing::Malla { vertices } => Some(mesh_size_m(vertices)),
            _ => None,
        };
        Focus {
            code: o.nombre.clone(),
            at: o.ubicacion,
            size_m: size.filter(|s| *s > 0.0).unwrap_or(FOCUS_SIZE_FALLBACK_M),
        }
    }

    fn summary(&self, focus: Option<String>) -> SceneSummary {
        SceneSummary {
            objetos: self.objects.len(),
            horneados: self.baked,
            respaldo: self.objects.len() - self.baked,
            segmentos_tendidos: self.laid,
            piezas_distintas: self.templates.len(),
            triangulos_terreno: 0,
            foco: focus,
        }
    }
}

struct Focus {
    code: String,
    at: [f64; 3],
    size_m: f64,
}

/// The largest side of the box a triangle soup takes.
fn mesh_size_m(flat: &[f64]) -> f64 {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for q in flat.chunks_exact(3) {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max)
}

fn laid_json(piece: &LaidPiece, first: [f64; 3]) -> LaidJson {
    let [cy, sy] = piece.yaw();
    let [cp, sp] = piece.pitch();
    LaidJson {
        inicio: local_to(piece.start, first),
        escala_x: round_to(piece.scale_x, 1e6),
        giro_deg: round_to(sy.atan2(cy).to_degrees(), 1e6),
        inclinacion_deg: round_to(sp.atan2(cp).to_degrees(), 1e6),
        solo_cuerpo: piece.kind == PieceKind::Barrel,
    }
}

fn local_to(q: [f64; 3], base: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| round_to(q[k] - base[k], 1e4))
}

fn fallback_link(
    p: &Project,
    l: &Link,
    axis: &[[f64; 3]],
    first: [f64; 3],
    why: String,
) -> SceneObject {
    let material = declared_material(l.get("material"));
    let colour = crate::parts::Material::new(0.6, 0.6, 0.6);
    let d_ext = l.diametro_exterior_m() as f32;
    let mut vertices = Vec::new();
    for w in axis.windows(2) {
        let [a, b] = [w[0], w[1]].map(|q| P3::new(q[0], q[1], q[2]));
        // The Blender scene keeps the pipe it had before VR-05: no ball joints, no rings.
        let mesh =
            crate::parts::tuberia_con_juntas_de_caja(a, b, d_ext, PIPE_LOD, colour, &material);
        for t in &mesh.tris {
            for v in t.p {
                let q = local_to([v[0] as f64, v[1] as f64, v[2] as f64], first);
                vertices.extend(q);
            }
        }
    }
    let drawing = if vertices.is_empty() {
        Drawing::Ninguno
    } else {
        Drawing::Malla { vertices }
    };
    let mut object = link_object(p, l, first, drawing);
    mark_fallback(&mut object, why);
    object
}

fn mark_fallback(object: &mut SceneObject, why: String) {
    object
        .propiedades
        .insert("redes_dibujo".into(), FALLBACK_DRAWING.into());
    object.propiedades.insert("redes_respaldo".into(), why);
}

fn node_object(p: &Project, n: &Node, z: f64, dibujo: Drawing) -> SceneObject {
    let red = node_network(p, n);
    let mut props = common_properties(&n.code, "nodo", &n.family, &n.ty, &red);
    props.insert("redes_estado".into(), n.estado.key().into());
    rows_as_properties(&mut props, "atributo", &node_attributes(p, n));
    rows_as_properties(&mut props, "dato", &imported_data(&n.datos));
    observations_as_properties(&mut props, &n.observaciones);
    let material = declared_material(n.get("material"));
    props.insert("redes_material".into(), material.clone());
    SceneObject {
        nombre: n.code.clone(),
        red,
        familia: n.family.clone(),
        estado: n.estado.key(),
        material,
        ubicacion: [
            round_to(n.pos.x - p.origin.x, 1e4),
            round_to(n.pos.y - p.origin.y, 1e4),
            round_to(z, 1e4),
        ],
        giro_deg: 0.0,
        dibujo,
        propiedades: props,
    }
}

fn link_object(p: &Project, l: &Link, first: [f64; 3], dibujo: Drawing) -> SceneObject {
    let red = link_network(l);
    let mut props = common_properties(&l.code, "tramo", &l.family, &l.ty, &red);
    props.insert("redes_estado".into(), l.estado.key().into());
    rows_as_properties(&mut props, "atributo", &link_attributes(p, l));
    rows_as_properties(&mut props, "tramo", &link_fields(p, l));
    rows_as_properties(&mut props, "tramo", &link_lengths(p, l));
    rows_as_properties(&mut props, "dato", &imported_data(&l.datos));
    observations_as_properties(&mut props, &l.observaciones);
    let material = declared_material(l.get("material"));
    props.insert("redes_material".into(), material.clone());
    SceneObject {
        nombre: l.code.clone(),
        red,
        familia: l.family.clone(),
        estado: l.estado.key(),
        material,
        ubicacion: first.map(|v| round_to(v, 1e4)),
        giro_deg: 0.0,
        dibujo,
        propiedades: props,
    }
}

fn common_properties(
    code: &str,
    class: &str,
    family: &str,
    ty: &str,
    network: &str,
) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("redes_codigo".into(), code.into()),
        ("redes_clase".into(), class.into()),
        ("redes_familia".into(), family.into()),
        ("redes_subtipo".into(), ty.into()),
        ("redes_red".into(), network.into()),
    ])
}

/// Each row as `redes_<kind>_<key>` with its value as the inspector writes it (`—` when the
/// delivery did not bring it) and, when it has one, `redes_<kind>_<key>_fuente`.
fn rows_as_properties(props: &mut BTreeMap<String, String>, kind: &str, rows: &[SheetRow]) {
    for row in rows {
        let name = format!("redes_{kind}_{}", row.key);
        if let Some(source) = &row.source {
            props.insert(format!("{name}_fuente"), source.clone());
        }
        props.insert(name, row.value_text());
    }
}

fn observations_as_properties(
    props: &mut BTreeMap<String, String>,
    observations: &[crate::base::Observacion],
) {
    for o in observations {
        props.insert(
            format!("redes_observacion_{}", o.id),
            format!("{}: {}", o.estado.key(), o.texto),
        );
    }
}

fn declared_material(value: Option<&crate::families::Value>) -> String {
    value
        .and_then(|v| v.as_str())
        .filter(|m| !m.trim().is_empty())
        .unwrap_or(NO_MATERIAL)
        .to_string()
}

/// The network collection of a node: its own, or the one of its pipes for a common family; a
/// common node with pipes of both networks, or of none, is common (D67).
fn node_network(p: &Project, n: &Node) -> String {
    let in_network = |network| {
        ExportScope {
            only_approved: false,
            network: Some(network),
        }
        .keeps_node(p, n)
    };
    network_name(in_network(Network::Agua), in_network(Network::Saneamiento))
}

fn link_network(l: &Link) -> String {
    let in_network = |network| {
        ExportScope {
            only_approved: false,
            network: Some(network),
        }
        .keeps_link(l)
    };
    network_name(in_network(Network::Agua), in_network(Network::Saneamiento))
}

fn network_name(water: bool, sewer: bool) -> String {
    match (water, sewer) {
        (true, false) => Network::Agua.key(),
        (false, true) => Network::Saneamiento.key(),
        _ => COMMON_NETWORK,
    }
    .to_string()
}

/// What the scene says of the project: its origin (in `f64`, as text too so no digit is lost),
/// CRS, vertical datum and deliveries.
fn scene_properties(p: &Project, local: Option<&LocalCoordinates>) -> BTreeMap<String, String> {
    let datum = serde_json::to_value(p.vertical_datum)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let sources: Vec<String> = provenance_rows(p)
        .iter()
        .map(|r| format!("{}: {}", r.label, r.value_text()))
        .collect();
    let mut props = BTreeMap::from([
        ("redes_esquema".into(), BLENDER_SCENE_SCHEMA.into()),
        ("redes_proyecto".into(), p.name.clone()),
        ("redes_proyecto_id".into(), p.id.clone()),
        ("redes_revision".into(), p.revision.to_string()),
        ("redes_crs".into(), p.crs.clone()),
        ("redes_datum_vertical".into(), datum),
        ("redes_origen_e".into(), format!("{}", p.origin.x)),
        ("redes_origen_n".into(), format!("{}", p.origin.y)),
        (
            "redes_coordenadas".into(),
            "locales: E y N menos el origen (redes_origen_e, redes_origen_n); Z es la cota".into(),
        ),
        ("redes_fuentes".into(), sources.join("; ")),
    ]);
    if let Some(l) = local {
        props.insert("redes_origen_z".into(), format!("{}", l.height_origin()));
        props.insert("redes_coordenadas".into(), l.aviso.clone());
    }
    props
}

/// The reference surface as one mesh, in local coordinates: whole, or cut to the triangles that
/// touch the network's box with its margin (D76), its vertices keeping their order.
fn terrain_mesh(p: &Project, frame: &Frame, extent: TerrainExtent) -> Option<TerrainMesh> {
    let t = p.terrain.as_ref().filter(|t| !t.tris.is_empty())?;
    let local: Vec<[f64; 3]> = t
        .points
        .iter()
        .map(|q| {
            [
                round_to(q.e - p.origin.x, 1e3),
                round_to(q.n - p.origin.y, 1e3),
                round_to(q.z, 1e3),
            ]
        })
        .collect();
    let datum = serde_json::to_value(t.vertical_datum)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let mut propiedades = BTreeMap::from([
        ("redes_clase".into(), "superficie".into()),
        ("redes_superficie".into(), t.name.clone()),
        ("redes_datum_vertical".into(), datum),
        ("redes_triangulos".into(), t.tris.len().to_string()),
    ]);
    let (vertices, triangulos) = match extent {
        TerrainExtent::Whole => (
            local.iter().flatten().copied().collect(),
            t.tris.iter().flatten().copied().collect(),
        ),
        TerrainExtent::AroundNetwork => {
            let margin = frame.terrain_margin();
            let kept = triangles_near(&local, &t.tris, frame, margin);
            if kept.is_empty() {
                return None;
            }
            propiedades.insert("redes_triangulos".into(), kept.len().to_string());
            propiedades.insert(
                "redes_triangulos_superficie".into(),
                t.tris.len().to_string(),
            );
            propiedades.insert(
                "redes_recorte".into(),
                format!(
                    "solo para el render (D76): los triángulos que tocan la red con {} m de margen",
                    round_to(margin, 1.0)
                ),
            );
            compact_mesh(&local, &kept)
        }
    };
    Some(TerrainMesh {
        nombre: t.name.clone(),
        color: TERRAIN_COLOUR,
        opacidad: TERRAIN_OPACITY,
        vertices,
        triangulos,
        propiedades,
    })
}

/// The triangles with a vertex inside the network's box grown by `margin`.
fn triangles_near(
    local: &[[f64; 3]],
    tris: &[[u32; 3]],
    frame: &Frame,
    margin: f64,
) -> Vec<[u32; 3]> {
    tris.iter()
        .copied()
        .filter(|tri| {
            tri.iter().any(|&i| {
                local
                    .get(i as usize)
                    .is_some_and(|q| frame.holds_plan(*q, margin))
            })
        })
        .collect()
}

/// The vertices the kept triangles use, in their order, and the triangles renumbered to them.
fn compact_mesh(points: &[[f64; 3]], tris: &[[u32; 3]]) -> (Vec<f64>, Vec<u32>) {
    let mut used = vec![false; points.len()];
    for &i in tris.iter().flatten() {
        if let Some(u) = used.get_mut(i as usize) {
            *u = true;
        }
    }
    let mut renumbered = vec![0u32; points.len()];
    let mut vertices = Vec::new();
    let kept = points.iter().enumerate().filter(|(i, _)| used[*i]);
    for (next, (i, q)) in (0u32..).zip(kept) {
        renumbered[i] = next;
        vertices.extend(q);
    }
    let triangulos = tris
        .iter()
        .flatten()
        .map(|&i| renumbered.get(i as usize).copied().unwrap_or(0))
        .collect();
    (vertices, triangulos)
}

/// Every link's drawn axis as a review line, coloured by its network.
fn review_lines(ejes: Vec<ReviewLine>) -> ReviewLines {
    ReviewLines {
        coleccion: REVIEW_LINES,
        pixeles: REVIEW_LINE_PIXELS,
        emision: REVIEW_LINE_EMISSION,
        colores: BTreeMap::from([
            (Network::Agua.key().to_string(), WATER_LINE_COLOUR),
            (Network::Saneamiento.key().to_string(), SEWER_LINE_COLOUR),
            (COMMON_NETWORK.to_string(), COMMON_LINE_COLOUR),
        ]),
        nota: REVIEW_LINE_NOTE,
        ejes,
    }
}

/// The box the network objects take, in local coordinates.
struct Frame {
    min: [f64; 3],
    max: [f64; 3],
}

impl Frame {
    fn of(p: &Project, objects: &[SceneObject], lines: &[ReviewLine]) -> Frame {
        let mut f = Frame {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        };
        for o in objects {
            f.include(o.ubicacion);
        }
        for q in lines.iter().flat_map(|l| &l.puntos) {
            f.include(*q);
        }
        for n in p.nodes.iter().filter(|n| !n.deleted) {
            let at = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_rim];
            f.include(at);
        }
        if f.min[0] > f.max[0] {
            f.include([0.0; 3]);
        }
        f
    }

    fn include(&mut self, q: [f64; 3]) {
        for (k, v) in q.into_iter().enumerate().filter(|(_, v)| v.is_finite()) {
            self.min[k] = self.min[k].min(v);
            self.max[k] = self.max[k].max(v);
        }
    }

    fn centre(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| round_to((self.min[k] + self.max[k]) * 0.5, 1e3))
    }

    fn extent(&self) -> f64 {
        let [dx, dy] = [0, 1].map(|k| self.max[k] - self.min[k]);
        dx.max(dy).max(MIN_EXTENT_M)
    }

    fn terrain_margin(&self) -> f64 {
        (self.extent() * TERRAIN_MARGIN_SHARE).max(TERRAIN_MARGIN_MIN_M)
    }

    /// Whether `q` falls in plan inside the box grown by `margin`.
    fn holds_plan(&self, q: [f64; 3], margin: f64) -> bool {
        (0..2).all(|k| q[k] >= self.min[k] - margin && q[k] <= self.max[k] + margin)
    }

    fn corners(&self) -> [[f64; 3]; 8] {
        std::array::from_fn(|i| {
            [0, 1, 2].map(|k| {
                if (i >> k) & 1 == 0 {
                    self.min[k]
                } else {
                    self.max[k]
                }
            })
        })
    }
}

/// The unit vectors of the iso view: towards the camera, to the right and up the picture.
struct IsoBasis {
    back: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
}

impl IsoBasis {
    fn new() -> IsoBasis {
        let back = unit(ISO_DIRECTION);
        let right = unit([-back[1], back[0], 0.0]);
        let up = cross(back, right);
        IsoBasis { back, right, up }
    }
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let len = dot(v, v).sqrt();
    v.map(|c| c / len)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Half the field of view of a lens, as a tangent, across the width and the height of the render.
fn half_view_tangents(lens_mm: f64) -> [f64; 2] {
    let across = SENSOR_WIDTH_MM * 0.5 / lens_mm;
    [
        across,
        across * RENDER_SIZE[1] as f64 / RENDER_SIZE[0] as f64,
    ]
}

/// How far from `centre` the iso camera stands so every corner of the network's box is in the
/// picture with the margin: the network fills the render, whatever the size of the terrain.
fn iso_distance(frame: &Frame, centre: [f64; 3]) -> f64 {
    framing_distance(frame, centre, half_view_tangents(ISO_LENS_MM))
}

/// How far from `centre`, along the iso direction, a view with these half-view tangents stands to
/// hold every corner of the network's box with the margin.
fn framing_distance(frame: &Frame, centre: [f64; 3], [tan_x, tan_y]: [f64; 2]) -> f64 {
    let basis = IsoBasis::new();
    frame
        .corners()
        .iter()
        .map(|c| {
            let q = [0, 1, 2].map(|k| c[k] - centre[k]);
            let toward = dot(q, basis.back);
            let across = dot(q, basis.right).abs() * FRAME_MARGIN / tan_x;
            let up = dot(q, basis.up).abs() * FRAME_MARGIN / tan_y;
            across.max(up) + toward
        })
        .fold(MIN_EXTENT_M, f64::max)
}

/// The radius of a line [`REVIEW_LINE_PIXELS`] wide at the target of a camera.
fn line_radius(pixel_m: f64) -> f64 {
    round_to(pixel_m * REVIEW_LINE_PIXELS * 0.5, 1e4)
}

fn perspective_pixel_m(distance: f64, lens_mm: f64) -> f64 {
    2.0 * distance * half_view_tangents(lens_mm)[0] / RENDER_SIZE[0] as f64
}

/// Iso, plan, focus and one camera per works; the iso one renders. The iso camera frames the
/// network's box, the plan camera frames it at the render's aspect ratio and each close camera
/// looks at its object from the iso direction.
fn cameras(frame: &Frame, focus: Option<&Focus>, works: &[Focus]) -> Vec<SceneCamera> {
    let centre = frame.centre();
    let extent = frame.extent();
    let far = round_to(extent * 20.0 + 1000.0, 1.0);
    let aspect = RENDER_SIZE[0] as f64 / RENDER_SIZE[1] as f64;
    let [dx, dy] = [0, 1].map(|k| (frame.max[k] - frame.min[k]).max(MIN_EXTENT_M));
    let iso = iso_distance(frame, centre);
    let plan_scale = round_to(dx.max(dy * aspect) * FRAME_MARGIN, 1e3);
    let mut out = vec![
        SceneCamera {
            nombre: "iso".into(),
            posicion: looking_at(centre, iso),
            objetivo: centre,
            ortografica: false,
            lente_mm: ISO_LENS_MM,
            sensor_mm: SENSOR_WIDTH_MM,
            escala_orto: 0.0,
            recorte_fin: far,
            fotograma: 0,
            radio_eje_m: line_radius(perspective_pixel_m(iso, ISO_LENS_MM)),
        },
        SceneCamera {
            nombre: "planta".into(),
            posicion: [centre[0], centre[1], round_to(frame.max[2] + extent, 1e3)],
            objetivo: centre,
            ortografica: true,
            lente_mm: ISO_LENS_MM,
            sensor_mm: SENSOR_WIDTH_MM,
            escala_orto: plan_scale,
            recorte_fin: far,
            fotograma: 0,
            radio_eje_m: line_radius(plan_scale / RENDER_SIZE[0] as f64),
        },
    ];
    if let Some(f) = focus {
        out.push(close_camera("foco".into(), f, far));
    }
    for w in works {
        out.push(close_camera(
            format!("{WORKS_CAMERA_PREFIX}{}", w.code),
            w,
            far,
        ));
    }
    for (i, camera) in out.iter_mut().enumerate() {
        camera.fotograma = i as u32 + 1;
    }
    out
}

fn close_camera(nombre: String, f: &Focus, far: f64) -> SceneCamera {
    let distance = (f.size_m * FOCUS_DISTANCE_PER_SIZE).max(FOCUS_MIN_DISTANCE_M);
    let target = f.at.map(|v| round_to(v, 1e3));
    SceneCamera {
        nombre,
        posicion: looking_at(target, distance),
        objetivo: target,
        ortografica: false,
        lente_mm: FOCUS_LENS_MM,
        sensor_mm: SENSOR_WIDTH_MM,
        escala_orto: 0.0,
        recorte_fin: far,
        fotograma: 0,
        radio_eje_m: line_radius(perspective_pixel_m(distance, FOCUS_LENS_MM)),
    }
}

fn looking_at(target: [f64; 3], distance: f64) -> [f64; 3] {
    let back = unit(ISO_DIRECTION);
    [0, 1, 2].map(|k| round_to(target[k] + back[k] * distance, 1e3))
}

fn round_to(x: f64, per_unit: f64) -> f64 {
    let r = (x * per_unit).round() / per_unit;
    if r == 0.0 { 0.0 } else { r }
}

#[cfg(test)]
mod tests;
