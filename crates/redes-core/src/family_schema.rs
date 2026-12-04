//! The language the family registry is written in (F15-15): units, attribute types, values,
//! groups, topological roles and the [`FamilyDef`] itself. It sits below both halves of the
//! registry, [`crate::families`] and [`crate::families_extra`], so neither depends on the other's
//! types; `families` re-exports them as the registry's public face.

use serde::{Deserialize, Serialize};

/// Unidad de presentación de un atributo. Internamente todo es SI (m, m³/s, m³…).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    None,
    M,
    Mm,
    M2,
    M3,
    M3s,
    Lps,
    Mps,
    Percent,
    Mperm,
    Pa,
    Mca,
    Deg,
    Kw,
    M3h,
    M3d,
    MgL,
    H,
    Min,
    Unt,
    S1,
}

impl Unit {
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::None => "",
            Unit::M => "m",
            Unit::Mm => "mm",
            Unit::M2 => "m²",
            Unit::M3 => "m³",
            Unit::M3s => "m³/s",
            Unit::Lps => "L/s",
            Unit::Mps => "m/s",
            Unit::Percent => "%",
            Unit::Mperm => "m/m",
            Unit::Pa => "Pa",
            Unit::Mca => "mca",
            Unit::Deg => "°",
            Unit::Kw => "kW",
            Unit::M3h => "m³/h",
            Unit::M3d => "m³/d",
            Unit::MgL => "mg/L",
            Unit::H => "h",
            Unit::Min => "min",
            Unit::Unt => "UNT",
            Unit::S1 => "s⁻¹",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Unit::None => "none",
            Unit::M => "m",
            Unit::Mm => "mm",
            Unit::M2 => "m2",
            Unit::M3 => "m3",
            Unit::M3s => "m3s",
            Unit::Lps => "lps",
            Unit::Mps => "mps",
            Unit::Percent => "percent",
            Unit::Mperm => "mperm",
            Unit::Pa => "pa",
            Unit::Mca => "mca",
            Unit::Deg => "deg",
            Unit::Kw => "kw",
            Unit::M3h => "m3h",
            Unit::M3d => "m3d",
            Unit::MgL => "mgl",
            Unit::H => "h",
            Unit::Min => "min",
            Unit::Unt => "unt",
            Unit::S1 => "s1",
        }
    }
}

/// Tipo de dato del atributo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttrType {
    Num,
    Int,
    Bool,
    Text,
    Enum(&'static [&'static str]),
}

impl AttrType {
    pub fn key(self) -> &'static str {
        match self {
            AttrType::Num => "num",
            AttrType::Int => "int",
            AttrType::Bool => "bool",
            AttrType::Text => "text",
            AttrType::Enum(_) => "enum",
        }
    }
    #[cfg(test)]
    pub fn options(self) -> &'static [&'static str] {
        match self {
            AttrType::Enum(o) => o,
            _ => &[],
        }
    }
}

/// Valor de un atributo, tanto el default del esquema como el valor de una instancia.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Num(f64),
    Int(i64),
    Bool(bool),
    Text(String),
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Int(i) => Some(*i as f64),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }
    #[cfg(test)]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

/// Restricción declarativa; la evalúa el motor de validación, no la UI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Constraint {
    Min(f64),
    Max(f64),
    Positive,
    NonNegative,
    OneOf(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    General,
    Geometrico,
    Hidraulico,
    Estructural,
    Material,
    Operacion,
}

impl Group {
    pub fn key(self) -> &'static str {
        match self {
            Group::General => "general",
            Group::Geometrico => "geometrico",
            Group::Hidraulico => "hidraulico",
            Group::Estructural => "estructural",
            Group::Material => "material",
            Group::Operacion => "operacion",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Editable,
    ReadOnly,
    Derived,
}

impl Access {
    pub fn key(self) -> &'static str {
        match self {
            Access::Editable => "editable",
            Access::ReadOnly => "readonly",
            Access::Derived => "derived",
        }
    }
}

/// Un atributo declarado por una familia.
#[derive(Clone, Debug)]
pub struct AttrDef {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: Unit,
    pub ty: AttrType,
    pub default: Option<Value>,
    pub required: bool,
    pub constraints: Vec<Constraint>,
    pub group: Group,
    pub access: Access,
}

