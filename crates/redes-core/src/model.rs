//! Modelo de datos de **Redes**: un documento para *ver* y *aprobar* redes ya diseñadas en
//! otras herramientas. Aquí no se calcula nada: los números que se muestran vienen del archivo
//! de origen y se guardan como datos con su procedencia.
//!
//! Invariantes:
//! - La identidad es [`ElementId`] (slot + generación); nunca un puntero ni un orden implícito.
//! - Los objetos **no se referencian entre sí** salvo por `ElementId`.
//! - La geometría es 3D: planta (E, N) en el CRS del proyecto y cotas en metros.
//! - Todo valor numérico de diseño se guarda en `resultados` con la app de la que vino; el
//!   visor lo muestra y **no lo recalcula**.

use crate::error::RedesError;
use crate::redes_err;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::base::{Comando, Observacion, ReglasValidacion, SCHEMA_VERSION, nota_vigente};
use crate::families::{Value, family};
use crate::geom::{Bbox, P2, P3};
use crate::pinned_element::{NodeElement, PinnedElement};
use crate::terrain::Terrain;

mod indice;

/// Identidad de un elemento. 8 bytes; `slot` nunca se reutiliza con la misma `generation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ElementId {
    pub slot: u32,
    pub generation: u32,
}

impl ElementId {
    pub const fn new(slot: u32, generation: u32) -> Self {
        ElementId { slot, generation }
    }
    pub fn short(self) -> String {
        format!("{:04x}.{:04x}", self.slot, self.generation)
    }
    pub fn parse(s: &str) -> Option<ElementId> {
        let (a, b) = s.split_once('.')?;
        Some(ElementId::new(
            u32::from_str_radix(a, 16).ok()?,
            u32::from_str_radix(b, 16).ok()?,
        ))
    }
}

impl std::fmt::Display for ElementId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.short())
    }
}

/// Estado de revisión de un objeto (el flujo de aprobación es la razón de ser del visor).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoObjeto {
    Pendiente,
    Aprobado,
    Observado,
}

impl EstadoObjeto {
    pub fn key(self) -> &'static str {
        match self {
            EstadoObjeto::Pendiente => "pendiente",
            EstadoObjeto::Aprobado => "aprobado",
            EstadoObjeto::Observado => "observado",
        }
    }
}

/// Estado global del proyecto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoProyecto {
    Importado,
    EnRevision,
    Aprobado,
}

impl EstadoProyecto {
    pub fn key(self) -> &'static str {
        match self {
            EstadoProyecto::Importado => "importado",
            EstadoProyecto::EnRevision => "en_revision",
            EstadoProyecto::Aprobado => "aprobado",
        }
    }
}

/// Un número que vino de otra aplicación. Se muestra tal cual, con su unidad y su fuente.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dato {
    pub valor: f64,
    pub unidad: String,
    /// Aplicación o archivo del que procede (`SWMM`, `Civil 3D`, `EPANET`…).
    pub fuente: String,
}

/// De dónde salió el proyecto.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fuente {
    pub app: String,
    pub archivo: String,
    pub formato: String,
    pub importado_en: String,
    /// The CRS the delivery declared (F21-10); `None` for what has no coordinates (a catalogue).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crs: Option<String>,
    /// The reprojection and datum shift applied at import, with its EPSG codes and accuracy.
    #[serde(
        rename = "reproyeccion",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub reprojection: Option<String>,
    /// The surface a survey went into (F21-07); `None` for what is not a survey.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superficie: Option<String>,
    /// How the survey's TIN was retouched at import, if it was (`--sin-terrazas`, F21-08).
    #[serde(
        rename = "triangulacion",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub triangulation: Option<String>,
    /// The thinning asked for at import (`--paso` of a LAS cloud, F21-06d): never silent.
    #[serde(rename = "aligerado", default, skip_serializing_if = "Option::is_none")]
    pub thinning: Option<String>,
    /// The coordinate epoch the delivery declared, in decimal years (RD-T10); `None` when it did
    /// not say. Deliveries in different epochs are warned of, never moved (D38).
    #[serde(rename = "epoca", default, skip_serializing_if = "Option::is_none")]
    pub epoch: Option<f64>,
}

/// Un nodo del grafo (pozo, cámara, tanque, descarga, captación, válvula, hidrante).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: ElementId,
    /// Clave de familia, `dominio.familia`.
    pub family: String,
    /// Subtipo de catálogo.
    pub ty: String,
    /// Código legible único en el proyecto (`PZ-001`).
    pub code: String,
    /// Planta en coordenadas del proyecto (m).
    pub pos: P2,
    /// Cota de terreno natural (m).
    pub z_terrain: f64,
    /// Cota de tapa / rasante (m).
    pub z_rim: f64,
    /// Cota de solera (fondo interior) (m).
    pub z_invert: f64,
    /// Atributos de la familia (geometría y descripción, no resultados).
    pub attrs: BTreeMap<String, Value>,
    /// Números calculados por la app de origen (caudal, volumen, presión…).
    #[serde(default)]
    pub datos: BTreeMap<String, Dato>,
    /// Pieza de la biblioteca que da la apariencia de este objeto (`biblioteca.json`).
    ///
    /// Si está vacío se dibuja la pieza paramétrica; si apunta a un `.glb` de la biblioteca, el
    /// visor usa ese modelo y sus medidas alimentan los datos del objeto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modelo: Option<String>,
    /// The library element the plan asked for and the import pinned (F25-05, D132): drawn in
    /// place of `modelo` when it was found, else the fallback piece.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elemento: Option<NodeElement>,
    #[serde(default = "estado_pendiente")]
    pub estado: EstadoObjeto,
    /// Observaciones de la revisión, con historial (F13-03). Sustituyen a la antigua `nota`
    /// única (sin conversión desde `redes.project/2`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observaciones: Vec<Observacion>,
    #[serde(default)]
    pub deleted: bool,
    /// Datos que el origen **no trajo** (F12-03): claves [`COTA_TERRENO`], [`COTA_TAPA`],
    /// [`COTA_SOLERA`]. El campo numérico correspondiente guarda solo un valor de **dibujo** (la
    /// otra cota conocida, de modo que la pieza sale plana) y nunca se muestra como dato: se lee
    /// con [`Node::cota_terreno`], [`Node::cota_tapa`] y [`Node::cota_solera`], que dan `None`.
    /// Vacío en los `.redes` anteriores: entonces todo lo guardado es dato.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sin_dato: Vec<String>,
}

