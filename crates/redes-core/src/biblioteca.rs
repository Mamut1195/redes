//! Lectura y revisión de modelos glTF 2.0 (`.glb`) para la biblioteca de piezas.
//!
//! Es el camino inverso de [`crate::gltf`]: un modelo hecho en Blender se exporta a `.glb`, se lee
//! aquí y se coloca en el visor. Por ahora **lee y valida**; la colocación en la escena depende del
//! manifiesto de la biblioteca (ver `docs/17-biblioteca-modelos.md`).

use crate::error::RedesError;
use crate::redes_err;
use crate::storage::Storage;
use serde_json::Value;

/// Caja envolvente en coordenadas del modelo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bbox3 {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Bbox3 {
    pub fn vacia() -> Bbox3 {
        Bbox3 {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        }
    }
    pub fn add(&mut self, p: [f64; 3]) {
        for ((mn, mx), v) in self.min.iter_mut().zip(self.max.iter_mut()).zip(p) {
            *mn = mn.min(v);
            *mx = mx.max(v);
        }
    }
    pub fn dimensiones(&self) -> [f64; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }
    pub fn centro(&self) -> [f64; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }
}

/// Una primitiva (una malla con un material).
#[derive(Clone, Debug, Default)]
pub struct Primitiva {
    pub nombre: String,
    pub material: Option<String>,
    pub triangulos: usize,
    pub vertices: usize,
    pub con_normales: bool,
    pub con_colores: bool,
    pub bbox: Bbox3,
}

/// Lo que se puede decir de un `.glb` sin colocarlo en la escena.
#[derive(Clone, Debug, Default)]
pub struct Modelo {
    pub nombre: String,
    pub primitivas: Vec<Primitiva>,
    pub triangulos: usize,
    pub bbox: Bbox3,
    pub materiales: Vec<String>,
    /// Giro del nodo raíz, si lo hay (para detectar Y-arriba).
    pub giro: Option<[f64; 4]>,
    /// Datos maestros declarados en Blender (propiedades personalizadas → `extras` de glTF).
    pub extras: std::collections::BTreeMap<String, String>,
    pub avisos: Vec<String>,
}

/// Aplana un objeto `extras` de glTF en pares clave → texto.
fn leer_extras(
    valor: &Value,
    prefijo: &str,
    destino: &mut std::collections::BTreeMap<String, String>,
) {
    let Some(obj) = valor.as_object() else { return };
    for (k, v) in obj {
        let clave = format!("{prefijo}.{k}");
        let texto = match v {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            otro => otro.to_string(),
        };
        destino.insert(clave, texto);
    }
}

fn nombre_o_indice(objeto: &Value, indice: usize) -> String {
    objeto
        .get("name")
        .and_then(|n| n.as_str())
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| indice.to_string())
}

/// Medidas sacadas de la geometría (no declaradas): volumen, área y si la malla es cerrada.
#[derive(Clone, Debug, Default)]
pub struct Cantidades {
    /// Volumen firmado; en una malla cerrada y bien orientada es positivo.
    pub volumen_m3: f64,
    pub area_m2: f64,
    /// Volumen por material (la clave es el nombre del material o `modelo`).
    pub por_material: std::collections::BTreeMap<String, f64>,
    /// Aristas que pertenecen a un solo triángulo: si hay, la malla está abierta.
    pub aristas_abiertas: usize,
}

impl Cantidades {
    pub fn cerrada(&self) -> bool {
        self.aristas_abiertas == 0
    }
}

/// Calcula volumen y área de un `.glb`.
///
/// El volumen se obtiene por el teorema de la divergencia (suma de tetraedros desde el origen), así
/// que solo es fiable en mallas cerradas; [`Cantidades::cerrada`] avisa de lo contrario.
pub fn cantidades_glb(bytes: &[u8]) -> Result<Cantidades, RedesError> {
    let (doc, bin) = abrir_glb(bytes)?;
    let mut c = Cantidades::default();
    let mut aristas: std::collections::HashMap<(i64, i64, i64, i64, i64, i64), u32> =
        std::collections::HashMap::new();

    let materiales: Vec<String> = doc
        .get("materials")
        .and_then(|m| m.as_array())
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, m)| {
                    m.get("name")
                        .and_then(|n| n.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("material_{i}"))
                })
                .collect()
        })
        .unwrap_or_default();

    let raices: Vec<usize> = match doc
        .get("scenes")
        .and_then(|s| s.as_array())
        .and_then(|s| s.first())
        .and_then(|s| s.get("nodes"))
    {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_u64())
            .map(|v| v as usize)
            .collect(),
        _ => (0..doc
            .get("nodes")
            .and_then(|n| n.as_array())
            .map(|a| a.len())
            .unwrap_or(0))
            .collect(),
    };
    let mut pendientes: Vec<(usize, [f64; 16])> =
        raices.into_iter().map(|i| (i, identidad())).collect();
    let mut visitados = 0;
    while let Some((indice, padre)) = pendientes.pop() {
        visitados += 1;
        if visitados > 10_000 {
            break;
        }
        let Some(nodo) = doc.get("nodes").and_then(|n| n.get(indice)) else {
            continue;
        };
        let mundo = multiplicar(padre, matriz_del_nodo(nodo));
        if let Some(malla_id) = nodo.get("mesh").and_then(|m| m.as_u64())
            && let Some(prims) = doc
                .get("meshes")
                .and_then(|m| m.get(malla_id as usize))
                .and_then(|m| m.get("primitives"))
                .and_then(|p| p.as_array())
        {
            for prim in prims {
                let material = prim
                    .get("material")
                    .and_then(|m| m.as_u64())
                    .map(|m| {
                        materiales
                            .get(m as usize)
                            .cloned()
                            .unwrap_or_else(|| format!("material_{m}"))
                    })
                    .unwrap_or_else(|| "modelo".to_string());
                let Some(pos) = prim
                    .get("attributes")
                    .and_then(|a| a.get("POSITION"))
                    .and_then(|v| v.as_u64())
                    .and_then(|i| leer_vec3(&doc, bin, i as usize))
                else {
                    continue;
                };
                let puntos: Vec<[f64; 3]> = pos.iter().map(|q| transformar(&mundo, *q)).collect();
                let indices = prim
                    .get("indices")
                    .and_then(|v| v.as_u64())
                    .and_then(|i| leer_escalares(&doc, bin, i as usize))
                    .unwrap_or_else(|| (0..puntos.len() as u32).collect());

                for tri in indices.chunks(3) {
                    if tri.len() < 3 {
                        break;
                    }
                    let (ia, ib, ic) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if ia >= puntos.len() || ib >= puntos.len() || ic >= puntos.len() {
                        continue;
                    }
                    let (a, b, cc) = (puntos[ia], puntos[ib], puntos[ic]);
                    // Volumen del tetraedro (0, a, b, c).
                    let vol = (a[0] * (b[1] * cc[2] - b[2] * cc[1])
                        - a[1] * (b[0] * cc[2] - b[2] * cc[0])
                        + a[2] * (b[0] * cc[1] - b[1] * cc[0]))
                        / 6.0;
                    c.volumen_m3 += vol;
                    *c.por_material.entry(material.clone()).or_insert(0.0) += vol;

                    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    let v = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
                    let n = [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ];
                    c.area_m2 += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();

                    // Aristas (cuantizadas a 0,1 mm) para saber si la malla cierra.
                    for (p, q) in [(ia, ib), (ib, ic), (ic, ia)] {
                        let k = arista(puntos[p], puntos[q]);
                        *aristas.entry(k).or_insert(0) += 1;
                    }
                }
            }
        }
        if let Some(hijos) = nodo.get("children").and_then(|c| c.as_array()) {
            for h in hijos.iter().filter_map(|v| v.as_u64()) {
                pendientes.push((h as usize, mundo));
            }
        }
    }
    c.aristas_abiertas = aristas.values().filter(|n| **n == 1).count();
    Ok(c)
}

/// One mesh node of a `.glb`, as a user's piece declares it (F20-15): its `redes_parte`, its
/// material and pieces, and what its mesh measures in the world frame.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshObject {
    pub name: String,
    pub part: Option<String>,
    /// `redes_material`, else the name of the glTF material of its first primitive.
    pub material: Option<String>,
    /// `redes_piezas` as declared; [`MeshObject::counted_pieces`] reads a missing one as 1.
    pub pieces: Option<f64>,
    pub volume_m3: f64,
    /// Edges not shared by exactly two faces (open or non-manifold), after welding vertices.
    pub open_edges: usize,
    pub triangles: usize,
    /// Corners `[min, max]` of its mesh in the mesh frame (Z up, as the anchors), if it has any
    /// triangle: a library element's connections are checked against them (F25-01).
    pub bounds: Option<[[f64; 3]; 2]>,
}

impl MeshObject {
    pub fn closed(&self) -> bool {
        self.open_edges == 0
    }

    /// The pieces the object stands for in a row counted in `u`: one unless it declares more
    /// (council of 01/12 on F20-15, Q2).
    pub fn counted_pieces(&self) -> f64 {
        self.pieces.unwrap_or(1.0)
    }
}

/// Vertices closer than this are one when a user's mesh is checked for closure (0.1 mm).
pub const WELD_TOLERANCE_M: f64 = 1e-4;

/// Welds vertices within [`WELD_TOLERANCE_M`] by distance, not by a rounding key: two copies of
/// a vertex on either side of a rounding boundary are still one (council of 01/12 on F20-15).
struct Welder {
    cells: std::collections::HashMap<[i64; 3], Vec<usize>>,
    points: Vec<[f64; 3]>,
}

impl Welder {
    fn new() -> Self {
        Welder {
            cells: std::collections::HashMap::new(),
            points: Vec::new(),
        }
    }

    fn cell(p: [f64; 3]) -> [i64; 3] {
        p.map(|c| (c / WELD_TOLERANCE_M).floor() as i64)
    }

    fn id(&mut self, p: [f64; 3]) -> usize {
        let [cx, cy, cz] = Self::cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    // Saturating: a hostile `.glb` with vertices at 1e30 m sits in the last cell
                    // and its neighbour overflowed (F25-02).
                    let neighbour = [
                        cx.saturating_add(dx),
                        cy.saturating_add(dy),
                        cz.saturating_add(dz),
                    ];
                    let Some(ids) = self.cells.get(&neighbour) else {
                        continue;
                    };
                    if let Some(&id) = ids
                        .iter()
                        .find(|&&id| distance(self.points[id], p) <= WELD_TOLERANCE_M)
                    {
                        return id;
                    }
                }
            }
        }
        let id = self.points.len();
        self.points.push(p);
        self.cells.entry([cx, cy, cz]).or_default().push(id);
        id
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Edges of the welded triangles not used by exactly two faces: an edge used once leaves the mesh
/// open, and one used three or more times makes it non-manifold; either way its volume cannot be
/// trusted. Triangles that weld into a segment or a point are left out.
pub fn non_manifold_edges(triangles: &[[[f64; 3]; 3]]) -> usize {
    let mut welder = Welder::new();
    let mut uses: std::collections::HashMap<(usize, usize), u32> = std::collections::HashMap::new();
    for t in triangles {
        let [a, b, c] = t.map(|p| welder.id(p));
        if a == b || b == c || c == a {
            continue;
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *uses.entry((u.min(v), u.max(v))).or_insert(0) += 1;
        }
    }
    uses.values().filter(|n| **n != 2).count()
}

/// How much measuring a `.glb` may read: a hostile file points thousands of nodes or primitives at
/// one big accessor, and a few megabytes would cost terabytes (F25-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshReadLimits {
    /// Accessor bytes read in all, counting every time an accessor is read again.
    pub accessor_bytes: u64,
    /// Triangles measured in all, counting every instance of a mesh.
    pub triangles: usize,
}

