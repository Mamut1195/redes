//! Catálogo de **familias de objetos** (el "registro" del dominio).
//!
//! Una familia declara: geometría, rol topológico, capacidades, atributos con unidad y subtipos.
//! Añadir una familia nueva es añadir una entrada a `data/familias.json` (`redes.familias/1`,
//! F15-03, D52) — no se toca el motor, ni la UI, ni el validador, que leen este mismo esquema.
//!
//! Decisión (ADR-M1): el esquema es **dato**, no código. Los campos "calientes" del dominio
//! (cotas de solera, diámetro, pendiente) además existen tipados en `model`; el resto de atributos
//! viaja por el esquema. Así el compilador protege lo que se calcula y el registro protege lo
//! que se declara.
//!
//! El registro se lee una vez, en el primer acceso ([`std::sync::LazyLock`]).

use std::sync::LazyLock;

mod registry_file;

pub use crate::family_schema::{
    Access, AttrDef, AttrType, Category, Constraint, FamilyDef, GeomKind, Group, TopoRole, TypeDef,
    Unit, Value, caps,
};

/// Todas las familias del producto, en el orden del archivo.
///
/// The embedded file is checked by `the_embedded_registry_loads_with_its_46_families_and_312_subtypes`
/// in CI, so the empty fallback only stands in for a panic the engine may not have (F15-10).
pub static FAMILIES: LazyLock<Vec<FamilyDef>> =
    LazyLock::new(|| registry_file::parse_registry(registry_file::EMBEDDED).unwrap_or_default());

/// Acceso al registro.
pub fn families() -> &'static [FamilyDef] {
    &FAMILIES
}

/// Busca una familia por su clave persistida.
pub fn family(key: &str) -> Option<&'static FamilyDef> {
    FAMILIES.iter().find(|f| f.key == key)
}

