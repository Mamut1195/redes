//! Salida: DXF para el detallado en CAD y GeoJSON para SIG.
//!
//! El visor no dibuja planos: aprueba el modelo y lo entrega. El DXF (R12, ASCII) sale listo para
//! que el dibujante trabaje en AutoCAD/Civil 3D/BricsCAD sin rehacer nada:
//!
//! - cabecera con `$INSUNITS = 6` (metros), `$DWGCODEPAGE = ANSI_1252` y extensión del dibujo;
//! - tabla de capas con color ACI por sistema (agua potable, sanitario, pluvial, combinado, común),
//!   capas de rotulación propias (`ROT_<sistema>_TRAMOS` / `ROT_<sistema>_NODOS`), la capa
//!   `OBSERVACIONES` de la revisión y la capa de datos `REDES_INFO` (apagada);
//! - nodos como bloque (círculo de diámetro interior, atributos ocultos con código, subtipo y
//!   cotas), punto en la solera y línea vertical de la tapa a la solera;
//! - tramos como polilínea 3D con su rótulo (DN, material, longitud, pendiente);
//! - solo se rotula lo que existe: un dato ausente no se escribe.
//!
//! Codificación y nombres (F19-06, D94): R12 no admite UTF-8 y su texto se interpreta con
//! `$DWGCODEPAGE`, así que el archivo entero es ASCII: los caracteres no ASCII van como `\U+XXXX`
//! (también en `REDES_INFO`, que `importar dxf` decodifica) y cada nombre de capa o bloque pasa por
//! [`r12::SymbolNames`]: mayúsculas sin tildes, solo `A–Z 0–9 $ - _` y hasta 31 caracteres. Una
//! carga de `REDES_INFO` más larga que una cadena R12 (255) va en trozos numerados que la vuelta
//! junta.

use crate::error::RedesError;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::families::{Category, Value, family};
use crate::geom::P3;
use crate::model::{EstadoObjeto, LengthMeasure, Link, Node, Project};

/// Altura del texto de rotulación (m de modelo): 2 mm de papel a 1:500.
pub const ALTO_TEXTO_DXF: f64 = 1.0;
/// Capa de las observaciones de la revisión.
pub const CAPA_OBSERVACIONES: &str = "OBSERVACIONES";
/// Capa de datos de la ida y vuelta (la lee `importar dxf`).
pub const CAPA_INFO: &str = "REDES_INFO";

// --- Lectura de los datos que pueden faltar: se leen siempre con los lectores del modelo, que
// devuelven `None` cuando el origen no trajo el dato (F12-03), aunque el campo guarde un valor de
// dibujo. ---

fn cota_terreno(node: &Node) -> Option<f64> {
    node.cota_terreno().filter(|z| z.is_finite())
}

fn cota_tapa(node: &Node) -> Option<f64> {
    node.cota_tapa().filter(|z| z.is_finite())
}

fn cota_solera(node: &Node) -> Option<f64> {
    node.cota_solera().filter(|z| z.is_finite())
}

/// Declared axis height of a pressure node (`datos.cota_eje`, F12-15): often the only height an
/// EPANET junction brings.
fn cota_eje(node: &Node) -> Option<f64> {
    node.datos
        .get("cota_eje")
        .map(|d| d.valor)
        .filter(|z| z.is_finite())
}

/// The declared height the node's symbol stands on (RD-B1): tapa, solera, terreno or eje, in that
/// order. `None` only for a node with no height at all, which neither the plan nor the DXF lets in.
fn cota_declarada(node: &Node) -> Option<f64> {
    cota_tapa(node)
        .or(cota_solera(node))
        .or(cota_terreno(node))
        .or(cota_eje(node))
}

/// Diámetro interior declarado del pozo (m). Sin valor por defecto: si falta, no se acota.
fn diametro_pozo(node: &Node) -> Option<f64> {
    node.num("diametro_interior")
        .filter(|d| d.is_finite() && *d > 0.0)
}

/// DN declarado del tramo (mm); `None` si el origen no lo trajo.
fn dn_mm(link: &Link) -> Option<u32> {
    link.dn()
}

mod plan_view;
mod profile_view;
pub(crate) mod r12;
mod scope;
mod terrain_mesh;

pub use plan_view::{
    CONTOUR_LABEL_LAYER, PLAN_TEXT_STYLE, PlanExport, PlanSymbol, PlanWritten, SURVEY_EDGE_LAYER,
    export_plan_as, plan_text,
};
pub use profile_view::{
    DrawnProfile, PROFILE_GRID_LAYER, PROFILE_GROUND_LAYER, PROFILE_TABLE_LAYER,
    PROFILE_TEXT_STYLE, PROFILE_TITLE_LAYER, ProfileExport, ProfileScales, ProfilesWritten,
    collector_of, collectors, export_profiles_as, profiles_text,
};
pub use scope::ExportScope;
pub use terrain_mesh::{Face, TERRAIN_LAYER, TerrainMesh};

/// Exporta el modelo a DXF ASCII (R12 cómodo para cualquier CAD).
pub fn export_dxf(p: &Project, path: &Path) -> Result<usize, RedesError> {
    export_dxf_as(p, path, &DxfExport::default()).map(|w| w.objects)
}

/// Sistema de la red al que pertenece un objeto: decide el color de su capa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sistema {
    AguaPotable,
    Sanitario,
    Pluvial,
    Combinado,
    Comun,
}

impl Sistema {
    fn sigla(self) -> &'static str {
        match self {
            Sistema::AguaPotable => "AP",
            Sistema::Sanitario => "SAN",
            Sistema::Pluvial => "PLU",
            Sistema::Combinado => "COMB",
            Sistema::Comun => "COM",
        }
    }
    /// Color ACI de la geometría.
    fn color(self) -> i16 {
        match self {
            Sistema::AguaPotable => 5,
            Sistema::Sanitario => 30,
            Sistema::Pluvial => 3,
            Sistema::Combinado => 6,
            Sistema::Comun => 8,
        }
    }
    /// Color ACI de la rotulación (el mismo tono, más claro).
    fn color_rotulo(self) -> i16 {
        match self {
            Sistema::AguaPotable => 150,
            Sistema::Sanitario => 32,
            Sistema::Pluvial => 92,
            Sistema::Combinado => 212,
            Sistema::Comun => 9,
        }
    }
}

/// Sistema por familia y, en saneamiento, por subtipo o tipo declarado (pluvial, combinado).
fn sistema(familia: &str, ty: &str, attrs: &BTreeMap<String, Value>) -> Sistema {
    let declarado = ["sistema", "tipo_acometida"]
        .iter()
        .find_map(|k| attrs.get(*k).and_then(|v| v.as_str()))
        .unwrap_or("");
    match family(familia).map(|f| f.category) {
        Some(Category::Agua) => Sistema::AguaPotable,
        Some(Category::Saneamiento) => {
            if declarado == "agua_potable" {
                Sistema::AguaPotable
            } else if declarado == "pluvial" || ty.contains("pluvial") {
                Sistema::Pluvial
            } else if declarado == "combinado" || ty.contains("combinado") {
                Sistema::Combinado
            } else {
                Sistema::Sanitario
            }
        }
        _ => Sistema::Comun,
    }
}

/// Capa de la geometría de un objeto. La familia da el nombre; si el sistema no es el propio de la
/// familia (un colector pluvial en la familia de tubería de saneamiento) se añade su sigla, para
/// que cada sistema tenga su color sin sobrescribir colores por entidad.
fn capa_objeto(familia: &str, ty: &str, attrs: &BTreeMap<String, Value>) -> (String, Sistema) {
    let s = sistema(familia, ty, attrs);
    let propio = match family(familia).map(|f| f.category) {
        Some(Category::Agua) => Sistema::AguaPotable,
        Some(Category::Saneamiento) => Sistema::Sanitario,
        _ => Sistema::Comun,
    };
    let base = layer_name(familia);
    if s == propio {
        (base, s)
    } else {
        (format!("{base}_{}", s.sigla()), s)
    }
}

/// Entidades y capas que se van escribiendo; la cabecera y las tablas se componen al final.
struct Dibujo {
    ent: String,
    /// Capa → color ACI (negativo = apagada).
    capas: BTreeMap<String, i16>,
    /// Bloques de nodo (nombre = capa).
    bloques: std::collections::BTreeSet<String>,
    /// Los nombres R12 de capas y bloques (D94).
    names: r12::SymbolNames,
    /// Cargas de `REDES_INFO` escritas: numeran las que van en trozos.
    info_payloads: usize,
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Dibujo {
    fn nuevo() -> Self {
        let mut capas = BTreeMap::new();
        capas.insert("0".to_string(), 7);
        capas.insert(CAPA_OBSERVACIONES.to_string(), 1);
        capas.insert(CAPA_INFO.to_string(), -8);
        Dibujo {
            ent: String::with_capacity(64 * 1024),
            capas,
            bloques: Default::default(),
            names: r12::SymbolNames::default(),
            info_payloads: 0,
            lo: [f64::INFINITY; 3],
            hi: [f64::NEG_INFINITY; 3],
        }
    }

    /// Declares the layer `wanted` and returns its R12 name, the one every entity must use.
    fn capa(&mut self, wanted: &str, color: i16) -> String {
        let name = self.names.name(wanted);
        self.capas.entry(name.clone()).or_insert(color);
        name
    }

    fn extension(&mut self, x: f64, y: f64, z: f64) {
        for (i, v) in [x, y, z].into_iter().enumerate() {
            if v.is_finite() {
                self.lo[i] = self.lo[i].min(v);
                self.hi[i] = self.hi[i].max(v);
            }
        }
    }

    /// TEXT de una línea. `centrado` alinea al centro de la base (72 = 1) en el punto dado.
    #[allow(clippy::too_many_arguments)]
    fn texto(
        &mut self,
        capa: &str,
        q: [f64; 3],
        alto: f64,
        giro_grados: f64,
        contenido: &str,
        centrado: bool,
    ) {
        let [x, y, z] = q;
        write!(
            self.ent,
            "0\nTEXT\n8\n{capa}\n10\n{x:.4}\n20\n{y:.4}\n30\n{z:.4}\n40\n{alto:.3}\n1\n{}\n50\n{giro_grados:.3}\n",
            r12::r12_text(contenido)
        )
        .ok();
        if centrado {
            write!(self.ent, "72\n1\n11\n{x:.4}\n21\n{y:.4}\n31\n{z:.4}\n").ok();
        }
    }

    /// TEXT de la capa de datos, que lee el importador: la carga escapada a ASCII y, si no cabe en
    /// una cadena R12, en trozos numerados en el mismo punto (D94).
    fn info(&mut self, q: [f64; 3], carga: &str) {
        self.info_payloads += 1;
        for line in r12::info_lines(carga, self.info_payloads) {
            write!(
                self.ent,
                "0\nTEXT\n8\n{CAPA_INFO}\n10\n{:.4}\n20\n{:.4}\n30\n{:.4}\n40\n0.200\n1\n{line}\n",
                q[0], q[1], q[2],
            )
            .ok();
        }
    }

    fn circulo(&mut self, capa: &str, q: [f64; 3], r: f64) {
        write!(
            self.ent,
            "0\nCIRCLE\n8\n{capa}\n10\n{:.4}\n20\n{:.4}\n30\n{:.4}\n40\n{r:.4}\n",
            q[0], q[1], q[2]
        )
        .ok();
    }

    /// Observación de la revisión junto al objeto: texto (código, estado, nota) y, si está
    /// observado, una nube (círculo) que lo rodea. Entra solo si está observado o tiene nota
    /// (cualquier estado): un aprobado o pendiente sin nota no lleva rótulo.
    fn observacion(
        &mut self,
        code: &str,
        estado: EstadoObjeto,
        nota: Option<&str>,
        q: [f64; 3],
        giro: f64,
        nube: f64,
    ) {
        let nota = nota.map(str::trim).filter(|s| !s.is_empty());
        if nota.is_none() && estado != EstadoObjeto::Observado {
            return;
        }
        let mut t = format!("{code} {}", estado.key().to_uppercase());
        if let Some(n) = nota {
            write!(t, ": {n}").ok();
        }
        self.texto(CAPA_OBSERVACIONES, q, ALTO_TEXTO_DXF, giro, &t, false);
        if estado == EstadoObjeto::Observado {
            self.circulo(CAPA_OBSERVACIONES, q, nube);
        }
    }
}

/// What `exportar dxf` writes besides the network: which objects, in which CRS, and the terrain's
/// contour lines and TIN.
#[derive(Clone, Copy, Default)]
pub struct DxfExport<'a> {
    pub scope: ExportScope,
    /// Another projected CRS (F21-10): the network is moved first, so the drawing, its labels and
    /// `REDES_INFO` are all in the CRS asked for.
    pub to: Option<&'a crate::crs::Reprojection>,
    /// The terrain's contour lines at this interval on their own layers (F21-02).
    pub contours: Option<&'a crate::terrain_contours::ContourSettings>,
    /// The terrain's TIN as 3DFACE on [`TERRAIN_LAYER`] (F18-08).
    pub terrain: bool,
}