impl MeshReadLimits {
    pub const NONE: MeshReadLimits = MeshReadLimits {
        accessor_bytes: u64::MAX,
        triangles: usize::MAX,
    };
}

/// Nodes a `.glb` walk visits at most; children beyond it are not even queued, or a node listing
/// itself as child a million times would fill the memory before the walk stops.
const MAX_NODE_VISITS: usize = 10_000;

/// Every mesh node of a `.glb` with its declared properties and measures, before normalising
/// (the normalised `.glb` is one mesh without names nor extras).
pub fn mesh_objects(bytes: &[u8]) -> Result<Vec<MeshObject>, RedesError> {
    mesh_objects_within(bytes, MeshReadLimits::NONE)
}

/// [`mesh_objects`] that stops with `E_BIB_ELEMENTO_GRANDE` past `limits`.
pub fn mesh_objects_within(
    bytes: &[u8],
    limits: MeshReadLimits,
) -> Result<Vec<MeshObject>, RedesError> {
    let (doc, bin) = abrir_glb(bytes)?;
    let materials: Vec<String> = doc
        .get("materials")
        .and_then(|m| m.as_array())
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, m)| {
                    m.get("name")
                        .and_then(|n| n.as_str())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("material_{i}"))
                })
                .collect()
        })
        .unwrap_or_default();
    let node_count = doc
        .get("nodes")
        .and_then(|n| n.as_array())
        .map_or(0, |a| a.len());
    let roots: Vec<usize> = match doc
        .get("scenes")
        .and_then(|s| s.as_array())
        .and_then(|s| s.first())
        .and_then(|s| s.get("nodes"))
    {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_u64())
            .map(|v| v as usize)
            .collect(),
        _ => (0..node_count).collect(),
    };
    let mut pending: Vec<(usize, [f64; 16])> =
        roots.into_iter().map(|i| (i, identidad())).collect();
    pending.truncate(MAX_NODE_VISITS);
    let mut out = Vec::new();
    let mut visited = 0;
    let mut budget = ReadBudget::new(limits);
    while let Some((index, parent)) = pending.pop() {
        visited += 1;
        if visited > MAX_NODE_VISITS {
            break;
        }
        let Some(node) = doc.get("nodes").and_then(|n| n.get(index)) else {
            continue;
        };
        let world = multiplicar(parent, matriz_del_nodo(node));
        if let Some(mesh) = node
            .get("mesh")
            .and_then(|m| m.as_u64())
            .and_then(|m| doc.get("meshes")?.get(m as usize))
        {
            let mesh = MeshNode {
                node,
                index,
                mesh,
                world: &world,
            };
            out.push(measure_mesh_node(&doc, bin, mesh, &materials, &mut budget)?);
        }
        if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
            for c in children.iter().filter_map(|v| v.as_u64()) {
                if visited + pending.len() >= MAX_NODE_VISITS {
                    break;
                }
                pending.push((c as usize, world));
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// What is left of the [`MeshReadLimits`] while a `.glb` is measured.
struct ReadBudget {
    limits: MeshReadLimits,
    accessor_bytes: u64,
    triangles: usize,
}

impl ReadBudget {
    fn new(limits: MeshReadLimits) -> ReadBudget {
        ReadBudget {
            limits,
            accessor_bytes: limits.accessor_bytes,
            triangles: limits.triangles,
        }
    }

    /// Takes the bytes of accessor `index` before it is read.
    fn read_accessor(&mut self, doc: &Value, bin: &[u8], index: usize) -> Result<(), RedesError> {
        let bytes = datos_crudos(doc, bin, index).map_or(0, |d| d.len() as u64);
        match self.accessor_bytes.checked_sub(bytes) {
            Some(left) => {
                self.accessor_bytes = left;
                Ok(())
            }
            None => Err(redes_err!(
                LibraryElementTooLarge,
                "el .glb pide leer más de {} MB de accesores (nodos o primitivas que repiten uno grande): no se mide",
                self.limits.accessor_bytes >> 20
            )),
        }
    }

    fn measure_triangles(&mut self, count: usize) -> Result<(), RedesError> {
        match self.triangles.checked_sub(count) {
            Some(left) => {
                self.triangles = left;
                Ok(())
            }
            None => Err(redes_err!(
                LibraryElementTooLarge,
                "el .glb pide medir más de {} triángulos contando cada instancia: no se mide",
                self.limits.triangles
            )),
        }
    }
}

/// A node with a mesh, where the walk found it.
struct MeshNode<'a> {
    node: &'a Value,
    index: usize,
    mesh: &'a Value,
    world: &'a [f64; 16],
}

fn measure_mesh_node(
    doc: &Value,
    bin: &[u8],
    found: MeshNode,
    materials: &[String],
    budget: &mut ReadBudget,
) -> Result<MeshObject, RedesError> {
    let MeshNode {
        node,
        index,
        mesh,
        world,
    } = found;
    let extra = |key: &str| node.get("extras").and_then(|e| e.get(key));
    let text = |key: &str| extra(key).and_then(|v| v.as_str()).map(str::to_string);
    let primitives = mesh
        .get("primitives")
        .and_then(|p| p.as_array())
        .cloned()
        .unwrap_or_default();
    let gltf_material = primitives
        .first()
        .and_then(|p| p.get("material"))
        .and_then(|m| m.as_u64())
        .and_then(|m| materials.get(m as usize).cloned());
    let mut volume = 0.0;
    let mut triangles = Vec::new();
    for prim in &primitives {
        let Some(position) = prim
            .get("attributes")
            .and_then(|a| a.get("POSITION"))
            .and_then(|v| v.as_u64())
            .map(|i| i as usize)
        else {
            continue;
        };
        budget.read_accessor(doc, bin, position)?;
        let Some(pos) = leer_vec3(doc, bin, position) else {
            continue;
        };
        let points: Vec<[f64; 3]> = pos.iter().map(|q| transformar(world, *q)).collect();
        let index_accessor = prim
            .get("indices")
            .and_then(|v| v.as_u64())
            .map(|i| i as usize);
        if let Some(i) = index_accessor {
            budget.read_accessor(doc, bin, i)?;
        }
        let indices = index_accessor
            .and_then(|i| leer_escalares(doc, bin, i))
            .unwrap_or_else(|| (0..points.len() as u32).collect());
        budget.measure_triangles(indices.len() / 3)?;
        for tri in indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
            if a >= points.len() || b >= points.len() || c >= points.len() {
                continue;
            }
            let (p, q, r) = (points[a], points[b], points[c]);
            // A huge node matrix turns finite vertices into infinities that never weld, and the
            // welder then compares every point with every other.
            if [p, q, r].iter().flatten().any(|v| !v.is_finite()) {
                continue;
            }
            volume += (p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0])
                + p[2] * (q[0] * r[1] - q[1] * r[0]))
                / 6.0;
            triangles.push([p, q, r]);
        }
    }
    Ok(MeshObject {
        name: nombre_o_indice(node, index),
        part: text("redes_parte"),
        material: text("redes_material").or(gltf_material),
        pieces: extra("redes_piezas").and_then(|v| v.as_f64()),
        volume_m3: volume.abs(),
        open_edges: non_manifold_edges(&triangles),
        triangles: triangles.len(),
        bounds: z_up_bounds(&triangles),
    })
}

fn z_up_bounds(triangles: &[[[f64; 3]; 3]]) -> Option<[[f64; 3]; 2]> {
    let mut corners = triangles.iter().flatten().map(|p| de_y_arriba(*p));
    let first = corners.next()?;
    Some(corners.fold([first, first], |[lo, hi], p| {
        [
            std::array::from_fn(|i| lo[i].min(p[i])),
            std::array::from_fn(|i| hi[i].max(p[i])),
        ]
    }))
}

fn arista(p: [f64; 3], q: [f64; 3]) -> (i64, i64, i64, i64, i64, i64) {
    let k = 10_000.0;
    let a = (
        (p[0] * k).round() as i64,
        (p[1] * k).round() as i64,
        (p[2] * k).round() as i64,
    );
    let b = (
        (q[0] * k).round() as i64,
        (q[1] * k).round() as i64,
        (q[2] * k).round() as i64,
    );
    if a <= b {
        (a.0, a.1, a.2, b.0, b.1, b.2)
    } else {
        (b.0, b.1, b.2, a.0, a.1, a.2)
    }
}

/// Grado de dureza de un aviso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gravedad {
    Info,
    Aviso,
    Error,
}

#[derive(Clone, Debug)]
pub struct Aviso {
    pub gravedad: Gravedad,
    pub texto: String,
}

/// Qué se espera del modelo para una familia (para validar escala y presupuesto).
#[derive(Clone, Copy, Debug)]
pub struct Expectativa {
    /// Tamaño máximo razonable en metros (la dimensión mayor).
    pub max_m: f64,
    /// Tamaño mínimo razonable en metros.
    pub min_m: f64,
    /// Triángulos máximos para el visor con GPU.
    pub max_triangulos: usize,
}

impl Expectativa {
    /// Valores por defecto para una pieza de red (válvula, pozo, cámara…).
    pub fn pieza() -> Expectativa {
        Expectativa {
            max_m: 30.0,
            min_m: 0.05,
            max_triangulos: 120_000,
        }
    }
    /// Valores para una planta de tratamiento.
    pub fn planta() -> Expectativa {
        Expectativa {
            max_m: 400.0,
            min_m: 2.0,
            max_triangulos: 400_000,
        }
    }
}

/// Lee un `.glb` y resume su contenido.
pub fn leer_glb(bytes: &[u8]) -> Result<Modelo, RedesError> {
    let (doc, bin) = glb_chunks(bytes)?;
    let mut modelo = Modelo {
        nombre: doc
            .get("asset")
            .and_then(|a| a.get("generator"))
            .and_then(|g| g.as_str())
            .unwrap_or("sin nombre")
            .to_string(),
        bbox: Bbox3::vacia(),
        ..Modelo::default()
    };

    let materiales = material_names(&doc);
    modelo.materiales = materiales.clone();

    if let Some(extras) = doc.get("asset").and_then(|a| a.get("extras")) {
        leer_extras(extras, "asset", &mut modelo.extras);
    }

    let mut pendientes: Vec<(usize, [f64; 16])> = root_nodes(&doc)
        .into_iter()
        .map(|i| (i, identidad()))
        .collect();
    let mut visitados = 0usize;

    while let Some((indice, padre)) = pendientes.pop() {
        visitados += 1;
        if visitados > 10_000 {
            modelo
                .avisos
                .push(redes_err!(GlbCycle, "demasiados nodos").to_string());
            break;
        }
        let Some(nodo) = doc.get("nodes").and_then(|n| n.get(indice)) else {
            continue;
        };
        let local = matriz_del_nodo(nodo);
        if modelo.giro.is_none()
            && let Some(giro) = nodo.get("rotation").and_then(|r| r.as_array())
            && giro.len() == 4
        {
            let q: Vec<f64> = giro.iter().filter_map(|v| v.as_f64()).collect();
            if q.len() == 4 {
                modelo.giro = Some([q[0], q[1], q[2], q[3]]);
            }
        }
        let mundo = multiplicar(padre, local);

        // Keyed by node (and mesh) name: a cover and a body both declare `redes_material`, and
        // with one shared prefix the last one read overwrote the other (docs/17 section 11.6).
        if let Some(extras) = nodo.get("extras") {
            let prefijo = format!("nodo.{}", nombre_o_indice(nodo, indice));
            leer_extras(extras, &prefijo, &mut modelo.extras);
        }
        if let Some(malla_id) = nodo.get("mesh").and_then(|m| m.as_u64())
            && let Some(malla) = doc.get("meshes").and_then(|m| m.get(malla_id as usize))
            && let Some(extras) = malla.get("extras")
        {
            let prefijo = format!("malla.{}", nombre_o_indice(malla, malla_id as usize));
            leer_extras(extras, &prefijo, &mut modelo.extras);
        }

        if let Some(malla) = nodo.get("mesh").and_then(|m| m.as_u64()) {
            leer_malla(&doc, bin, malla as usize, &mundo, &materiales, &mut modelo);
        }
        if let Some(hijos) = nodo.get("children").and_then(|c| c.as_array()) {
            for h in hijos.iter().filter_map(|v| v.as_u64()) {
                pendientes.push((h as usize, mundo));
            }
        }
    }

    if modelo.primitivas.is_empty() {
        modelo
            .avisos
            .push(redes_err!(GlbNoMeshes, "el archivo no contiene triángulos").to_string());
    }
    Ok(modelo)
}