/// Clave de [`Node::sin_dato`]: falta la cota de terreno.
pub const COTA_TERRENO: &str = "cota_terreno";
/// Clave de [`Node::sin_dato`]: falta la cota de tapa.
pub const COTA_TAPA: &str = "cota_tapa";
/// Clave de [`Node::sin_dato`] y [`Link::sin_dato`]: falta la cota de solera (en un tramo, la de
/// su trazado).
pub const COTA_SOLERA: &str = "cota_solera";
/// Clave de [`Link::sin_dato`]: los vértices intermedios no traían cota y su Z se interpoló por
/// longitud entre las soleras declaradas del tramo (F12-15). Es geometría de dibujo, no dato; las
/// soleras de los extremos sí lo son.
pub const COTA_VERTICES: &str = "cota_vertices";
/// Clave de [`Link::sin_dato`]: falta el diámetro nominal.
pub const DIAMETRO_NOMINAL: &str = "diametro_nominal";

/// Diameter (m) of the fallback piece of a node that declares none. Drawing only: the inspector
/// shows `—` for the missing datum (D4).
pub const FALLBACK_DRAWING_DIAMETER_M: f64 = 1.20;

/// Texto con que se muestra un dato ausente.
pub const SIN_DATO: &str = "—";

/// Why a link has no 3D length: its heights are not data (D30).
pub const NO_DECLARED_HEIGHTS: &str = "el tramo no trae cotas que sean dato";
/// Why a link has no 3D length: its intermediate heights were interpolated for drawing (F12-15).
pub const INTERPOLATED_VERTEX_HEIGHTS: &str =
    "las cotas de los vértices intermedios se interpolaron para dibujar: no son dato";

/// Every length is measured on the grid of the project's CRS: Redes applies no scale or elevation
/// factor (that would be a calculation, D4), and says so (D30).
pub const GRID_OF_PROJECT_CRS: &str = "de cuadrícula (CRS del proyecto)";

/// What the main figure of a length row is (D30).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LengthMeasure {
    /// Along the declared heights.
    Grid3d,
    /// In plan, because the heights are not data, and why.
    GridPlan { why: &'static str },
}

impl LengthMeasure {
    pub fn label(self) -> String {
        match self {
            LengthMeasure::Grid3d => self.kind().to_string(),
            LengthMeasure::GridPlan { why } => format!("{}; sin 3D: {why}", self.kind()),
        }
    }
    /// The label without the reason, to total the rows of one kind.
    pub fn kind(self) -> &'static str {
        match self {
            LengthMeasure::Grid3d => "3D de cuadrícula (CRS del proyecto)",
            LengthMeasure::GridPlan { .. } => "en planta de cuadrícula (CRS del proyecto)",
        }
    }
    /// The main length of a link and what it measures.
    pub fn of(l: &Link) -> (LengthMeasure, f64) {
        match l.length_3d_from_data() {
            Ok(length) => (LengthMeasure::Grid3d, length),
            Err(why) => (LengthMeasure::GridPlan { why }, l.length_2d()),
        }
    }
}

fn estado_pendiente() -> EstadoObjeto {
    EstadoObjeto::Pendiente
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.attrs.get(key)
    }
    pub fn num(&self, key: &str) -> Option<f64> {
        self.attrs.get(key).and_then(|v| v.as_f64())
    }
    /// ¿Falta este dato en el origen? (`clave` de [`Node::sin_dato`]).
    pub fn falta(&self, clave: &str) -> bool {
        self.sin_dato.iter().any(|k| k == clave)
    }
    /// Cota de terreno, si el origen la trajo.
    pub fn cota_terreno(&self) -> Option<f64> {
        (!self.falta(COTA_TERRENO)).then_some(self.z_terrain)
    }
    /// Cota de tapa, si el origen la trajo.
    pub fn cota_tapa(&self) -> Option<f64> {
        (!self.falta(COTA_TAPA)).then_some(self.z_rim)
    }
    /// Cota de solera, si el origen la trajo.
    pub fn cota_solera(&self) -> Option<f64> {
        (!self.falta(COTA_SOLERA)).then_some(self.z_invert)
    }
    /// Sin altura dibujable: falta la solera, o faltan a la vez tapa y terreno. Se dibuja un
    /// símbolo plano «sin dato», no una pieza con una altura inventada.
    pub fn sin_altura(&self) -> bool {
        self.falta(COTA_SOLERA) || (self.falta(COTA_TAPA) && self.falta(COTA_TERRENO))
    }
    /// Altura con datos: (tapa o, si falta, terreno) − solera. `None` si falta alguna.
    pub fn altura_dato(&self) -> Option<f64> {
        let arriba = self.cota_tapa().or(self.cota_terreno())?;
        Some((arriba - self.cota_solera()?).max(0.0))
    }
    /// Diferencia geométrica terreno − solera (para dibujar la altura del pozo).
    pub fn altura(&self) -> f64 {
        (self.z_terrain - self.z_invert).max(0.0)
    }
    /// Declared inner diameter (m), if the source brought one.
    pub fn inner_diameter_m(&self) -> Option<f64> {
        self.num("diametro_interior")
            .filter(|d| d.is_finite() && *d > 0.0)
    }
    /// Size the fallback piece is drawn with: the declared inner diameter or, without it, a
    /// drawing constant that is never shown as data (D4).
    pub fn drawing_diameter_m(&self) -> f64 {
        self.inner_diameter_m()
            .unwrap_or(FALLBACK_DRAWING_DIAMETER_M)
    }
    /// Texto de la última observación abierta (lo que antes mostraba la `nota`).
    pub fn nota_vigente(&self) -> Option<&str> {
        nota_vigente(&self.observaciones)
    }
}

/// Un arco del grafo (tubería, canal, acometida, sifón).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: ElementId,
    pub family: String,
    pub ty: String,
    pub code: String,
    pub from: ElementId,
    pub to: ElementId,
    /// 3D path: plan and, at every vertex, the height the source declared, in the reference of
    /// [`Link::height_reference`] (D27): axis, invert or crown. Never converted between them.
    pub path: Vec<P3>,
    /// Diámetro nominal (mm). Es una designación comercial: no es el interior ni el exterior.
    pub d_mm: u32,
    pub attrs: BTreeMap<String, Value>,
    #[serde(default)]
    pub datos: BTreeMap<String, Dato>,
    #[serde(default = "estado_pendiente")]
    pub estado: EstadoObjeto,
    /// Observaciones de la revisión, con historial (F13-03). Sustituyen a la antigua `nota`
    /// única (sin conversión desde `redes.project/2`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observaciones: Vec<Observacion>,
    #[serde(default)]
    pub deleted: bool,
    /// Cota de solera declarada por el origen al inicio del tramo (m). `None` si no la trae: no
    /// se toma la del pozo, que puede estar más baja (caída) o en otra entrada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cota_solera_inicio: Option<f64>,
    /// Cota de solera declarada por el origen al final del tramo (m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cota_solera_fin: Option<f64>,
    /// Datos que el origen no trajo (F12-03): [`DIAMETRO_NOMINAL`] (entonces `d_mm` = 0) y
    /// [`COTA_SOLERA`] (las cotas del trazado son solo de dibujo). Ver [`Node::sin_dato`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sin_dato: Vec<String>,
    /// Library piece the link is drawn with: one baked segment laid along it (F17-04), like
    /// [`Node::modelo`]. Without it the link keeps the parametric pipe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modelo: Option<String>,
    /// What the heights of [`Link::path`] stand for, as the source declared it (D27). `None`: the
    /// source did not say, and nothing that needs it is shown or evaluated.
    #[serde(
        rename = "referencia_z",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub height_reference: Option<DeclaredHeightReference>,
}

