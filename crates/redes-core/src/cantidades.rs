//! Cantidades del proyecto: lo que se cuenta, se mide y se exporta a una hoja de cálculo.
//!
//! El producto **no calcula** hidráulica ni tierras: suma lo que ya está en el modelo (unidades,
//! longitudes, volúmenes medidos de los modelos y pesos de una densidad declarada) y deja cada
//! cifra con su procedencia. Nada se estima por defecto sin decirlo.

use std::collections::BTreeMap;

use crate::model::{Dato, Node, Project};
pub use crate::model::{GRID_OF_PROJECT_CRS, LengthMeasure};

/// Una línea del listado.
#[derive(Clone, Debug, PartialEq)]
pub struct Fila {
    /// Agrupación: `familia`, `material`, `dn`, `subtipo`…
    pub grupo: String,
    pub clave: String,
    pub unidad: &'static str,
    /// The main figure; in a length row, the one its [`LengthMeasure`] names (D30).
    pub cantidad: f64,
    /// De dónde sale la cifra (`modelo`, `atributo`, `conteo`, `medido`…).
    pub fuente: String,
    /// What a length row measures; `None` in every other row.
    pub medida: Option<LengthMeasure>,
    /// The plan length beside the main one, in a length row.
    pub cantidad_planta: Option<f64>,
}

/// Unidades por familia (conteo de objetos), en orden alfabético de clave.
pub fn por_familia(p: &Project) -> Vec<Fila> {
    let mut cuenta: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        *cuenta.entry((n.family.as_str(), "nodo")).or_default() += 1;
    }
    for l in p.links.iter().filter(|l| !l.deleted) {
        *cuenta.entry((l.family.as_str(), "arco")).or_default() += 1;
    }
    cuenta
        .into_iter()
        .map(|((familia, rol), n)| Fila {
            grupo: "familia".into(),
            clave: format!("{familia} ({rol})"),
            unidad: "ud",
            cantidad: n as f64,
            fuente: "conteo".into(),
            medida: None,
            cantidad_planta: None,
        })
        .collect()
}

/// Pipe length by family, diameter and material (D30): the 3D length along the declared heights
/// as the main figure with the plan length beside it; the links whose heights are not data go in
/// their own row, measured in plan and saying why, so no row mixes the two.
pub fn longitudes(p: &Project) -> Vec<Fila> {
    type Group = (String, Option<u32>, String, LengthMeasure);
    let mut groups: BTreeMap<Group, (f64, f64)> = BTreeMap::new();
    for l in p.links.iter().filter(|l| !l.deleted) {
        let material = l
            .get("material")
            .and_then(|v| v.as_str())
            .unwrap_or("sin_material")
            .to_string();
        let (measure, main) = LengthMeasure::of(l);
        let sums = groups
            .entry((l.family.clone(), l.dn(), material, measure))
            .or_default();
        sums.0 += main;
        sums.1 += l.length_2d();
    }
    groups
        .into_iter()
        .map(|((familia, dn, material, measure), (main, plan))| Fila {
            grupo: "longitud".into(),
            clave: format!(
                "{familia} · DN {} · {material}",
                dn.map(|d| d.to_string())
                    .unwrap_or_else(|| crate::model::SIN_DATO.to_string())
            ),
            unidad: "m",
            cantidad: main,
            fuente: "geometria".into(),
            medida: Some(measure),
            cantidad_planta: Some(plan),
        })
        .collect()
}