/// The JSON document of a `.glb` and its binary chunk (empty when there is none: data URIs are
/// not supported).
fn glb_chunks(bytes: &[u8]) -> Result<(Value, &[u8]), RedesError> {
    if bytes.len() < 20 {
        return Err(redes_err!(GlbShort, "el archivo no tiene cabecera glTF"));
    }
    let magia = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if magia != 0x4654_6C67 {
        return Err(redes_err!(GlbMagic, "no es un .glb (¿un .gltf de texto?)"));
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 {
        return Err(redes_err!(GlbVersion, "glTF {version}, se espera 2"));
    }
    let total = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    if total > bytes.len() {
        return Err(redes_err!(
            GlbTruncated,
            "declara {total} bytes y hay {}",
            bytes.len()
        ));
    }
    let largo_json = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    if 20 + largo_json > bytes.len() {
        return Err(redes_err!(GlbJson, "el bloque JSON se sale del archivo"));
    }
    let json = std::str::from_utf8(&bytes[20..20 + largo_json])
        .map_err(|e| redes_err!(GlbJson, "{e}"))?
        .trim_end_matches([' ', '\0'])
        .to_string();
    let doc: Value = serde_json::from_str(&json).map_err(|e| redes_err!(GlbJson, "{e}"))?;
    let mut bin: &[u8] = &[];
    let offset_bin = 20 + largo_json;
    if offset_bin + 8 <= bytes.len() {
        let largo = u32::from_le_bytes([
            bytes[offset_bin],
            bytes[offset_bin + 1],
            bytes[offset_bin + 2],
            bytes[offset_bin + 3],
        ]) as usize;
        let tipo = u32::from_le_bytes([
            bytes[offset_bin + 4],
            bytes[offset_bin + 5],
            bytes[offset_bin + 6],
            bytes[offset_bin + 7],
        ]);
        if tipo == 0x004E_4942 && offset_bin + 8 + largo <= bytes.len() {
            bin = &bytes[offset_bin + 8..offset_bin + 8 + largo];
        }
    }
    Ok((doc, bin))
}

/// The materials by index, named `material_<i>` when they have no name.
fn material_names(doc: &Value) -> Vec<String> {
    doc.get("materials")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(i, m)| {
                    m.get("name")
                        .and_then(|n| n.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("material_{i}"))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The nodes of the first scene; every node without scenes.
fn root_nodes(doc: &Value) -> Vec<usize> {
    let escenas = doc.get("scenes").and_then(|s| s.as_array());
    match escenas.and_then(|s| s.first()).and_then(|s| s.get("nodes")) {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_u64())
            .map(|v| v as usize)
            .collect(),
        _ => (0..doc
            .get("nodes")
            .and_then(|n| n.as_array())
            .map(|a| a.len())
            .unwrap_or(0))
            .collect(),
    }
}

fn leer_malla(
    doc: &Value,
    bin: &[u8],
    indice: usize,
    mundo: &[f64; 16],
    materiales: &[String],
    modelo: &mut Modelo,
) {
    let Some(malla) = doc.get("meshes").and_then(|m| m.get(indice)) else {
        return;
    };
    let nombre_malla = malla
        .get("name")
        .and_then(|n| n.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("malla_{indice}"));
    let Some(prims) = malla.get("primitives").and_then(|p| p.as_array()) else {
        return;
    };
    for (i, prim) in prims.iter().enumerate() {
        let mut p = Primitiva {
            nombre: format!("{nombre_malla}[{i}]"),
            bbox: Bbox3::vacia(),
            ..Primitiva::default()
        };
        let atributos = prim.get("attributes");
        let posiciones = atributos
            .and_then(|a| a.get("POSITION"))
            .and_then(|v| v.as_u64())
            .and_then(|idx| leer_vec3(doc, bin, idx as usize));
        let Some(posiciones) = posiciones else {
            modelo.avisos.push(
                redes_err!(
                    GlbPositions,
                    "la primitiva {} no tiene POSITION legible",
                    p.nombre
                )
                .to_string(),
            );
            continue;
        };
        p.vertices = posiciones.len();
        p.con_normales = atributos
            .map(|a| a.get("NORMAL").is_some())
            .unwrap_or(false);
        p.con_colores = atributos
            .map(|a| a.get("COLOR_0").is_some())
            .unwrap_or(false);
        p.material = prim.get("material").and_then(|m| m.as_u64()).map(|m| {
            materiales
                .get(m as usize)
                .cloned()
                .unwrap_or_else(|| format!("material_{m}"))
        });

        // Índices (si no hay, se toman los vértices en orden).
        let indices = prim
            .get("indices")
            .and_then(|v| v.as_u64())
            .and_then(|idx| leer_escalares(doc, bin, idx as usize));
        let tri = match &indices {
            Some(ix) => ix.len() / 3,
            None => posiciones.len() / 3,
        };
        p.triangulos = tri;

        for pos in &posiciones {
            let m = de_y_arriba(transformar(mundo, *pos));
            p.bbox.add(m);
            modelo.bbox.add(m);
        }
        modelo.triangulos += tri;
        modelo.primitivas.push(p);
    }
}

fn leer_vec3(doc: &Value, bin: &[u8], indice: usize) -> Option<Vec<[f64; 3]>> {
    let (datos, cuenta) = datos_del_accessor(doc, bin, indice, 3)?;
    let mut out = Vec::with_capacity(capacity_for(cuenta, datos, 12));
    for i in 0..cuenta {
        let base = i * 12;
        if base + 12 > datos.len() {
            break;
        }
        let x = f32::from_le_bytes([
            datos[base],
            datos[base + 1],
            datos[base + 2],
            datos[base + 3],
        ]);
        let y = f32::from_le_bytes([
            datos[base + 4],
            datos[base + 5],
            datos[base + 6],
            datos[base + 7],
        ]);
        let z = f32::from_le_bytes([
            datos[base + 8],
            datos[base + 9],
            datos[base + 10],
            datos[base + 11],
        ]);
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return None;
        }
        out.push([x as f64, y as f64, z as f64]);
    }
    Some(out)
}

fn leer_escalares(doc: &Value, bin: &[u8], indice: usize) -> Option<Vec<u32>> {
    let acc = doc.get("accessors")?.get(indice)?;
    let tipo = acc.get("componentType")?.as_u64()?;
    let cuenta = acc.get("count")?.as_u64()? as usize;
    let datos = datos_crudos(doc, bin, indice)?;
    let mut out = Vec::with_capacity(capacity_for(cuenta, datos, 1));
    match tipo {
        5123 => {
            for i in 0..cuenta {
                let b = i * 2;
                if b + 2 > datos.len() {
                    break;
                }
                out.push(u16::from_le_bytes([datos[b], datos[b + 1]]) as u32);
            }
        }
        5125 => {
            for i in 0..cuenta {
                let b = i * 4;
                if b + 4 > datos.len() {
                    break;
                }
                out.push(u32::from_le_bytes([
                    datos[b],
                    datos[b + 1],
                    datos[b + 2],
                    datos[b + 3],
                ]));
            }
        }
        5121 => out.extend(datos.iter().take(cuenta).map(|v| *v as u32)),
        _ => return None,
    }
    Some(out)
}

/// Room for the elements the bytes can hold, not for the `count` the file claims: a `.glb` that
/// said 2³² elements asked for 96 GiB and aborted the process (F15-10).
fn capacity_for(count: usize, bytes: &[u8], min_element_bytes: usize) -> usize {
    count.min(bytes.len() / min_element_bytes)
}

/// Datos crudos del accessor y su número de elementos.
fn datos_del_accessor<'a>(
    doc: &Value,
    bin: &'a [u8],
    indice: usize,
    componentes: usize,
) -> Option<(&'a [u8], usize)> {
    let acc = doc.get("accessors")?.get(indice)?;
    if acc.get("componentType")?.as_u64()? != 5126 {
        return None;
    }
    let tipo = acc.get("type")?.as_str()?;
    let esperado = match tipo {
        "VEC3" => 3,
        "SCALAR" => 1,
        _ => return None,
    };
    if esperado != componentes {
        return None;
    }
    let cuenta = acc.get("count")?.as_u64()? as usize;
    let datos = datos_crudos(doc, bin, indice)?;
    Some((datos, cuenta))
}

fn datos_crudos<'a>(doc: &Value, bin: &'a [u8], indice: usize) -> Option<&'a [u8]> {
    let acc = doc.get("accessors")?.get(indice)?;
    let vista = doc
        .get("bufferViews")?
        .get(acc.get("bufferView")?.as_u64()? as usize)?;
    let offset_vista = vista
        .get("byteOffset")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let offset_acc = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let largo = vista.get("byteLength")?.as_u64()? as usize;
    let inicio = offset_vista.saturating_add(offset_acc);
    let fin = offset_vista.saturating_add(largo).min(bin.len());
    if inicio >= fin {
        return None;
    }
    Some(&bin[inicio..fin])
}

/// Convierte de Y-arriba (glTF) a Z-arriba (la aplicación).
fn de_y_arriba(p: [f64; 3]) -> [f64; 3] {
    [p[0], -p[2], p[1]]
}

fn identidad() -> [f64; 16] {
    let mut m = [0.0; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

/// A node's `translation`, `scale` or `rotation`. One of another length is ignored like a
/// `matrix` that is not 16 long: a malformed `.glb` used to panic here (F15-10).
fn node_floats<const N: usize>(nodo: &Value, key: &str, default: [f64; N]) -> [f64; N] {
    match nodo.get(key).and_then(|v| v.as_array()) {
        Some(a) if a.len() == N => std::array::from_fn(|i| a[i].as_f64().unwrap_or(default[i])),
        _ => default,
    }
}

fn matriz_del_nodo(nodo: &Value) -> [f64; 16] {
    if let Some(m) = nodo.get("matrix").and_then(|m| m.as_array())
        && m.len() == 16
    {
        let mut out = [0.0; 16];
        for i in 0..16 {
            out[i] = m[i].as_f64().unwrap_or(0.0);
        }
        return out;
    }
    let t = node_floats(nodo, "translation", [0.0; 3]);
    let s = node_floats(nodo, "scale", [1.0; 3]);
    let q = node_floats(nodo, "rotation", [0.0, 0.0, 0.0, 1.0]);
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let r = [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y - z * w),
        2.0 * (x * z + y * w),
        2.0 * (x * y + z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z - x * w),
        2.0 * (x * z - y * w),
        2.0 * (y * z + x * w),
        1.0 - 2.0 * (x * x + y * y),
    ];
    // Columna mayor, como glTF: la columna c es (R[0][c], R[1][c], R[2][c]).
    // `r` está en filas, así que hay que transponer al empaquetar (si no, se aplica la
    // rotación inversa y el modelo sale del revés).
    [
        r[0] * s[0],
        r[3] * s[0],
        r[6] * s[0],
        0.0,
        r[1] * s[1],
        r[4] * s[1],
        r[7] * s[1],
        0.0,
        r[2] * s[2],
        r[5] * s[2],
        r[8] * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ]
}

fn multiplicar(a: [f64; 16], b: [f64; 16]) -> [f64; 16] {
    let mut out = [0.0; 16];
    for col in 0..4 {
        for row in 0..4 {
            let mut suma = 0.0;
            for k in 0..4 {
                suma += a[k * 4 + row] * b[col * 4 + k];
            }
            out[col * 4 + row] = suma;
        }
    }
    out
}

fn transformar(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    ]
}