/// What a DXF export wrote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DxfWritten {
    pub objects: usize,
    /// Contour lines, when they were asked for.
    pub contour_lines: Option<usize>,
    /// Terrain faces, when the terrain was asked for and the project has one.
    pub terrain_faces: Option<usize>,
}

/// The project as a DXF at `path`, as `req` asks for.
pub fn export_dxf_as(p: &Project, path: &Path, req: &DxfExport) -> Result<DxfWritten, RedesError> {
    let contours = req.contours.map(|c| dxf_contours(p, c, req.to));
    let terrain = req
        .terrain
        .then_some(p.terrain.as_ref())
        .flatten()
        .map(|terrain| TerrainMesh {
            terrain,
            to: req.to,
        });
    let extras = DxfExtras {
        contours: contours.as_deref().unwrap_or_default(),
        terrain,
    };
    let moved = req.to.map(|r| crate::crs::reproject_network(p, r));
    let (text, written) = dxf_text(moved.as_ref().unwrap_or(p), &req.scope, &extras);
    write_output(path, text.as_bytes())?;
    Ok(DxfWritten {
        contour_lines: contours.map(|c| c.len()),
        ..written
    })
}

/// Layers of the terrain's contour lines in the DXF (F21-02).
pub const CONTOUR_INDEX_LAYER: &str = "CURVAS_MAESTRAS";
pub const CONTOUR_INTERMEDIATE_LAYER: &str = "CURVAS_INTERMEDIAS";

/// A contour line for the DXF: its elevation, whether it is an index line and its plan points.
pub type DxfContour = (f64, bool, Vec<[f64; 2]>);

/// The project's contour lines at full resolution, in the target CRS: 3D polylines at their
/// elevation, traced on the full TIN. Presentation only (D21).
pub fn dxf_contours(
    p: &Project,
    contours: &crate::terrain_contours::ContourSettings,
    to: Option<&crate::crs::Reprojection>,
) -> Vec<DxfContour> {
    let Some(t) = p.terrain.as_ref() else {
        return Vec::new();
    };
    t.ensure_pyramid();
    let settings = contours.sanitised();
    let Some(set) = crate::terrain_contours::ContourSet::new(t, settings.interval_m) else {
        return Vec::new();
    };
    set.full_lines(t)
        .into_iter()
        .map(|(level, points)| {
            let points = points
                .into_iter()
                .map(|q| match to {
                    Some(r) => {
                        let (x, y) = r.apply(q[0], q[1]);
                        [x, y]
                    }
                    None => q,
                })
                .collect();
            (
                level as f64 * settings.interval_m,
                settings.is_index(level),
                points,
            )
        })
        .collect()
}

/// Writes an export through the disk `Storage` (F15-08b): whole or not at all, creating its folder.
fn write_output(path: &Path, bytes: &[u8]) -> Result<(), RedesError> {
    use crate::storage::Storage;
    crate::storage::DiskStorage
        .write(path, bytes)
        .map_err(|e| RedesError::io(&e))
}

/// The terrain layers of a DXF, already in its CRS.
#[derive(Clone, Copy, Default)]
pub struct DxfExtras<'a> {
    pub contours: &'a [DxfContour],
    pub terrain: Option<TerrainMesh<'a>>,
}

/// The DXF of the objects `scope` keeps with the terrain layers of `extras`, and what it carries:
/// the export without a file (F15-08b). The contour lines are not counted here.
pub fn dxf_text(p: &Project, scope: &ExportScope, extras: &DxfExtras) -> (String, DxfWritten) {
    let nodos: Vec<&Node> = p.nodes.iter().filter(|x| scope.keeps_node(p, x)).collect();
    let arcos: Vec<&Link> = p
        .links
        .iter()
        .filter(|x| scope.keeps_link(x) && x.path.len() >= 2)
        .collect();

    let mut d = Dibujo::nuevo();
    let terrain_faces = extras
        .terrain
        .map(|mesh| terrain_mesh::write_terrain_faces(&mut d, &mesh));
    for node in &nodos {
        escribe_nodo(&mut d, node);
    }
    for link in &arcos {
        escribe_tramo(&mut d, link);
    }
    for (z, index, points) in extras.contours {
        write_contour(&mut d, *z, *index, points);
    }
    // Capa de datos: lo que el CAD no guarda en la geometría (familia, subtipo, código, atributos y
    // datos). Es lo que permite que la ida y vuelta no pierda nada; está apagada para no tapar el
    // dibujo.
    for node in &nodos {
        info_nodo(&mut d, node);
    }
    let node_code = |id| p.node(id).map(|n| n.code.clone()).unwrap_or_default();
    for link in &arcos {
        info_tramo(&mut d, link, node_code);
    }
    // Dispositivos de enlace (F12-15): `REDES|1|E|dispositivo|desde|hasta`, con los códigos de los
    // nodos exportados (vacío si falta ese lado). Un importador anterior ignora la línea.
    let exported = |id| nodos.iter().find(|n| n.id == id);
    let codigo = |id| exported(id).map(|n| n.code.as_str());
    for e in &p.enlaces {
        let Some(n) = exported(e.dispositivo) else {
            continue;
        };
        let disp = n.code.as_str();
        let lado = |x: Option<crate::model::ElementId>| x.and_then(codigo).unwrap_or("");
        let (desde, hasta) = (lado(e.desde), lado(e.hasta));
        if desde.is_empty() && hasta.is_empty() {
            continue;
        }
        d.info(
            [n.pos.x, n.pos.y, n.z_invert],
            &format!("REDES|1|E|{disp}|{desde}|{hasta}"),
        );
    }
    for zone in &p.zonas {
        d.info(zone_anchor(p, zone), &zone_line(zone));
    }
    let crs_anchor = nodos
        .first()
        .map(|n| [n.pos.x, n.pos.y, n.z_invert])
        .or_else(|| {
            arcos
                .first()
                .map(|l| [l.path[0].x, l.path[0].y, l.path[0].z])
        })
        .unwrap_or([0.0; 3]);
    d.info(crs_anchor, &format!("{CRS_INFO_PREFIX}{}", p.crs));
    if let Some(epoch) = p.declared_epoch() {
        d.info(crs_anchor, &format!("{EPOCH_INFO_PREFIX}{epoch}"));
    }
    let written = DxfWritten {
        objects: nodos.len() + arcos.len(),
        contour_lines: None,
        terrain_faces,
    };

    let mut s = String::with_capacity(d.ent.len() + 16 * 1024);
    cabecera(&mut s, &d);
    tablas(&mut s, &d);
    bloques(&mut s, &d);
    s.push_str("0\nSECTION\n2\nENTITIES\n");
    s.push_str(&d.ent);
    s.push_str("0\nENDSEC\n0\nEOF\n");
    (s, written)
}

fn cabecera(s: &mut String, d: &Dibujo) {
    let (lo, hi) = if d.lo[0].is_finite() {
        (d.lo, d.hi)
    } else {
        ([0.0; 3], [0.0; 3])
    };
    write!(
        s,
        "0\nSECTION\n2\nHEADER\n\
9\n$ACADVER\n1\nAC1009\n\
9\n$DWGCODEPAGE\n3\nANSI_1252\n\
9\n$INSUNITS\n70\n6\n\
9\n$EXTMIN\n10\n{:.4}\n20\n{:.4}\n30\n{:.4}\n\
9\n$EXTMAX\n10\n{:.4}\n20\n{:.4}\n30\n{:.4}\n\
9\n$TEXTSIZE\n40\n{ALTO_TEXTO_DXF:.3}\n\
0\nENDSEC\n",
        lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
    )
    .ok();
}

fn tablas(s: &mut String, d: &Dibujo) {
    s.push_str("0\nSECTION\n2\nTABLES\n");
    s.push_str(
        "0\nTABLE\n2\nLTYPE\n70\n1\n\
0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n\
0\nENDTAB\n",
    );
    write!(s, "0\nTABLE\n2\nLAYER\n70\n{}\n", d.capas.len()).ok();
    for (nombre, color) in &d.capas {
        write!(
            s,
            "0\nLAYER\n2\n{nombre}\n70\n0\n62\n{color}\n6\nCONTINUOUS\n"
        )
        .ok();
    }
    s.push_str("0\nENDTAB\n");
    s.push_str(
        "0\nTABLE\n2\nSTYLE\n70\n1\n\
0\nSTYLE\n2\nSTANDARD\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n1.0\n3\ntxt\n4\n\n\
0\nENDTAB\n",
    );
    s.push_str("0\nENDSEC\n");
}

/// Atributos de los bloques de nodo, ocultos: son datos para extraer (DATAEXTRACTION), la
/// rotulación visible va en las capas `ROT_*` para que el dibujante la mueva o apague.
const ATRIBUTOS_NODO: [&str; 5] = [
    "CODIGO",
    "SUBTIPO",
    "COTA_TAPA",
    "COTA_SOLERA",
    "PROFUNDIDAD",
];