/// Volume and area declared on the nodes, by family and source (audit ING-02): only a datum in
/// m³ (or m²) with its source is added, and each row names that source; one in another unit is
/// not converted by guess, it goes to [`medidas_ilegibles`] with why. A row that does not cover
/// every object of its family says how many it adds, so a partial sum does not pass for the
/// family's total (audit ING-05).
pub fn de_modelos(p: &Project) -> Vec<Fila> {
    let mut objects: BTreeMap<&str, usize> = BTreeMap::new();
    // Keyed by the measure's place first: volumes, then areas, as the listing always had them.
    let mut sums: BTreeMap<(usize, &str, String), (f64, usize)> = BTreeMap::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        *objects.entry(&n.family).or_default() += 1;
        for (at, measure) in MEASURES.iter().enumerate() {
            if let Some(Ok(value)) = measure.read(n) {
                let source = n.datos[measure.key].fuente.trim().to_string();
                let sum = sums.entry((at, &n.family, source)).or_default();
                sum.0 += value;
                sum.1 += 1;
            }
        }
    }
    sums.into_iter()
        .map(|((at, familia, fuente), (cantidad, counted))| {
            let of_family = objects[familia];
            Fila {
                grupo: MEASURES[at].group.into(),
                clave: if counted < of_family {
                    format!("{familia} · {counted} de {of_family} objetos")
                } else {
                    familia.to_string()
                },
                unidad: MEASURES[at].unit,
                cantidad,
                fuente,
                medida: None,
                cantidad_planta: None,
            }
        })
        .collect()
}

/// A measure a node declares in its data, added by family: its key, row group and the one unit
/// it is read in.
struct DeclaredMeasure {
    key: &'static str,
    group: &'static str,
    unit: &'static str,
    units: [&'static str; 2],
    unreadable: &'static str,
}

const MEASURES: [DeclaredMeasure; 2] = [
    DeclaredMeasure {
        key: VOLUME_KEY,
        group: "volumen",
        unit: "m3",
        units: ["m3", "m³"],
        unreadable: VOLUME_UNREADABLE,
    },
    DeclaredMeasure {
        key: AREA_KEY,
        group: "area",
        unit: "m2",
        units: ["m2", "m²"],
        unreadable: AREA_UNREADABLE,
    },
];

impl DeclaredMeasure {
    /// `None` without the datum; else its value, or why Redes does not read it.
    fn read(&self, n: &Node) -> Option<Result<f64, &'static str>> {
        let d = n.datos.get(self.key)?;
        let readable = self.units.contains(&d.unidad.trim())
            && !d.fuente.trim().is_empty()
            && d.valor.is_finite()
            && d.valor >= 0.0;
        Some(if readable {
            Ok(d.valor)
        } else {
            Err(self.unreadable)
        })
    }
}

/// A declared volume Redes does not add: not in m³, without a source or not a number ≥ 0.
pub const VOLUME_UNREADABLE: &str =
    "volumen declarado que Redes no lee: un número ≥ 0 en m3 con su fuente";
/// A declared area Redes does not add: not in m², without a source or not a number ≥ 0.
pub const AREA_UNREADABLE: &str =
    "área declarada que Redes no lee: un número ≥ 0 en m2 con su fuente";

/// The nodes whose declared volume or area is not added, with the measure and why: their figure
/// is `—` (audit ING-02).
pub fn medidas_ilegibles(p: &Project) -> Vec<(String, &'static str, &'static str)> {
    p.nodes
        .iter()
        .filter(|n| !n.deleted)
        .flat_map(|n| {
            MEASURES.iter().filter_map(move |m| match m.read(n)? {
                Ok(_) => None,
                Err(why) => Some((n.code.clone(), m.group, why)),
            })
        })
        .collect()
}

/// Key of a node's volume in its data.
pub const VOLUME_KEY: &str = "volumen_m3";
/// Key of a node's surface area in its data.
pub const AREA_KEY: &str = "area_m2";
/// Key of a node's density in its data (D26): it arrives with the design, always with its
/// source. The components of a piece take theirs from the catalogue (D22) or the breakdown (D24,
/// F15-11c). Redes keeps no table of densities.
pub const DENSITY_KEY: &str = "densidad";

/// Why a node with a volume has no weight.
pub const NO_DECLARED_DENSITY: &str = "sin densidad declarada con fuente (D26)";
/// A density in a unit Redes does not read is not converted by guess.
pub const DENSITY_UNREADABLE: &str =
    "densidad declarada que Redes no lee: un número > 0 en t/m3 o kg/m3";

/// A weight from a declared volume and a declared density, with the density's source.
#[derive(Clone, Debug, PartialEq)]
pub struct Weight {
    pub tonnes: f64,
    pub density_t_m3: f64,
    pub density_source: String,
}