/// Revisa un modelo contra lo que espera la familia (escala, presupuesto, origen).
pub fn revisar(modelo: &Modelo, esperado: Expectativa) -> Vec<Aviso> {
    let mut out = Vec::new();
    let d = modelo.bbox.dimensiones();
    let mayor = d[0].max(d[1]).max(d[2]);
    let menor = d[0].min(d[1]).min(d[2]);

    if !mayor.is_finite() || mayor <= 0.0 {
        out.push(Aviso {
            gravedad: Gravedad::Error,
            texto: "el modelo no tiene volumen".into(),
        });
        return out;
    }
    if mayor > esperado.max_m {
        out.push(Aviso {
            gravedad: Gravedad::Error,
            texto: format!(
                "mide {mayor:.1} m; para esta familia el máximo es {:.1} m (¿está en milímetros o en otra escala?)",
                esperado.max_m
            ),
        });
    }
    if menor < esperado.min_m {
        out.push(Aviso {
            gravedad: Gravedad::Aviso,
            texto: format!("la dimensión menor es {menor:.3} m; parece demasiado pequeño"),
        });
    }
    if modelo.triangulos > esperado.max_triangulos {
        out.push(Aviso {
            gravedad: Gravedad::Aviso,
            texto: format!(
                "{} triángulos; el visor va cómodo hasta {} (habría que simplificar)",
                modelo.triangulos, esperado.max_triangulos
            ),
        });
    }
    // Origen: la base debe apoyar en z = 0 y el centro en planta estar cerca de (0,0).
    let c = modelo.bbox.centro();
    if modelo.bbox.min[2].abs() > 0.05 {
        out.push(Aviso {
            gravedad: Gravedad::Aviso,
            texto: format!(
                "la base está a {:.3} m de z=0: conviene poner el origen en la base",
                modelo.bbox.min[2]
            ),
        });
    }
    if c[0].abs() > 0.5 || c[1].abs() > 0.5 {
        out.push(Aviso {
            gravedad: Gravedad::Info,
            texto: format!(
                "el centro en planta está en ({:.2}, {:.2}); se puede centrar al colocar",
                c[0], c[1]
            ),
        });
    }
    if let Some(q) = modelo.giro {
        // Giro de −90° en X: X≈-0.707, W≈0.707 (Y-arriba de glTF → Z-arriba de Blender).
        if (q[0] + std::f64::consts::FRAC_1_SQRT_2).abs() < 0.02 && q[3].abs() > 0.7 {
            out.push(Aviso {
                gravedad: Gravedad::Info,
                texto: "el nodo raíz gira −90° en X: el modelo viene en Y-arriba (normal en glTF)"
                    .into(),
            });
        }
    }
    if modelo.materiales.is_empty() {
        out.push(Aviso {
            gravedad: Gravedad::Info,
            texto: "sin materiales: se usará el color de la familia".into(),
        });
    }
    out
}

/// Triángulo leído de un `.glb`, ya en coordenadas de la aplicación (Z-arriba).
#[derive(Clone, Copy, Debug)]
pub struct TrianguloLeido {
    pub pos: [[f64; 3]; 3],
    pub color: Option<[f32; 3]>,
    /// The unit normal at each corner from the primitive's `NORMAL`, in the same frame as `pos`;
    /// `None` when the primitive has none (or one of the three is unusable).
    pub normals: Option<[[f64; 3]; 3]>,
}

impl TrianguloLeido {
    /// The normal at each corner: the `.glb`'s own when it has them, so a round part baked with
    /// smooth shading is drawn smooth (F20-07e), else the face's.
    pub fn corner_normals(&self) -> [[f32; 3]; 3] {
        match self.normals {
            Some(n) => n.map(|v| v.map(|c| c as f32)),
            None => [self.face_normal(); 3],
        }
    }

    fn face_normal(&self) -> [f32; 3] {
        let [a, b, c] = self.pos;
        let u = [0, 1, 2].map(|k| b[k] - a[k]);
        let v = [0, 1, 2].map(|k| c[k] - a[k]);
        unit(cross(u, v)).map_or([0.0, 0.0, 1.0], |n| n.map(|c| c as f32))
    }
}

fn cross(u: [f64; 3], v: [f64; 3]) -> [f64; 3] {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len.is_finite() && len > 1e-12).then(|| v.map(|c| c / len))
}

/// What carries a normal through a node transform: the inverse transpose of its linear part, up to
/// a positive factor (the columns of the cofactor matrix, signed by the determinant so a mirror
/// keeps the normal on its side). `None` when the transform flattens space.
fn normal_matrix(m: &[f64; 16]) -> Option<[[f64; 3]; 3]> {
    let column = |c: usize| [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]];
    let (a0, a1, a2) = (column(0), column(1), column(2));
    let cofactors = [cross(a1, a2), cross(a2, a0), cross(a0, a1)];
    let det = a0[0] * cofactors[0][0] + a0[1] * cofactors[0][1] + a0[2] * cofactors[0][2];
    if !det.is_finite() || det.abs() <= 1e-12 {
        return None;
    }
    Some(cofactors.map(|c| c.map(|v| v * det.signum())))
}

/// The primitive's `NORMAL`, carried to the world frame (Z up) and made unit; `None` per vertex
/// whose normal is unusable, and for the whole primitive if it has none.
fn world_normals(
    doc: &Value,
    bin: &[u8],
    atributos: Option<&Value>,
    mundo: &[f64; 16],
) -> Option<Vec<Option<[f64; 3]>>> {
    let indice = atributos?.get("NORMAL")?.as_u64()?;
    let normals = leer_vec3(doc, bin, indice as usize)?;
    let [c0, c1, c2] = normal_matrix(mundo)?;
    Some(
        normals
            .iter()
            .map(|n| {
                let v = [0, 1, 2].map(|k| c0[k] * n[0] + c1[k] * n[1] + c2[k] * n[2]);
                unit(de_y_arriba(v))
            })
            .collect(),
    )
}

/// Resultado de normalizar un modelo.
#[derive(Clone, Debug, Default)]
pub struct Normalizacion {
    pub triangulos: usize,
    /// Escala aplicada (1.0 si no se pidió).
    pub escala: f64,
    /// Centro en planta que tenía el modelo antes de centrarlo.
    pub centro_previo: [f64; 3],
    /// Cota de la base antes de apoyarla en z = 0.
    pub base_previa: f64,
    /// Caja resultante tras normalizar.
    pub bbox: Bbox3,
    pub materiales: Vec<String>,
}

/// Extrae los triángulos de un `.glb` aplicando la transformación de los nodos.
pub fn triangulos_de_glb(bytes: &[u8]) -> Result<Vec<TrianguloLeido>, RedesError> {
    let mut out = Vec::new();
    visit_glb_triangles(bytes, |_, t| out.push(t))?;
    Ok(out)
}

