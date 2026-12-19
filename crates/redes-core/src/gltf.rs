//! Exportador glTF 2.0 (`.glb`) para abrir el modelo en Blender, three.js o cualquier visor
//! estándar.
//!
//! La geometría fija va en una primitiva por familia, y cada pieza en un nodo hijo que comparte su
//! malla con las piezas iguales. Posiciones, normales y color por vértice; material `unlit` para
//! que el visor externo muestre el mismo color que la app (que ya sombrea por triángulo). El nodo
//! raíz lleva la rotación de Z-arriba (modelo) a Y-arriba (glTF).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::geom::{P2, P3};
use crate::glb::{GlbDocument, GlbNode, GlbPrimitive, Source, normal_de};
pub use crate::glb::{GlbTooLarge, Triangulo, Vertice, glb_desde_vertices};
use crate::model::Project;
use crate::parts;
use crate::routing::{SIDE_PIPE_AMBER, SidePipeMarks};

/// The material of a stretch with the amber mark (VR-06).
const SIDE_PIPE_MATERIAL: parts::Material =
    parts::Material::new(SIDE_PIPE_AMBER[0], SIDE_PIPE_AMBER[1], SIDE_PIPE_AMBER[2]);

/// Opciones de exportación.
#[derive(Clone, Copy, Debug)]
pub struct OpcionesGltf {
    /// Incluir el terreno como malla (por defecto sí).
    pub con_terreno: bool,
}

impl Default for OpcionesGltf {
    fn default() -> Self {
        OpcionesGltf { con_terreno: true }
    }
}

/// Malla completa con la lista de familias que la componen.
#[derive(Clone, Debug, Default)]
pub struct Malla {
    pub familias: Vec<String>,
    pub tris: Vec<Triangulo>,
}

/// Extrae la geometría del proyecto en triángulos con normal y color.
///
/// Es la fuente única del `.glb` y del pase 3D con profundidad: así el visor externo y el interno
/// dibujan exactamente la misma malla.
pub fn triangulos_exportables(p: &Project, con_terreno: bool) -> Malla {
    triangulos_con_cache(p, con_terreno, &mut crate::mallas::CachePiezas::default())
}

/// Igual que [`triangulos_exportables`], pero toma las mallas de pieza de una caché que vive
/// entre reconstrucciones (F14-06): las piezas que no cambiaron no se vuelven a generar.
pub fn triangulos_con_cache(
    p: &Project,
    con_terreno: bool,
    cache: &mut crate::mallas::CachePiezas,
) -> Malla {
    let mut out = Malla::default();
    let mut families = FamilyTable::default();
    cache.iniciar_pasada();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let malla = cache.pieza(p, n, 2);
        let family = families.id(&mut out, &n.family);
        for tri in &malla.tris {
            let pos = tri.p.map(|v| {
                to_local(
                    p,
                    P3::new(
                        v[0] as f64 + n.pos.x,
                        v[1] as f64 + n.pos.y,
                        v[2] as f64 + n.z_invert,
                    ),
                )
            });
            out.tris.push(Triangulo {
                pos,
                normal: normal_de(pos),
                color: [tri.color[0], tri.color[1], tri.color[2]],
                familia: family,
            });
        }
    }
    cache.podar();
    let pipes = StaticPipes {
        drawn_elsewhere: &Default::default(),
        anchors: &Default::default(),
        marks: &Default::default(),
    };
    push_static_triangles(p, con_terreno, &mut out, &mut families, &pipes);
    out
}

/// Everything but the node pieces: pipes, urban context and terrain. The GPU scene draws these
/// as culled batches and the pieces as instances (F14-05).
pub fn static_triangles(p: &Project, with_terrain: bool) -> Malla {
    static_triangles_around(
        p,
        with_terrain,
        &Default::default(),
        &Default::default(),
        &Default::default(),
    )
}