fn bloques(s: &mut String, d: &Dibujo) {
    s.push_str("0\nSECTION\n2\nBLOCKS\n");
    for nombre in &d.bloques {
        // 70 = 2: el bloque tiene definiciones de atributo. Geometría en la capa 0 para que tome
        // la capa del INSERT.
        write!(
            s,
            "0\nBLOCK\n8\n0\n2\n{nombre}\n70\n2\n10\n0.0\n20\n0.0\n30\n0.0\n3\n{nombre}\n"
        )
        .ok();
        // Círculo de diámetro 1: el INSERT lo escala por el diámetro interior (radio = DI/2).
        s.push_str("0\nCIRCLE\n8\n0\n10\n0.0\n20\n0.0\n30\n0.0\n40\n0.5\n");
        for (i, etiqueta) in ATRIBUTOS_NODO.iter().enumerate() {
            write!(
                s,
                "0\nATTDEF\n8\n0\n10\n0.6\n20\n{:.2}\n30\n0.0\n40\n0.25\n1\n\n3\n{etiqueta}\n2\n{etiqueta}\n70\n1\n",
                0.0 - (i as f64) * 0.35
            )
            .ok();
        }
        s.push_str("0\nENDBLK\n8\n0\n");
    }
    s.push_str("0\nENDSEC\n");
}

fn escribe_nodo(d: &mut Dibujo, node: &Node) {
    let (capa, sis) = capa_objeto(&node.family, &node.ty, &node.attrs);
    let capa = d.capa(&capa, sis.color());
    let rot = d.capa(&format!("ROT_{}_NODOS", sis.sigla()), sis.color_rotulo());
    d.bloques.insert(capa.clone());
    let (x, y) = (node.pos.x, node.pos.y);
    let tapa = cota_tapa(node);
    let solera = cota_solera(node);
    let profundidad = match (tapa, solera) {
        (Some(t), Some(s)) if t > s => Some(t - s),
        _ => None,
    };
    // Without any declared height the symbol stays on the plane Z = 0, DXF's "no elevation".
    let z = cota_declarada(node).unwrap_or(0.0);
    // Sin DI declarado el bloque sale a escala 1 (símbolo de 1 m), sin cota de diámetro.
    let di = diametro_pozo(node).unwrap_or(1.0);
    d.extension(x - di, y - di, z);
    d.extension(x + di, y + di, solera.unwrap_or(z));

    // Bloque con atributos: el objeto del CAD. Solo se escriben los atributos con valor.
    write!(
        d.ent,
        "0\nINSERT\n8\n{capa}\n66\n1\n2\n{capa}\n10\n{x:.4}\n20\n{y:.4}\n30\n{z:.4}\n41\n{di:.3}\n42\n{di:.3}\n43\n1.0\n"
    )
    .ok();
    let valores = [
        Some(node.code.clone()),
        Some(node.ty.clone()),
        tapa.map(|v| format!("{v:.3}")),
        solera.map(|v| format!("{v:.3}")),
        profundidad.map(|v| format!("{v:.3}")),
    ];
    for (i, (etiqueta, valor)) in ATRIBUTOS_NODO.iter().zip(valores).enumerate() {
        let Some(valor) = valor.filter(|v| !v.is_empty()) else {
            continue;
        };
        write!(
            d.ent,
            "0\nATTRIB\n8\n{capa}\n10\n{:.4}\n20\n{:.4}\n30\n{z:.4}\n40\n0.25\n1\n{}\n2\n{etiqueta}\n70\n1\n",
            x + 0.6 * di,
            y - (i as f64) * 0.35 * di,
            r12::r12_text(&valor)
        )
        .ok();
    }
    write!(d.ent, "0\nSEQEND\n8\n{capa}\n").ok();

    // Punto en la solera y altura del pozo: línea vertical de la tapa hacia abajo, a la solera.
    if let Some(s) = solera {
        write!(
            d.ent,
            "0\nPOINT\n8\n{capa}\n10\n{x:.4}\n20\n{y:.4}\n30\n{s:.4}\n"
        )
        .ok();
    }
    if let (Some(t), Some(s), Some(_)) = (tapa, solera, profundidad) {
        write!(
            d.ent,
            "0\nLINE\n8\n{capa}\n10\n{x:.4}\n20\n{y:.4}\n30\n{t:.4}\n11\n{x:.4}\n21\n{y:.4}\n31\n{s:.4}\n"
        )
        .ok();
    }

    // Rótulo: código y cotas (CT tapa, CS solera, H profundidad, CE eje), solo las que existen.
    let h = ALTO_TEXTO_DXF;
    let mut lineas = vec![node.code.clone()];
    if let Some(t) = tapa {
        lineas.push(format!("CT {t:.2}"));
    }
    if let Some(s) = solera {
        lineas.push(format!("CS {s:.2}"));
    }
    if let Some(e) = cota_eje(node) {
        lineas.push(format!("CE {e:.2}"));
    }
    if let Some(p) = profundidad {
        lineas.push(format!("H {p:.2}"));
    }
    let x0 = x + di * 0.5 + 0.5 * h;
    for (i, l) in lineas.iter().filter(|l| !l.is_empty()).enumerate() {
        d.texto(&rot, [x0, y - (i as f64) * 1.5 * h, z], h, 0.0, l, false);
    }

    d.observacion(
        &node.code,
        node.estado,
        node.nota_vigente(),
        [x0, y + 1.5 * h, z],
        0.0,
        (di * 0.5 + 1.0).max(2.0),
    );
}

/// A contour line as a 3D polyline at its elevation, on the index or the intermediate layer.
fn write_contour(d: &mut Dibujo, z: f64, index: bool, points: &[[f64; 2]]) {
    if points.len() < 2 {
        return;
    }
    let (layer, colour) = if index {
        (CONTOUR_INDEX_LAYER, 33)
    } else {
        (CONTOUR_INTERMEDIATE_LAYER, 41)
    };
    let layer = d.capa(layer, colour);
    write!(d.ent, "0\nPOLYLINE\n8\n{layer}\n66\n1\n70\n8\n").ok();
    for q in points {
        d.extension(q[0], q[1], z);
        write!(
            d.ent,
            "0\nVERTEX\n8\n{layer}\n10\n{:.4}\n20\n{:.4}\n30\n{z:.4}\n70\n32\n",
            q[0], q[1]
        )
        .ok();
    }
    write!(d.ent, "0\nSEQEND\n8\n{layer}\n").ok();
}

fn escribe_tramo(d: &mut Dibujo, link: &Link) {
    let (capa, sis) = capa_objeto(&link.family, &link.ty, &link.attrs);
    let capa = d.capa(&capa, sis.color());
    let rot = d.capa(&format!("ROT_{}_TRAMOS", sis.sigla()), sis.color_rotulo());

    let flat = drawing_only_z(link);
    if flat {
        write_plan_polyline(d, &capa, &link.path);
    } else {
        write_3d_polyline(d, &capa, &link.path);
    }

    let (medio, giro) = punto_medio(&link.path);
    let medio_z = if flat { 0.0 } else { medio.z };
    let h = ALTO_TEXTO_DXF;
    let (sn, cs) = giro.to_radians().sin_cos();
    let desplaza = |k: f64| [medio.x - sn * k, medio.y + cs * k, medio_z];
    let rotulo = rotulo_tramo(link);
    if !rotulo.is_empty() {
        d.texto(&rot, desplaza(0.5 * h), h, giro, &rotulo, true);
    }
    d.observacion(
        &link.code,
        link.estado,
        link.nota_vigente(),
        desplaza(-2.0 * h),
        giro,
        2.0_f64.max(link.diametro_interior_m() + 1.0),
    );
}

/// Some Z of the path is drawing, not data (an undeclared solera, or vertices interpolated between
/// the ends): the CAD must not take it for design, so the link goes out in plan (RD-I1, D4).
fn drawing_only_z(link: &Link) -> bool {
    link.falta(crate::model::COTA_SOLERA) || link.falta(crate::model::COTA_VERTICES)
}

/// POLYLINE 3D (70 = 8): every vertex at its declared height.
fn write_3d_polyline(d: &mut Dibujo, capa: &str, path: &[P3]) {
    write!(d.ent, "0\nPOLYLINE\n8\n{capa}\n66\n1\n70\n8\n").ok();
    for v in path {
        d.extension(v.x, v.y, v.z);
        write!(
            d.ent,
            "0\nVERTEX\n8\n{capa}\n10\n{:.4}\n20\n{:.4}\n30\n{:.4}\n70\n32\n",
            v.x, v.y, v.z
        )
        .ok();
    }
    write!(d.ent, "0\nSEQEND\n8\n{capa}\n").ok();
}

/// 2D POLYLINE (70 = 0) without elevation: the plan of a link whose heights are not all data. Its
/// drawing heights travel only in `REDES_INFO`, so the round trip keeps them as drawing.
fn write_plan_polyline(d: &mut Dibujo, capa: &str, path: &[P3]) {
    write!(d.ent, "0\nPOLYLINE\n8\n{capa}\n66\n1\n70\n0\n").ok();
    for v in path {
        d.extension(v.x, v.y, 0.0);
        write!(
            d.ent,
            "0\nVERTEX\n8\n{capa}\n10\n{:.4}\n20\n{:.4}\n",
            v.x, v.y
        )
        .ok();
    }
    write!(d.ent, "0\nSEQEND\n8\n{capa}\n").ok();
}

/// Rótulo de tramo: `código DN200 PVC L=45.20 m i=0.50 %`. Cada dato solo si existe. La pendiente
/// declarada (atributo `pendiente`, m/m) se escribe tal cual; si no hay, se deriva de las soleras
/// declaradas del tramo y se marca `(soleras)`; si hay las dos y no cuadran, salen ambas.
fn rotulo_tramo(link: &Link) -> String {
    let mut partes: Vec<String> = Vec::new();
    if !link.code.is_empty() {
        partes.push(link.code.clone());
    }
    if let Some(dn) = dn_mm(link) {
        partes.push(format!("DN{dn}"));
    }
    if let Some(m) = link
        .get("material")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        partes.push(m.to_uppercase());
    }
    let l = link.length_2d();
    if l.is_finite() && l > 0.0 {
        partes.push(format!("L={l:.2} m"));
    }
    let declarada = link.num("pendiente").filter(|i| i.is_finite());
    let derivada = pendiente_por_soleras(link);
    match (declarada, derivada) {
        (Some(i), Some(g)) if (i - g).abs() * 100.0 >= 0.005 => {
            // No cuadran: se escriben las dos, cada una con su procedencia (no se corrige).
            partes.push(format!("i={:.2} % (soleras {:.2} %)", i * 100.0, g * 100.0));
        }
        (Some(i), _) => partes.push(format!("i={:.2} %", i * 100.0)),
        (None, Some(g)) => partes.push(format!("i={:.2} % (soleras)", g * 100.0)),
        (None, None) => {}
    }
    if let Some(tag) = height_reference_tag(link) {
        partes.push(tag.to_string());
    }
    partes.join(" ")
}

/// What the Z of a link's polyline is, when it is not the invert a CAD user would assume (D27).
fn height_reference_tag(link: &Link) -> Option<&'static str> {
    link.cotas_trazado()?;
    match link.height_reference() {
        Some(crate::model::HeightReference::Solera) => None,
        Some(crate::model::HeightReference::Eje) => Some("Z=eje"),
        Some(crate::model::HeightReference::Clave) => Some("Z=clave"),
        None => Some("Z sin referencia"),
    }
}