/// The triangles of a `.glb` grouped by part: the `redes_parte` extra of their node (what the
/// recipes write), or the node name. A baked pipe is drawn by parts (docs/familias/F17-04).
pub fn triangles_by_part(
    bytes: &[u8],
) -> Result<std::collections::BTreeMap<String, Vec<TrianguloLeido>>, RedesError> {
    let mut out: std::collections::BTreeMap<String, Vec<TrianguloLeido>> = Default::default();
    visit_glb_triangles(bytes, |node, t| {
        let part = node
            .get("extras")
            .and_then(|e| e.get("redes_parte"))
            .or_else(|| node.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        out.entry(part.to_string()).or_default().push(t);
    })?;
    Ok(out)
}

fn visit_glb_triangles(
    bytes: &[u8],
    mut visit: impl FnMut(&Value, TrianguloLeido),
) -> Result<(), RedesError> {
    let (doc, bin) = abrir_glb(bytes)?;
    let materiales = doc
        .get("materials")
        .and_then(|m| m.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let _ = materiales;

    let mut any = false;
    let raices: Vec<usize> = match doc
        .get("scenes")
        .and_then(|s| s.as_array())
        .and_then(|s| s.first())
        .and_then(|s| s.get("nodes"))
    {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_u64())
            .map(|v| v as usize)
            .collect(),
        _ => (0..doc
            .get("nodes")
            .and_then(|n| n.as_array())
            .map(|a| a.len())
            .unwrap_or(0))
            .collect(),
    };
    let mut pendientes: Vec<(usize, [f64; 16])> =
        raices.into_iter().map(|i| (i, identidad())).collect();
    let mut visitados = 0;
    while let Some((indice, padre)) = pendientes.pop() {
        visitados += 1;
        if visitados > 10_000 {
            return Err(redes_err!(
                GlbCycle,
                "jerarquía de nodos demasiado profunda o circular"
            ));
        }
        let Some(nodo) = doc.get("nodes").and_then(|n| n.get(indice)) else {
            continue;
        };
        let mundo = multiplicar(padre, matriz_del_nodo(nodo));
        if let Some(malla) = nodo.get("mesh").and_then(|m| m.as_u64())
            && let Some(prims) = doc
                .get("meshes")
                .and_then(|m| m.get(malla as usize))
                .and_then(|m| m.get("primitives"))
                .and_then(|p| p.as_array())
        {
            for prim in prims {
                let atributos = prim.get("attributes");
                let Some(posiciones) = atributos
                    .and_then(|a| a.get("POSITION"))
                    .and_then(|v| v.as_u64())
                    .and_then(|i| leer_vec3(&doc, bin, i as usize))
                else {
                    continue;
                };
                let colores = atributos
                    .and_then(|a| a.get("COLOR_0"))
                    .and_then(|v| v.as_u64())
                    .and_then(|i| leer_colores(&doc, bin, i as usize));
                // Blender exports colour as the material's base colour, not per vertex.
                let color_material = color_base_del_material(&doc, prim);
                let indices = prim
                    .get("indices")
                    .and_then(|v| v.as_u64())
                    .and_then(|i| leer_escalares(&doc, bin, i as usize));

                let normales = world_normals(&doc, bin, atributos, &mundo).unwrap_or_default();
                let corner_normal = |i: usize| normales.get(i).copied().flatten();
                let mut mundo_pos: Vec<[f64; 3]> = posiciones
                    .iter()
                    .map(|p| de_y_arriba(transformar(&mundo, *p)))
                    .collect();
                // Si no hay índices, el orden es el de los vértices.
                let lista: Vec<u32> = match indices {
                    Some(ix) => ix,
                    None => (0..mundo_pos.len() as u32).collect(),
                };
                for trozo in lista.chunks(3) {
                    if trozo.len() < 3 {
                        break;
                    }
                    let (a, b, c) = (trozo[0] as usize, trozo[1] as usize, trozo[2] as usize);
                    if a >= mundo_pos.len() || b >= mundo_pos.len() || c >= mundo_pos.len() {
                        continue;
                    }
                    let color = colores
                        .as_ref()
                        .and_then(|cs| cs.get(a).or_else(|| cs.first()).copied())
                        .or(color_material);
                    any = true;
                    visit(
                        nodo,
                        TrianguloLeido {
                            pos: [mundo_pos[a], mundo_pos[b], mundo_pos[c]],
                            color,
                            normals: corner_normal(a)
                                .zip(corner_normal(b))
                                .zip(corner_normal(c))
                                .map(|((na, nb), nc)| [na, nb, nc]),
                        },
                    );
                }
                mundo_pos.clear();
            }
        }
        if let Some(hijos) = nodo.get("children").and_then(|c| c.as_array()) {
            for h in hijos.iter().filter_map(|v| v.as_u64()) {
                pendientes.push((h as usize, mundo));
            }
        }
    }
    if !any {
        return Err(redes_err!(GlbNoMeshes, "el archivo no contiene triángulos"));
    }
    Ok(())
}

fn color_base_del_material(doc: &Value, prim: &Value) -> Option<[f32; 3]> {
    let indice = prim.get("material")?.as_u64()? as usize;
    let factor = doc
        .get("materials")?
        .get(indice)?
        .get("pbrMetallicRoughness")?
        .get("baseColorFactor")?
        .as_array()?;
    let canal = |i: usize| factor.get(i).and_then(|v| v.as_f64()).map(|v| v as f32);
    Some([canal(0)?, canal(1)?, canal(2)?])
}

fn leer_colores(doc: &Value, bin: &[u8], indice: usize) -> Option<Vec<[f32; 3]>> {
    let acc = doc.get("accessors")?.get(indice)?;
    let componentes = match acc.get("type")?.as_str()? {
        "VEC3" => 3,
        "VEC4" => 4,
        _ => return None,
    };
    let tipo = acc.get("componentType")?.as_u64()?;
    let cuenta = acc.get("count")?.as_u64()? as usize;
    let datos = datos_crudos(doc, bin, indice)?;
    let mut out = Vec::with_capacity(capacity_for(cuenta, datos, componentes));
    match tipo {
        5126 => {
            for i in 0..cuenta {
                let base = i * componentes * 4;
                if base + componentes * 4 > datos.len() {
                    break;
                }
                let leer = |k: usize| {
                    let o = base + k * 4;
                    f32::from_le_bytes([datos[o], datos[o + 1], datos[o + 2], datos[o + 3]])
                };
                out.push([leer(0), leer(1), leer(2)]);
            }
        }
        5121 => {
            for i in 0..cuenta {
                let base = i * componentes;
                if base + componentes > datos.len() {
                    break;
                }
                out.push([
                    datos[base] as f32 / 255.0,
                    datos[base + 1] as f32 / 255.0,
                    datos[base + 2] as f32 / 255.0,
                ]);
            }
        }
        _ => return None,
    }
    Some(out)
}

/// Normaliza un `.glb` para el visor: centra en planta, apoya la base en `z = 0`, aplica la
/// escala pedida y devuelve el binario reescrito junto con lo que se cambió.
///
/// El color por defecto se usa cuando el modelo no trae `COLOR_0`.
pub fn normalizar_glb(
    bytes: &[u8],
    escala: f64,
    color_defecto: [f32; 3],
) -> Result<(Vec<u8>, Normalizacion), RedesError> {
    let tris = triangulos_de_glb(bytes)?;
    let mut bbox = Bbox3::vacia();
    for t in &tris {
        for p in t.pos {
            bbox.add(p);
        }
    }
    let centro = bbox.centro();
    let base = bbox.min[2];
    let k = if escala.is_finite() && escala > 0.0 {
        escala
    } else {
        1.0
    };

    let mut por_familia: std::collections::BTreeMap<String, Vec<crate::glb::Vertice>> =
        std::collections::BTreeMap::new();
    let mut nuevo_bbox = Bbox3::vacia();
    for t in &tris {
        let mut p = [[0f32; 3]; 3];
        for (i, q) in t.pos.iter().enumerate() {
            let x = (q[0] - centro[0]) * k;
            let y = (q[1] - centro[1]) * k;
            let z = (q[2] - base) * k;
            p[i] = [x as f32, y as f32, z as f32];
            nuevo_bbox.add([x, y, z]);
        }
        // Moving and scaling by the same factor on every axis leaves the normals as they are.
        let normals = t.corner_normals();
        let color = t.color.unwrap_or(color_defecto);
        let destino = por_familia.entry("modelo".to_string()).or_default();
        for (pos, normal) in p.into_iter().zip(normals) {
            destino.push(crate::glb::Vertice { pos, normal, color });
        }
    }
    let glb =
        crate::glb::glb_desde_vertices(&por_familia).map_err(|e| redes_err!(IoTooLarge, "{e}"))?;
    Ok((
        glb,
        Normalizacion {
            triangulos: tris.len(),
            escala: k,
            centro_previo: centro,
            base_previa: base,
            bbox: nuevo_bbox,
            materiales: vec!["modelo".to_string()],
        },
    ))
}

/// Points declared as *empties* in the `.glb`, by node name, in the mesh frame (Z up, the same
/// frame [`triangulos_de_glb`] returns, with every parent transform applied).
///
/// A node without mesh counts when its name contains `entrada`, `salida`, `boca` (a port of a bent
/// piece, F20-13), `cielo`, `rebose`, `desague` or `solera` (case-insensitive). The key is the whole name, so a manhole with three
/// inlets keeps three anchors (`entrada__TR-1`, `entrada__TR-2`…).
pub fn anclas_de_glb(
    bytes: &[u8],
) -> Result<std::collections::BTreeMap<String, [f32; 3]>, RedesError> {
    let (doc, _) = abrir_glb(bytes)?;
    Ok(anclas_desde_doc(&doc))
}

/// Names that count as a connection point, plus the invert reference of a baked piece.
const NOMBRES_ANCLA: &[&str] = &[
    "entrada",
    "salida",
    crate::port_frame::NEUTRAL_PORT,
    "cielo",
    "rebose",
    "desague",
    "desagüe",
    ANCLA_SOLERA,
];

/// Anchor at the invert of a piece (bottom of the channel). A piece that declares it sits with
/// this point on the object's invert elevation; one that does not, with its base on the rim.
pub const ANCLA_SOLERA: &str = "solera";

fn anclas_desde_doc(doc: &Value) -> std::collections::BTreeMap<String, [f32; 3]> {
    let mut out = std::collections::BTreeMap::new();
    let Some(nodos) = doc.get("nodes").and_then(|n| n.as_array()) else {
        return out;
    };
    let raices: Vec<usize> = match doc
        .get("scenes")
        .and_then(|s| s.as_array())
        .and_then(|s| s.first())
        .and_then(|s| s.get("nodes"))
    {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_u64())
            .map(|v| v as usize)
            .collect(),
        _ => (0..nodos.len()).collect(),
    };
    let mut pendientes: Vec<(usize, [f64; 16])> =
        raices.into_iter().map(|i| (i, identidad())).collect();
    let mut visitados = 0;
    while let Some((indice, padre)) = pendientes.pop() {
        visitados += 1;
        if visitados > 10_000 {
            break;
        }
        let Some(n) = nodos.get(indice) else { continue };
        let mundo = multiplicar(padre, matriz_del_nodo(n));
        let nombre = n.get("name").and_then(|x| x.as_str()).unwrap_or("");
        let minusculas = nombre.to_lowercase();
        if n.get("mesh").is_none() && NOMBRES_ANCLA.iter().any(|k| minusculas.contains(k)) {
            let p = de_y_arriba(transformar(&mundo, [0.0, 0.0, 0.0]));
            out.insert(nombre.to_string(), [p[0] as f32, p[1] as f32, p[2] as f32]);
        }
        if let Some(hijos) = n.get("children").and_then(|c| c.as_array()) {
            for h in hijos.iter().filter_map(|v| v.as_u64()) {
                pendientes.push((h as usize, mundo));
            }
        }
    }
    out
}

/// Anchors moved like the vertices when a model is normalised (centred in plan, base at z = 0).
pub fn anclas_normalizadas(
    anclas: std::collections::BTreeMap<String, [f32; 3]>,
    info: &Normalizacion,
) -> std::collections::BTreeMap<String, [f32; 3]> {
    let k = info.escala;
    anclas
        .into_iter()
        .map(|(nombre, a)| {
            let p = [
                (a[0] as f64 - info.centro_previo[0]) * k,
                (a[1] as f64 - info.centro_previo[1]) * k,
                (a[2] as f64 - info.base_previa) * k,
            ];
            (nombre, [p[0] as f32, p[1] as f32, p[2] as f32])
        })
        .collect()
}

/// Elevation where z = 0 of a model goes for this object: its invert minus the height of the
/// piece's invert anchor, or the rim for a piece that declares none (docs/17 section F17-03).
pub fn cota_base_modelo(
    n: &crate::model::Node,
    anclas: &std::collections::BTreeMap<String, [f32; 3]>,
) -> f64 {
    match anclas.get(ANCLA_SOLERA) {
        Some(solera) => n.z_invert - solera[2] as f64,
        None => n.z_rim,
    }
}

fn abrir_glb(bytes: &[u8]) -> Result<(Value, &[u8]), RedesError> {
    if bytes.len() < 20 {
        return Err(redes_err!(GlbShort, "el archivo no tiene cabecera glTF"));
    }
    if u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) != 0x4654_6C67 {
        return Err(redes_err!(GlbMagic, "no es un .glb (¿un .gltf de texto?)"));
    }
    let largo_json = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    if 20 + largo_json > bytes.len() {
        return Err(redes_err!(GlbJson, "el bloque JSON se sale del archivo"));
    }
    let json = std::str::from_utf8(&bytes[20..20 + largo_json])
        .map_err(|e| redes_err!(GlbJson, "{e}"))?
        .trim_end_matches([' ', '\0']);
    let doc: Value = serde_json::from_str(json).map_err(|e| redes_err!(GlbJson, "{e}"))?;
    let mut bin: &[u8] = &[];
    let offset = 20 + largo_json;
    if offset + 8 <= bytes.len() {
        let largo = u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]) as usize;
        let tipo = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]);
        if tipo == 0x004E_4942 && offset + 8 + largo <= bytes.len() {
            bin = &bytes[offset + 8..offset + 8 + largo];
        }
    }
    Ok((doc, bin))
}

/// Una pieza de la biblioteca: un modelo propio asociado a una familia y subtipo.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Entrada {
    pub id: String,
    pub familia: String,
    #[serde(default)]
    pub subtipo: Option<String>,
    #[serde(default)]
    pub dn_mm: Option<u32>,
    /// Ruta relativa al manifiesto.
    pub archivo: String,
    pub escala: f64,
    pub triangulos: usize,
    pub dimensiones_m: [f64; 3],
    pub bytes: usize,
    /// Volumen medido de la malla (m³) al importar.
    #[serde(default)]
    pub volumen_m3: Option<f64>,
    /// Área de superficie medida (m²).
    #[serde(default)]
    pub area_m2: Option<f64>,
    /// La malla cierra (sin aristas de un solo triángulo).
    #[serde(default)]
    pub cerrada: Option<bool>,
    /// Puntos de conexión que el modelo declara con empties (`entrada`, `salida`, `cielo`…).
    ///
    /// Ya normalizados como los vértices: centrados en planta y con la base en z = 0, de modo que
    /// se colocan con la misma transformación que la malla.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub anclas: std::collections::BTreeMap<String, [f32; 3]>,
    /// Datos maestros declarados en Blender (`extras` de glTF).
    #[serde(default)]
    pub extras: std::collections::BTreeMap<String, String>,
    /// Breakdown of a baked piece (D24): what its recipe wrote next to the `.glb`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub despiece: Vec<Component>,
    /// Why a user's own piece entered without breakdown (F20-15): the bill names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sin_despiece: Option<String>,
    #[serde(default)]
    pub licencia: Option<String>,
    #[serde(default)]
    pub autor: Option<String>,
}