/// [`static_triangles`] without the links drawn elsewhere (baked pipes, F17-04); the others
/// stop at the anchors of the nodes drawn by a baked piece, and the stretches `marks` names are
/// tinted amber (VR-06: the 3D view only; the `.glb` passes no marks).
pub fn static_triangles_around(
    p: &Project,
    with_terrain: bool,
    drawn_elsewhere: &std::collections::HashSet<crate::model::ElementId>,
    anchors: &crate::pipe_layout::NodeAnchors,
    marks: &SidePipeMarks,
) -> Malla {
    let mut out = Malla::default();
    let pipes = StaticPipes {
        drawn_elsewhere,
        anchors,
        marks,
    };
    push_static_triangles(
        p,
        with_terrain,
        &mut out,
        &mut FamilyTable::default(),
        &pipes,
    );
    out
}

/// Which links the static geometry draws, where they stop and which stretches carry the amber
/// mark of a pipe that comes into a valve from the side (VR-06).
struct StaticPipes<'a> {
    drawn_elsewhere: &'a std::collections::HashSet<crate::model::ElementId>,
    anchors: &'a crate::pipe_layout::NodeAnchors,
    marks: &'a SidePipeMarks,
}

#[derive(Default)]
struct FamilyTable {
    index: BTreeMap<String, u16>,
}

impl FamilyTable {
    fn id(&mut self, malla: &mut Malla, name: &str) -> u16 {
        if let Some(i) = self.index.get(name) {
            return *i;
        }
        let i = malla.familias.len() as u16;
        malla.familias.push(name.to_string());
        self.index.insert(name.to_string(), i);
        i
    }
}

/// Subtracts the origin in `f64` before going down to `f32` (docs/15).
fn to_local(p: &Project, q: P3) -> [f32; 3] {
    [
        (q.x - p.origin.x) as f32,
        (q.y - p.origin.y) as f32,
        q.z as f32,
    ]
}

/// The pipes of [`static_triangles_around`] as triangular prisms, for the 3D view when they are
/// thin on screen (F21-12). Presentation only: the `.glb` always has the full pipes.
pub fn coarse_static_pipes(
    p: &Project,
    drawn_elsewhere: &std::collections::HashSet<crate::model::ElementId>,
    anchors: &crate::pipe_layout::NodeAnchors,
    marks: &SidePipeMarks,
) -> Malla {
    let mut out = Malla::default();
    let pipes = StaticPipes {
        drawn_elsewhere,
        anchors,
        marks,
    };
    push_static_pipes(p, &mut out, &mut FamilyTable::default(), &pipes, 0);
    out
}

/// The level of a pipe the painter draws close up: twelve sides and a joint every
/// [`parts::separacion_juntas`] of its material (see [`parts::tuberia_de_material`]).
pub const NEAR_PIPE_LOD: u8 = 2;

/// A straight stretch of a link the static geometry draws, in local coordinates (the origin is
/// subtracted in `f64`, docs/15), with what [`parts::tuberia_de_material`] needs to draw it at any
/// level.
#[derive(Clone, Debug)]
pub struct PipeRun {
    pub from: P3,
    pub to: P3,
    pub outer_diameter_m: f32,
    pub colour: parts::Material,
    /// `attrs.material` of its link: it sets the spacing of the joints.
    pub material: Arc<str>,
    /// Whether the pipe turns at its end, which a ball joint caps at [`NEAR_PIPE_LOD`] (VR-05).
    pub ball_joint_at_end: bool,
}

impl PipeRun {
    /// Its pipe at `lod` ([`NEAR_PIPE_LOD`]: twelve sides, joints and the ball joint of its turn;
    /// 1: six sides; 0: three). The simple and the far level carry no ball joint (ADV-04-01): the
    /// mitre it caps is millimetres from there, and a joint per turn would not fit the GPU.
    pub fn mesh(&self, lod: u8) -> parts::Mesh {
        let mut mesh = self.pipe_mesh(lod);
        if lod >= NEAR_PIPE_LOD
            && let Some(joint) = self.ball_joint()
        {
            mesh.extend(joint);
        }
        mesh
    }