/// Pendiente derivada (m/m) de las soleras declaradas en los extremos del tramo y su longitud en
/// planta: geometría, no hidráulica. `None` si falta alguna solera o la longitud.
fn pendiente_por_soleras(link: &Link) -> Option<f64> {
    let (a, b) = (link.cota_solera_inicio?, link.cota_solera_fin?);
    let l = link.length_2d();
    (a.is_finite() && b.is_finite() && l.is_finite() && l > 0.0).then(|| (a - b) / l)
}

/// Punto a mitad de longitud del trazado y giro (grados) del tramo que lo contiene, siempre
/// legible (entre −90° y 90°).
fn punto_medio(path: &[P3]) -> (P3, f64) {
    let total: f64 = path.windows(2).map(|w| w[0].p2().dist(w[1].p2())).sum();
    let mut resto = total * 0.5;
    for w in path.windows(2) {
        let l = w[0].p2().dist(w[1].p2());
        if l <= 0.0 {
            continue;
        }
        if resto <= l {
            let t = resto / l;
            let q = P3::new(
                w[0].x + (w[1].x - w[0].x) * t,
                w[0].y + (w[1].y - w[0].y) * t,
                w[0].z + (w[1].z - w[0].z) * t,
            );
            return (q, giro_legible(w[0], w[1]));
        }
        resto -= l;
    }
    (path[path.len() / 2], 0.0)
}

fn giro_legible(a: P3, b: P3) -> f64 {
    let mut g = (b.y - a.y).atan2(b.x - a.x).to_degrees();
    if g > 90.0 {
        g -= 180.0;
    } else if g <= -90.0 {
        g += 180.0;
    }
    g
}

fn info_nodo(d: &mut Dibujo, node: &Node) {
    let q = [node.pos.x, node.pos.y, cota_declarada(node).unwrap_or(0.0)];
    // Una cota ausente va vacía: el importador la lee como «sin dato» (F12-03). La del eje viaja
    // en `DATOS` (`cota_eje`) y el importador la usa para ubicar el nodo si no hay otra (RD-B1).
    let cota = |z: Option<f64>| z.map(|z| z.to_string()).unwrap_or_default();
    let carga = format!(
        "REDES|1|N|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        node.family,
        node.ty,
        node.code,
        node.estado.key(),
        node.pos.x,
        node.pos.y,
        cota(cota_tapa(node)),
        cota(cota_solera(node)),
        cota(cota_terreno(node))
    );
    d.info(q, &carga);
    info_attrs_datos(d, q, &node.code, &node.attrs, &node.datos);
}

fn info_tramo(d: &mut Dibujo, link: &Link, node_code: impl Fn(crate::model::ElementId) -> String) {
    let medio = link.path[link.path.len() / 2];
    let q = [medio.x, medio.y, medio.z];
    let trazado: Vec<String> = link
        .path
        .iter()
        .map(|v| format!("{:.4},{:.4},{:.4}", v.x, v.y, v.z))
        .collect();
    // Campos 7 y 8: soleras propias del tramo (caídas), vacías si el origen no las declaró (F12-15).
    // Campos 9 y 10: códigos de los nodos extremos, que el importador une por código y no por
    // cercanía (RD-B1). Campo 11: el `sin_dato` del tramo, separado por comas (RD-I1). Fields 12
    // and 13: the reference of the heights and who declared it, empty if unknown (D27).
    let solera = |z: Option<f64>| {
        z.filter(|z| z.is_finite())
            .map(|z| z.to_string())
            .unwrap_or_default()
    };
    let carga = format!(
        "REDES|1|L|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        link.family,
        link.ty,
        link.code,
        link.estado.key(),
        dn_mm(link).map(|d| d.to_string()).unwrap_or_default(),
        trazado.join(";"),
        solera(link.cota_solera_inicio),
        solera(link.cota_solera_fin),
        node_code(link.from),
        node_code(link.to),
        link.sin_dato.join(","),
        link.height_reference().map_or("", |r| r.key()),
        link.height_reference
            .as_ref()
            .map_or(String::new(), |r| r.source.replace('|', " "))
    );
    d.info(q, &carga);
    info_attrs_datos(d, q, &link.code, &link.attrs, &link.datos);
}

/// Prefix of the drawing's CRS in `REDES_INFO` (F21-10): `importar dxf` reads it back, so the
/// round trip never has to be told the CRS.
pub const CRS_INFO_PREFIX: &str = "REDES|1|CRS|";

/// Prefix of the coordinate epoch in `REDES_INFO` (RD-T10b), written when the project's deliveries
/// agree on one: the round trip keeps `fuentes[].epoca` without `--epoca`.
pub const EPOCH_INFO_PREFIX: &str = "REDES|1|EPOCA|";

/// Prefix of a zone in `REDES_INFO` (F20-00f); the zone follows as its plan JSON, so a name or a
/// coordinate comes back exactly as it left.
pub const ZONE_INFO_PREFIX: &str = "REDES|1|Z|";

fn zone_line(zone: &crate::zone::Zone) -> String {
    let json = serde_json::to_string(zone).unwrap_or_default();
    format!("{ZONE_INFO_PREFIX}{json}")
}

/// Where the zone's text sits: its first vertex, or its first object that exists.
fn zone_anchor(p: &Project, zone: &crate::zone::Zone) -> [f64; 3] {
    if let Some(v) = zone.polygon.first() {
        return [v[0], v[1], 0.0];
    }
    let at = zone.codes.iter().find_map(|c| {
        p.node_by_code(c)
            .map(|n| n.pos)
            .or_else(|| p.link_by_code(c)?.path.first().map(|q| q.p2()))
    });
    at.map_or([0.0; 3], |q| [q.x, q.y, 0.0])
}

/// `ATTRS|código|k=v;…` y `DATOS|código|k=valor=unidad=fuente;…` (formato que lee el importador).
fn info_attrs_datos(
    d: &mut Dibujo,
    q: [f64; 3],
    code: &str,
    attrs: &BTreeMap<String, Value>,
    datos: &BTreeMap<String, crate::model::Dato>,
) {
    if !attrs.is_empty() {
        let a: Vec<String> = attrs
            .iter()
            .map(|(k, v)| format!("{k}={}", valor_a_texto(v)))
            .collect();
        d.info(q, &format!("ATTRS|{code}|{}", a.join(";")));
    }
    let limpio = |s: &str| s.replace([';', '|', '='], " ");
    let ds: Vec<String> = datos
        .iter()
        .filter(|(_, x)| x.valor.is_finite())
        .map(|(k, x)| {
            format!(
                "{k}={}={}={}",
                x.valor,
                limpio(&x.unidad),
                x.fuente.replace([';', '|'], " ")
            )
        })
        .collect();
    if !ds.is_empty() {
        d.info(q, &format!("DATOS|{code}|{}", ds.join(";")));
    }
}

/// The family's layer as it is wanted, `<prefijo>_<nombre>`; [`r12::SymbolNames`] makes it a valid
/// R12 name (`Sedimentador (agua potable)` → `SD_SEDIMENTADOR_AGUA_POTABLE`, D94).
fn layer_name(family_key: &str) -> String {
    let Some(f) = family(family_key) else {
        return "REDES".into();
    };
    format!("{}_{}", f.code_prefix, f.label)
}

/// Valor de atributo como texto estable para el DXF (`numo`, `int`, `bool`, `texto`).
fn valor_a_texto(v: &crate::families::Value) -> String {
    match v {
        crate::families::Value::Num(n) => format!("{n}"),
        crate::families::Value::Int(i) => format!("{i}"),
        crate::families::Value::Bool(b) => format!("{b}"),
        crate::families::Value::Text(s) => s.replace(';', ",").replace('|', "/"),
    }
}

/// A family attribute as the GeoJSON writes it (D146): a number whose family schema declares a
/// unit as `{valor, unidad}` with that unit's symbol, a number without one as a number, both as
/// stored and never converted; text and booleans as text, as the DXF writes them.
fn geojson_attr_value(family_key: &str, attr_key: &str, v: &Value) -> serde_json::Value {
    let number = match v {
        Value::Num(n) => serde_json::json!(n),
        Value::Int(i) => serde_json::json!(i),
        Value::Bool(_) | Value::Text(_) => return serde_json::json!(valor_a_texto(v)),
    };
    let unit = family(family_key)
        .and_then(|f| f.attr(attr_key))
        .map(|a| a.unit)
        .filter(|u| *u != crate::families::Unit::None);
    match unit {
        Some(u) => serde_json::json!({ "valor": number, "unidad": u.symbol() }),
        None => number,
    }
}

/// Exporta a GeoJSON (puntos y líneas con sus datos importados).
pub fn export_geojson(p: &Project, path: &Path) -> Result<usize, RedesError> {
    export_geojson_as(p, path, &GeojsonExport::default()).map(|w| w.features)
}

/// What `exportar geojson` writes: which objects, in which CRS, and the terrain's TIN.
#[derive(Clone, Copy, Default)]
pub struct GeojsonExport<'a> {
    pub scope: ExportScope,
    /// Another CRS (F21-10). Only the coordinates move: lengths and every other property stay
    /// those of the project, so a file in degrees still says metres.
    pub to: Option<&'a crate::crs::Reprojection>,
    /// The terrain's TIN as one MultiPolygon feature of its triangles (F18-08, D67).
    pub terrain: bool,
}

/// What a GeoJSON export wrote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeojsonWritten {
    /// Every feature, the terrain's included.
    pub features: usize,
    /// Terrain triangles, when the terrain was asked for and the project has one.
    pub terrain_triangles: Option<usize>,
}

/// The project as a GeoJSON at `path`, as `req` asks for.
pub fn export_geojson_as(
    p: &Project,
    path: &Path,
    req: &GeojsonExport,
) -> Result<GeojsonWritten, RedesError> {
    let (text, written) = geojson_text(p, req);
    write_output(path, text.as_bytes())?;
    Ok(written)
}

/// The GeoJSON of [`export_geojson_as`] and what it carries, without a file (F15-08b). One
/// feature per line: the terrain's can hold millions of triangles and is written as text.
pub fn geojson_text(p: &Project, req: &GeojsonExport) -> (String, GeojsonWritten) {
    let xy = |x: f64, y: f64| req.to.map_or((x, y), |r| r.apply(x, y));
    let mut features: Vec<String> = p
        .nodes
        .iter()
        .filter(|x| req.scope.keeps_node(p, x))
        .map(|n| node_feature(n, xy).to_string())
        .chain(
            p.links
                .iter()
                .filter(|x| req.scope.keeps_link(x) && x.path.len() >= 2)
                .map(|l| link_feature(l, xy).to_string()),
        )
        .collect();
    let mesh = req
        .terrain
        .then_some(p.terrain.as_ref())
        .flatten()
        .map(|terrain| TerrainMesh {
            terrain,
            to: req.to,
        });
    let terrain_triangles = mesh.map(|mesh| {
        let (feature, triangles) = terrain_mesh::terrain_feature(&mesh);
        features.push(feature);
        triangles
    });
    let crs = serde_json::json!({
        "type": "name",
        "properties": { "name": req.to.map_or(p.crs.as_str(), |r| r.target.id.as_str()) },
    });
    let text = format!(
        "{{\"type\":\"FeatureCollection\",\"crs\":{crs},\"features\":[\n{}\n]}}\n",
        features.join(",\n")
    );
    let written = GeojsonWritten {
        features: features.len(),
        terrain_triangles,
    };
    (text, written)
}