/// Schema of the project's `biblioteca.json` (D135): `redes.biblioteca/1` names a library element
/// (`library_element`), not this list. No conversion from the old name (D10).
pub const PROJECT_LIBRARY_SCHEMA: &str = "redes.biblioteca.proyecto/1";

/// Manifiesto de la biblioteca del proyecto (`biblioteca.json`).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Biblioteca {
    pub schema: String,
    #[serde(default)]
    pub piezas: Vec<Entrada>,
}

impl Default for Biblioteca {
    fn default() -> Self {
        Biblioteca {
            schema: PROJECT_LIBRARY_SCHEMA.to_string(),
            piezas: Vec::new(),
        }
    }
}

impl Biblioteca {
    /// Carga el manifiesto; si no existe, devuelve uno vacío.
    pub fn cargar(ruta: &std::path::Path) -> Result<Biblioteca, RedesError> {
        Biblioteca::cargar_de(&crate::storage::DiskStorage, ruta)
    }

    /// [`Biblioteca::cargar`] from `storage` (F15-08b, D61).
    pub fn cargar_de(
        storage: &dyn Storage,
        ruta: &std::path::Path,
    ) -> Result<Biblioteca, RedesError> {
        if !storage.exists(ruta) {
            return Ok(Biblioteca::default());
        }
        let texto = storage
            .read_to_string(ruta)
            .map_err(|e| RedesError::io(&e))?;
        Biblioteca::from_text(&texto)
    }

    /// A manifest from its text, as the channel reads it through `Fuentes` (F15-14e).
    pub fn from_text(texto: &str) -> Result<Biblioteca, RedesError> {
        let b: Biblioteca = serde_json::from_str(texto.trim_start_matches('\u{feff}'))
            .map_err(|e| redes_err!(FormatParse, "{e}"))?;
        if b.schema != PROJECT_LIBRARY_SCHEMA {
            return Err(redes_err!(
                LibrarySchema,
                "esquema {} (se espera {PROJECT_LIBRARY_SCHEMA})",
                b.schema
            ));
        }
        // A piece's file is read beside the manifest; one named to leave its folder never is
        // (audit SEG-02).
        for piece in &b.piezas {
            crate::storage::confined(&format!("piezas[{}].archivo", piece.id), &piece.archivo)?;
        }
        Ok(b)
    }

    /// Saves atomically: a reader finds the old manifest or the new one, never half of one.
    pub fn guardar(&self, ruta: &std::path::Path) -> Result<(), RedesError> {
        self.guardar_en(&crate::storage::DiskStorage, ruta)
    }

    /// [`Biblioteca::guardar`] into `storage`.
    pub fn guardar_en(
        &self,
        storage: &dyn Storage,
        ruta: &std::path::Path,
    ) -> Result<(), RedesError> {
        let texto =
            serde_json::to_string_pretty(self).map_err(|e| redes_err!(FormatParse, "{e}"))?;
        storage
            .write(ruta, texto.as_bytes())
            .map_err(|e| RedesError::io(&e))
    }

    /// Applies `change` to the manifest at `path` under its lock file: re-read, merged and saved
    /// atomically, so concurrent publishers of a shared library keep each other's pieces (F20-13).
    pub fn update_under_lock(
        path: &std::path::Path,
        change: impl FnOnce(&mut Biblioteca),
    ) -> Result<(), RedesError> {
        Biblioteca::update_under_lock_in(&crate::storage::DiskStorage, path, change)
    }

    /// [`Biblioteca::update_under_lock`] in `storage`, under its lock.
    pub fn update_under_lock_in(
        storage: &dyn Storage,
        path: &std::path::Path,
        change: impl FnOnce(&mut Biblioteca),
    ) -> Result<(), RedesError> {
        let _lock = storage.lock(path)?;
        let mut manifest = Biblioteca::cargar_de(storage, path)?;
        change(&mut manifest);
        manifest.guardar_en(storage, path)
    }

    /// Inserta o reemplaza por `id`.
    pub fn insertar(&mut self, entrada: Entrada) {
        match self.piezas.iter_mut().find(|e| e.id == entrada.id) {
            Some(slot) => *slot = entrada,
            None => self.piezas.push(entrada),
        }
        self.piezas.sort_by(|a, b| a.id.cmp(&b.id));
    }

    /// La entrada que corresponde a una familia y subtipo (y DN, si se indica).
    pub fn buscar(&self, familia: &str, subtipo: &str, dn_mm: Option<u32>) -> Option<&Entrada> {
        self.piezas.iter().find(|e| {
            e.familia == familia
                && e.subtipo.as_deref().map(|s| s == subtipo).unwrap_or(true)
                && match (dn_mm, e.dn_mm) {
                    (Some(a), Some(b)) => a == b,
                    (Some(_), None) => true,
                    _ => true,
                }
        })
    }
}

/// Color de material por defecto según la familia (cuando el modelo no trae `COLOR_0`).
pub fn color_sugerido(familia: &str) -> [f32; 3] {
    use crate::family_key::Family;
    if familia.starts_with("agua.") {
        return [0.36, 0.52, 0.68];
    }
    match Family::of(familia) {
        Some(Family::Manhole | Family::Chamber | Family::InspectionBox) => [0.62, 0.60, 0.56],
        Some(Family::SewerPipe | Family::Channel | Family::InvertedSiphon) => [0.70, 0.62, 0.48],
        Some(Family::Fitting | Family::Cover | Family::Ladder) => [0.48, 0.49, 0.52],
        _ => [0.60, 0.58, 0.55],
    }
}