    /// Its pipe at `lod` without the ball joint.
    pub fn pipe_mesh(&self, lod: u8) -> parts::Mesh {
        parts::tuberia_de_material(
            self.from,
            self.to,
            self.outer_diameter_m,
            lod,
            self.colour,
            &self.material,
        )
    }

    /// The ball joint that caps the turn at its end, as [`NEAR_PIPE_LOD`] draws it (VR-05).
    pub fn ball_joint(&self) -> Option<parts::Mesh> {
        self.ball_joint_at_end
            .then(|| parts::ball_joint(self.to, self.outer_diameter_m, NEAR_PIPE_LOD, self.colour))
    }

    /// The box its ball joint fills, if it has one: the sphere's, around the end.
    pub fn ball_joint_box(&self) -> Option<([f32; 3], [f32; 3])> {
        let radius = self.outer_diameter_m * 0.5;
        let c = [self.to.x as f32, self.to.y as f32, self.to.z as f32];
        self.ball_joint_at_end
            .then(|| (c.map(|v| v - radius), c.map(|v| v + radius)))
    }
}

/// The straight stretches of the links of [`coarse_static_pipes`] whose family is `visible`, for
/// the cells the 3D view draws close up (VR-04): the GPU scene keeps them and builds the pipes of
/// a cell at [`NEAR_PIPE_LOD`] only when a camera comes near. No export reads them (D21).
pub fn near_pipe_runs(
    p: &Project,
    drawn_elsewhere: &std::collections::HashSet<crate::model::ElementId>,
    anchors: &crate::pipe_layout::NodeAnchors,
    marks: &SidePipeMarks,
    visible: impl Fn(&str) -> bool,
) -> Vec<PipeRun> {
    let pipes = StaticPipes {
        drawn_elsewhere,
        anchors,
        marks,
    };
    let mut axis = Vec::new();
    let mut runs = Vec::new();
    for l in static_links(p, &pipes).filter(|l| visible(&l.family)) {
        runs.extend(runs_of(p, l, &pipes, &mut axis));
    }
    runs
}

fn push_static_triangles(
    p: &Project,
    con_terreno: bool,
    out: &mut Malla,
    families: &mut FamilyTable,
    pipes: &StaticPipes,
) {
    let a_local = |q: P3| to_local(p, q);
    push_static_pipes(p, out, families, pipes, 1);
    push_surroundings(p, con_terreno, out, families, &a_local);
}

/// The links the static geometry draws: alive, with a path, and not drawn elsewhere.
fn static_links<'a>(
    p: &'a Project,
    pipes: &'a StaticPipes,
) -> impl Iterator<Item = &'a crate::model::Link> {
    p.links
        .iter()
        .filter(|l| !l.deleted && l.path.len() >= 2 && !pipes.drawn_elsewhere.contains(&l.id))
}