/// The point of the pipe section a declared height refers to (D27).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HeightReference {
    /// The pipe axis: what EPANET and a Civil 3D pressure network give.
    Eje,
    /// The invert, the lowest point inside the pipe.
    Solera,
    /// The crown, the highest point inside the pipe.
    Clave,
}

impl HeightReference {
    pub const ALL: [HeightReference; 3] = [
        HeightReference::Eje,
        HeightReference::Solera,
        HeightReference::Clave,
    ];

    pub fn key(self) -> &'static str {
        match self {
            HeightReference::Eje => "eje",
            HeightReference::Solera => "solera",
            HeightReference::Clave => "clave",
        }
    }

    pub fn parse(text: &str) -> Option<HeightReference> {
        Self::ALL.into_iter().find(|r| r.key() == text.trim())
    }

    /// How far the pipe axis lies above a height in this reference, for a bore of `bore_m`. Only
    /// to place the drawn solid: no height in the data is ever moved by it (D27).
    pub fn axis_rise_m(self, bore_m: f64) -> f64 {
        match self {
            HeightReference::Eje => 0.0,
            HeightReference::Solera => bore_m * 0.5,
            HeightReference::Clave => -bore_m * 0.5,
        }
    }
}

/// A height reference with the source that declared it, like a [`Dato`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeclaredHeightReference {
    #[serde(rename = "valor")]
    pub value: HeightReference,
    #[serde(rename = "fuente")]
    pub source: String,
}

impl DeclaredHeightReference {
    pub fn new(value: HeightReference, source: impl Into<String>) -> Self {
        DeclaredHeightReference {
            value,
            source: source.into(),
        }
    }
}

/// How a link is drawn (D27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipeDrawing {
    /// A pipe of its diameter, placed from its heights in their declared reference.
    Solid,
    /// A line at the declared heights: the reference or the diameter that would place the
    /// solid is missing.
    Line(LineReason),
    /// No declared height: a grey line at drawing heights (F12-03).
    WithoutHeights,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineReason {
    NoReference,
    NoDiameter(HeightReference),
}

impl LineReason {
    /// Why the link is a line, for the inspector and the legend.
    pub fn label(self) -> &'static str {
        match self {
            LineReason::NoReference => "sin referencia de Z: línea a la cota declarada",
            LineReason::NoDiameter(HeightReference::Eje) => "sin diámetro: eje como línea",
            LineReason::NoDiameter(_) => "sin diámetro: línea a la cota declarada",
        }
    }
}

impl Link {
    /// ¿Falta este dato en el origen? (`clave` de [`Link::sin_dato`]).
    pub fn falta(&self, clave: &str) -> bool {
        self.sin_dato.iter().any(|k| k == clave)
    }
    /// Diámetro nominal (mm), si el origen lo trajo.
    pub fn dn(&self) -> Option<u32> {
        (!self.falta(DIAMETRO_NOMINAL) && self.d_mm > 0).then_some(self.d_mm)
    }
    /// Declared heights of the path at the start and the end, in their reference (D27), if they
    /// are data and not drawing.
    pub fn cotas_trazado(&self) -> Option<(f64, f64)> {
        if self.falta(COTA_SOLERA) {
            return None;
        }
        Some((self.path.first()?.z, self.path.last()?.z))
    }
    pub fn height_reference(&self) -> Option<HeightReference> {
        self.height_reference.as_ref().map(|r| r.value)
    }
    /// Are the path heights declared inverts? Only then a rule may read them as solera (D27).
    pub fn heights_are_inverts(&self) -> bool {
        self.height_reference() == Some(HeightReference::Solera)
    }
    /// Declared inverts at the start and the end: [`Link::cotas_trazado`] when they are inverts.
    pub fn invert_ends(&self) -> Option<(f64, f64)> {
        self.heights_are_inverts()
            .then(|| self.cotas_trazado())
            .flatten()
    }
    fn has_drawing_bore(&self) -> bool {
        self.diametro_interior_m() > 0.0
    }
    /// How the link is drawn (D27): a solid needs its heights, their reference and a diameter.
    pub fn drawing(&self) -> PipeDrawing {
        if self.falta(COTA_SOLERA) {
            return PipeDrawing::WithoutHeights;
        }
        match self.height_reference() {
            None => PipeDrawing::Line(LineReason::NoReference),
            Some(r) if !self.has_drawing_bore() => PipeDrawing::Line(LineReason::NoDiameter(r)),
            Some(_) => PipeDrawing::Solid,
        }
    }
    /// Drawn as a line and not as a pipe solid (see [`Link::drawing`]).
    pub fn drawn_as_line(&self) -> bool {
        self.drawing() != PipeDrawing::Solid
    }
    /// Why the link is drawn as a line, if it is.
    pub fn line_reason(&self) -> Option<&'static str> {
        match self.drawing() {
            PipeDrawing::Solid => None,
            PipeDrawing::Line(reason) => Some(reason.label()),
            PipeDrawing::WithoutHeights => Some("sin cotas: línea sin dato"),
        }
    }
    pub fn d_m(&self) -> f64 {
        self.d_mm as f64 / 1000.0
    }
    /// Diámetro interior para dibujar (m): el declarado (`attrs.diametro_interior`, mm) o, si
    /// falta, el nominal. El DN es la mejor aproximación geométrica que hay, no un dato nuevo.
    pub fn diametro_interior_m(&self) -> f64 {
        self.num("diametro_interior")
            .filter(|d| *d > 0.0)
            .map(|d| d / 1000.0)
            .unwrap_or_else(|| self.d_m())
    }
    /// Espesor de pared para dibujar (m): el declarado (`attrs.espesor_pared`) o uno típico.
    pub fn espesor_pared_m(&self) -> f64 {
        self.num("espesor_pared")
            .filter(|e| *e > 0.0)
            .unwrap_or(0.008)
    }
    /// Diámetro exterior para dibujar (m): DI + 2 · espesor. El DN no es el diámetro exterior.
    pub fn diametro_exterior_m(&self) -> f64 {
        self.diametro_interior_m() + 2.0 * self.espesor_pared_m()
    }
    /// How far the drawn axis lies above the declared heights, for a bore of `bore_m`: by the
    /// declared reference for a solid, none for a line (D27). Drawing only, never data.
    pub fn axis_rise_m(&self, bore_m: f64) -> f64 {
        match (self.drawing(), self.height_reference()) {
            (PipeDrawing::Solid, Some(r)) => r.axis_rise_m(bore_m),
            _ => 0.0,
        }
    }
    pub fn length_2d(&self) -> f64 {
        self.path
            .windows(2)
            .map(|w| w[0].p2().dist(w[1].p2()))
            .sum()
    }
    pub fn length_3d(&self) -> f64 {
        crate::geom::polyline_len_3d(&self.path)
    }
    /// Length along the declared heights (D30), or why there is none. Drawing heights are never
    /// data: neither a path without heights nor intermediate vertices interpolated between the
    /// ends (F12-15). Axis, invert and crown lines are parallel, so the declared reference (D27)
    /// does not change the length.
    pub fn length_3d_from_data(&self) -> Result<f64, &'static str> {
        if self.falta(COTA_SOLERA) {
            return Err(NO_DECLARED_HEIGHTS);
        }
        if self.falta(COTA_VERTICES) && self.path.len() > 2 {
            return Err(INTERPOLATED_VERTEX_HEIGHTS);
        }
        Ok(self.length_3d())
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.attrs.get(key)
    }
    pub fn num(&self, key: &str) -> Option<f64> {
        self.attrs.get(key).and_then(|v| v.as_f64())
    }
    /// Texto de la última observación abierta (lo que antes mostraba la `nota`).
    pub fn nota_vigente(&self) -> Option<&str> {
        nota_vigente(&self.observaciones)
    }
    /// The length the delivery declared for this link, with its unit, as it came: never the
    /// measured one and never converted. `datos.longitud_origen` first, the key the ingestion
    /// skill writes (`skills/redes-ingesta/references/plan.md`, F18-03b); then the family
    /// attribute `longitud` (in m) and `datos.longitud`.
    pub fn declared_length(&self) -> Option<(f64, &str)> {
        let datum = |key: &str| self.datos.get(key).map(|d| (d.valor, d.unidad.as_str()));
        datum(DECLARED_LENGTH_KEY)
            .or_else(|| self.num(LENGTH_KEY).map(|v| (v, "m")))
            .or_else(|| datum(LENGTH_KEY))
    }
}