/// One row of a piece's breakdown, as the recipe writes it and the manifest keeps it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Component {
    #[serde(rename = "componente")]
    pub name: String,
    #[serde(rename = "descripcion")]
    pub description: String,
    /// `None` is a quantity no datum gives, shown `—` with [`Component::reason`].
    #[serde(rename = "cantidad")]
    pub quantity: Option<f64>,
    #[serde(rename = "unidad")]
    pub unit: String,
    pub material: Option<String>,
    pub dn_mm: Option<u32>,
    #[serde(rename = "clase")]
    pub class: Option<String>,
    #[serde(rename = "fuente")]
    pub source: Option<String>,
    #[serde(rename = "motivo")]
    pub reason: Option<String>,
    /// The density the component is weighed with (D26, F15-11c): the one a user's piece declares
    /// for it, or the catalogue's that drew the piece. A recipe declares none.
    #[serde(rename = "densidad", default, skip_serializing_if = "Option::is_none")]
    pub density: Option<crate::model::Dato>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D135: `redes.biblioteca/1` is now an element's manifest, so the project's list under that
    /// name (or any other) is refused, not converted.
    #[test]
    fn the_project_manifest_is_read_only_under_its_own_schema() {
        let manifest = |schema: &str| format!(r#"{{"schema":"{schema}","piezas":[]}}"#);
        assert!(Biblioteca::from_text(&manifest(PROJECT_LIBRARY_SCHEMA)).is_ok());
        for other in ["redes.biblioteca/1", "redes.biblioteca.proyecto/2"] {
            let err = Biblioteca::from_text(&manifest(other)).unwrap_err();
            assert_eq!(
                err.code(),
                crate::error::ErrorCode::LibrarySchema,
                "{other}"
            );
        }
        assert_eq!(Biblioteca::default().schema, PROJECT_LIBRARY_SCHEMA);
    }

    /// The twelve triangles of an axis-aligned box from `lo` to `hi`, each face on its own.
    fn box_triangles(lo: [f64; 3], hi: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
        let corner = |i: usize| {
            [
                if i & 1 == 0 { lo[0] } else { hi[0] },
                if i & 2 == 0 { lo[1] } else { hi[1] },
                if i & 4 == 0 { lo[2] } else { hi[2] },
            ]
        };
        let faces = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        faces
            .iter()
            .flat_map(|[a, b, c, d]| {
                [
                    [corner(*a), corner(*b), corner(*c)],
                    [corner(*a), corner(*c), corner(*d)],
                ]
            })
            .collect()
    }

    #[test]
    fn a_closed_box_has_no_open_edge_and_a_missing_face_has_some() {
        let cube = box_triangles([0.0; 3], [0.1, 0.2, 0.3]);
        assert_eq!(non_manifold_edges(&cube), 0);
        assert!(non_manifold_edges(&cube[2..]) > 0);
    }

    /// Council of 01/12 on F20-15: a vertex whose copies fall on either side of the 0.1 mm
    /// rounding boundary is still one vertex, so a closed mesh does not read as open.
    #[test]
    fn copies_of_a_vertex_across_a_rounding_boundary_are_welded() {
        // Half a tolerance is where a rounding key splits; a whole one is where the weld grid does.
        for boundary in [0.5 * WELD_TOLERANCE_M, WELD_TOLERANCE_M] {
            let lo = boundary + 1e-9;
            let mut cube = box_triangles([lo, 0.0, 0.0], [0.1, 0.2, 0.3]);
            let mut nudged = 0;
            for t in cube.iter_mut().step_by(2) {
                for p in t.iter_mut().filter(|p| p[0] == lo) {
                    p[0] = boundary - 1e-9;
                    nudged += 1;
                }
            }
            assert!(nudged > 0);
            assert_eq!(non_manifold_edges(&cube), 0, "across {boundary}");
        }
    }

    /// An edge shared by three or more faces (two boxes touching along an edge, a fin) is
    /// non-manifold: its volume cannot be trusted either.
    #[test]
    fn an_edge_used_by_more_than_two_faces_is_not_closed() {
        let mut two = box_triangles([0.0; 3], [0.1, 0.1, 0.1]);
        two.extend(box_triangles([0.1, 0.1, 0.0], [0.2, 0.2, 0.1]));
        assert!(non_manifold_edges(&two) > 0);
        let mut fin = box_triangles([0.0; 3], [0.1, 0.1, 0.1]);
        fin.push([[0.0, 0.0, 0.1], [0.1, 0.0, 0.1], [0.05, -0.1, 0.2]]);
        assert!(non_manifold_edges(&fin) > 0);
    }

    #[test]
    fn ida_y_vuelta_del_exportador() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let glb = crate::gltf::exportar_glb(&p, crate::gltf::OpcionesGltf { con_terreno: false })
            .expect("cabe en un .glb");
        let m = leer_glb(&glb).expect("se lee lo que exportamos");
        assert!(m.triangulos > 1000, "triángulos: {}", m.triangulos);
        assert!(!m.primitivas.is_empty());
        let d = m.bbox.dimensiones();
        assert!(d[0] > 1.0 && d[0] < 500.0, "ancho fuera de rango: {d:?}");
        // El catálogo entero ocupa ~110 m: se valida con la expectativa de conjunto, no de pieza.
        let avisos = revisar(&m, Expectativa::planta());
        let errores: Vec<_> = avisos
            .iter()
            .filter(|a| a.gravedad == Gravedad::Error)
            .collect();
        assert!(errores.is_empty(), "errores inesperados: {errores:?}");
    }

    #[test]
    fn normalizar_centra_y_apoya_la_base() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let glb = crate::gltf::exportar_glb(&p, crate::gltf::OpcionesGltf { con_terreno: false })
            .expect("cabe en un .glb");
        let antes = leer_glb(&glb).expect("legible");
        let (norm, info) = normalizar_glb(&glb, 1.0, [0.6, 0.6, 0.6]).expect("normaliza");
        let despues = leer_glb(&norm).expect("el normalizado se vuelve a leer");
        assert_eq!(
            info.triangulos, antes.triangulos,
            "no se pierden triángulos"
        );
        let c = despues.bbox.centro();
        assert!(
            c[0].abs() < 0.01 && c[1].abs() < 0.01,
            "centro en planta: {c:?}"
        );
        assert!(
            despues.bbox.min[2].abs() < 0.01,
            "base en z=0: {:?}",
            despues.bbox.min
        );
        // La normalización informa la base del modelo original (no un valor cualquiera): debe
        // coincidir con el mínimo en z del glb de entrada.
        assert!(
            (info.base_previa - antes.bbox.min[2]).abs() < 1e-4,
            "base_previa {:?} vs min z original {:?}",
            info.base_previa,
            antes.bbox.min[2]
        );
        // Y es idempotente: normalizar lo ya normalizado no mueve nada.
        let (otra, info2) =
            normalizar_glb(&norm, 1.0, [0.6, 0.6, 0.6]).expect("normaliza otra vez");
        let b2 = leer_glb(&otra).expect("legible").bbox;
        assert!(info2.base_previa.abs() < 1e-4, "base ya en cero");
        for i in 0..3 {
            assert!(
                (b2.min[i] - despues.bbox.min[i]).abs() < 1e-4
                    && (b2.max[i] - despues.bbox.max[i]).abs() < 1e-4,
                "eje {i}: {:?} vs {:?}",
                b2,
                despues.bbox
            );
        }
    }

    #[test]
    fn normalizar_aplica_la_escala() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let glb = crate::gltf::exportar_glb(&p, crate::gltf::OpcionesGltf { con_terreno: false })
            .expect("cabe en un .glb");
        let (_, uno) = normalizar_glb(&glb, 1.0, [0.6, 0.6, 0.6]).expect("normaliza");
        let (_, medio) = normalizar_glb(&glb, 0.5, [0.6, 0.6, 0.6]).expect("normaliza");
        let d1 = uno.bbox.dimensiones()[0];
        let d2 = medio.bbox.dimensiones()[0];
        assert!((d2 - d1 * 0.5).abs() < 0.01, "{d2} vs {d1} * 0.5");
    }

    #[test]
    fn el_manifiesto_busca_por_familia_y_subtipo() {
        let mut b = Biblioteca::default();
        b.insertar(Entrada {
            id: "v1".into(),
            familia: "agua.valvula".into(),
            subtipo: Some("compuerta".into()),
            dn_mm: Some(200),
            archivo: "biblioteca/v1.glb".into(),
            escala: 1.0,
            triangulos: 100,
            dimensiones_m: [0.3, 0.6, 0.9],
            bytes: 1000,
            volumen_m3: Some(0.05),
            area_m2: Some(1.2),
            cerrada: Some(true),
            extras: Default::default(),
            anclas: Default::default(),
            despiece: Vec::new(),
            sin_despiece: None,
            licencia: None,
            autor: None,
        });
        assert!(b.buscar("agua.valvula", "compuerta", Some(200)).is_some());
        assert!(b.buscar("agua.valvula", "mariposa", Some(200)).is_none());
    }

    fn piece(id: &str) -> Entrada {
        Entrada {
            id: id.into(),
            familia: "comun.accesorio".into(),
            subtipo: Some("codo".into()),
            dn_mm: Some(110),
            archivo: format!("biblioteca/horneado/{id}.glb"),
            escala: 1.0,
            triangulos: 10,
            dimensiones_m: [0.1, 0.1, 0.1],
            bytes: 100,
            volumen_m3: None,
            area_m2: None,
            cerrada: None,
            extras: Default::default(),
            anclas: Default::default(),
            despiece: Vec::new(),
            sin_despiece: None,
            licencia: None,
            autor: None,
        }
    }

    /// F20-13 (consejo, B1/B3): projects publishing to the shared library at once keep each
    /// other's pieces, and nobody ever reads half a manifest.
    #[test]
    fn concurrent_publishers_keep_each_others_pieces() {
        let dir = crate::scratch::scratch_dir("manifiesto-concurrente");
        let path = dir.join("biblioteca.json");
        const PUBLISHERS: usize = 8;
        const PIECES_EACH: usize = 5;
        std::thread::scope(|s| {
            for t in 0..PUBLISHERS {
                let path = &path;
                s.spawn(move || {
                    for i in 0..PIECES_EACH {
                        Biblioteca::update_under_lock(path, |m| {
                            m.insertar(piece(&format!("p{t}-{i}")))
                        })
                        .unwrap();
                    }
                });
            }
        });
        let manifest = Biblioteca::cargar(&path).unwrap();
        assert_eq!(manifest.piezas.len(), PUBLISHERS * PIECES_EACH);
        assert!(!crate::atomic_file::FileLock::path_for(&path).exists());
    }

    /// F15-08b: the manifest loads, updates and saves in a storage without the disk; a missing
    /// one is empty.
    #[test]
    fn the_manifest_lives_in_any_storage() {
        let storage = crate::storage::MemoryStorage::new();
        let path = std::path::Path::new("lib/biblioteca.json");
        assert!(
            Biblioteca::cargar_de(&storage, path)
                .unwrap()
                .piezas
                .is_empty()
        );
        Biblioteca::update_under_lock_in(&storage, path, |m| m.insertar(piece("a"))).unwrap();
        Biblioteca::update_under_lock_in(&storage, path, |m| m.insertar(piece("b"))).unwrap();
        let manifest = Biblioteca::cargar_de(&storage, path).unwrap();
        let ids: Vec<&str> = manifest.piezas.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(storage.paths(), vec![path.to_path_buf()], "no lock file");
        let broken = storage.with(path, b"{".to_vec());
        assert!(Biblioteca::cargar_de(&broken, path).is_err());
    }

    #[test]
    fn el_volumen_de_un_cubo_es_exacto() {
        // Cubo de 2 m de lado construido a mano (12 triángulos).
        let mut m = std::collections::BTreeMap::new();
        let mut verts = Vec::new();
        let caras_tri =
            |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| vec![[a, b, c], [a, c, d]];
        let v = |x: f32, y: f32, z: f32| [x, y, z];
        let mut tris = Vec::new();
        // Cada cara del cubo [-1,1]^3.
        tris.extend(caras_tri(
            v(-1.0, -1.0, 1.0),
            v(1.0, -1.0, 1.0),
            v(1.0, 1.0, 1.0),
            v(-1.0, 1.0, 1.0),
        ));
        tris.extend(caras_tri(
            v(-1.0, -1.0, -1.0),
            v(-1.0, 1.0, -1.0),
            v(1.0, 1.0, -1.0),
            v(1.0, -1.0, -1.0),
        ));
        tris.extend(caras_tri(
            v(-1.0, -1.0, -1.0),
            v(1.0, -1.0, -1.0),
            v(1.0, -1.0, 1.0),
            v(-1.0, -1.0, 1.0),
        ));
        tris.extend(caras_tri(
            v(1.0, 1.0, -1.0),
            v(-1.0, 1.0, -1.0),
            v(-1.0, 1.0, 1.0),
            v(1.0, 1.0, 1.0),
        ));
        tris.extend(caras_tri(
            v(1.0, -1.0, -1.0),
            v(1.0, 1.0, -1.0),
            v(1.0, 1.0, 1.0),
            v(1.0, -1.0, 1.0),
        ));
        tris.extend(caras_tri(
            v(-1.0, 1.0, -1.0),
            v(-1.0, -1.0, -1.0),
            v(-1.0, -1.0, 1.0),
            v(-1.0, 1.0, 1.0),
        ));
        for t in tris {
            let n = crate::glb::normal_de(t);
            for p in t {
                verts.push(crate::glb::Vertice {
                    pos: p,
                    normal: n,
                    color: [0.6, 0.6, 0.6],
                });
            }
        }
        m.insert("hormigon".to_string(), verts);
        let glb = crate::glb::glb_desde_vertices(&m).expect("cabe en un .glb");
        let c = cantidades_glb(&glb).expect("cantidades");
        assert!(
            (c.volumen_m3.abs() - 8.0).abs() < 0.01,
            "volumen: {}",
            c.volumen_m3
        );
        assert!((c.area_m2 - 24.0).abs() < 0.05, "área: {}", c.area_m2);
        assert!(c.cerrada(), "aristas abiertas: {}", c.aristas_abiertas);
    }

    #[test]
    fn un_archivo_que_no_es_glb_se_rechaza() {
        let err = leer_glb(b"no soy un glb").unwrap_err();
        assert_eq!(err.code(), crate::error::ErrorCode::GlbShort, "{err}");
        let err = leer_glb(&[0u8; 32]).unwrap_err();
        assert_eq!(err.code(), crate::error::ErrorCode::GlbMagic, "{err}");
    }

    /// The same `.glb` with its JSON chunk replaced.
    fn with_json(glb: &[u8], json: &Value) -> Vec<u8> {
        let (_, bin) = abrir_glb(glb).expect("legible");
        let mut text = json.to_string().into_bytes();
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&((12 + 8 + text.len() + 8 + bin.len()) as u32).to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(bin);
        out
    }

    /// F15-10: a node whose translation, scale or rotation is shorter than glTF says panicked.
    #[test]
    fn a_short_node_transform_is_ignored_not_a_panic() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let glb = crate::gltf::exportar_glb(&p, crate::gltf::OpcionesGltf { con_terreno: false })
            .expect("cabe en un .glb");
        let (mut json, _) = abrir_glb(&glb).expect("legible");
        let nodes = json["nodes"].as_array_mut().expect("nodes");
        for (i, node) in nodes.iter_mut().enumerate() {
            let key = ["translation", "scale", "rotation"][i % 3];
            node[key] = serde_json::json!([1.0]);
        }
        let short = with_json(&glb, &json);
        let read = leer_glb(&short).expect("still read");
        assert_eq!(read.triangulos, leer_glb(&glb).expect("legible").triangulos);
        triangulos_de_glb(&short).expect("triangles still read");
        anclas_de_glb(&short).expect("anchors still read");
    }

    /// F15-10: an accessor claiming 2³² elements reserved room for all of them (96 GiB) and the
    /// allocation aborted the process; what is read is bounded by the bytes there are.
    #[test]
    fn an_accessor_count_past_its_bytes_reads_what_is_there() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let glb = crate::gltf::exportar_glb(&p, crate::gltf::OpcionesGltf { con_terreno: false })
            .expect("cabe en un .glb");
        let (mut json, _) = abrir_glb(&glb).expect("legible");
        for accessor in json["accessors"].as_array_mut().expect("accessors") {
            accessor["count"] = serde_json::json!(1u64 << 32);
        }
        let huge = with_json(&glb, &json);
        let read = leer_glb(&huge).expect("still read");
        assert!(read.triangulos >= leer_glb(&glb).expect("legible").triangulos);
        triangulos_de_glb(&huge).expect("triangles still read");
    }

    /// Smooth corner normals of a triangle lying flat (its face normal is +Z), as a recipe bakes a
    /// round wall (F20-07e).
    const SMOOTH_NORMALS: [[f32; 3]; 3] = [[0.6, 0.0, 0.8], [0.0, 0.6, 0.8], [-0.48, -0.36, 0.8]];

    fn glb_with_smooth_normals() -> Vec<u8> {
        let pos = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let verts = pos
            .into_iter()
            .zip(SMOOTH_NORMALS)
            .map(|(pos, normal)| crate::glb::Vertice {
                pos,
                normal,
                color: [0.6, 0.6, 0.6],
            })
            .collect();
        crate::glb::glb_desde_vertices(&std::collections::BTreeMap::from([(
            "muro".to_string(),
            verts,
        )]))
        .expect("cabe en un .glb")
    }

    fn assert_normals_close(got: [[f32; 3]; 3], want: [[f32; 3]; 3]) {
        for (g, w) in got.iter().zip(&want) {
            assert!(
                (0..3).all(|k| (g[k] - w[k]).abs() < 1e-5),
                "{got:?} vs {want:?}"
            );
        }
    }

    fn only_triangle(glb: &[u8]) -> TrianguloLeido {
        let tris = triangulos_de_glb(glb).expect("legible");
        assert_eq!(tris.len(), 1);
        tris[0]
    }

    /// F20-07e: the viewer recomputed one normal per face, so a wall baked smooth showed facets.
    #[test]
    fn the_baked_normals_are_read_not_recomputed() {
        let t = only_triangle(&glb_with_smooth_normals());
        assert_normals_close(t.corner_normals(), SMOOTH_NORMALS);
        assert_ne!(
            t.corner_normals(),
            [[0.0, 0.0, 1.0]; 3],
            "not the face normal"
        );
    }

    /// A primitive without `NORMAL` keeps one normal per face.
    #[test]
    fn without_normal_the_face_normal_stands_in() {
        let glb = glb_with_smooth_normals();
        let (mut json, _) = abrir_glb(&glb).expect("legible");
        let attributes = json["meshes"][0]["primitives"][0]["attributes"]
            .as_object_mut()
            .expect("attributes");
        attributes.remove("NORMAL");
        let t = only_triangle(&with_json(&glb, &json));
        assert!(t.normals.is_none());
        assert_normals_close(t.corner_normals(), [[0.0, 0.0, 1.0]; 3]);
    }

    /// Normals go through a node by the inverse transpose, mirror included: scaling X by 2 halves
    /// their X, and flipping Z flips theirs (the plain matrix would double X; ignoring the sign of
    /// the determinant would turn them inside out).
    #[test]
    fn a_scaled_mirrored_node_carries_normals_by_the_inverse_transpose() {
        let glb = glb_with_smooth_normals();
        let (mut json, _) = abrir_glb(&glb).expect("legible");
        // The root node turns Z up into Y up; the scale acts first, on the Z-up mesh.
        json["nodes"][0]["scale"] = serde_json::json!([2.0, 1.0, -1.0]);
        let t = only_triangle(&with_json(&glb, &json));
        let want = SMOOTH_NORMALS.map(|n| {
            let v = [n[0] / 2.0, n[1], -n[2]];
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            v.map(|c| c / len)
        });
        assert_normals_close(t.corner_normals(), want);
    }

    /// A node that flattens space has no normal transform: the face normal stands in.
    #[test]
    fn a_flattening_node_falls_back_to_the_face_normal() {
        let glb = glb_with_smooth_normals();
        let (mut json, _) = abrir_glb(&glb).expect("legible");
        json["nodes"][0]["scale"] = serde_json::json!([1.0, 0.0, 1.0]);
        let t = only_triangle(&with_json(&glb, &json));
        assert!(t.normals.is_none());
    }

    /// Normalising a model moves and scales it alike on every axis: its normals stay.
    #[test]
    fn normalising_keeps_the_baked_normals() {
        let (norm, _) =
            normalizar_glb(&glb_with_smooth_normals(), 2.5, [0.6; 3]).expect("normaliza");
        assert_normals_close(only_triangle(&norm).corner_normals(), SMOOTH_NORMALS);
    }

    #[test]
    fn detecta_un_modelo_gigante() {
        let m = Modelo {
            bbox: Bbox3 {
                min: [0.0, 0.0, 0.0],
                max: [500.0, 20.0, 30.0],
            },
            triangulos: 100,
            ..Modelo::default()
        };
        let avisos = revisar(&m, Expectativa::pieza());
        assert!(avisos.iter().any(|a| a.gravedad == Gravedad::Error));
    }
}