/// The weight of a node: `None` when it has no volume to weigh; otherwise the weight from its
/// declared density, or why there is none. A volume not in m³ weighs nothing (audit ING-02).
pub fn node_weight(n: &Node) -> Option<Result<Weight, &'static str>> {
    let volume_m3 = MEASURES[0].read(n)?;
    Some(volume_m3.and_then(|v| weight_of(v, n.datos.get(DENSITY_KEY))))
}

/// The weight of a node as the inspector writes it (D26): tonnes, the declared density and its
/// source, or `—` and why. `None` when there is no volume to weigh.
pub fn node_weight_text(n: &Node) -> Option<String> {
    Some(match node_weight(n)? {
        Ok(w) => format!(
            "{:.2} t · {:.2} t/m³ · {}",
            w.tonnes, w.density_t_m3, w.density_source
        ),
        Err(why) => format!("{} ({why})", crate::model::SIN_DATO),
    })
}

/// A volume (m³) times its declared density, or why it has no weight (D26).
pub fn weight_of(volume_m3: f64, density: Option<&Dato>) -> Result<Weight, &'static str> {
    let d = density.ok_or(NO_DECLARED_DENSITY)?;
    let t_m3 = declared_density_t_m3(d)?;
    Ok(Weight {
        tonnes: volume_m3 * t_m3,
        density_t_m3: t_m3,
        density_source: d.fuente.clone(),
    })
}

/// A declared density in t/m³: a number > 0 in t/m³ or kg/m³ with a source, else why not.
pub fn declared_density_t_m3(d: &Dato) -> Result<f64, &'static str> {
    if d.fuente.trim().is_empty() {
        return Err(NO_DECLARED_DENSITY);
    }
    let tonnes_per_unit = match d.unidad.trim() {
        "t/m3" | "t/m³" => 1.0,
        "kg/m3" | "kg/m³" => 0.001,
        _ => return Err(DENSITY_UNREADABLE),
    };
    let value = d.valor * tonnes_per_unit;
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(DENSITY_UNREADABLE)
    }
}

fn material_of(n: &Node) -> String {
    n.get("material")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| "sin_material".into())
}

/// Weight by material and declared density (D26): only the nodes whose density arrives as a datum
/// with its source, and each row names that source.
pub fn pesos(p: &Project) -> Vec<Fila> {
    let mut groups: BTreeMap<(String, u64, String), f64> = BTreeMap::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if let Some(Ok(w)) = node_weight(n) {
            let key = (material_of(n), w.density_t_m3.to_bits(), w.density_source);
            *groups.entry(key).or_default() += w.tonnes;
        }
    }
    groups
        .into_iter()
        .map(|((material, bits, source), tonnes)| {
            let density = f64::from_bits(bits);
            Fila {
                grupo: "peso".into(),
                clave: format!("{material} ({density:.2} t/m³)"),
                unidad: "t",
                cantidad: tonnes,
                fuente: format!("volumen × densidad declarada ({source})"),
                medida: None,
                cantidad_planta: None,
            }
        })
        .collect()
}

/// The nodes with a volume and no weight, with why: their weight is `—`.
pub fn sin_peso(p: &Project) -> Vec<(String, &'static str)> {
    p.nodes
        .iter()
        .filter(|n| !n.deleted)
        .filter_map(|n| match node_weight(n)? {
            Ok(_) => None,
            Err(why) => Some((n.code.clone(), why)),
        })
        .collect()
}

/// Discrepancia entre lo que declara un modelo y lo que mide la geometría.
#[derive(Clone, Debug)]
pub struct Discrepancia {
    pub codigo: String,
    pub familia: String,
    pub declarado: f64,
    pub medido: f64,
    pub desvio_pct: f64,
}