/// The straight stretches of `l` along its drawn axis (left in `axis`), which stops at the node
/// walls as the painter draws it instead of crossing the manhole; a stretch the marks name takes
/// the amber of [`SIDE_PIPE_AMBER`] (VR-06).
fn runs_of<'a>(
    p: &Project,
    l: &crate::model::Link,
    pipes: &StaticPipes,
    axis: &'a mut Vec<P3>,
) -> impl Iterator<Item = PipeRun> + 'a {
    let es_agua = l.family.starts_with("agua");
    let colour = if es_agua {
        parts::Material::new(0.34, 0.55, 0.82)
    } else {
        parts::Material::new(0.78, 0.62, 0.44)
    };
    // Eje = solera + DI/2; sección = diámetro exterior (F12-02).
    let outer_diameter_m = l.diametro_exterior_m() as f32;
    let material: Arc<str> = Arc::from(l.get("material").and_then(|v| v.as_str()).unwrap_or(""));
    crate::pipe_layout::drawn_axis(p, l, pipes.anchors, axis);
    let axis: &'a [P3] = axis;
    let stretches = axis.len().saturating_sub(1);
    let marked = pipes.marks.stretches_of(l.id);
    let mut joints = crate::pipe_layout::ball_joint_vertices(axis).peekable();
    let origin = p.origin;
    // En local: construir tubos con coordenadas UTM en f32 los colapsa. `tuberia` devuelve esas
    // mismas coordenadas locales (x, y) y la z absoluta: no hay que volver a restar el origen.
    axis.windows(2).enumerate().map(move |(i, w)| PipeRun {
        from: P3::new(w[0].x - origin.x, w[0].y - origin.y, w[0].z),
        to: P3::new(w[1].x - origin.x, w[1].y - origin.y, w[1].z),
        outer_diameter_m,
        colour: if marked.marks(i, stretches) {
            SIDE_PIPE_MATERIAL
        } else {
            colour
        },
        material: Arc::clone(&material),
        ball_joint_at_end: joints.next_if_eq(&(i + 1)).is_some(),
    })
}

/// The links the static geometry draws, at `lod` ([`NEAR_PIPE_LOD`]: twelve sides and joints; 1:
/// six sides; 0: three, see [`parts::tuberia_de_material`]).
fn push_static_pipes(
    p: &Project,
    out: &mut Malla,
    families: &mut FamilyTable,
    pipes: &StaticPipes,
    lod: u8,
) {
    let mut axis = Vec::new();
    for l in static_links(p, pipes) {
        let family = families.id(out, &l.family);
        for run in runs_of(p, l, pipes, &mut axis) {
            out.tris
                .extend(run.mesh(lod).tris.iter().map(|tri| Triangulo {
                    pos: tri.p,
                    normal: normal_de(tri.p),
                    color: [tri.color[0], tri.color[1], tri.color[2]],
                    familia: family,
                }));
        }
    }
}