/// Aplica una pieza a **un** objeto: fija el modelo y escribe las medidas con su fuente.
///
/// Only what the `.glb` measures is written, with the source `modelo:<id>`: no weight (the model
/// carries no density, D26) and no 0 for a measure it lacks. A datum another model wrote is
/// replaced or dropped with it; a datum from any other source is kept, and its key returned. Both
/// the CLI and the inspector's picker use it.
pub fn aplicar_a(n: &mut crate::model::Node, pieza: &Entrada) -> Vec<String> {
    let fuente = format!("modelo:{}", pieza.id);
    n.modelo = Some(pieza.id.clone());
    n.datos
        .retain(|_, d| !d.fuente.starts_with(MODEL_SOURCE_PREFIX) || d.fuente == fuente);
    let mut conservados = Vec::new();
    for (clave, medida, unidad) in [
        (crate::cantidades::VOLUME_KEY, pieza.volumen_m3, "m3"),
        (crate::cantidades::AREA_KEY, pieza.area_m2, "m2"),
    ] {
        if n.datos.get(clave).is_some_and(|d| d.fuente != fuente) {
            conservados.push(format!("{}:{clave}", n.code));
            continue;
        }
        match medida {
            Some(valor) => {
                n.datos.insert(
                    clave.to_string(),
                    crate::model::Dato {
                        valor,
                        unidad: unidad.to_string(),
                        fuente: fuente.clone(),
                    },
                );
            }
            None => {
                n.datos.remove(clave);
            }
        }
    }
    conservados
}

/// Source prefix of the data a library model writes.
const MODEL_SOURCE_PREFIX: &str = "modelo:";

#[cfg(test)]
mod tests_aplicar {
    use super::*;
    use std::collections::BTreeMap;

    fn biblioteca_de_prueba() -> Biblioteca {
        Biblioteca {
            schema: PROJECT_LIBRARY_SCHEMA.into(),
            piezas: vec![Entrada {
                id: "pozo-tipo".into(),
                familia: "saneamiento.pozo".into(),
                subtipo: Some("inspeccion".into()),
                dn_mm: None,
                archivo: "biblioteca/pozo-tipo.glb".into(),
                escala: 1.0,
                triangulos: 120,
                dimensiones_m: [1.2, 1.2, 2.4],
                bytes: 4096,
                volumen_m3: Some(2.0),
                area_m2: Some(9.0),
                cerrada: Some(true),
                anclas: Default::default(),
                extras: Default::default(),
                despiece: Vec::new(),
                sin_despiece: None,
                licencia: None,
                autor: None,
            }],
        }
    }

    /// F15-11b: a model writes only what its `.glb` measures, and no datum survives from a
    /// model no longer applied.
    #[test]
    fn a_model_writes_no_datum_its_glb_does_not_carry() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let mut bib = biblioteca_de_prueba();
        let mut n = p.nodes[0].clone();
        n.datos.insert(
            "peso_t".into(),
            crate::model::Dato {
                valor: 4.8,
                unidad: "t".into(),
                fuente: "modelo:otro".into(),
            },
        );
        aplicar_a(&mut n, &bib.piezas[0]);
        assert!(!n.datos.contains_key("peso_t"), "{:?}", n.datos);
        assert_eq!(n.datos["area_m2"].fuente, "modelo:pozo-tipo");

        bib.piezas[0].volumen_m3 = None;
        aplicar_a(&mut n, &bib.piezas[0]);
        assert!(
            !n.datos.contains_key("volumen_m3"),
            "no 0 m³ for a volume the .glb lacks: {:?}",
            n.datos
        );
        assert!(
            n.datos
                .values()
                .filter(|d| d.fuente.starts_with("modelo:"))
                .all(|d| d.fuente == "modelo:pozo-tipo")
        );
    }

    #[test]
    fn anchors_are_read_by_name_in_the_mesh_frame_through_their_parents() {
        // Toy glTF (Y up): a body, two connection empties under a moved parent and a stray node.
        let doc = serde_json::json!({
            "asset": {"version": "2.0"},
            "scenes": [{"nodes": [0, 3, 4]}],
            "nodes": [
                {"name": "raiz", "translation": [1.0, 0.0, 0.0], "children": [1, 2]},
                {"name": "entrada__TR-1", "translation": [0.5, 1.0, 0.0]},
                {"name": "SALIDA", "translation": [0.5, 2.0, 1.0]},
                {"name": "cuerpo", "mesh": 0},
                {"name": "otra_cosa", "translation": [9.0, 9.0, 9.0]}
            ]
        });
        let anclas = anclas_desde_doc(&doc);
        assert_eq!(anclas.len(), 2, "only the known names: {anclas:?}");
        // glTF (x, y, z) -> Z up (x, -z, y), after the parent's translation.
        assert_eq!(anclas["entrada__TR-1"], [1.5, 0.0, 1.0]);
        assert_eq!(anclas["SALIDA"], [1.5, -1.0, 2.0]);
    }

    #[test]
    fn normalising_moves_the_anchors_like_the_vertices() {
        let info = Normalizacion {
            escala: 2.0,
            centro_previo: [1.0, -1.0, 0.0],
            base_previa: 0.5,
            ..Default::default()
        };
        let anclas = BTreeMap::from([("entrada".to_string(), [2.0f32, 0.0, 1.5])]);
        assert_eq!(
            anclas_normalizadas(anclas, &info)["entrada"],
            [2.0, 2.0, 2.0]
        );
    }

    #[test]
    fn a_piece_with_an_invert_anchor_sits_on_the_invert() {
        let mut n = crate::demo_catalog::catalogo().unwrap().nodes[0].clone();
        n.z_rim = 2502.0;
        n.z_invert = 2500.0;
        let sin = BTreeMap::new();
        assert_eq!(
            cota_base_modelo(&n, &sin),
            2502.0,
            "no anchor: base on the rim"
        );
        let con = BTreeMap::from([(ANCLA_SOLERA.to_string(), [0.0f32, 0.0, 0.2])]);
        assert!((cota_base_modelo(&n, &con) - 2499.8).abs() < 1e-6);
    }

    #[test]
    fn un_glb_sin_empties_no_declara_anclas() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let glb = crate::gltf::exportar_glb(&p, crate::gltf::OpcionesGltf { con_terreno: false })
            .expect("cabe en un .glb");
        let anclas = anclas_de_glb(&glb).expect("lee");
        assert!(anclas.is_empty(), "{anclas:?}");
    }

    #[test]
    fn aplicar_a_un_objeto_es_lo_que_usa_el_inspector() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let bib = biblioteca_de_prueba();
        let pieza = &bib.piezas[0];
        let mut n = p.nodes[0].clone();
        let conservados = aplicar_a(&mut n, pieza);
        assert!(conservados.is_empty(), "{conservados:?}");
        assert_eq!(n.modelo.as_deref(), Some("pozo-tipo"));
        let v = n.datos.get("volumen_m3").expect("volumen");
        assert!((v.valor - 2.0).abs() < 1e-9);
        assert_eq!(v.fuente, "modelo:pozo-tipo");

        // Un dato con otra fuente no se pisa y se informa.
        let mut m = p.nodes[0].clone();
        m.datos.insert(
            "volumen_m3".to_string(),
            crate::model::Dato {
                valor: 9.0,
                unidad: "m3".into(),
                fuente: "Civil 3D".into(),
            },
        );
        let conservados = aplicar_a(&mut m, pieza);
        assert_eq!(conservados.len(), 1);
        assert!((m.datos["volumen_m3"].valor - 9.0).abs() < 1e-9);
        assert_eq!(m.modelo.as_deref(), Some("pozo-tipo"));
    }
}
