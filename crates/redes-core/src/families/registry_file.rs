//! The family registry as data (F15-03, D52): `data/familias.json`, a `redes.familias/1` file
//! embedded in the binary and checked when it is read. The Spanish field names are the ones
//! `redes esquema` publishes; the enumerated values are the `key()` of the schema types.

use serde::{Deserialize, Serialize};

use crate::error::{ErrorCode, RedesError};
use crate::family_schema::{
    Access, AttrDef, AttrType, Category, Constraint, FamilyDef, GeomKind, Group, TopoRole, TypeDef,
    Unit, caps,
};

pub(crate) const SCHEMA: &str = "redes.familias/1";

/// The registry the product ships.
pub(crate) const EMBEDDED: &str = include_str!("../../data/familias.json");

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegistryFile {
    #[serde(rename = "esquema")]
    pub schema: String,
    /// Attributes every family declares (F19-03): one line here instead of one per family.
    #[serde(
        rename = "atributos_comunes",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub common_attrs: Vec<AttrEntry>,
    #[serde(rename = "familias")]
    pub families: Vec<FamilyEntry>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FamilyEntry {
    #[serde(rename = "clave")]
    pub key: String,
    #[serde(rename = "etiqueta")]
    pub label: String,
    #[serde(rename = "prefijo")]
    pub code_prefix: String,
    #[serde(rename = "categoria")]
    pub category: String,
    #[serde(rename = "rol")]
    pub topo: String,
    #[serde(rename = "geometria")]
    pub geom: String,
    #[serde(rename = "capacidades")]
    pub caps: Vec<String>,
    #[serde(rename = "atributos")]
    pub attrs: Vec<AttrEntry>,
    #[serde(rename = "subtipos")]
    pub types: Vec<SubtypeEntry>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AttrEntry {
    #[serde(rename = "clave")]
    pub key: String,
    #[serde(rename = "etiqueta")]
    pub label: String,
    #[serde(rename = "unidad")]
    pub unit: String,
    #[serde(rename = "tipo")]
    pub ty: String,
    /// The closed list of an `enum` attribute, and only of one.
    #[serde(rename = "valores", default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
    #[serde(rename = "requerido", default, skip_serializing_if = "is_false")]
    pub required: bool,
    #[serde(rename = "grupo")]
    pub group: String,
    #[serde(
        rename = "restricciones",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub constraints: Vec<ConstraintEntry>,
    /// Absent means editable.
    #[serde(rename = "acceso", default, skip_serializing_if = "Option::is_none")]
    pub access: Option<String>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum ConstraintEntry {
    #[serde(rename = "min")]
    Min(f64),
    #[serde(rename = "max")]
    Max(f64),
    #[serde(rename = "positivo")]
    Positive,
    #[serde(rename = "no_negativo")]
    NonNegative,
    #[serde(rename = "una_de")]
    OneOf(Vec<String>),
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SubtypeEntry {
    #[serde(rename = "clave")]
    pub key: String,
    #[serde(rename = "etiqueta")]
    pub label: String,
    #[serde(rename = "requeridos")]
    pub required: Vec<String>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn invalid(message: String) -> RedesError {
    RedesError::new(ErrorCode::FamilyRegistry, message)
}

/// The registry is read once and lives as long as the program, so its texts are leaked into the
/// `&'static str` the schema types hold (no `String` reaches the rest of the engine).
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn leak_list(list: Vec<String>) -> &'static [&'static str] {
    Box::leak(
        list.into_iter()
            .map(leak)
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    )
}

/// Reads and checks a `redes.familias/1` text.
pub(crate) fn parse_registry(text: &str) -> Result<Vec<FamilyDef>, RedesError> {
    let file: RegistryFile = serde_json::from_str(text).map_err(|e| {
        invalid(format!(
            "el registro de familias no es {SCHEMA} legible: {e}"
        ))
    })?;
    if file.schema != SCHEMA {
        return Err(invalid(format!(
            "el registro de familias declara «{}» y Redes lee {SCHEMA}",
            file.schema
        )));
    }
    let common = file
        .common_attrs
        .into_iter()
        .map(|a| attr_def(COMMON, a))
        .collect::<Result<Vec<_>, _>>()?;
    let families = file
        .families
        .into_iter()
        .map(|f| family_def(f, &common))
        .collect::<Result<Vec<_>, _>>()?;
    check_unique_identities(&families)?;
    Ok(families)
}

fn check_unique_identities(families: &[FamilyDef]) -> Result<(), RedesError> {
    for (i, f) in families.iter().enumerate() {
        for earlier in &families[..i] {
            if earlier.key == f.key {
                return Err(invalid(format!("familia {} repetida", f.key)));
            }
            if earlier.code_prefix == f.code_prefix {
                return Err(invalid(format!(
                    "{} y {} comparten el prefijo {}",
                    earlier.key, f.key, f.code_prefix
                )));
            }
        }
    }
    Ok(())
}

fn lookup<T>(found: Option<T>, family: &str, what: &str, value: &str) -> Result<T, RedesError> {
    found.ok_or_else(|| invalid(format!("{family}: {what} «{value}» desconocido")))
}

/// How a reading error names the common attributes.
const COMMON: &str = "atributos_comunes";

fn family_def(entry: FamilyEntry, common: &[AttrDef]) -> Result<FamilyDef, RedesError> {
    let key = entry.key;
    let category = lookup(
        Category::from_key(&entry.category),
        &key,
        "categoria",
        &entry.category,
    )?;
    let topo = lookup(TopoRole::from_key(&entry.topo), &key, "rol", &entry.topo)?;
    let geom = lookup(
        GeomKind::from_key(&entry.geom),
        &key,
        "geometria",
        &entry.geom,
    )?;
    let mut bits = 0;
    for name in &entry.caps {
        bits |= lookup(caps::from_name(name), &key, "capacidad", name)?;
    }
    let mut attrs: Vec<AttrDef> = Vec::with_capacity(entry.attrs.len());
    for a in entry.attrs {
        let def = attr_def(&key, a)?;
        if attrs.iter().any(|seen| seen.key == def.key) {
            return Err(invalid(format!("{key}: atributo {} repetido", def.key)));
        }
        attrs.push(def);
    }
    for c in common {
        if attrs.iter().any(|seen| seen.key == c.key) {
            return Err(invalid(format!(
                "{key}: declara {}, que ya es de {COMMON}",
                c.key
            )));
        }
        attrs.push(c.clone());
    }
    let mut types: Vec<TypeDef> = Vec::with_capacity(entry.types.len());
    for t in entry.types {
        if types.iter().any(|seen| seen.key == t.key) {
            return Err(invalid(format!("{key}: subtipo {} repetido", t.key)));
        }
        if let Some(missing) = t
            .required
            .iter()
            .find(|r| !attrs.iter().any(|a| a.key == r.as_str()))
        {
            return Err(invalid(format!(
                "{key}/{}: pide el atributo {missing}, que la familia no declara",
                t.key
            )));
        }
        types.push(TypeDef {
            key: leak(t.key),
            label: leak(t.label),
            required: t.required.into_iter().map(leak).collect(),
        });
    }
    Ok(FamilyDef {
        key: leak(key),
        code_prefix: leak(entry.code_prefix),
        label: leak(entry.label),
        category,
        topo,
        geom,
        caps: bits,
        attrs,
        types,
    })
}

fn attr_def(family: &str, a: AttrEntry) -> Result<AttrDef, RedesError> {
    let at = format!("{family}.{}", a.key);
    let unit = lookup(Unit::from_key(&a.unit), &at, "unidad", &a.unit)?;
    let group = lookup(Group::from_key(&a.group), &at, "grupo", &a.group)?;
    let access = match &a.access {
        None => Access::Editable,
        Some(k) => lookup(Access::from_key(k), &at, "acceso", k)?,
    };
    let ty = attr_type(&at, &a.ty, a.options)?;
    let constraints = a
        .constraints
        .into_iter()
        .map(|c| match c {
            ConstraintEntry::Min(v) => Constraint::Min(v),
            ConstraintEntry::Max(v) => Constraint::Max(v),
            ConstraintEntry::Positive => Constraint::Positive,
            ConstraintEntry::NonNegative => Constraint::NonNegative,
            ConstraintEntry::OneOf(list) => Constraint::OneOf(leak_list(list)),
        })
        .collect();
    Ok(AttrDef {
        key: leak(a.key),
        label: leak(a.label),
        unit,
        ty,
        required: a.required,
        constraints,
        group,
        access,
    })
}

fn attr_type(at: &str, key: &str, options: Option<Vec<String>>) -> Result<AttrType, RedesError> {
    let ty = match key {
        "num" => AttrType::Num,
        "int" => AttrType::Int,
        "bool" => AttrType::Bool,
        "text" => AttrType::Text,
        "enum" => match options {
            Some(list) if !list.is_empty() => return Ok(AttrType::Enum(leak_list(list))),
            _ => return Err(invalid(format!("{at}: tipo enum sin valores"))),
        },
        other => return Err(invalid(format!("{at}: tipo «{other}» desconocido"))),
    };
    if options.is_some() {
        return Err(invalid(format!(
            "{at}: valores en un atributo que no es enum"
        )));
    }
    Ok(ty)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn minimal() -> serde_json::Value {
        json!({
            "esquema": SCHEMA,
            "familias": [{
                "clave": "agua.prueba",
                "etiqueta": "Prueba",
                "prefijo": "PR",
                "categoria": "agua",
                "rol": "node",
                "geometria": "point",
                "capacidades": ["reportable"],
                "atributos": [
                    {"clave": "diametro_nominal", "etiqueta": "DN", "unidad": "mm", "tipo": "int",
                     "requerido": true, "grupo": "hidraulico",
                     "restricciones": [{"min": 50.0}, {"max": 3000.0}]},
                    {"clave": "forma", "etiqueta": "Forma", "unidad": "none", "tipo": "enum",
                     "valores": ["a", "b"], "grupo": "general", "acceso": "derived"}
                ],
                "subtipos": [{"clave": "uno", "etiqueta": "Uno", "requeridos": ["diametro_nominal"]}]
            }]
        })
    }

    /// The canonical form of `data/familias.json` (F15-03b): one family per block and one
    /// attribute or subtype per line, so a diff reads per family.
    fn canonical_text(file: &RegistryFile) -> String {
        let families: Vec<String> = file.families.iter().map(family_block).collect();
        let common = match file.common_attrs.as_slice() {
            [] => String::new(),
            attrs => format!(
                "  \"atributos_comunes\": {},\n",
                one_per_line(attrs).replace("\n    ", "\n")
            ),
        };
        format!(
            "{{\n  \"esquema\": {},\n{common}  \"familias\": [\n{}\n  ]\n}}\n",
            one_line(&file.schema),
            families.join(",\n")
        )
    }

    fn family_block(f: &FamilyEntry) -> String {
        let fields = [
            format!("\"clave\": {}", one_line(&f.key)),
            format!("\"etiqueta\": {}", one_line(&f.label)),
            format!("\"prefijo\": {}", one_line(&f.code_prefix)),
            format!("\"categoria\": {}", one_line(&f.category)),
            format!("\"rol\": {}", one_line(&f.topo)),
            format!("\"geometria\": {}", one_line(&f.geom)),
            format!("\"capacidades\": {}", one_line(&f.caps)),
            format!("\"atributos\": {}", one_per_line(&f.attrs)),
            format!("\"subtipos\": {}", one_per_line(&f.types)),
        ];
        let lines: Vec<String> = fields.iter().map(|l| format!("      {l}")).collect();
        format!("    {{\n{}\n    }}", lines.join(",\n"))
    }

    fn one_per_line<T: Serialize>(items: &[T]) -> String {
        if items.is_empty() {
            return "[]".to_string();
        }
        let lines: Vec<String> = items
            .iter()
            .map(|i| format!("        {}", one_line(i)))
            .collect();
        format!("[\n{}\n      ]", lines.join(",\n"))
    }

    fn one_line(value: &impl Serialize) -> String {
        let mut out = Vec::new();
        let mut ser = serde_json::Serializer::with_formatter(&mut out, OneLine);
        value.serialize(&mut ser).unwrap();
        String::from_utf8(out).unwrap()
    }

    /// Compact JSON with the file's spacing: `", "` between items and `": "` after a key.
    struct OneLine;

    impl serde_json::ser::Formatter for OneLine {
        fn begin_array_value<W: ?Sized + std::io::Write>(
            &mut self,
            writer: &mut W,
            first: bool,
        ) -> std::io::Result<()> {
            if first {
                Ok(())
            } else {
                writer.write_all(b", ")
            }
        }

        fn begin_object_key<W: ?Sized + std::io::Write>(
            &mut self,
            writer: &mut W,
            first: bool,
        ) -> std::io::Result<()> {
            if first {
                Ok(())
            } else {
                writer.write_all(b", ")
            }
        }

        fn begin_object_value<W: ?Sized + std::io::Write>(
            &mut self,
            writer: &mut W,
        ) -> std::io::Result<()> {
            writer.write_all(b": ")
        }
    }

    fn registry_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/familias.json")
    }

    #[test]
    fn the_registry_file_is_in_its_canonical_form() {
        let file: RegistryFile = serde_json::from_str(EMBEDDED).unwrap();
        let canonical = canonical_text(&file);
        if let Some((n, (found, expected))) = EMBEDDED
            .lines()
            .zip(canonical.lines())
            .enumerate()
            .find(|(_, (a, b))| a != b)
        {
            panic!(
                "data/familias.json no está en su forma canónica en la línea {}:\n  hay:    {found}\n  espera: {expected}\nregenérala con `cargo test -p redes-core --lib regenerate_the_canonical_registry_file -- --ignored`",
                n + 1
            );
        }
        assert!(
            canonical == EMBEDDED,
            "data/familias.json difiere de su forma canónica al final del archivo"
        );
    }

    /// Rewrites `data/familias.json` in its canonical form, keeping its content.
    #[test]
    #[ignore = "reescribe data/familias.json; se lanza a mano"]
    fn regenerate_the_canonical_registry_file() {
        let path = registry_path();
        let text = std::fs::read_to_string(&path).unwrap();
        parse_registry(&text).unwrap();
        let file: RegistryFile = serde_json::from_str(&text).unwrap();
        std::fs::write(&path, canonical_text(&file)).unwrap();
    }

    /// Words the registry once wrote without their accent (F18-03e): the inspector shows every
    /// label, so «Numero entradas» reads as a typo.
    const WITHOUT_ACCENT: [&str; 27] = [
        "angulo",
        "area",
        "caida",
        "camara",
        "camaras",
        "collarin",
        "conexion",
        "derivacion",
        "diametro",
        "escalon",
        "galeria",
        "minima",
        "numero",
        "peldanos",
        "presion",
        "proteccion",
        "seccion",
        "separacion",
        "sifon",
        "subacuatica",
        "tapon",
        "tuberia",
        "util",
        "valvula",
        "valvulas",
        "vastago",
        "ventilacion",
    ];

    fn words_without_accent(label: &str) -> Vec<String> {
        label
            .split(|c: char| !c.is_alphabetic())
            .map(str::to_lowercase)
            .filter(|w| WITHOUT_ACCENT.contains(&w.as_str()))
            .collect()
    }

    #[test]
    fn no_label_of_the_registry_writes_a_known_word_without_its_accent() {
        assert_eq!(words_without_accent("Numero entradas"), ["numero"]);
        assert_eq!(
            words_without_accent("Tipo válvula (utilidad)"),
            [] as [&str; 0]
        );
        let file: RegistryFile = serde_json::from_str(EMBEDDED).unwrap();
        let labels = file.families.iter().flat_map(|f| {
            std::iter::once(&f.label)
                .chain(f.attrs.iter().map(|a| &a.label))
                .chain(f.types.iter().map(|t| &t.label))
        });
        let wrong: Vec<&String> = labels
            .filter(|l| !words_without_accent(l).is_empty())
            .collect();
        assert!(wrong.is_empty(), "etiquetas sin tilde: {wrong:?}");
    }

    fn rejected(text: &str) -> RedesError {
        match parse_registry(text) {
            Ok(_) => panic!("accepted: {text}"),
            Err(e) => e,
        }
    }

    fn with(edit: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut v = minimal();
        edit(&mut v);
        v.to_string()
    }

    #[test]
    fn the_embedded_registry_loads_with_its_46_families_and_315_subtypes() {
        let families = parse_registry(EMBEDDED).unwrap();
        assert_eq!(families.len(), 46);
        assert_eq!(families.iter().map(|f| f.types.len()).sum::<usize>(), 315);
        let pozo = &families[0];
        assert_eq!((pozo.key, pozo.code_prefix), ("saneamiento.pozo", "PZ"));
        let di = pozo.attr("diametro_interior").unwrap();
        assert_eq!(
            di.constraints,
            vec![Constraint::Min(0.6), Constraint::Max(6.0)]
        );
        assert_eq!(pozo.attr("profundidad").unwrap().access, Access::Derived);
        assert!(pozo.can(caps::EXCAVATABLE) && !pozo.can(caps::SOURCE));
    }

    /// F19-03: the construction stage is declared once and every family has it, optional and as
    /// text, with no default (D71 c).
    #[test]
    fn every_family_has_the_common_construction_stage() {
        let families = parse_registry(EMBEDDED).unwrap();
        for f in &families {
            let stage = f.attr("etapa").unwrap_or_else(|| panic!("{}", f.key));
            assert_eq!((stage.ty, stage.unit), (AttrType::Text, Unit::None));
            assert!(!stage.required, "{}", f.key);
        }
    }

    #[test]
    fn a_family_cannot_redeclare_a_common_attribute() {
        let common = json!([{"clave": "forma", "etiqueta": "Forma", "unidad": "none",
                             "tipo": "text", "grupo": "general"}]);
        let e = rejected(&with(|v| v["atributos_comunes"] = common));
        assert_eq!(e.code(), ErrorCode::FamilyRegistry);
        assert!(e.message().contains("atributos_comunes"), "{e:?}");
        let fine = json!([{"clave": "etapa", "etiqueta": "Etapa", "unidad": "none",
                           "tipo": "text", "grupo": "general"}]);
        let families = parse_registry(&with(|v| v["atributos_comunes"] = fine)).unwrap();
        assert_eq!(families[0].attrs.last().map(|a| a.key), Some("etapa"));
    }

    #[test]
    fn a_minimal_registry_reads_every_field() {
        let families = parse_registry(&minimal().to_string()).unwrap();
        let f = &families[0];
        assert_eq!(f.caps, caps::REPORTABLE);
        assert_eq!(
            (f.category, f.topo, f.geom),
            (Category::Agua, TopoRole::Node, GeomKind::Point)
        );
        let dn = f.attr("diametro_nominal").unwrap();
        assert_eq!(
            (dn.unit, dn.ty, dn.group),
            (Unit::Mm, AttrType::Int, Group::Hidraulico)
        );
        assert!(dn.required);
        assert_eq!(dn.access, Access::Editable);
        let forma = f.attr("forma").unwrap();
        assert_eq!(forma.ty, AttrType::Enum(&["a", "b"]));
        assert_eq!(forma.access, Access::Derived);
        assert!(!forma.required);
        assert_eq!(f.ty("uno").unwrap().required, vec!["diametro_nominal"]);
    }

    #[test]
    fn a_malformed_registry_fails_with_a_typed_error() {
        let fam = |v: &mut serde_json::Value| v["familias"][0].take();
        let cases: Vec<(&str, String)> = vec![
            ("not json", "{".to_string()),
            (
                "other version",
                with(|v| v["esquema"] = json!("redes.familias/2")),
            ),
            (
                "unknown field",
                with(|v| v["familias"][0]["color"] = json!("rojo")),
            ),
            (
                "unknown unit",
                with(|v| v["familias"][0]["atributos"][0]["unidad"] = json!("pulgadas")),
            ),
            (
                "unknown type",
                with(|v| v["familias"][0]["atributos"][0]["tipo"] = json!("fecha")),
            ),
            (
                "unknown group",
                with(|v| v["familias"][0]["atributos"][0]["grupo"] = json!("otro")),
            ),
            (
                "unknown access",
                with(|v| v["familias"][0]["atributos"][0]["acceso"] = json!("oculto")),
            ),
            (
                "unknown category",
                with(|v| v["familias"][0]["categoria"] = json!("gas")),
            ),
            (
                "unknown role",
                with(|v| v["familias"][0]["rol"] = json!("arco")),
            ),
            (
                "unknown geometry",
                with(|v| v["familias"][0]["geometria"] = json!("volumen")),
            ),
            (
                "unknown capability",
                with(|v| v["familias"][0]["capacidades"] = json!(["vuela"])),
            ),
            (
                "enum without values",
                with(|v| {
                    v["familias"][0]["atributos"][1]["valores"] = json!([]);
                }),
            ),
            (
                "values on a number",
                with(|v| {
                    v["familias"][0]["atributos"][0]["valores"] = json!(["1"]);
                }),
            ),
            (
                // RD-M3, D71: no design value comes from the registry.
                "a default value",
                with(|v| {
                    v["familias"][0]["atributos"][0]["defecto"] = json!(200);
                }),
            ),
            (
                "repeated attribute",
                with(|v| {
                    let a = v["familias"][0]["atributos"][0].clone();
                    v["familias"][0]["atributos"]
                        .as_array_mut()
                        .unwrap()
                        .push(a);
                }),
            ),
            (
                "repeated subtype",
                with(|v| {
                    let t = v["familias"][0]["subtipos"][0].clone();
                    v["familias"][0]["subtipos"].as_array_mut().unwrap().push(t);
                }),
            ),
            (
                "subtype requiring a missing attribute",
                with(|v| {
                    v["familias"][0]["subtipos"][0]["requeridos"] = json!(["altura"]);
                }),
            ),
            (
                "repeated family",
                with(|v| {
                    let f = fam(v);
                    v["familias"] = json!([f.clone(), f]);
                }),
            ),
            (
                "repeated prefix",
                with(|v| {
                    let f = fam(v);
                    let mut g = f.clone();
                    g["clave"] = json!("agua.otra");
                    v["familias"] = json!([f, g]);
                }),
            ),
        ];
        for (what, text) in cases {
            let e = rejected(&text);
            assert_eq!(e.code(), ErrorCode::FamilyRegistry, "{what}: {e:?}");
            assert!(!e.message().is_empty(), "{what}");
        }
    }
}