/// Streets and blocks at the height of the terrain, and the terrain itself if asked.
fn push_surroundings(
    p: &Project,
    con_terreno: bool,
    out: &mut Malla,
    families: &mut FamilyTable,
    a_local: &impl Fn(P3) -> [f32; 3],
) {
    if let Some(ent) = &p.entorno {
        let cota = |q: P2| -> Option<f64> { p.terrain.as_ref().and_then(|t| t.z_at(q)) };
        let asfalto = [0.18f32, 0.19, 0.21];
        for calle in &ent.calles {
            let half = calle.ancho as f32 * 0.5;
            let family = families.id(out, &calle.nombre);
            for w in calle.eje.windows(2) {
                let (a, b) = (w[0].p2(), w[1].p2());
                let d = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
                if d < 0.05 {
                    continue;
                }
                let nx = -(b.y - a.y) / d * half as f64;
                let ny = (b.x - a.x) / d * half as f64;
                let esquinas = [
                    P2::new(a.x + nx, a.y + ny),
                    P2::new(b.x + nx, b.y + ny),
                    P2::new(b.x - nx, b.y - ny),
                    P2::new(a.x - nx, a.y - ny),
                ];
                let mut pt = [[0f32; 3]; 4];
                let mut ok = true;
                for (i, q) in esquinas.iter().enumerate() {
                    match cota(*q) {
                        Some(z) => pt[i] = a_local(P3::new(q.x, q.y, z + 0.2)),
                        None => ok = false,
                    }
                }
                if !ok {
                    continue;
                }
                for tri in [[pt[0], pt[1], pt[2]], [pt[0], pt[2], pt[3]]] {
                    out.tris.push(Triangulo {
                        pos: tri,
                        normal: normal_de(tri),
                        color: asfalto,
                        familia: family,
                    });
                }
            }
        }
        for mz in &ent.manzanas {
            if mz.poligono.len() < 3 {
                continue;
            }
            let cotas: Vec<f64> = mz.poligono.iter().filter_map(|q| cota(*q)).collect();
            if cotas.len() < 3 {
                continue;
            }
            let base = cotas.iter().fold(f64::INFINITY, |a, b| a.min(*b)) - 1.0;
            let alta = cotas.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b));
            let top = alta + mz.altura.max(3.0);
            let pared = if mz.uso == "comercio" {
                [0.50f32, 0.55, 0.62]
            } else {
                [0.70f32, 0.64, 0.55]
            };
            let n = mz.poligono.len();
            let family = families.id(out, &mz.uso);
            let roof = families.id(out, "cubierta");
            for i in 0..n {
                let q1 = mz.poligono[i];
                let q2 = mz.poligono[(i + 1) % n];
                let (b1, b2) = (
                    a_local(P3::new(q1.x, q1.y, base)),
                    a_local(P3::new(q2.x, q2.y, base)),
                );
                let (t1, t2) = (
                    a_local(P3::new(q1.x, q1.y, top)),
                    a_local(P3::new(q2.x, q2.y, top)),
                );
                for tri in [[b1, b2, t2], [b1, t2, t1]] {
                    out.tris.push(Triangulo {
                        pos: tri,
                        normal: normal_de(tri),
                        color: pared,
                        familia: family,
                    });
                }
            }
            // Cubierta en abanico.
            let cx = mz.poligono.iter().map(|q| q.x).sum::<f64>() / n as f64;
            let cy = mz.poligono.iter().map(|q| q.y).sum::<f64>() / n as f64;
            let centro = a_local(P3::new(cx, cy, top));
            for i in 0..n {
                let q1 = mz.poligono[i];
                let q2 = mz.poligono[(i + 1) % n];
                let tri = [
                    centro,
                    a_local(P3::new(q1.x, q1.y, top)),
                    a_local(P3::new(q2.x, q2.y, top)),
                ];
                out.tris.push(Triangulo {
                    pos: tri,
                    normal: normal_de(tri),
                    color: [0.38, 0.36, 0.35],
                    familia: roof,
                });
            }
        }
    }

    if con_terreno && let Some(t) = &p.terrain {
        let (zmin, zmax) = t.z_range();
        let zspan = (zmax - zmin).max(1e-6);
        let family = families.id(out, "terreno");
        for tri in &t.tris {
            let pts = [
                &t.points[tri[0] as usize],
                &t.points[tri[1] as usize],
                &t.points[tri[2] as usize],
            ];
            let pos = pts.map(|q| a_local(P3::new(q.e, q.n, q.z)));
            let zc = (pts[0].z + pts[1].z + pts[2].z) / 3.0;
            let t01 = ((zc - zmin) / zspan).clamp(0.0, 1.0) as f32;
            out.tris.push(Triangulo {
                pos,
                normal: normal_de(pos),
                color: [0.26 + 0.34 * t01, 0.40 + 0.16 * t01, 0.26 + 0.06 * t01],
                familia: family,
            });
        }
    }
}

/// Número de primitivas por familia que tendría el `.glb` del proyecto (familias con geometría).
pub fn contar_primitivas(p: &Project, con_terreno: bool) -> usize {
    let fixed = static_triangles(p, con_terreno);
    let mut families: std::collections::BTreeSet<&str> = fixed
        .tris
        .iter()
        .map(|t| fixed.familias[t.familia as usize].as_str())
        .collect();
    let mut cache = crate::mallas::CachePiezas::default();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if !cache.pieza(p, n, 2).is_empty() {
            families.insert(n.family.as_str());
        }
    }
    families.len()
}