fn node_feature(n: &Node, xy: impl Fn(f64, f64) -> (f64, f64)) -> serde_json::Value {
    let mut props = serde_json::json!({
        "codigo": n.code,
        "familia": n.family,
        "subtipo": n.ty,
        "cota_terreno": cota_terreno(n),
        "estado": n.estado.key(),
        "nota": n.nota_vigente(),
    });
    for (k, v) in &n.attrs {
        props[k] = geojson_attr_value(&n.family, k, v);
    }
    for (k, d) in &n.datos {
        props[k] = serde_json::json!({ "valor": d.valor, "unidad": d.unidad, "fuente": d.fuente });
    }
    // La cota del nodo es su solera (fondo interior), no la clave (F12-01). Va después de
    // los atributos para que el valor tipado no se pise con su copia en texto.
    props["cota_solera"] = serde_json::json!(cota_solera(n));
    let (x, y) = xy(n.pos.x, n.pos.y);
    let coordinates = match cota_solera(n) {
        Some(z) => vec![x, y, z],
        None => vec![x, y],
    };
    serde_json::json!({
        "type": "Feature",
        "geometry": { "type": "Point", "coordinates": coordinates },
        "properties": props,
    })
}

fn link_feature(l: &Link, xy: impl Fn(f64, f64) -> (f64, f64)) -> serde_json::Value {
    let (measure, length) = LengthMeasure::of(l);
    let mut props = serde_json::json!({
        "codigo": l.code,
        "familia": l.family,
        "subtipo": l.ty,
        "diametro_mm": dn_mm(l),
        "longitud_m": length,
        "longitud_medida": measure.label(),
        "longitud_planta_m": l.length_2d(),
        "estado": l.estado.key(),
        "nota": l.nota_vigente(),
    });
    for (k, v) in &l.attrs {
        props[k] = geojson_attr_value(&l.family, k, v);
    }
    for (k, d) in &l.datos {
        props[k] = serde_json::json!({ "valor": d.valor, "unidad": d.unidad, "fuente": d.fuente });
    }
    // Soleras declaradas del tramo (F12-02); si el origen no las trajo, no se escriben.
    if let Some(z) = l.cota_solera_inicio {
        props["cota_solera_inicio"] = serde_json::json!(z);
    }
    if let Some(z) = l.cota_solera_fin {
        props["cota_solera_fin"] = serde_json::json!(z);
    }
    // What the Z of the coordinates stands for, as declared (D27); null if the source did not
    // say.
    props["referencia_z"] = serde_json::json!(l.height_reference().map(|r| r.key()));
    if let Some(r) = &l.height_reference {
        props["referencia_z_fuente"] = serde_json::json!(r.source);
    }
    let with_heights = l.cotas_trazado().is_some();
    let coordinates: Vec<Vec<f64>> = l
        .path
        .iter()
        .map(|q| {
            let (x, y) = xy(q.x, q.y);
            if with_heights {
                vec![x, y, q.z]
            } else {
                vec![x, y]
            }
        })
        .collect();
    serde_json::json!({
        "type": "Feature",
        "geometry": { "type": "LineString", "coordinates": coordinates },
        "properties": props,
    })
}