/// Compara lo que declara la app de origen con lo que mide el modelo de la biblioteca.
///
/// No corrige nada: si SWMM dice 3,4 m³ y la pieza mide 1,2 m³, se muestran los dos y se avisa.
/// Esa es la regla del producto: una discrepancia se ve, no se resuelve sola.
pub fn discrepancias(
    p: &Project,
    bib: Option<&crate::biblioteca::Biblioteca>,
    tolerancia_pct: f64,
) -> Vec<Discrepancia> {
    let mut out = Vec::new();
    let Some(bib) = bib else { return out };
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let Some(modelo_id) = n.modelo.as_ref() else {
            continue;
        };
        let Some(pieza) = bib.piezas.iter().find(|x| &x.id == modelo_id) else {
            continue;
        };
        let Some(medido) = pieza.volumen_m3 else {
            continue;
        };
        // Only a volume in m³ with its source is compared; one in another unit is not converted
        // by guess: it goes to `medidas_ilegibles` with why (audit ING-08).
        let Some(Ok(declarado)) = MEASURES[0].read(n) else {
            continue;
        };
        let es_del_modelo = n.datos[VOLUME_KEY].fuente.starts_with("modelo:");
        if es_del_modelo || medido <= 0.0 {
            continue;
        }
        let desvio = (declarado - medido) / medido * 100.0;
        if desvio.abs() > tolerancia_pct {
            out.push(Discrepancia {
                codigo: n.code.clone(),
                familia: n.family.clone(),
                declarado,
                medido,
                desvio_pct: desvio,
            });
        }
    }
    out
}

/// The sum of the rows of one group, unit and, for lengths, kind of measure.
#[derive(Clone, Debug, PartialEq)]
pub struct Total {
    pub grupo: String,
    pub unidad: &'static str,
    /// For lengths, what the total measures: 3D and plan rows are never added together.
    pub medida: Option<&'static str>,
    pub cantidad: f64,
    pub cantidad_planta: Option<f64>,
}

/// Suma de una lista de filas por grupo, unidad y tipo de medida.
pub fn totales(filas: &[Fila]) -> Vec<Total> {
    type Key = (String, Option<&'static str>, &'static str);
    let mut sums: BTreeMap<Key, (f64, Option<f64>)> = BTreeMap::new();
    for f in filas {
        let key = (f.grupo.clone(), f.medida.map(LengthMeasure::kind), f.unidad);
        let sum = sums.entry(key).or_default();
        sum.0 += f.cantidad;
        if let Some(plan) = f.cantidad_planta {
            sum.1 = Some(sum.1.unwrap_or(0.0) + plan);
        }
    }
    sums.into_iter()
        .map(
            |((grupo, medida, unidad), (cantidad, cantidad_planta))| Total {
                grupo,
                unidad,
                medida,
                cantidad,
                cantidad_planta,
            },
        )
        .collect()
}