/// Exports the project to a binary glTF (`.glb`).
///
/// Pipes, urban context and terrain go in one mesh with a primitive per family. Each node piece is
/// a child node with its translation, and nodes with the same piece (same `ClavePieza`) share one
/// mesh, so 20k equal manholes write one manhole mesh instead of 20k copies (F14-05).
pub fn exportar_glb(p: &Project, opts: OpcionesGltf) -> Result<Vec<u8>, GlbTooLarge> {
    let fixed = static_triangles(p, opts.con_terreno);
    let mut cache = crate::mallas::CachePiezas::default();
    let pieces: Vec<(&crate::model::Node, std::sync::Arc<parts::Mesh>)> = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| (n, cache.pieza(p, n, 2)))
        .filter(|(_, m)| !m.is_empty())
        .collect();
    // The base goes to z = 0: in glTF height becomes Y through the root rotation, and 2 500 m of
    // elevation would leave the model floating 2.5 km up in an external viewer.
    let z0 = lowest_elevation(&fixed, &pieces);

    let mut by_family: BTreeMap<&str, Vec<&Triangulo>> = BTreeMap::new();
    for t in &fixed.tris {
        by_family
            .entry(fixed.familias[t.familia as usize].as_str())
            .or_default()
            .push(t);
    }
    let mut glb = GlbDocument::default();
    let root_primitives: Vec<GlbPrimitive> = by_family
        .into_iter()
        .map(|(family, tris)| glb.primitive(family, Source::Triangles(tris, z0)))
        .collect();
    if !root_primitives.is_empty() {
        glb.root_mesh = Some(glb.add_mesh("redes", root_primitives));
    }

    let mut mesh_of: std::collections::HashMap<usize, usize> = Default::default();
    for (n, mesh) in &pieces {
        let key = std::sync::Arc::as_ptr(mesh) as usize;
        let index = match mesh_of.get(&key) {
            Some(i) => *i,
            None => {
                let primitive = glb.primitive(&n.family, Source::Piece(mesh));
                let i = glb.add_mesh(&n.family, vec![primitive]);
                mesh_of.insert(key, i);
                i
            }
        };
        glb.nodes.push(GlbNode {
            name: n.code.clone(),
            mesh: index,
            translation: [
                (n.pos.x - p.origin.x) as f32,
                (n.pos.y - p.origin.y) as f32,
                (n.z_invert - z0) as f32,
            ],
        });
    }
    glb.write()
}