/// Resumen de revisión para la barra de estado y los informes.
pub fn revision_summary(p: &Project) -> (usize, usize, usize) {
    let (mut pend, mut ok, mut obs) = (0, 0, 0);
    for e in p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.estado)
        .chain(p.links.iter().filter(|l| !l.deleted).map(|l| l.estado))
    {
        match e {
            EstadoObjeto::Pendiente => pend += 1,
            EstadoObjeto::Aprobado => ok += 1,
            EstadoObjeto::Observado => obs += 1,
        }
    }
    (pend, ok, obs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F15-08b: the exports come out as text without a file, and the path wrappers write that very
    /// text.
    #[test]
    fn the_exports_are_text_without_the_disk() {
        let original = crate::demo::project().unwrap();
        let all = ExportScope::default();
        let (dxf, written) = dxf_text(&original, &all, &DxfExtras::default());
        let objects = written.objects;
        assert!(objects > 0);
        assert!(dxf.starts_with("0\nSECTION\n") && dxf.ends_with("0\nEOF\n"));
        let mut back = crate::model::Project::new("vuelta", "EPSG:32717");
        crate::ingest::import_dxf_text(
            &mut back,
            &dxf,
            Path::new("vuelta.dxf"),
            &crate::ingest::SourceCrs::default(),
        )
        .expect("the DXF text reads back");
        assert_eq!(back.nodes.len() + back.links.len(), objects);
        let approved_scope = ExportScope {
            only_approved: true,
            network: None,
        };
        let (approved, only) = dxf_text(&original, &approved_scope, &DxfExtras::default());
        assert!(only.objects <= objects && approved.len() <= dxf.len());

        let (geojson, written) = geojson_text(&original, &GeojsonExport::default());
        let features = written.features;
        let doc: serde_json::Value = serde_json::from_str(&geojson).unwrap();
        assert_eq!(doc["features"].as_array().unwrap().len(), features);
        assert_eq!(doc["crs"]["properties"]["name"], original.crs.as_str());

        let dir = crate::scratch::scratch_dir("texto");
        let (dxf_path, json_path) = (dir.join("a/x.dxf"), dir.join("b/x.geojson"));
        assert_eq!(export_dxf(&original, &dxf_path).unwrap(), objects);
        assert_eq!(export_geojson(&original, &json_path).unwrap(), features);
        assert_eq!(std::fs::read_to_string(&dxf_path).unwrap(), dxf);
        assert_eq!(std::fs::read_to_string(&json_path).unwrap(), geojson);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// La ida y vuelta por DXF no pierde familia, subtipo, código ni atributos (F8-01).
    #[test]
    fn el_dxf_vuelve_con_los_mismos_objetos() {
        let original = crate::demo_catalog::catalogo_completo().unwrap();
        let (text, written) = dxf_text(&original, &ExportScope::default(), &DxfExtras::default());
        assert!(written.objects > 0);

        let mut destino = crate::model::Project::new("vuelta", "EPSG:32717");
        let given = crate::ingest::SourceCrs::default();
        crate::ingest::import_dxf_text(&mut destino, &text, Path::new("rt.dxf"), &given)
            .expect("importa");

        assert_eq!(
            destino.nodes.len(),
            original.nodes.len(),
            "nodos: {} vs {}",
            destino.nodes.len(),
            original.nodes.len()
        );
        assert_eq!(destino.links.len(), original.links.len(), "arcos");
        for n in &original.nodes {
            let otro = destino
                .nodes
                .iter()
                .find(|x| x.code == n.code)
                .unwrap_or_else(|| panic!("falta {}", n.code));
            assert_eq!(otro.family, n.family, "familia de {}", n.code);
            assert_eq!(otro.ty, n.ty, "subtipo de {}", n.code);
            assert_eq!(
                otro.attrs.len(),
                n.attrs.len(),
                "atributos de {}: {:?} vs {:?}",
                n.code,
                otro.attrs.keys().collect::<Vec<_>>(),
                n.attrs.keys().collect::<Vec<_>>()
            );
            assert!((otro.pos.x - n.pos.x).abs() < 1e-3, "x de {}", n.code);
            assert!((otro.z_rim - n.z_rim).abs() < 1e-3, "cota de {}", n.code);
        }
    }

    /// F19-06 (D94): the chain and the city come back with every attribute and datum as they left,
    /// a unit like `m³` and a payload longer than an R12 string included, from a file that is
    /// ASCII only, with no string past 255 bytes and every layer and block name valid for R12.
    #[test]
    fn the_demos_come_back_whole_from_an_r12_file() {
        let mut pieces = false;
        for original in [
            crate::demo_cadena::cadena().unwrap(),
            crate::demo_city::ciudad().unwrap(),
        ] {
            let (text, _) = dxf_text(&original, &ExportScope::default(), &DxfExtras::default());
            assert!(text.is_ascii(), "{}: a byte past ASCII", original.name);
            assert!(text.lines().all(|l| l.len() <= r12::MAX_TEXT_BYTES));
            pieces |= text.contains(r12::INFO_PIECE_PREFIX);
            let lines: Vec<&str> = text.lines().collect();
            for pair in lines.chunks(2) {
                if let ["8", name] = pair {
                    assert_eq!(r12::r12_name(name), *name, "layer {name}");
                }
            }
            let mut back = crate::model::Project::new("vuelta", "EPSG:32717");
            crate::ingest::import_dxf_text(
                &mut back,
                &text,
                Path::new("r12.dxf"),
                &crate::ingest::SourceCrs::default(),
            )
            .expect("reads back");
            // An attribute travels as text: `Int(4)` comes back as `Num(4.0)`, the same value.
            let as_text = |attrs: &BTreeMap<String, Value>| -> BTreeMap<String, String> {
                attrs
                    .iter()
                    .map(|(k, v)| (k.clone(), valor_a_texto(v)))
                    .collect()
            };
            for n in original.nodes.iter().filter(|n| !n.deleted) {
                let other = back.node_by_code(&n.code).expect("node back");
                assert_eq!(
                    as_text(&other.attrs),
                    as_text(&n.attrs),
                    "attrs of {}",
                    n.code
                );
                assert_eq!(other.datos, n.datos, "datos of {}", n.code);
            }
            for l in original.links.iter().filter(|l| !l.deleted) {
                let other = back.link_by_code(&l.code).expect("link back");
                assert_eq!(
                    as_text(&other.attrs),
                    as_text(&l.attrs),
                    "attrs of {}",
                    l.code
                );
                assert_eq!(other.datos, l.datos, "datos of {}", l.code);
                assert_eq!(other.path.len(), l.path.len(), "path of {}", l.code);
            }
        }
        assert!(pieces, "a payload longer than an R12 string goes in pieces");
    }

    /// F21-02: the contours go to their two layers as 3D polylines at their elevation, every
    /// vertex on the level, and the drawing still comes back with the same objects.
    #[test]
    fn the_contours_go_to_their_layers_and_the_round_trip_holds() {
        let original = crate::demo::project().unwrap();
        let ruta = crate::scratch::scratch_dir("curvas").join("curvas.dxf");
        let settings = crate::terrain_contours::ContourSettings {
            shown: true,
            interval_m: 0.2,
            index_every: 5,
            labels: true,
        };
        let req = DxfExport {
            contours: Some(&settings),
            ..DxfExport::default()
        };
        let written = export_dxf_as(&original, &ruta, &req).expect("exporta");
        let lines = written.contour_lines.expect("contours asked for");
        assert!(lines > 10, "{lines} lines");
        let text = std::fs::read_to_string(&ruta).unwrap();
        let polylines_on =
            |layer: &str| text.matches(&format!("0\nPOLYLINE\n8\n{layer}\n")).count();
        let (index, intermediate) = (
            polylines_on(CONTOUR_INDEX_LAYER),
            polylines_on(CONTOUR_INTERMEDIATE_LAYER),
        );
        assert_eq!(index + intermediate, lines);
        assert!(
            index > 0 && intermediate > index,
            "{index} index, {intermediate} others"
        );
        let heights: Vec<f64> = text
            .split(&format!("0\nVERTEX\n8\n{CONTOUR_INDEX_LAYER}\n"))
            .skip(1)
            .map(|v| {
                let z = v.split("\n30\n").nth(1).unwrap().lines().next().unwrap();
                z.parse::<f64>().unwrap()
            })
            .collect();
        assert!(
            heights.iter().all(|z| (z - z.round()).abs() < 1e-6),
            "{heights:?}"
        );
        let mut back = crate::model::Project::new("vuelta", &original.crs);
        crate::ingest::import_dxf(&mut back, &crate::sources::FuentesDisco, &ruta)
            .expect("importa");
        let live = |p: &crate::model::Project| {
            (
                p.nodes.iter().filter(|n| !n.deleted).count(),
                p.links.iter().filter(|l| !l.deleted).count(),
            )
        };
        assert_eq!(live(&back), live(&original), "the contours are not objects");
        let _ = std::fs::remove_file(&ruta);
    }

    fn codes_kept(p: &Project, scope: &ExportScope) -> Vec<String> {
        let (text, _) = geojson_text(
            p,
            &GeojsonExport {
                scope: *scope,
                ..GeojsonExport::default()
            },
        );
        text.lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l.trim_end_matches(',')).ok())
            .filter_map(|f| f["properties"]["codigo"].as_str().map(str::to_string))
            .collect()
    }

    fn network(network: crate::base::catalogue::Network) -> ExportScope {
        ExportScope {
            only_approved: false,
            network: Some(network),
        }
    }

    /// F18-08, D67: a per-network export keeps the objects of that network; a common node goes
    /// with the network of its pipes, and one with no pipe stays out of both.
    #[test]
    fn a_network_export_keeps_its_objects_and_the_common_nodes_on_its_pipes() {
        use crate::family_key::Family;
        let mut p = crate::demo::project().unwrap();
        let fitting = p
            .nodes
            .iter()
            .position(|n| Family::ConductionChamber.is(&n.family))
            .unwrap();
        p.nodes[fitting].family = Family::Fitting.key().into();
        let outfall = p
            .nodes
            .iter()
            .position(|n| Family::Outfall.is(&n.family))
            .unwrap();
        let outfall_id = p.nodes[outfall].id;
        for l in &mut p.links {
            if l.from == outfall_id || l.to == outfall_id {
                l.deleted = true;
            }
        }
        p.nodes[outfall].family = Family::Benchmark.key().into();
        p.reindexar();
        let (fitting, outfall) = (p.nodes[fitting].code.clone(), p.nodes[outfall].code.clone());

        let water = codes_kept(&p, &network(crate::base::catalogue::Network::Agua));
        let sewer = codes_kept(&p, &network(crate::base::catalogue::Network::Saneamiento));
        let all = codes_kept(&p, &ExportScope::default());
        assert!(water.contains(&fitting) && !sewer.contains(&fitting));
        assert!(!water.contains(&outfall) && !sewer.contains(&outfall));
        assert!(all.contains(&outfall));
        assert_eq!(
            water.len() + sewer.len() + 1,
            all.len(),
            "{water:?} {sewer:?}"
        );
        let family_of = |code: &String| {
            let n = p.node_by_code(code).map(|n| n.family.clone());
            n.or_else(|| p.link_by_code(code).map(|l| l.family.clone()))
                .unwrap()
        };
        assert!(
            sewer
                .iter()
                .all(|c| family_of(c).starts_with("saneamiento."))
        );
        assert!(
            water
                .iter()
                .all(|c| *c == fitting || family_of(c).starts_with("agua."))
        );

        let (dxf, written) = dxf_text(
            &p,
            &network(crate::base::catalogue::Network::Agua),
            &DxfExtras::default(),
        );
        assert_eq!(written.objects, water.len());
        assert!(dxf.contains("ROT_AP_") && !dxf.contains("ROT_SAN_"));
    }

    /// F18-08: `only_approved` reaches the GeoJSON as it reaches the DXF.
    #[test]
    fn the_geojson_carries_only_the_approved_when_asked() {
        let mut p = crate::demo::project().unwrap();
        for n in &mut p.nodes {
            n.estado = EstadoObjeto::Pendiente;
        }
        for l in &mut p.links {
            l.estado = EstadoObjeto::Observado;
        }
        p.nodes[0].estado = EstadoObjeto::Aprobado;
        let approved = p.nodes[0].code.clone();
        let scope = ExportScope {
            only_approved: true,
            network: None,
        };
        assert_eq!(codes_kept(&p, &scope), vec![approved]);
        let (_, written) = dxf_text(&p, &scope, &DxfExtras::default());
        assert_eq!(written.objects, 1);
    }

    /// F18-08, D67: the TIN goes out as it is, one 3DFACE per triangle at the vertices' heights in
    /// the DXF and one MultiPolygon of its triangles in the GeoJSON; the DXF still reads back.
    #[test]
    fn the_terrain_goes_out_as_its_triangles() {
        let p = crate::demo::project().unwrap();
        let t = p.terrain.as_ref().unwrap();
        let mesh = TerrainMesh {
            terrain: t,
            to: None,
        };
        let extras = DxfExtras {
            contours: &[],
            terrain: Some(mesh),
        };
        let (dxf, written) = dxf_text(&p, &ExportScope::default(), &extras);
        assert_eq!(written.terrain_faces, Some(t.tris.len()));
        let faces = dxf
            .matches(&format!("0\n3DFACE\n8\n{TERRAIN_LAYER}\n"))
            .count();
        assert_eq!(faces, t.tris.len());
        let first = t.tris[0].map(|i| t.points[i as usize]);
        let corner = format!(
            "10\n{:.4}\n20\n{:.4}\n30\n{:.4}\n",
            first[0].e, first[0].n, first[0].z
        );
        assert!(dxf.contains(&corner), "{corner}");
        let mut back = Project::new("vuelta", &p.crs);
        crate::ingest::import_dxf_text(
            &mut back,
            &dxf,
            Path::new("t.dxf"),
            &crate::ingest::SourceCrs::default(),
        )
        .unwrap();
        assert_eq!(back.nodes.len() + back.links.len(), written.objects);

        let req = GeojsonExport {
            terrain: true,
            ..GeojsonExport::default()
        };
        let (text, written) = geojson_text(&p, &req);
        let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
        let features = doc["features"].as_array().unwrap();
        assert_eq!(features.len(), written.features);
        let terrain = features.last().unwrap();
        assert_eq!(terrain["properties"]["capa"], "terreno");
        assert_eq!(written.terrain_triangles, Some(t.tris.len()));
        let polygons = terrain["geometry"]["coordinates"].as_array().unwrap();
        assert_eq!(polygons.len(), t.tris.len());
        let ring = polygons[0][0].as_array().unwrap();
        assert_eq!(ring.len(), 4, "closed triangle");
        assert_eq!(ring[0], ring[3]);
        assert_eq!(ring[0][2].as_f64(), Some(first[0].z));
    }

    #[test]
    fn el_dxf_sale_con_entidades() {
        let p = crate::demo::project().unwrap();
        let path = crate::scratch::scratch_dir("dxf").join("p.dxf");
        let n = export_dxf(&p, &path).unwrap();
        assert!(n > 10);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("POLYLINE"));
        assert!(text.ends_with("EOF\n"));
        let _ = std::fs::remove_file(&path);
    }

    // --- Lector independiente de DXF (pares grupo/valor) para verificar la estructura (F12-08) ---

    type Ent = Vec<(i32, String)>;

    /// Lee el archivo en pares y lo parte en secciones → entidades. No usa nada del exportador.
    struct Leido {
        cabecera: BTreeMap<String, Vec<(i32, String)>>,
        capas: BTreeMap<String, i32>,
        bloques: BTreeMap<String, Vec<Ent>>,
        entidades: Vec<(String, Ent)>,
    }

    fn lee_dxf(texto: &str) -> Leido {
        let lineas: Vec<&str> = texto.lines().collect();
        assert!(lineas.len().is_multiple_of(2), "número impar de líneas");
        let pares: Vec<(i32, String)> = lineas
            .chunks(2)
            .map(|c| {
                let g = c[0].trim().parse::<i32>().unwrap_or_else(|_| {
                    panic!("código de grupo no numérico: {:?}", c[0]);
                });
                (g, c[1].to_string())
            })
            .collect();
        assert_eq!(pares.last().map(|p| p.1.as_str()), Some("EOF"));
        // Registros: cada `0` abre uno.
        let mut regs: Vec<(String, Ent)> = Vec::new();
        for (g, v) in pares {
            if g == 0 {
                regs.push((v, Vec::new()));
            } else {
                regs.last_mut()
                    .expect("par antes del primer 0")
                    .1
                    .push((g, v));
            }
        }
        let mut l = Leido {
            cabecera: BTreeMap::new(),
            capas: BTreeMap::new(),
            bloques: BTreeMap::new(),
            entidades: Vec::new(),
        };
        let mut seccion = String::new();
        let mut bloque: Option<String> = None;
        let mut secciones = Vec::new();
        for (tipo, datos) in regs {
            let val = |g: i32| datos.iter().find(|p| p.0 == g).map(|p| p.1.clone());
            match tipo.as_str() {
                "SECTION" => {
                    seccion = val(2).expect("sección sin nombre");
                    secciones.push(seccion.clone());
                    if seccion == "HEADER" {
                        let mut var = String::new();
                        for (g, v) in &datos[1..] {
                            if *g == 9 {
                                var = v.clone();
                            } else {
                                l.cabecera
                                    .entry(var.clone())
                                    .or_default()
                                    .push((*g, v.clone()));
                            }
                        }
                    }
                }
                "ENDSEC" => seccion.clear(),
                "EOF" | "TABLE" | "ENDTAB" | "SEQEND" => {}
                "LAYER" if seccion == "TABLES" => {
                    let color = val(62).expect("capa sin color").parse().unwrap();
                    assert!(val(6).is_some(), "capa sin tipo de línea");
                    l.capas.insert(val(2).expect("capa sin nombre"), color);
                }
                _ if seccion == "TABLES" => {}
                "BLOCK" => {
                    let n = val(2).expect("bloque sin nombre");
                    l.bloques.insert(n.clone(), Vec::new());
                    bloque = Some(n);
                }
                "ENDBLK" => bloque = None,
                _ if seccion == "BLOCKS" => {
                    let b = bloque.clone().expect("entidad fuera de BLOCK");
                    l.bloques.get_mut(&b).unwrap().push(datos);
                }
                _ if seccion == "ENTITIES" => l.entidades.push((tipo, datos)),
                otro => panic!("registro {otro} fuera de sección ({seccion})"),
            }
        }
        assert_eq!(secciones, ["HEADER", "TABLES", "BLOCKS", "ENTITIES"]);
        l
    }

    fn g(e: &Ent, grupo: i32) -> Option<&str> {
        e.iter().find(|p| p.0 == grupo).map(|p| p.1.as_str())
    }
    fn gf(e: &Ent, grupo: i32) -> f64 {
        g(e, grupo)
            .unwrap_or_else(|| panic!("falta el grupo {grupo}"))
            .parse()
            .unwrap()
    }

    /// The DXF `export_dxf` writes, built in memory.
    fn exporta(p: &Project) -> String {
        dxf_text(p, &ExportScope::default(), &DxfExtras::default()).0
    }

    /// F12-08: cabecera con unidades y página de códigos, y tabla de capas con todas las capas
    /// usadas, en ASCII y con color por sistema.
    #[test]
    fn el_dxf_declara_unidades_codificacion_y_capas() {
        let l = lee_dxf(&exporta(&crate::demo_catalog::catalogo_completo().unwrap()));
        assert_eq!(l.cabecera["$INSUNITS"], [(70, "6".to_string())], "metros");
        assert_eq!(l.cabecera["$DWGCODEPAGE"], [(3, "ANSI_1252".to_string())]);
        assert_eq!(l.cabecera["$ACADVER"], [(1, "AC1009".to_string())]);
        assert!(l.cabecera.contains_key("$EXTMIN") && l.cabecera.contains_key("$EXTMAX"));
        assert!(l.capas.len() > 5, "tabla LAYER con entradas: {:?}", l.capas);
        for (nombre, color) in &l.capas {
            assert!(nombre.is_ascii(), "capa no ASCII: {nombre}");
            assert!(
                !nombre.contains(['<', '>', '/', '\\', '"', ':', ';', '?', '*', '|', ',', '=']),
                "capa con carácter prohibido: {nombre}"
            );
            assert!(
                (1..=255).contains(&color.abs()),
                "color ACI de {nombre}: {color}"
            );
        }
        // Toda capa usada por una entidad está declarada.
        for (tipo, e) in &l.entidades {
            let c = g(e, 8).unwrap_or_else(|| panic!("{tipo} sin capa"));
            assert!(l.capas.contains_key(c), "{tipo} en capa no declarada {c}");
        }
        // Colores por sistema: agua potable azul, sanitario naranja; datos apagados.
        assert_eq!(l.capas["TB_TUBERIA_DE_AGUA_POTABLE"], 5);
        assert_eq!(l.capas["CL_TUBERIA"], 30);
        assert_eq!(l.capas[CAPA_OBSERVACIONES], 1);
        assert!(l.capas[CAPA_INFO] < 0, "REDES_INFO apagada");
        // Lo visible es ASCII (lo único con UTF-8 es la carga de REDES_INFO).
        for (tipo, e) in &l.entidades {
            if g(e, 8) != Some(CAPA_INFO) {
                for (_, v) in e {
                    assert!(v.is_ascii(), "{tipo} con texto no ASCII: {v}");
                }
            }
        }
    }

    /// F12-08: el bloque del pozo mide DI (radio DI/2), la línea va de la tapa a la solera hacia
    /// abajo y los atributos llevan código y cotas.
    #[test]
    fn el_pozo_sale_con_su_diametro_su_altura_y_sus_atributos() {
        let p = crate::demo::project().unwrap();
        let pozo = p
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo" && n.num("diametro_interior").is_some())
            .expect("la demo tiene pozos");
        let l = lee_dxf(&exporta(&p));
        let ins = l
            .entidades
            .iter()
            .position(|(t, e)| {
                t == "INSERT"
                    && (gf(e, 10) - pozo.pos.x).abs() < 1e-3
                    && (gf(e, 20) - pozo.pos.y).abs() < 1e-3
            })
            .expect("INSERT del pozo");
        let e = &l.entidades[ins].1;
        let bloque = &l.bloques[g(e, 2).unwrap()];
        let circ = bloque
            .iter()
            .find(|b| b.iter().any(|p| p.0 == 40) && g(b, 2).is_none())
            .expect("círculo en el bloque");
        let radio = gf(circ, 40) * gf(e, 41);
        assert!(
            (radio - pozo.drawing_diameter_m() / 2.0).abs() < 1e-3,
            "radio dibujado {radio} para DI {}",
            pozo.drawing_diameter_m()
        );
        assert!((gf(e, 30) - pozo.z_rim).abs() < 1e-3, "inserto en la tapa");
        // Atributos tras el INSERT hasta el SEQEND.
        let mut attribs = BTreeMap::new();
        for (t, a) in &l.entidades[ins + 1..] {
            if t != "ATTRIB" {
                break;
            }
            attribs.insert(g(a, 2).unwrap().to_string(), g(a, 1).unwrap().to_string());
        }
        assert_eq!(attribs["CODIGO"], pozo.code);
        assert_eq!(attribs["COTA_TAPA"], format!("{:.3}", pozo.z_rim));
        assert_eq!(attribs["COTA_SOLERA"], format!("{:.3}", pozo.z_invert));
        assert_eq!(
            attribs["PROFUNDIDAD"],
            format!("{:.3}", pozo.z_rim - pozo.z_invert)
        );
        // Cada ATTRIB tiene su ATTDEF en el bloque.
        let defs: Vec<&str> = bloque.iter().filter_map(|b| g(b, 2)).collect();
        assert!(attribs.keys().all(|k| defs.contains(&k.as_str())));

        let linea = l
            .entidades
            .iter()
            .find(|(t, e)| {
                t == "LINE"
                    && (gf(e, 10) - pozo.pos.x).abs() < 1e-3
                    && (gf(e, 20) - pozo.pos.y).abs() < 1e-3
            })
            .map(|(_, e)| e)
            .expect("línea del pozo");
        assert!(
            (gf(linea, 30) - pozo.z_rim).abs() < 1e-3,
            "arranca en la tapa"
        );
        assert!(
            (gf(linea, 31) - pozo.z_invert).abs() < 1e-3,
            "baja a la solera"
        );

        // Rótulo del pozo en su capa de rotulación.
        let rot: Vec<&str> = l
            .entidades
            .iter()
            .filter(|(t, e)| t == "TEXT" && g(e, 8) == Some("ROT_SAN_NODOS"))
            .filter_map(|(_, e)| g(e, 1))
            .collect();
        assert!(rot.contains(&pozo.code.as_str()));
        assert!(rot.contains(&format!("CT {:.2}", pozo.z_rim).as_str()));
        assert!(rot.contains(&format!("CS {:.2}", pozo.z_invert).as_str()));
        assert!(rot.contains(&format!("H {:.2}", pozo.z_rim - pozo.z_invert).as_str()));
    }

    /// F12-08: un pozo sin solera ni diámetro declarados no recibe cotas ni diámetro inventados.
    #[test]
    fn el_pozo_sin_datos_no_inventa_cotas() {
        let mut p = crate::demo::project().unwrap();
        let i = p
            .nodes
            .iter()
            .position(|n| n.family == "saneamiento.pozo")
            .unwrap();
        p.nodes[i].z_invert = f64::NAN;
        p.nodes[i].attrs.remove("diametro_interior");
        let pozo = p.nodes[i].clone();
        let l = lee_dxf(&exporta(&p));
        let en_pozo = |e: &Ent| {
            (gf(e, 10) - pozo.pos.x).abs() < 1e-3 && (gf(e, 20) - pozo.pos.y).abs() < 1e-3
        };
        let ins = l
            .entidades
            .iter()
            .position(|(t, e)| t == "INSERT" && en_pozo(e))
            .unwrap();
        assert_eq!(
            gf(&l.entidades[ins].1, 41),
            1.0,
            "sin DI: símbolo a escala 1"
        );
        let etiquetas: Vec<&str> = l.entidades[ins + 1..]
            .iter()
            .take_while(|(t, _)| t == "ATTRIB")
            .filter_map(|(_, a)| g(a, 2))
            .collect();
        assert!(etiquetas.contains(&"CODIGO") && etiquetas.contains(&"COTA_TAPA"));
        assert!(!etiquetas.contains(&"COTA_SOLERA"), "{etiquetas:?}");
        assert!(!etiquetas.contains(&"PROFUNDIDAD"), "{etiquetas:?}");
        assert!(
            !l.entidades
                .iter()
                .any(|(t, e)| (t == "LINE" || t == "POINT") && en_pozo(e)),
            "sin solera no hay línea ni punto"
        );
        // La carga de REDES_INFO no cambia de formato (F8); lo visible no lleva NaN.
        for (_, e) in l
            .entidades
            .iter()
            .filter(|(t, e)| t == "TEXT" && g(e, 8) != Some(CAPA_INFO))
        {
            let v = g(e, 1).unwrap_or("");
            assert!(!v.contains("NaN"), "texto con NaN: {v}");
        }
    }

    /// F12-08: rótulo de tramo con DN, material, longitud y pendiente; sin dato no hay rótulo de
    /// ese dato; la pendiente derivada de las soleras se marca, y si no cuadra con la declarada
    /// salen las dos.
    #[test]
    fn el_tramo_se_rotula_solo_con_lo_que_existe() {
        let mut p = crate::demo::project().unwrap();
        let i = p
            .links
            .iter()
            .position(|x| x.get("material").is_some() && x.num("pendiente").is_some())
            .expect("tramo con material y pendiente");
        let otros: Vec<usize> = (0..p.links.len()).filter(|k| *k != i).take(3).collect();
        let (j, k, m) = (otros[0], otros[1], otros[2]);
        // Tramo j: sin material, sin pendiente, sin DN y sin soleras declaradas.
        for x in [j, k] {
            p.links[x].attrs.remove("material");
            p.links[x].attrs.remove("pendiente");
            p.links[x].d_mm = 0;
            p.links[x].cota_solera_inicio = None;
            p.links[x].cota_solera_fin = None;
        }
        // Tramo k: solo soleras declaradas (1 m de caída).
        p.links[k].cota_solera_inicio = Some(100.0);
        p.links[k].cota_solera_fin = Some(99.0);
        // Tramo m: pendiente declarada que no cuadra con sus soleras.
        p.links[m]
            .attrs
            .insert("pendiente".into(), Value::Num(0.02));
        p.links[m].cota_solera_inicio = Some(100.0);
        p.links[m].cota_solera_fin = Some(100.0);
        let (ti, tj, tk, tm) = (
            p.links[i].clone(),
            p.links[j].clone(),
            p.links[k].clone(),
            p.links[m].clone(),
        );
        let l = lee_dxf(&exporta(&p));
        let rotulos: Vec<String> = l
            .entidades
            .iter()
            .filter(|(t, e)| t == "TEXT" && g(e, 8).is_some_and(|c| c.ends_with("_TRAMOS")))
            .filter_map(|(_, e)| g(e, 1).map(String::from))
            .collect();
        let de = |code: &str| {
            rotulos
                .iter()
                .find(|r| r.split(' ').next() == Some(code))
                .unwrap_or_else(|| panic!("sin rótulo para {code}: {rotulos:?}"))
                .clone()
        };
        let ri = de(&ti.code);
        assert!(ri.contains(&format!("DN{}", ti.d_mm)), "{ri}");
        let mat = ti.get("material").unwrap().as_str().unwrap().to_uppercase();
        assert!(ri.contains(&mat), "{ri}");
        assert!(ri.contains(&format!("L={:.2} m", ti.length_2d())), "{ri}");
        let pend = ti.num("pendiente").unwrap() * 100.0;
        assert!(ri.contains(&format!("i={pend:.2} %")), "{ri}");
        assert!(!ri.contains("soleras"), "pendiente declarada: {ri}");

        let rj = de(&tj.code);
        assert!(!rj.contains("DN"), "sin DN no se rotula DN: {rj}");
        assert!(!rj.contains(&mat), "sin material no se inventa: {rj}");
        assert!(
            !rj.contains("i="),
            "sin pendiente ni soleras no hay pendiente: {rj}"
        );
        assert!(rj.contains("L="), "la longitud es geometría: {rj}");

        let rk = de(&tk.code);
        let g_k = 100.0 / tk.length_2d();
        assert!(rk.contains(&format!("i={g_k:.2} % (soleras)")), "{rk}");

        let rm = de(&tm.code);
        assert!(
            rm.contains("i=2.00 % (soleras 0.00 %)"),
            "discrepancia: {rm}"
        );
    }

    /// F12-08: notas y estados de la revisión en la capa OBSERVACIONES, con tildes escapadas.
    #[test]
    fn las_observaciones_van_a_su_capa() {
        let mut p = crate::demo::project().unwrap();
        let (cn, cl) = (p.nodes[0].code.clone(), p.links[0].code.clone());
        p.observar(&cn, "Revisar cota de tubería\nen campo", None)
            .unwrap();
        p.observar(&cl, "Falta junta", None).unwrap();
        let l = lee_dxf(&exporta(&p));
        let obs: Vec<&Ent> = l
            .entidades
            .iter()
            .filter(|(_, e)| g(e, 8) == Some(CAPA_OBSERVACIONES))
            .map(|(_, e)| e)
            .collect();
        let textos: Vec<&str> = obs.iter().filter_map(|e| g(e, 1)).collect();
        assert!(
            textos.contains(
                &format!("{cn} OBSERVADO: Revisar cota de tuber\\U+00EDa en campo").as_str()
            ),
            "{textos:?}"
        );
        assert!(
            textos
                .iter()
                .any(|t| t.starts_with(&cl) && t.ends_with("Falta junta")),
            "{textos:?}"
        );
        // Nube alrededor del observado.
        assert!(obs.iter().any(|e| g(e, 1).is_none() && g(e, 40).is_some()));
        // Un pendiente sin nota no genera observación.
        let pendiente = p
            .nodes
            .iter()
            .find(|n| n.estado == EstadoObjeto::Pendiente && n.nota_vigente().is_none())
            .unwrap();
        assert!(
            !textos
                .iter()
                .any(|t| t.starts_with(&format!("{} ", pendiente.code)))
        );
    }

    /// F12-08 y F13-03: un aprobado no entra en OBSERVACIONES aunque tuviera observaciones (ya
    /// cerradas); un observado (con alguna abierta), siempre.
    #[test]
    fn observaciones_solo_si_observado_o_con_nota() {
        let mut p = crate::demo::project().unwrap();
        let c: Vec<String> = (0..3).map(|i| p.nodes[i].code.clone()).collect();
        p.aprobar_objeto(&c[0], None).unwrap();
        p.observar(&c[1], "Cumple", None).unwrap();
        p.aprobar_objeto(&c[1], Some("Revisado")).unwrap();
        p.observar(&c[2], "Revisar", None).unwrap();
        let l = lee_dxf(&exporta(&p));
        let textos: Vec<&str> = l
            .entidades
            .iter()
            .filter(|(_, e)| g(e, 8) == Some(CAPA_OBSERVACIONES))
            .filter_map(|(_, e)| g(e, 1))
            .collect();
        let hay = |code: &str| textos.iter().any(|t| t.starts_with(&format!("{code} ")));
        assert!(!hay(&c[0]), "aprobado sin nota: {textos:?}");
        assert!(!hay(&c[1]), "aprobado con observación cerrada: {textos:?}");
        assert!(hay(&c[2]), "observado: {textos:?}");
    }

    /// F12-03: un pozo sin terreno y un tramo sin DN no se rotulan y siguen sin ese dato tras
    /// exportar e importar.
    #[test]
    fn lo_que_falta_no_se_rotula_y_vuelve_como_falta() {
        let mut p = crate::demo::project().unwrap();
        p.nodes[0].z_terrain = -777.0;
        p.nodes[0].sin_dato = vec![crate::model::COTA_TERRENO.to_string()];
        p.links[0].d_mm = 200;
        p.links[0].sin_dato = vec![crate::model::DIAMETRO_NOMINAL.to_string()];
        let (cn, cl) = (p.nodes[0].code.clone(), p.links[0].code.clone());
        let t = exporta(&p);
        assert!(!t.contains("-777"), "el valor de dibujo no se escribe");
        let l = lee_dxf(&t);
        for (_, e) in &l.entidades {
            if let Some(x) = g(e, 1)
                && x.starts_with(&cl)
                && g(e, 8).is_some_and(|c| c.starts_with("ROT_"))
            {
                assert!(!x.contains("DN"), "{x}");
            }
        }
        let mut d = crate::model::Project::new("vuelta", "EPSG:32717");
        let given = crate::ingest::SourceCrs::default();
        crate::ingest::import_dxf_text(&mut d, &t, Path::new("faltas.dxf"), &given).unwrap();
        let n = d.nodes.iter().find(|x| x.code == cn).unwrap();
        assert_eq!(n.cota_terreno(), None);
        let k = d.links.iter().find(|x| x.code == cl).unwrap();
        assert_eq!(k.dn(), None);
        let n1 = d.nodes.iter().find(|x| x.code == p.nodes[1].code).unwrap();
        assert!(n1.cota_terreno().is_some());
    }

    /// RD-I1: a link whose path Z is drawing (undeclared solera or interpolated vertices) goes out
    /// as a plan polyline without Z; one with every height declared stays a 3D polyline.
    #[test]
    fn drawing_only_heights_go_out_in_plan() {
        let mut p = crate::demo::project().unwrap();
        p.links[0].sin_dato = vec![crate::model::COTA_VERTICES.to_string()];
        p.links[1].sin_dato = vec![crate::model::COTA_SOLERA.to_string()];
        let l = lee_dxf(&exporta(&p));
        let polylines: Vec<&Ent> = l
            .entidades
            .iter()
            .filter(|(t, e)| t == "POLYLINE" && g(e, 8).is_some_and(|c| !c.starts_with("CURVAS")))
            .map(|(_, e)| e)
            .collect();
        assert_eq!(polylines.len(), p.links.len());
        assert_eq!(g(polylines[0], 70), Some("0"), "interpolated vertices");
        assert_eq!(g(polylines[1], 70), Some("0"), "undeclared solera");
        assert!(polylines[2..].iter().all(|e| g(e, 70) == Some("8")));
        let first_vertices: Vec<&Ent> = l
            .entidades
            .iter()
            .skip_while(|(t, _)| t != "POLYLINE")
            .skip(1)
            .take_while(|(t, _)| t == "VERTEX")
            .map(|(_, e)| e)
            .collect();
        assert_eq!(first_vertices.len(), p.links[0].path.len());
        assert!(first_vertices.iter().all(|v| g(v, 30).is_none()), "no Z");
    }

    /// Los datos de los tramos también vuelven (antes no se escribían y los de los nodos salían en
    /// un formato que el importador descartaba).
    #[test]
    fn los_datos_vuelven_por_el_dxf() {
        let mut original = crate::demo::project().unwrap();
        original.links[0].datos.insert(
            "caudal".into(),
            crate::model::Dato {
                valor: 12.5,
                unidad: "L/s".into(),
                fuente: "SWMM".into(),
            },
        );
        let mut destino = crate::model::Project::new("vuelta", "EPSG:32717");
        let given = crate::ingest::SourceCrs::default();
        crate::ingest::import_dxf_text(
            &mut destino,
            &exporta(&original),
            Path::new("datos.dxf"),
            &given,
        )
        .unwrap();
        for n in original.nodes.iter().filter(|n| !n.deleted) {
            let otro = destino.nodes.iter().find(|x| x.code == n.code).unwrap();
            assert_eq!(otro.datos.len(), n.datos.len(), "datos de {}", n.code);
        }
        let l0 = &original.links[0];
        let otro = destino.links.iter().find(|x| x.code == l0.code).unwrap();
        let d = &otro.datos["caudal"];
        assert_eq!(
            (d.valor, d.unidad.as_str(), d.fuente.as_str()),
            (12.5, "L/s", "SWMM")
        );
    }

    #[test]
    fn el_geojson_tiene_features() {
        let p = crate::demo::project().unwrap();
        let path = crate::scratch::scratch_dir("geojson").join("p.geojson");
        let n = export_geojson(&p, &path).unwrap();
        assert_eq!(n, p.count());
        let _ = std::fs::remove_file(&path);
    }

    /// RD-M5b, D30: a link's `longitud_m` is the 3D one when its heights are data and the plan
    /// one otherwise, `longitud_medida` says which, and the plan one goes beside it.
    #[test]
    fn the_geojson_says_what_each_length_measures() {
        let mut p = crate::demo::project().unwrap();
        p.links[0].sin_dato.push(crate::model::COTA_SOLERA.into());
        let (text, _) = geojson_text(&p, &GeojsonExport::default());
        let fc: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut seen = (0, 0);
        for f in fc["features"].as_array().unwrap() {
            let props = &f["properties"];
            let Some(l) = p.links.iter().find(|l| props["codigo"] == l.code.as_str()) else {
                continue;
            };
            let (measure, length) = LengthMeasure::of(l);
            assert_eq!(props["longitud_m"].as_f64(), Some(length), "{}", l.code);
            assert_eq!(props["longitud_planta_m"].as_f64(), Some(l.length_2d()));
            assert_eq!(props["longitud_medida"], measure.label().as_str());
            match measure {
                LengthMeasure::Grid3d => seen.0 += 1,
                LengthMeasure::GridPlan { .. } => seen.1 += 1,
            }
        }
        assert!(seen.0 > 0 && seen.1 > 0, "{seen:?}");
    }

    /// El GeoJSON escribe la solera del nodo como `cota_solera`, nunca como `cota_clave` (F12-01).
    #[test]
    fn el_geojson_exporta_la_solera_y_no_la_llama_clave() {
        let p = crate::demo::project().unwrap();
        let (text, _) = geojson_text(&p, &GeojsonExport::default());
        let fc: serde_json::Value = serde_json::from_str(&text).unwrap();
        let features = fc["features"].as_array().unwrap();
        let mut puntos = 0;
        for f in features.iter().filter(|f| f["geometry"]["type"] == "Point") {
            let props = &f["properties"];
            assert!(
                props.get("cota_clave").is_none(),
                "nodo con cota_clave: {props}"
            );
            let codigo = props["codigo"].as_str().unwrap();
            let n = p.nodes.iter().find(|n| n.code == codigo).unwrap();
            assert_eq!(props["cota_solera"].as_f64(), Some(n.z_invert), "{codigo}");
            puntos += 1;
        }
        assert!(puntos > 0);
    }
}