/// Data key where the ingestion skill writes the length the source declares (F18-03b).
pub const DECLARED_LENGTH_KEY: &str = "longitud_origen";
/// The family attribute and the data key of the same name where a delivery may also declare it.
pub const LENGTH_KEY: &str = "longitud";

/// One change of the project: the full command, readable back as a [`Comando`] (F15-14a).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub revision: u64,
    #[serde(rename = "comando")]
    pub command: Comando,
    /// Usuario del sistema que hizo el cambio, si se pudo leer.
    ///
    /// No es una firma criptográfica: identifica la sesión, no prueba quién estuvo delante de la
    /// pantalla. Sirve para saber a quién preguntar y para que una aprobación no quede anónima.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usuario: Option<String>,
    /// Fecha del cambio, en UTC (`YYYY-MM-DDTHH:MM:SSZ`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuando: Option<String>,
}

/// Un dispositivo puntual que une nodos sin tramo (F12-15): una bomba o una válvula de EPANET, un
/// vertedero de SWMM. `desde`/`hasta` son los nodos del origen; uno puede faltar cuando el propio
/// dispositivo es un extremo (la cámara húmeda que representa a la bomba).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Enlace {
    pub dispositivo: ElementId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desde: Option<ElementId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hasta: Option<ElementId>,
}

/// El documento: la única fuente de verdad de lo que se ve.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub schema: String,
    pub id: String,
    pub name: String,
    /// CRS del proyecto, p. ej. `EPSG:32717`.
    pub crs: String,
    /// Vertical datum of the network heights, as the plan declared it (F17-12).
    #[serde(rename = "datum_vertical")]
    pub vertical_datum: crate::terrain::VerticalDatum,
    /// Origen local para el render (resta en f64 antes de pasar a f32).
    pub origin: P2,
    pub revision: u64,
    pub estado: EstadoProyecto,
    /// Aplicaciones y archivos de los que se importó.
    #[serde(default)]
    pub fuentes: Vec<Fuente>,
    /// The reference surface (F21-07): the one heights, `validar`, the profile's ground line and
    /// the shaded view read. `None` with surfaces in [`Project::other_surfaces`]: none was chosen.
    pub terrain: Option<Terrain>,
    /// The other named surfaces (a proposed grading, a later survey), drawn and profiled but never
    /// read for a height (F21-07). Serialised right after `terrain`: `save` cites their terrain
    /// files in that order (`terrain_file::citing`).
    #[serde(rename = "superficies", default, skip_serializing_if = "Vec::is_empty")]
    pub other_surfaces: Vec<Terrain>,
    /// Contexto urbano (calles y manzanas) para la vista 3D.
    #[serde(default)]
    pub entorno: Option<crate::city::Entorno>,
    /// Ruta del manifiesto de la biblioteca de modelos (`biblioteca.json`), relativa al proyecto.
    ///
    /// Se guarda la ruta y no el manifiesto: el archivo de piezas puede crecer y no tiene por qué
    /// duplicarse dentro de cada `.redes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biblioteca: Option<String>,
    /// The library elements the nodes use, pinned by their full reference with layer and exact
    /// version (F25-05, D130): the tree, its fingerprints and the copy of its files beside the
    /// project, so the project opens without the libraries.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub elementos: BTreeMap<String, PinnedElement>,
    /// Manufacturer catalogues the engineer chose, each assigned to a network and material, a
    /// zone or some links (D22, F20-00a, F20-00e).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub catalogos: Vec<crate::base::catalogue::AssignedCatalogue>,
    /// Zones the plan declares, to assign a catalogue to them (F20-00e).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zonas: Vec<crate::base::zone::Zone>,
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    /// Dispositivos de enlace (bomba, válvula, vertedero) que en el origen unían nodos sin un tramo
    /// propio (F12-15). En Redes son nodos; esto le dice a la topología a qué nodos están unidos,
    /// sin inventar tramos. Vacío en los `.redes` anteriores.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enlaces: Vec<Enlace>,
    /// Umbrales propios de `redes validar` (F13-01). `None`: los de referencia
    /// ([`ReglasValidacion::default`]). Ausente en los `.redes` anteriores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reglas_validacion: Option<ReglasValidacion>,
    /// How the views draw the terrain (F21-01): shading, light and ramp. `None`: the defaults.
    /// Presentation only: it changes no height (D21).
    #[serde(
        rename = "vista_terreno",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub terrain_look: Option<crate::base::TerrainLook>,
    /// The orthophoto draped on the terrain (F21-03): what it is and where its file is; the pixels
    /// live in `redes.ortofoto/1` beside the `.redes`. Presentation only (D21).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ortofoto: Option<crate::ortho_file::Orthophoto>,
    pub(crate) next_slot: u32,
    #[serde(default)]
    pub journal: Vec<JournalEntry>,
    /// Campos que esta versión no conoce: se conservan al guardar en vez de borrarlos.
    ///
    /// Sin esto, abrir un archivo de una versión futura y guardarlo destruye en silencio los
    /// campos nuevos (revisión adversarial, D-04).
    #[serde(flatten, default)]
    pub extras: std::collections::BTreeMap<String, serde_json::Value>,
    /// Índices por id, código y nodo → tramos (F14-01). No se guardan: se reconstruyen al abrir.
    #[serde(skip)]
    pub(crate) indice: indice::Indice,
    /// Who the journal and the remarks name (D2): nobody unless the caller hands an identity in
    /// with [`Project::set_journal_user`]. The core reads no environment (F15-08); never saved.
    #[serde(skip)]
    pub(crate) journal_user: Option<String>,
    /// Where the journal, the remarks and the imports take the time from: the caller's, handed
    /// in with [`Project::set_clock`]. The core reads no clock (F15-08b, D61); never saved.
    #[serde(skip)]
    pub(crate) clock: crate::base::Clock,
}

