//! The language the family registry is written in (F15-15): units, attribute types, values,
//! groups, topological roles and the [`FamilyDef`] itself. The registry is data
//! (`data/familias.json`, F15-03, D52); [`crate::families`] reads it into these types and
//! re-exports them as the registry's public face.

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
    pub const ALL: [Unit; 21] = [
        Unit::None,
        Unit::M,
        Unit::Mm,
        Unit::M2,
        Unit::M3,
        Unit::M3s,
        Unit::Lps,
        Unit::Mps,
        Unit::Percent,
        Unit::Mperm,
        Unit::Pa,
        Unit::Mca,
        Unit::Deg,
        Unit::Kw,
        Unit::M3h,
        Unit::M3d,
        Unit::MgL,
        Unit::H,
        Unit::Min,
        Unit::Unt,
        Unit::S1,
    ];

    /// The value whose [`Unit::key`] is `key`.
    pub fn from_key(key: &str) -> Option<Unit> {
        Self::ALL.into_iter().find(|v| v.key() == key)
    }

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

/// Valor de un atributo de una instancia.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    // `Int` goes first: an untagged `f64` also takes `160`, so `Int(160)` opened as `Num(160.0)`
    // and saved back as `160.0` (D145). `160.0` does not fit an `i64` and still reads as `Num`.
    Int(i64),
    Num(f64),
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
    pub const ALL: [Group; 6] = [
        Group::General,
        Group::Geometrico,
        Group::Hidraulico,
        Group::Estructural,
        Group::Material,
        Group::Operacion,
    ];

    /// The value whose [`Group::key`] is `key`.
    pub fn from_key(key: &str) -> Option<Group> {
        Self::ALL.into_iter().find(|v| v.key() == key)
    }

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
    pub const ALL: [Access; 3] = [Access::Editable, Access::ReadOnly, Access::Derived];

    /// The value whose [`Access::key`] is `key`.
    pub fn from_key(key: &str) -> Option<Access> {
        Self::ALL.into_iter().find(|v| v.key() == key)
    }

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
    pub required: bool,
    pub constraints: Vec<Constraint>,
    pub group: Group,
    pub access: Access,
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
    pub const ALL: [TopoRole; 4] = [
        TopoRole::Node,
        TopoRole::Link,
        TopoRole::Device,
        TopoRole::Support,
    ];

    /// The value whose [`TopoRole::key`] is `key`.
    pub fn from_key(key: &str) -> Option<TopoRole> {
        Self::ALL.into_iter().find(|v| v.key() == key)
    }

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
    pub const ALL: [GeomKind; 3] = [GeomKind::Point, GeomKind::Polyline, GeomKind::Polygon];

    /// The value whose [`GeomKind::key`] is `key`.
    pub fn from_key(key: &str) -> Option<GeomKind> {
        Self::ALL.into_iter().find(|v| v.key() == key)
    }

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
    pub const ALL: [Category; 4] = [
        Category::Agua,
        Category::Saneamiento,
        Category::Topografia,
        Category::Comun,
    ];

    /// The value whose [`Category::key`] is `key`.
    pub fn from_key(key: &str) -> Option<Category> {
        Self::ALL.into_iter().find(|v| v.key() == key)
    }

    pub fn key(self) -> &'static str {
        match self {
            Category::Agua => "agua",
            Category::Saneamiento => "saneamiento",
            Category::Topografia => "topografia",
            Category::Comun => "comun",
        }
    }
}

/// Un subtipo de catálogo y los atributos que pide. No trae valores: el registro no da diseño (D71).
#[derive(Clone, Debug)]
pub struct TypeDef {
    pub key: &'static str,
    pub label: &'static str,
    pub required: Vec<&'static str>,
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

    const NAMED: [(u32, &str); 8] = [
        (HYDRAULIC_EDGE, "hydraulic_edge"),
        (HYDRAULIC_NODE, "hydraulic_node"),
        (EXCAVATABLE, "excavatable"),
        (STRUCTURAL, "structural"),
        (ATTACHABLE, "attachable"),
        (REPORTABLE, "reportable"),
        (CONSUMES_FLOW, "consumes_flow"),
        (SOURCE, "source"),
    ];

    pub fn names(caps: u32) -> Vec<&'static str> {
        NAMED
            .into_iter()
            .filter(|(bit, _)| caps & bit != 0)
            .map(|(_, name)| name)
            .collect()
    }

    /// The bit of a capability by the name [`names`] gives it.
    pub fn from_name(name: &str) -> Option<u32> {
        NAMED
            .into_iter()
            .find(|(_, n)| *n == name)
            .map(|(bit, _)| bit)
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
    /// The list attribute that names the object's kind (`tipo_valvula`…), which lists exactly
    /// the family's subtypes (D71), so its value can be set against the subtype.
    pub fn kind_attr(&self) -> Option<&AttrDef> {
        self.attrs.iter().find(|a| match a.ty {
            AttrType::Enum(values) => {
                values.len() == self.types.len()
                    && self.types.iter().all(|t| values.contains(&t.key))
            }
            _ => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Value;

    /// A `.redes` keeps its bytes when opened and saved again: an integer attribute
    /// (`"diametro_nominal":160`) used to open as `Num(160.0)` and save back as `160.0`.
    #[test]
    fn an_attribute_value_opens_as_it_was_saved() {
        for value in [
            Value::Int(160),
            Value::Int(-3),
            Value::Num(160.0),
            Value::Num(2515.8),
            Value::Bool(true),
            Value::Text("compuerta".into()),
        ] {
            let saved = serde_json::to_string(&value).unwrap();
            let opened: Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(opened, value, "{saved}");
            assert_eq!(serde_json::to_string(&opened).unwrap(), saved);
        }
    }
}