impl AttrDef {
    pub fn num(mut self, v: f64) -> Self {
        self.default = Some(Value::Num(v));
        self
    }
    pub fn int(mut self, v: i64) -> Self {
        self.default = Some(Value::Int(v));
        self
    }
    pub fn text(mut self, v: &str) -> Self {
        self.default = Some(Value::Text(v.to_string()));
        self
    }
    pub fn bounds(mut self, lo: f64, hi: f64) -> Self {
        self.constraints = vec![Constraint::Min(lo), Constraint::Max(hi)];
        self
    }
    pub fn positive(mut self) -> Self {
        self.constraints = vec![Constraint::Positive];
        self
    }
    pub fn derived(mut self) -> Self {
        self.access = Access::Derived;
        self
    }
}

/// Constructor de atributo.
pub(crate) fn attr(
    key: &'static str,
    label: &'static str,
    unit: Unit,
    ty: AttrType,
    required: bool,
    group: Group,
) -> AttrDef {
    AttrDef {
        key,
        label,
        unit,
        ty,
        default: None,
        required,
        constraints: Vec::new(),
        group,
        access: Access::Editable,
    }
}

/// Rol topológico de la familia en el grafo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopoRole {
    Node,
    Link,
    Device,
    Support,
}

impl TopoRole {
    pub fn key(self) -> &'static str {
        match self {
            TopoRole::Node => "node",
            TopoRole::Link => "link",
            TopoRole::Device => "device",
            TopoRole::Support => "support",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeomKind {
    Point,
    Polyline,
    Polygon,
}

impl GeomKind {
    pub fn key(self) -> &'static str {
        match self {
            GeomKind::Point => "point",
            GeomKind::Polyline => "polyline",
            GeomKind::Polygon => "polygon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Agua,
    Saneamiento,
    Topografia,
    Comun,
}

impl Category {
    pub fn key(self) -> &'static str {
        match self {
            Category::Agua => "agua",
            Category::Saneamiento => "saneamiento",
            Category::Topografia => "topografia",
            Category::Comun => "comun",
        }
    }
}

/// Un subtipo de catálogo: atributos obligatorios y presets propios (MOD-02).
#[derive(Clone, Debug)]
pub struct TypeDef {
    pub key: &'static str,
    pub label: &'static str,
    pub required: Vec<&'static str>,
    pub presets: Vec<(&'static str, Value)>,
}

pub(crate) fn subtype(
    key: &'static str,
    label: &'static str,
    required: &[&'static str],
) -> TypeDef {
    TypeDef {
        key,
        label,
        required: required.to_vec(),
        presets: Vec::new(),
    }
}

/// Capacidades declaradas (bits; sin dependencia de `bitflags`).
pub mod caps {
    pub const HYDRAULIC_EDGE: u32 = 1 << 0;
    pub const HYDRAULIC_NODE: u32 = 1 << 1;
    pub const EXCAVATABLE: u32 = 1 << 2;
    pub const STRUCTURAL: u32 = 1 << 3;
    pub const ATTACHABLE: u32 = 1 << 4;
    pub const REPORTABLE: u32 = 1 << 5;
    pub const CONSUMES_FLOW: u32 = 1 << 6;
    pub const SOURCE: u32 = 1 << 7;

    pub fn names(caps: u32) -> Vec<&'static str> {
        let mut v = Vec::new();
        for (bit, name) in [
            (HYDRAULIC_EDGE, "hydraulic_edge"),
            (HYDRAULIC_NODE, "hydraulic_node"),
            (EXCAVATABLE, "excavatable"),
            (STRUCTURAL, "structural"),
            (ATTACHABLE, "attachable"),
            (REPORTABLE, "reportable"),
            (CONSUMES_FLOW, "consumes_flow"),
            (SOURCE, "source"),
        ] {
            if caps & bit != 0 {
                v.push(name);
            }
        }
        v
    }
}

/// Definición completa de una familia.
#[derive(Clone, Debug)]
pub struct FamilyDef {
    /// Identidad persistida, `dominio.familia`.
    pub key: &'static str,
    /// Prefijo de código legible (`PZ`, `CL`…).
    pub code_prefix: &'static str,
    pub label: &'static str,
    pub category: Category,
    pub topo: TopoRole,
    pub geom: GeomKind,
    pub caps: u32,
    pub attrs: Vec<AttrDef>,
    pub types: Vec<TypeDef>,
}

impl FamilyDef {
    pub fn attr(&self, key: &str) -> Option<&AttrDef> {
        self.attrs.iter().find(|a| a.key == key)
    }
    pub fn ty(&self, key: &str) -> Option<&TypeDef> {
        self.types.iter().find(|t| t.key == key)
    }
    pub fn can(&self, cap: u32) -> bool {
        self.caps & cap != 0
    }
}