impl Project {
    /// The coordinate epoch every delivery that declares one agrees on (RD-T10b); `None` when
    /// none declares it or two disagree, since Redes never picks one of them (D38).
    pub fn declared_epoch(&self) -> Option<f64> {
        let mut epochs = self.fuentes.iter().filter_map(|f| f.epoch);
        let first = epochs.next()?;
        epochs.all(|e| e == first).then_some(first)
    }

    pub fn new(name: &str, crs: &str) -> Project {
        Project {
            schema: format!("redes.project/{}", SCHEMA_VERSION),
            id: format!("prj_{:08x}", fnv1a(name.as_bytes())),
            name: name.into(),
            crs: crs.into(),
            vertical_datum: Default::default(),
            origin: P2::new(0.0, 0.0),
            revision: 0,
            estado: EstadoProyecto::Importado,
            fuentes: Vec::new(),
            terrain: None,
            other_surfaces: Vec::new(),
            entorno: None,
            nodes: Vec::new(),
            links: Vec::new(),
            enlaces: Vec::new(),
            reglas_validacion: None,
            terrain_look: None,
            ortofoto: None,
            next_slot: 1,
            journal: Vec::new(),
            biblioteca: None,
            elementos: BTreeMap::new(),
            catalogos: Vec::new(),
            zonas: Vec::new(),
            extras: Default::default(),
            indice: Default::default(),
            journal_user: None,
            clock: Default::default(),
        }
    }

    /// The clock the next journal entries, remarks and imports are stamped with; without one
    /// they carry no time. The caller decides it (D61).
    pub fn set_clock(&mut self, clock: crate::base::Clock) {
        self.clock = clock;
    }

    /// The clock the caller handed in.
    pub fn clock(&self) -> crate::base::Clock {
        self.clock
    }

    /// Today's date in UTC as the imports record it (`importado_en`); blank without a clock.
    pub(crate) fn import_date(&self) -> String {
        self.clock.utc_date().unwrap_or_default()
    }

    /// The identity the next journal entries and remarks carry; `None` names nobody (D2). The
    /// caller decides it, usually with [`journal_identity`].
    pub fn set_journal_user(&mut self, user: Option<String>) {
        self.journal_user = user.filter(|u| !u.trim().is_empty());
    }

    /// The identity the journal and the remarks carry, if the caller handed one in.
    pub fn journal_user(&self) -> Option<&str> {
        self.journal_user.as_deref()
    }

    /// The terrain's look the views use: the project's, within range, or the defaults.
    pub fn effective_terrain_look(&self) -> crate::base::TerrainLook {
        self.terrain_look.unwrap_or_default().sanitised()
    }

    fn alloc(&mut self) -> ElementId {
        let slot = self.next_slot;
        self.next_slot += 1;
        ElementId::new(slot, 1)
    }

    /// Nodo vivo por id. O(1) con el índice (F14-01).
    pub fn node(&self, id: ElementId) -> Option<&Node> {
        self.pos_nodo(id, true).map(|i| &self.nodes[i])
    }
    /// Tramo vivo por id. O(1) con el índice.
    pub fn link(&self, id: ElementId) -> Option<&Link> {
        self.pos_tramo(id, true).map(|i| &self.links[i])
    }
    /// Nodo vivo por código, sin distinguir mayúsculas. O(1) con el índice.
    pub fn node_by_code(&self, code: &str) -> Option<&Node> {
        self.pos_nodo_codigo(code).map(|i| &self.nodes[i])
    }
    /// Tramo vivo por código, sin distinguir mayúsculas. O(1) con el índice.
    pub fn link_by_code(&self, code: &str) -> Option<&Link> {
        self.pos_tramo_codigo(code).map(|i| &self.links[i])
    }
    /// Nodo vivo por código, para editarlo en su sitio. O(1) con el índice. Quien cambie su id o
    /// su código llama después a [`Project::reindexar`].
    pub fn node_by_code_mut(&mut self, code: &str) -> Option<&mut Node> {
        self.pos_nodo_codigo(code).map(|i| &mut self.nodes[i])
    }

    /// Siguiente código libre de una familia (`PZ-001`, `PZ-002`…).
    pub fn next_code(&self, family_key: &str) -> String {
        let prefix = family(family_key).map(|f| f.code_prefix).unwrap_or("EL");
        let mut n = self.cuantos_de_familia(family_key) + 1;
        loop {
            let code = format!("{prefix}-{n:03}");
            if !self.codigo_usado(&code) {
                return code;
            }
            n += 1;
        }
    }

    /// D11: nodos y tramos vivos comparten un único espacio de códigos (la CLI direcciona por
    /// `--codigo` sin tipo y `project_io` exige la unicidad entre ambos al abrir). Un código dado
    /// de baja sí se puede reutilizar.
    fn codigo_libre(&self, code: &str) -> Result<(), RedesError> {
        let usa = if self.node_by_code(code).is_some() {
            "un nodo"
        } else if self.link_by_code(code).is_some() {
            "un tramo"
        } else {
            return Ok(());
        };
        Err(redes_err!(
            StateDuplicateName,
            "código duplicado {code} (ya lo usa {usa})"
        ))
    }