/// CSV con cabecera y BOM (Excel en español abre bien los acentos y las comas).
pub fn a_csv(filas: &[Fila]) -> String {
    let mut s = String::from("\u{feff}grupo;clave;unidad;cantidad;medida;cantidad_planta;fuente\n");
    for f in filas {
        s.push_str(&format!(
            "{};{};{};{:.3};{};{};{}\n",
            f.grupo,
            f.clave.replace(';', ","),
            f.unidad,
            f.cantidad,
            f.medida.map(LengthMeasure::label).unwrap_or_default(),
            f.cantidad_planta
                .map(|v| format!("{v:.3}"))
                .unwrap_or_default(),
            f.fuente.replace(';', ","),
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuenta_objetos_y_mide_longitudes() {
        let p = crate::demo_cadena::cadena().unwrap();
        let fam = por_familia(&p);
        assert!(fam.iter().any(|f| f.clave.starts_with("agua.bocatoma")));
        let long = longitudes(&p);
        let total: f64 = long.iter().filter_map(|f| f.cantidad_planta).sum();
        assert!(
            total > 100.0,
            "la cadena tiene más de 100 m de red: {total}"
        );
        // La longitud por tramo cuadra con la suma de los arcos.
        let directo: f64 = p
            .links
            .iter()
            .filter(|l| !l.deleted)
            .map(|l| l.length_2d())
            .sum();
        assert!((total - directo).abs() < 1e-6, "{total} vs {directo}");
    }

    #[test]
    fn el_csv_abre_en_excel() {
        let p = crate::demo_cadena::cadena().unwrap();
        let csv = a_csv(&por_familia(&p));
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.lines().count() > 5);
        assert!(
            csv.lines()
                .next()
                .unwrap()
                .ends_with("cantidad;medida;cantidad_planta;fuente")
        );
    }

    /// One straight sloped link: 30 m in plan, 4 m of fall.
    fn sloped_project() -> Project {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        p.links.retain(|l| !l.deleted);
        p.links.truncate(1);
        let l = &mut p.links[0];
        l.sin_dato.clear();
        let start = l.path[0];
        let mut end = start;
        end.x += 30.0;
        end.z = start.z - 4.0;
        l.path = vec![start, end];
        p
    }

    #[test]
    fn a_sloped_link_gives_its_3d_grid_length_with_the_plan_one_beside() {
        let p = sloped_project();
        let rows = longitudes(&p);
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert!((row.cantidad - 30.0_f64.hypot(4.0)).abs() < 1e-9, "{row:?}");
        assert!((row.cantidad_planta.unwrap() - 30.0).abs() < 1e-9);
        assert_eq!(row.medida, Some(LengthMeasure::Grid3d));
        let csv = a_csv(&rows);
        let line = csv.lines().nth(1).unwrap();
        assert!(
            line.contains(";30.265;3D de cuadrícula (CRS del proyecto);30.000;"),
            "{line}"
        );
        let totals = totales(&rows);
        assert_eq!(
            totals[0].medida,
            Some("3D de cuadrícula (CRS del proyecto)")
        );
    }

    #[test]
    fn without_declared_heights_the_length_is_plan_only_and_says_why() {
        let mut p = sloped_project();
        p.links[0].sin_dato.push(crate::model::COTA_SOLERA.into());
        let rows = longitudes(&p);
        let row = &rows[0];
        assert!((row.cantidad - 30.0).abs() < 1e-9, "{row:?}");
        assert_eq!(
            row.medida,
            Some(LengthMeasure::GridPlan {
                why: crate::model::NO_DECLARED_HEIGHTS
            })
        );
        let label = row.medida.unwrap().label();
        assert!(label.starts_with("en planta de cuadrícula (CRS del proyecto); sin 3D"));
    }

    #[test]
    fn interpolated_vertex_heights_are_not_a_3d_length() {
        let mut p = sloped_project();
        let l = &mut p.links[0];
        let mut mid = l.path[0];
        mid.x += 15.0;
        mid.y += 5.0;
        mid.z += 9.0;
        l.path.insert(1, mid);
        l.sin_dato.push(crate::model::COTA_VERTICES.into());
        let row = &longitudes(&p)[0];
        assert!((row.cantidad - p.links[0].length_2d()).abs() < 1e-9);
        assert_eq!(
            row.medida,
            Some(LengthMeasure::GridPlan {
                why: crate::model::INTERPOLATED_VERTEX_HEIGHTS
            })
        );
    }

    fn biblioteca_con_volumen(volumen: f64) -> crate::biblioteca::Biblioteca {
        crate::biblioteca::Biblioteca {
            schema: "redes.biblioteca.proyecto/1".into(),
            piezas: vec![crate::biblioteca::Entrada {
                id: "pozo-tipo".into(),
                familia: "saneamiento.pozo".into(),
                subtipo: Some("inspeccion".into()),
                dn_mm: None,
                archivo: "biblioteca/pozo-tipo.glb".into(),
                escala: 1.0,
                triangulos: 120,
                dimensiones_m: [1.2, 1.2, 2.4],
                bytes: 4096,
                volumen_m3: Some(volumen),
                area_m2: Some(9.0),
                cerrada: Some(true),
                extras: Default::default(),
                anclas: Default::default(),
                despiece: Vec::new(),
                sin_despiece: None,
                licencia: None,
                autor: None,
            }],
        }
    }

    #[test]
    fn avisa_cuando_lo_declarado_no_cuadra_con_el_modelo() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        p.nodes[0].modelo = Some("pozo-tipo".into());
        p.nodes[0].datos.insert(
            "volumen_m3".to_string(),
            crate::model::Dato {
                valor: 3.4,
                unidad: "m3".into(),
                fuente: "SWMM".into(),
            },
        );
        let bib = biblioteca_con_volumen(1.2);
        let d = discrepancias(&p, Some(&bib), 10.0);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].codigo, p.nodes[0].code);
        assert!((d[0].declarado - 3.4).abs() < 1e-9);
        assert!((d[0].medido - 1.2).abs() < 1e-9);
        assert!(d[0].desvio_pct > 100.0, "{:?}", d[0]);

        // Dentro de tolerancia no hay aviso, y un dato del propio modelo tampoco.
        let cerca = discrepancias(&p, Some(&biblioteca_con_volumen(3.5)), 10.0);
        assert!(cerca.is_empty());
    }

    /// Audit ING-08: a volume declared in litres is not compared with the m³ the piece measures
    /// (no conversion by guess): it is no discrepancy, its figure is `—` in `medidas_ilegibles`.
    #[test]
    fn a_volume_not_in_cubic_metres_is_not_compared_with_the_model() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        p.nodes[0].modelo = Some("pozo-tipo".into());
        p.nodes[0]
            .datos
            .insert(VOLUME_KEY.into(), datum(3400.0, "L", "SWMM"));
        let d = discrepancias(&p, Some(&biblioteca_con_volumen(3.4)), 10.0);
        assert!(d.is_empty(), "{d:?}");
        let code = p.nodes[0].code.clone();
        assert!(
            medidas_ilegibles(&p).contains(&(code, "volumen", VOLUME_UNREADABLE)),
            "{:?}",
            medidas_ilegibles(&p)
        );

        p.nodes[0]
            .datos
            .insert(VOLUME_KEY.into(), datum(3.4, "m3", " "));
        let d = discrepancias(&p, Some(&biblioteca_con_volumen(1.2)), 10.0);
        assert!(
            d.is_empty(),
            "a volume without source is not compared: {d:?}"
        );
    }

    fn datum(valor: f64, unidad: &str, fuente: &str) -> Dato {
        Dato {
            valor,
            unidad: unidad.into(),
            fuente: fuente.into(),
        }
    }

    #[test]
    fn no_declared_density_means_no_weight() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        let n = &mut p.nodes[0];
        n.attrs.insert(
            "material".into(),
            crate::families::Value::Text("hormigon".into()),
        );
        n.datos
            .insert(VOLUME_KEY.into(), datum(2.0, "m3", "modelo:pozo-tipo"));
        assert!(pesos(&p).is_empty(), "no table of densities fills it in");
        assert_eq!(
            sin_peso(&p),
            vec![(p.nodes[0].code.clone(), NO_DECLARED_DENSITY)]
        );

        p.nodes[0]
            .datos
            .insert(DENSITY_KEY.into(), datum(2400.0, "kg/m3", "planos EPMAPS"));
        let rows = pesos(&p);
        assert_eq!(rows.len(), 1);
        assert!((rows[0].cantidad - 4.8).abs() < 1e-9, "{:?}", rows[0]);
        assert_eq!(rows[0].clave, "hormigon (2.40 t/m³)");
        assert_eq!(
            rows[0].fuente,
            "volumen × densidad declarada (planos EPMAPS)"
        );
        assert!(sin_peso(&p).is_empty());

        p.nodes[0]
            .datos
            .insert(DENSITY_KEY.into(), datum(2.4, "lb/ft3", "planos"));
        assert!(pesos(&p).is_empty());
        assert_eq!(sin_peso(&p)[0].1, DENSITY_UNREADABLE);
        p.nodes[0]
            .datos
            .insert(DENSITY_KEY.into(), datum(2.4, "t/m3", " "));
        assert_eq!(sin_peso(&p)[0].1, NO_DECLARED_DENSITY);
    }

    /// D26: no weight without a declared density, and the declared one names its source.
    #[test]
    fn the_inspector_weighs_only_with_a_declared_density() {
        let p = crate::demo_catalog::catalogo().unwrap();
        let mut n = p.nodes[0].clone();
        n.datos.clear();
        assert_eq!(node_weight_text(&n), None);
        n.datos
            .insert("volumen_m3".into(), datum(2.0, "m3", "modelo:pozo"));
        let missing = node_weight_text(&n).unwrap();
        assert!(missing.starts_with("— (sin densidad"), "{missing}");
        n.datos
            .insert("densidad".into(), datum(2.4, "t/m3", "planos EPMAPS"));
        assert_eq!(
            node_weight_text(&n).unwrap(),
            "4.80 t · 2.40 t/m³ · planos EPMAPS"
        );
        // Paridad CLI–app (ticket 02, ING): a density without its source is not a datum.
        n.datos.insert("densidad".into(), datum(2.4, "t/m3", " "));
        assert_eq!(
            node_weight_text(&n).unwrap(),
            format!("— ({NO_DECLARED_DENSITY})")
        );
    }

    /// Audit ING-02: a volume declared in litres is not added as m³ nor weighed; its figure is `—`
    /// with why. One in m³ is added and its row names its real source.
    #[test]
    fn a_volume_not_in_cubic_metres_is_neither_added_nor_weighed() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        for n in &mut p.nodes {
            n.datos.remove(VOLUME_KEY);
            n.datos.remove(AREA_KEY);
        }
        let n = &mut p.nodes[0];
        let (code, family) = (n.code.clone(), n.family.clone());
        n.datos
            .insert(VOLUME_KEY.into(), datum(3400.0, "L", "SWMM"));
        n.datos
            .insert(DENSITY_KEY.into(), datum(2.4, "t/m3", "planos"));
        n.datos.insert(AREA_KEY.into(), datum(9.0, "m2", ""));
        assert!(de_modelos(&p).is_empty(), "{:?}", de_modelos(&p));
        assert!(pesos(&p).is_empty(), "{:?}", pesos(&p));
        assert_eq!(sin_peso(&p), vec![(code.clone(), VOLUME_UNREADABLE)]);
        assert_eq!(
            medidas_ilegibles(&p),
            vec![
                (code.clone(), "volumen", VOLUME_UNREADABLE),
                (code.clone(), "area", AREA_UNREADABLE)
            ]
        );

        let n = &mut p.nodes[0];
        n.datos.insert(VOLUME_KEY.into(), datum(3.4, "m3", "SWMM"));
        let rows = de_modelos(&p);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].clave.starts_with(&family), "{rows:?}");
        assert_eq!(rows[0].fuente, "SWMM");
        assert!((rows[0].cantidad - 3.4).abs() < 1e-9);
        assert!((pesos(&p)[0].cantidad - 8.16).abs() < 1e-9);
    }

    /// Audit ING-05: a volume row that adds only some objects of its family says how many of how
    /// many; one that adds them all is the family's total and says only the family.
    #[test]
    fn a_partial_volume_row_says_how_many_objects_it_adds() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        p.nodes.retain(|n| !n.deleted);
        for n in &mut p.nodes {
            n.datos.remove(VOLUME_KEY);
            n.datos.remove(AREA_KEY);
        }
        let family = p.nodes[0].family.clone();
        let of_family = p.nodes.iter().filter(|n| n.family == family).count();
        assert!(of_family > 1, "the catalogue has more than one {family}");
        p.nodes[0]
            .datos
            .insert(VOLUME_KEY.into(), datum(2.0, "m3", "SWMM"));
        assert_eq!(
            de_modelos(&p)[0].clave,
            format!("{family} · 1 de {of_family} objetos")
        );

        for n in p.nodes.iter_mut().filter(|n| n.family == family) {
            n.datos.insert(VOLUME_KEY.into(), datum(2.0, "m3", "SWMM"));
        }
        let rows = de_modelos(&p);
        assert_eq!(rows[0].clave, family);
        assert!((rows[0].cantidad - 2.0 * of_family as f64).abs() < 1e-9);
    }
}