/// Familias de una categoría.
#[cfg(test)]
pub fn by_category(c: Category) -> impl Iterator<Item = &'static FamilyDef> {
    FAMILIES.iter().filter(move |f| f.category == c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ninguna_familia_repite_un_atributo() {
        let mut repetidos = Vec::new();
        for f in families() {
            let mut vistos = HashSet::new();
            for a in &f.attrs {
                if !vistos.insert(a.key) {
                    repetidos.push(format!("{}.{}", f.key, a.key));
                }
            }
        }
        assert!(repetidos.is_empty(), "atributos repetidos: {repetidos:?}");
    }

    /// First words of an attribute key that name a length or a size.
    const LENGTH_WORDS: [&str; 18] = [
        "dn",
        "diametro",
        "espesor",
        "altura",
        "ancho",
        "largo",
        "longitud",
        "lado",
        "luz",
        "profundidad",
        "cota",
        "tirante",
        "abertura",
        "base",
        "radio",
        "separacion",
        "distancia",
        "recubrimiento",
    ];

    /// RD-M2, D71: every numeric attribute that names a length has a length unit, and the pipe
    /// sizes of an object (`dn_*`, and the diameters of a pipe) share the unit of its DN, mm;
    /// before, `dn_ramal` had none and a pipe's outside diameter was in m beside its inside one
    /// in mm.
    #[test]
    fn every_length_has_a_unit_and_pipe_sizes_share_the_dn_unit() {
        let mut wrong = Vec::new();
        for f in families() {
            let is_pipe = f.topo == TopoRole::Link && f.attr("diametro_nominal").is_some();
            for a in f.attrs.iter().filter(|a| matches!(a.ty, AttrType::Num | AttrType::Int)) {
                let first = a.key.split('_').next().unwrap_or_default();
                if LENGTH_WORDS.contains(&first) && !matches!(a.unit, Unit::M | Unit::Mm) {
                    wrong.push(format!("{}.{} sin unidad de longitud", f.key, a.key));
                }
                let pipe_size = a.key.starts_with("dn_")
                    || a.key == "diametro_nominal"
                    || (is_pipe && a.key.starts_with("diametro_"));
                if pipe_size && a.unit != Unit::Mm {
                    wrong.push(format!("{}.{} no está en mm", f.key, a.key));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Lists that name something other than the kind, though some values look like subtypes:
    /// the section shape and the network a connection serves (D71).
    const LISTS_THAT_ARE_NOT_THE_KIND: [&str; 2] = ["seccion", "tipo_acometida"];

    /// RD-M1, D71: a list that shares a value with the family's subtypes names the object's kind,
    /// so it lists exactly those subtypes; before, `tipo_valvula` had no value for a
    /// `reguladora_caudal` valve and `tipo_accesorio` offered a `valvula_aire` no subtype draws.
    #[test]
    fn every_list_naming_the_kind_lists_exactly_the_subtypes() {
        let mut mismatched = Vec::new();
        for f in families() {
            for a in &f.attrs {
                let AttrType::Enum(values) = a.ty else {
                    continue;
                };
                let names_a_subtype = values.iter().any(|v| f.ty(v).is_some());
                if !names_a_subtype || LISTS_THAT_ARE_NOT_THE_KIND.contains(&a.key) {
                    continue;
                }
                if f.kind_attr().map(|k| k.key) != Some(a.key) {
                    mismatched.push(format!("{}.{}", f.key, a.key));
                }
            }
        }
        assert!(
            mismatched.is_empty(),
            "listas que no casan con los subtipos: {mismatched:?}"
        );
        assert_eq!(
            family("agua.valvula").and_then(|f| f.kind_attr()).map(|a| a.key),
            Some("tipo_valvula")
        );
    }

    #[test]
    fn las_tuberias_declaran_di_de_espesor_y_sdr() {
        for k in ["saneamiento.tuberia", "agua.tuberia"] {
            let f = family(k).unwrap();
            for a in [
                "diametro_nominal",
                "diametro_interior",
                "diametro_exterior",
                "espesor_pared",
                "sdr",
                "clase_presion",
                "material",
            ] {
                assert!(f.attr(a).is_some(), "{k} no declara {a}");
            }
        }
        let sec = family("saneamiento.tuberia")
            .unwrap()
            .attr("seccion")
            .unwrap();
        assert!(sec.ty.options().contains(&"herradura"));
    }

    #[test]
    fn claves_y_prefijos_unicos() {
        let mut keys = HashSet::new();
        let mut prefixes = HashSet::new();
        for f in families() {
            assert!(keys.insert(f.key), "clave duplicada: {}", f.key);
            assert!(
                prefixes.insert(f.code_prefix),
                "prefijo duplicado: {}",
                f.code_prefix
            );
            assert!(!f.types.is_empty(), "{} no declara subtipos", f.key);
        }
    }

    /// Clave y solera son cotas distintas: un nodo tiene solera y la clave es del tubo (F12-01).
    #[test]
    fn la_clave_no_se_confunde_con_la_solera() {
        for f in families() {
            if let Some(a) = f.attr("cota_clave") {
                assert!(
                    f.topo == TopoRole::Link,
                    "{}: un nodo no tiene clave, tiene solera",
                    f.key
                );
                let etiqueta = a.label.to_lowercase();
                assert!(
                    !etiqueta.contains("invert") && !etiqueta.contains("solera"),
                    "{}: «{}»",
                    f.key,
                    a.label
                );
            }
        }
        for k in ["saneamiento.pozo", "saneamiento.camara", "saneamiento.caja"] {
            assert!(family(k).unwrap().attr("cota_solera").is_some(), "{k}");
        }
    }

    #[test]
    fn todo_subtipo_declara_atributos_existentes() {
        for f in families() {
            for ty in &f.types {
                for req in &ty.required {
                    assert!(
                        f.attr(req).is_some(),
                        "{}/{} pide atributo inexistente {req}",
                        f.key,
                        ty.key
                    );
                }
            }
        }
    }

    #[test]
    fn los_defaults_respetan_su_tipo() {
        for f in families() {
            for a in &f.attrs {
                if let Some(v) = &a.default {
                    match a.ty {
                        AttrType::Num => assert!(
                            v.as_f64().is_some(),
                            "{}.{} default no numérico",
                            f.key,
                            a.key
                        ),
                        AttrType::Int => assert!(
                            matches!(v, Value::Int(_)),
                            "{}.{} default no entero",
                            f.key,
                            a.key
                        ),
                        AttrType::Bool => {
                            assert!(v.as_bool().is_some(), "{}.{} default no bool", f.key, a.key)
                        }
                        AttrType::Text | AttrType::Enum(_) => {
                            assert!(v.as_str().is_some(), "{}.{} default no texto", f.key, a.key)
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn el_catalogo_tiene_la_escala_del_consejo() {
        // 29 familias y 216 subtipos: el catálogo objetivo de docs/consejo/06.
        assert!(families().len() >= 29, "familias: {}", families().len());
        let subtipos: usize = families().iter().map(|f| f.types.len()).sum();
        assert!(subtipos >= 216, "subtipos: {subtipos}");
        for f in families() {
            assert!(
                f.types.len() >= 4,
                "{} solo tiene {} subtipos",
                f.key,
                f.types.len()
            );
            for t in &f.types {
                assert!(
                    !t.label.contains('`'),
                    "etiqueta con backtick en {}/{}",
                    f.key,
                    t.key
                );
                assert!(!t.label.is_empty(), "{}/{} sin etiqueta", f.key, t.key);
            }
        }
    }

    #[test]
    fn hay_familias_para_las_dos_redes() {
        assert!(by_category(Category::Agua).count() >= 5);
        assert!(by_category(Category::Saneamiento).count() >= 6);
        assert!(family("saneamiento.pozo").is_some());
        assert!(family("agua.valvula").is_some());
        assert!(family("agua.llave").is_some());
    }
}