    /// Añade un nodo. Solo valida estructura: familia, subtipo y código único (D11).
    pub fn add_node(&mut self, mut node: Node) -> Result<ElementId, RedesError> {
        let def = family(&node.family)
            .ok_or_else(|| redes_err!(ArgInvalid, "familia desconocida: {}", node.family))?;
        if def.ty(&node.ty).is_none() {
            return Err(redes_err!(
                ArgInvalid,
                "subtipo '{}' no existe en {}",
                node.ty,
                node.family
            ));
        }
        self.asegurar_indice();
        if node.code.is_empty() {
            node.code = self.next_code(&node.family);
        }
        self.codigo_libre(&node.code)?;
        node.id = self.alloc();
        let id = node.id;
        self.indice.alta_nodo(self.nodes.len(), &node);
        self.nodes.push(node);
        Ok(id)
    }

    /// Añade un arco entre dos nodos existentes.
    pub fn add_link(&mut self, mut link: Link) -> Result<ElementId, RedesError> {
        let def = family(&link.family)
            .ok_or_else(|| redes_err!(ArgInvalid, "familia desconocida: {}", link.family))?;
        if def.ty(&link.ty).is_none() {
            return Err(redes_err!(
                ArgInvalid,
                "subtipo '{}' no existe en {}",
                link.ty,
                link.family
            ));
        }
        self.asegurar_indice();
        if link.from == link.to {
            return Err(redes_err!(
                TopoSelfLoop,
                "el arco empieza y termina en el mismo nodo"
            ));
        }
        if self.node(link.from).is_none() || self.node(link.to).is_none() {
            return Err(redes_err!(
                TopoOrphanLink,
                "el arco apunta a un nodo inexistente"
            ));
        }
        if link.code.is_empty() {
            link.code = self.next_code(&link.family);
        }
        self.codigo_libre(&link.code)?;
        link.id = self.alloc();
        let id = link.id;
        self.indice.alta_tramo(self.links.len(), &link);
        self.links.push(link);
        Ok(id)
    }

    /// Raises the revision and journals the command that made the change, once per change.
    pub fn commit(&mut self, command: Comando) {
        self.revision += 1;
        self.journal.push(JournalEntry {
            revision: self.revision,
            command,
            usuario: self.journal_user.clone(),
            cuando: self.clock.utc_timestamp(),
        });
    }

    pub fn remove(&mut self, id: ElementId) -> Result<(), RedesError> {
        // Una baja no cambia el índice (guarda también los borrados y filtra al leer, F14-01);
        // solo se rehace si alguien tocó los vectores a mano.
        self.asegurar_indice();
        if let Some(i) = self.pos_nodo(id, false) {
            if self.tramos_de(id).next().is_some() {
                return Err(redes_err!(
                    StateReferenced,
                    "el nodo tiene arcos conectados"
                ));
            }
            self.nodes[i].deleted = true;
            return Ok(());
        }
        if let Some(i) = self.pos_tramo(id, false) {
            self.links[i].deleted = true;
            return Ok(());
        }
        Err(redes_err!(StateNotFound, "no hay ningún objeto con ese id"))
    }

    pub fn bbox(&self) -> Bbox {
        let mut b = Bbox::default();
        for n in self.nodes.iter().filter(|n| !n.deleted) {
            b.add(n.pos);
        }
        for l in self.links.iter().filter(|l| !l.deleted) {
            for p in &l.path {
                b.add(p.p2());
            }
        }
        for (t, _) in self.surfaces() {
            b.add(P2::new(t.bbox.xmin, t.bbox.ymin));
            b.add(P2::new(t.bbox.xmax, t.bbox.ymax));
        }
        if let Some(e) = &self.entorno {
            let eb = e.bbox();
            if !eb.is_empty() {
                b.add(P2::new(eb.xmin, eb.ymin));
                b.add(P2::new(eb.xmax, eb.ymax));
            }
        }
        b
    }

    /// Rango de cotas del modelo (para encuadrar la cámara).
    pub fn z_range(&self) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for n in self.nodes.iter().filter(|n| !n.deleted) {
            lo = lo.min(n.z_invert);
            hi = hi.max(n.z_rim.max(n.z_terrain));
        }
        for l in self.links.iter().filter(|l| !l.deleted) {
            for p in &l.path {
                lo = lo.min(p.z);
                hi = hi.max(p.z);
            }
        }
        for (t, _) in self.surfaces() {
            let (a, b) = t.z_range();
            lo = lo.min(a);
            hi = hi.max(b);
        }
        if lo > hi { (0.0, 1.0) } else { (lo, hi) }
    }

    /// Nothing imported yet: no objects and no surface.
    pub fn is_empty(&self) -> bool {
        self.count() == 0 && self.surface_count() == 0
    }

    /// Puts the local origin at the centre of what the project holds. The render subtracts it in
    /// f64 before going down to f32; left at (0, 0) after the first import, UTM magnitudes reach
    /// f32 and break the geometry (docs/15, MAM-1176).
    pub fn center_origin(&mut self) {
        let b = self.bbox();
        if !b.is_empty() {
            self.origin = b.center();
        }
    }

    pub fn count(&self) -> usize {
        self.nodes.iter().filter(|n| !n.deleted).count()
            + self.links.iter().filter(|l| !l.deleted).count()
    }

    /// Cuántos objetos hay en cada estado de revisión.
    pub fn revision_counts(&self) -> (usize, usize, usize) {
        let mut p = 0;
        let mut a = 0;
        let mut o = 0;
        for e in self.nodes.iter().filter(|n| !n.deleted).map(|n| n.estado) {
            match e {
                EstadoObjeto::Pendiente => p += 1,
                EstadoObjeto::Aprobado => a += 1,
                EstadoObjeto::Observado => o += 1,
            }
        }
        for e in self.links.iter().filter(|l| !l.deleted).map(|l| l.estado) {
            match e {
                EstadoObjeto::Pendiente => p += 1,
                EstadoObjeto::Aprobado => a += 1,
                EstadoObjeto::Observado => o += 1,
            }
        }
        (p, a, o)
    }
}