fn lowest_elevation(
    fixed: &Malla,
    pieces: &[(&crate::model::Node, std::sync::Arc<parts::Mesh>)],
) -> f64 {
    let fixed_min = fixed
        .tris
        .iter()
        .flat_map(|t| t.pos.iter().map(|v| v[2] as f64))
        .fold(f64::INFINITY, f64::min);
    let pieces_min = pieces
        .iter()
        .map(|(n, m)| n.z_invert + m.bbox().0[2] as f64)
        .fold(f64::INFINITY, f64::min);
    let z = fixed_min.min(pieces_min);
    if z.is_finite() { z } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leer_json(glb: &[u8]) -> String {
        let largo_json = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        String::from_utf8(glb[20..20 + largo_json].to_vec()).unwrap()
    }

    #[test]
    fn el_proyecto_guardado_conserva_el_entorno() {
        let p = crate::demo_city::ciudad().unwrap();
        let ruta = crate::scratch::scratch_dir("entorno").join("entorno.redes");
        crate::project_io::save(&p, &ruta).expect("guardar");
        let q = crate::project_io::load(&ruta).expect("cargar");
        let n = q.entorno.as_ref().map(|e| e.calles.len()).unwrap_or(0);
        assert!(n >= 10, "el archivo perdió las calles: {n}");
        let m = triangulos_exportables(&q, false);
        assert!(
            m.familias
                .iter()
                .any(|f| f.starts_with("Av.") || f.starts_with("Calle")),
            "sin calles en la malla: {:?}",
            m.familias
        );
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn la_ciudad_exporta_calles_y_edificios() {
        let p = crate::demo_city::ciudad().unwrap();
        let malla = triangulos_exportables(&p, false);
        let hay_calle = malla
            .familias
            .iter()
            .any(|f| f.starts_with("Av.") || f.starts_with("Calle"));
        let hay_cubierta = malla.familias.iter().any(|f| f == "cubierta");
        assert!(hay_calle, "faltan calles: {:?}", malla.familias);
        assert!(hay_cubierta, "faltan cubiertas: {:?}", malla.familias);
    }

    #[test]
    fn el_glb_tiene_cabecera_y_json_validos() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let glb = exportar_glb(&p, OpcionesGltf::default()).expect("fits");
        assert_eq!(&glb[0..4], b"glTF", "magic");
        assert_eq!(
            u32::from_le_bytes([glb[4], glb[5], glb[6], glb[7]]),
            2,
            "versión"
        );
        let total = u32::from_le_bytes([glb[8], glb[9], glb[10], glb[11]]) as usize;
        assert_eq!(total, glb.len(), "el largo declarado debe coincidir");

        let json = leer_json(&glb);
        assert!(json.contains(r#""version":"2.0""#));
        assert!(json.contains(r#""primitives""#));
        // Al menos una primitiva por familia del catálogo.
        let primitivas = json.matches(r#""mode":4"#).count();
        assert!(primitivas >= 10, "primitivas: {primitivas}");
        assert!(json.contains("KHR_materials_unlit"));
    }

    #[test]
    fn las_coordenadas_estan_en_metros_y_dentro_del_modelo() {
        let p = crate::demo_city::ciudad().unwrap();
        let glb = exportar_glb(&p, OpcionesGltf { con_terreno: false }).expect("fits");
        let json = leer_json(&glb);
        // El primer accessor POSITION lleva min/max: deben ser coordenadas locales en metros.
        let inicio = json.find(r#""min":["#).expect("min del POSITION");
        let trozo = &json[inicio..(inicio + 160).min(json.len())];
        let nums: Vec<f32> = trozo
            .split(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
            .filter(|s| !s.is_empty() && *s != "-" && *s != ".")
            .filter_map(|s| s.parse().ok())
            .collect();
        for v in nums.iter().take(6) {
            assert!(v.abs() < 20_000.0, "coordenada fuera de rango: {v}");
        }
    }

    #[test]
    fn el_documento_serializado_pesa_lo_razonable() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let glb = exportar_glb(&p, OpcionesGltf::default()).expect("fits");
        assert!(
            glb.len() > 10_000,
            "un catálogo no puede pesar {} bytes",
            glb.len()
        );
        assert!(glb.len() < 40_000_000, "demasiado grande: {}", glb.len());
    }

    fn json_of(glb: &[u8]) -> serde_json::Value {
        serde_json::from_str(&leer_json(glb)).expect("valid JSON")
    }

    /// Nodes with the same piece point at one shared mesh, and the file still holds every
    /// triangle of the project once the node translations are applied (F14-05).
    #[test]
    fn equal_pieces_share_one_mesh_and_keep_every_triangle() {
        let mut p = crate::demo_city::ciudad().unwrap();
        let manhole = p
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo")
            .expect("manhole")
            .clone();
        let copies = 6;
        for k in 1..=copies {
            let mut copy = manhole.clone();
            copy.code = format!("{}-{k}", manhole.code);
            copy.pos.x += 3.0 * k as f64;
            p.nodes.push(copy);
        }
        let glb = exportar_glb(&p, OpcionesGltf::default()).expect("fits");
        let doc = json_of(&glb);
        let meshes = doc["meshes"].as_array().expect("meshes").len();
        let piece_nodes = doc["nodes"].as_array().expect("nodes").len() - 1;
        assert_eq!(piece_nodes, p.nodes.iter().filter(|n| !n.deleted).count());
        assert!(
            meshes + copies <= piece_nodes + 1,
            "{meshes} meshes for {piece_nodes} pieces"
        );

        let read = crate::biblioteca::leer_glb(&glb).expect("readable");
        let exported = triangulos_exportables(&p, true).tris.len();
        assert_eq!(read.triangulos, exported);
    }
}