fn fnv1a(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in bytes {
        h ^= *b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// The variable that opts in to naming the system user in the journal (D2).
pub const JOURNAL_USER_ENV: &str = "REDES_JOURNAL_USUARIO";

/// The journal identity from the variables the caller looks up (`|k| std::env::var(k).ok()` in
/// the CLI and the app): the system login (`USERNAME`, else `USER`) only when
/// [`JOURNAL_USER_ENV`] is `1` or `true`. D2: the review names nobody by default.
pub fn journal_identity(lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    let asked =
        lookup(JOURNAL_USER_ENV).is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    if !asked {
        return None;
    }
    ["USERNAME", "USER"]
        .into_iter()
        .find_map(&lookup)
        .map(|login| login.trim().to_string())
        .filter(|login| !login.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pozo(p: &mut Project, x: f64, y: f64, z: f64) -> ElementId {
        p.add_node(Node {
            id: ElementId::new(0, 0),
            family: "saneamiento.pozo".into(),
            ty: "inspeccion".into(),
            code: String::new(),
            pos: P2::new(x, y),
            z_terrain: z + 2.0,
            z_rim: z + 2.0,
            z_invert: z,
            attrs: BTreeMap::from([("diametro_interior".to_string(), Value::Num(1.2))]),
            datos: BTreeMap::new(),
            estado: EstadoObjeto::Pendiente,
            observaciones: Vec::new(),
            modelo: None,
            elemento: None,
            deleted: false,
            sin_dato: Vec::new(),
        })
        .unwrap()
    }

    #[test]
    fn codigos_correlativos_y_unicos() {
        let mut p = Project::new("t", "EPSG:32717");
        let a = pozo(&mut p, 0.0, 0.0, 100.0);
        let b = pozo(&mut p, 10.0, 0.0, 99.0);
        assert_eq!(p.node(a).unwrap().code, "PZ-001");
        assert_eq!(p.node(b).unwrap().code, "PZ-002");
    }

    /// Las aprobaciones no quedan anónimas: el journal anota usuario y fecha (F11-02 parcial).
    #[test]
    fn el_journal_registra_usuario_y_fecha() {
        let mut p = Project::new("journal", "EPSG:32717");
        p.set_clock(crate::base::Clock::Fixed(1_796_651_109));
        p.commit(Comando::AprobarProyecto);
        let e = p.journal.last().expect("entrada");
        assert_eq!(e.command, Comando::AprobarProyecto);
        // Sin `REDES_JOURNAL_USUARIO=1` no se identifica a nadie (decisión del producto).
        assert!(e.usuario.is_none(), "no debe identificar por defecto");
        assert_eq!(e.cuando.as_deref(), Some("2026-12-07T13:45:09Z"));
        assert_eq!(p.import_date(), "2026-12-07");
    }

    /// The core reads no clock (F15-08b, D61): a project nobody handed a clock to stamps nothing,
    /// and the clock is never saved.
    #[test]
    fn without_a_clock_the_journal_carries_no_time() {
        let mut p = Project::new("journal", "EPSG:32717");
        p.commit(Comando::AprobarProyecto);
        assert_eq!(p.journal.last().unwrap().cuando, None);
        assert_eq!(p.import_date(), "");
        p.set_clock(crate::base::Clock::Fixed(0));
        assert_eq!(p.clock().seconds(), Some(0));
        let saved = serde_json::to_string(&p).unwrap();
        assert!(!saved.contains("clock"), "the clock is not saved");
    }

    fn lookup<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| {
            vars.iter()
                .find(|(name, _)| *name == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn the_journal_names_the_login_only_when_the_caller_opts_in() {
        let login = [("USERNAME", "revisora")];
        assert_eq!(
            journal_identity(lookup(&login)),
            None,
            "D2: nobody by default"
        );
        for yes in ["1", "true", "TRUE"] {
            let vars = [(JOURNAL_USER_ENV, yes), ("USERNAME", "revisora")];
            assert_eq!(journal_identity(lookup(&vars)).as_deref(), Some("revisora"));
        }
        let no = [(JOURNAL_USER_ENV, "0"), ("USERNAME", "revisora")];
        assert_eq!(journal_identity(lookup(&no)), None);
        let unix = [(JOURNAL_USER_ENV, "1"), ("USER", " ana ")];
        assert_eq!(journal_identity(lookup(&unix)).as_deref(), Some("ana"));
        let blank = [(JOURNAL_USER_ENV, "1"), ("USERNAME", "  ")];
        assert_eq!(journal_identity(lookup(&blank)), None);
    }

    #[test]
    fn the_injected_user_signs_the_journal_and_the_remarks() {
        let mut p = Project::new("journal", "EPSG:32717");
        let a = pozo(&mut p, 0.0, 0.0, 100.0);
        let code = p.node(a).unwrap().code.clone();
        p.set_journal_user(Some("revisora".into()));
        p.commit(Comando::AprobarProyecto);
        assert_eq!(
            p.journal.last().unwrap().usuario.as_deref(),
            Some("revisora")
        );
        p.observar(&code, "Tapa desplazada", None).unwrap();
        p.cerrar_observacion(&code, 1, Some("Corregida")).unwrap();
        let o = &p.observaciones_de(&code).unwrap()[0];
        assert_eq!(o.autor.as_deref(), Some("revisora"));
        assert_eq!(o.autor_cierre.as_deref(), Some("revisora"));
        let saved = serde_json::to_string(&p).unwrap();
        assert!(!saved.contains("journal_user"), "the identity is not saved");
        p.set_journal_user(Some(" ".into()));
        assert_eq!(p.journal_user(), None);
    }

    fn tramo(code: &str, from: ElementId, to: ElementId) -> Link {
        Link {
            id: ElementId::new(0, 0),
            family: "saneamiento.tuberia".into(),
            ty: "colector_sanitario".into(),
            code: code.into(),
            from,
            to,
            path: vec![P3::new(0.0, 0.0, 100.0), P3::new(10.0, 0.0, 99.0)],
            d_mm: 200,
            attrs: BTreeMap::new(),
            datos: BTreeMap::new(),
            estado: EstadoObjeto::Pendiente,
            observaciones: Vec::new(),
            cota_solera_inicio: None,
            cota_solera_fin: None,
            deleted: false,
            sin_dato: Vec::new(),
            modelo: None,
            height_reference: Some(DeclaredHeightReference::new(
                HeightReference::Solera,
                "prueba",
            )),
        }
    }

    /// D11: un nodo y un tramo vivos no comparten código, porque el proyecto no volvería a abrir.
    #[test]
    fn nodos_y_tramos_comparten_un_espacio_de_codigos() {
        let mut p = Project::new("d11", "EPSG:32717");
        let a = pozo(&mut p, 0.0, 0.0, 100.0);
        let b = pozo(&mut p, 10.0, 0.0, 99.0);
        let err = p.add_link(tramo("PZ-001", a, b)).unwrap_err();
        assert_eq!(
            err.code(),
            crate::error::ErrorCode::StateDuplicateName,
            "{err}"
        );
        assert!(err.to_string().contains("nodo"), "{err}");
        // Sin distinguir mayúsculas, como el resto de búsquedas por código.
        assert!(p.add_link(tramo("pz-002", a, b)).is_err());
        let t = p.add_link(tramo("CL-001", a, b)).unwrap();
        let mut n = p.node(a).unwrap().clone();
        n.code = "CL-001".into();
        let err = p.add_node(n.clone()).unwrap_err();
        assert_eq!(
            err.code(),
            crate::error::ErrorCode::StateDuplicateName,
            "{err}"
        );
        assert!(err.to_string().contains("tramo"), "{err}");
        // Dado de baja el tramo, su código queda libre para un nodo.
        p.links.iter_mut().find(|l| l.id == t).unwrap().deleted = true;
        p.add_node(n).expect("código de un tramo borrado");

        // Lo que se da de alta siempre se guarda y se vuelve a abrir.
        let ruta = crate::scratch::scratch_dir("d11").join("d11.redes");
        crate::project_io::save(&p, &ruta).expect("guarda");
        let abierto = crate::project_io::load(&ruta);
        let _ = std::fs::remove_file(&ruta);
        abierto.expect("abre");
    }

    #[test]
    fn no_se_crea_un_arco_colgante() {
        let mut p = Project::new("t", "EPSG:32717");
        let a = pozo(&mut p, 0.0, 0.0, 100.0);
        let r = p.add_link(Link {
            id: ElementId::new(0, 0),
            family: "saneamiento.tuberia".into(),
            ty: "colector_sanitario".into(),
            code: String::new(),
            from: a,
            to: ElementId::new(999, 1),
            path: vec![],
            d_mm: 200,
            attrs: BTreeMap::new(),
            datos: BTreeMap::new(),
            estado: EstadoObjeto::Pendiente,
            observaciones: Vec::new(),
            cota_solera_inicio: None,
            cota_solera_fin: None,
            deleted: false,
            sin_dato: Vec::new(),
            modelo: None,
            height_reference: None,
        });
        assert!(r.is_err());
    }

    /// Un tramo guardado antes de F12-02 (sin cotas de solera declaradas) sigue abriendo.
    #[test]
    fn un_tramo_viejo_sin_cotas_declaradas_abre() {
        let viejo = r#"{"id":{"slot":3,"generation":1},"family":"saneamiento.tuberia",
            "ty":"colector_sanitario","code":"CL-001","from":{"slot":1,"generation":1},
            "to":{"slot":2,"generation":1},"path":[{"x":0,"y":0,"z":100},{"x":10,"y":0,"z":99.9}],"d_mm":300,
            "attrs":{}}"#;
        let l: Link = serde_json::from_str(viejo).expect("abre");
        assert_eq!(l.cota_solera_inicio, None);
        assert_eq!(l.cota_solera_fin, None);
        // Y al guardar no aparecen campos vacíos.
        let texto = serde_json::to_string(&l).unwrap();
        assert!(!texto.contains("cota_solera"), "{texto}");
        // Sin `sin_dato` todo lo guardado es dato (F12-03).
        assert_eq!(l.dn(), Some(300));
        assert_eq!(l.cotas_trazado(), Some((100.0, 99.9)));
        assert!(!texto.contains("sin_dato"));
    }

    /// Un nodo de un `.redes` anterior a F12-03 abre con todas sus cotas como dato.
    #[test]
    fn un_nodo_viejo_conserva_sus_cotas_como_dato() {
        let viejo = r#"{"id":{"slot":1,"generation":1},"family":"saneamiento.pozo",
            "ty":"inspeccion","code":"PZ-001","pos":{"x":0,"y":0},
            "z_terrain":100.0,"z_rim":100.1,"z_invert":98.0,"attrs":{}}"#;
        let n: Node = serde_json::from_str(viejo).expect("abre");
        assert_eq!(n.cota_terreno(), Some(100.0));
        assert_eq!(n.cota_tapa(), Some(100.1));
        assert_eq!(n.cota_solera(), Some(98.0));
        assert!(!n.sin_altura());
        assert!(!serde_json::to_string(&n).unwrap().contains("sin_dato"));
    }

    /// D27: the drawn axis rises half the bore over an invert, stays on a declared axis and sinks
    /// half the bore under a crown; the declared heights are never moved.
    #[test]
    fn the_axis_is_placed_from_the_declared_reference() {
        let mut l: Link = serde_json::from_str(
            r#"{"id":{"slot":3,"generation":1},"family":"agua.tuberia",
            "ty":"distribucion_primaria","code":"TB-001","from":{"slot":1,"generation":1},
            "to":{"slot":2,"generation":1},"path":[{"x":0,"y":0,"z":100},{"x":10,"y":0,"z":100}],"d_mm":315,
            "attrs":{"diametro_interior":300.0,"espesor_pared":0.0077}}"#,
        )
        .unwrap();
        assert!(
            (l.diametro_interior_m() - 0.30).abs() < 1e-9,
            "DI declarado, no DN"
        );
        assert!((l.diametro_exterior_m() - (0.30 + 2.0 * 0.0077)).abs() < 1e-9);
        assert_eq!(l.drawing(), PipeDrawing::Line(LineReason::NoReference));
        assert_eq!(l.axis_rise_m(0.30), 0.0);
        for (reference, rise) in [
            (HeightReference::Solera, 0.15),
            (HeightReference::Eje, 0.0),
            (HeightReference::Clave, -0.15),
        ] {
            l.height_reference = Some(DeclaredHeightReference::new(reference, "prueba"));
            assert_eq!(l.drawing(), PipeDrawing::Solid);
            assert!((l.axis_rise_m(0.30) - rise).abs() < 1e-12, "{reference:?}");
            assert_eq!(l.cotas_trazado(), Some((100.0, 100.0)));
        }
        assert_eq!(l.invert_ends(), None, "a crown is not an invert");
    }

    /// D27: without a diameter the declared axis is a line at its height, not a grey «sin dato».
    #[test]
    fn without_a_diameter_the_axis_is_a_line() {
        let mut l: Link = serde_json::from_str(
            r#"{"id":{"slot":3,"generation":1},"family":"agua.tuberia",
            "ty":"distribucion_primaria","code":"TB-001","from":{"slot":1,"generation":1},
            "to":{"slot":2,"generation":1},"path":[{"x":0,"y":0,"z":100},{"x":10,"y":0,"z":100}],"d_mm":0,
            "attrs":{},"sin_dato":["diametro_nominal"],"referencia_z":{"valor":"eje","fuente":"EPANET"}}"#,
        )
        .unwrap();
        assert_eq!(
            l.drawing(),
            PipeDrawing::Line(LineReason::NoDiameter(HeightReference::Eje))
        );
        assert_eq!(l.line_reason(), Some("sin diámetro: eje como línea"));
        l.sin_dato.push(COTA_SOLERA.into());
        assert_eq!(l.drawing(), PipeDrawing::WithoutHeights);
    }

    #[test]
    fn cuenta_estados_de_revision() {
        let mut p = Project::new("t", "EPSG:32717");
        pozo(&mut p, 0.0, 0.0, 100.0);
        pozo(&mut p, 10.0, 0.0, 99.0);
        assert_eq!(p.revision_counts(), (2, 0, 0));
    }
}
