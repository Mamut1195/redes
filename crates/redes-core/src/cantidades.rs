//! Cantidades del proyecto: lo que se cuenta, se mide y se exporta a una hoja de cálculo.
//!
//! El producto **no calcula** hidráulica ni tierras: suma lo que ya está en el modelo (unidades,
//! longitudes, volúmenes medidos de los modelos y pesos de una densidad declarada) y deja cada
//! cifra con su procedencia. Nada se estima por defecto sin decirlo.

use std::collections::BTreeMap;

use crate::model::{Dato, Link, Node, Project};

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

/// Volumen y área medidos de los modelos, por familia.
pub fn de_modelos(p: &Project) -> Vec<Fila> {
    let mut vol: BTreeMap<String, f64> = BTreeMap::new();
    let mut area: BTreeMap<String, f64> = BTreeMap::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if let Some(d) = n.datos.get(VOLUME_KEY) {
            *vol.entry(n.family.clone()).or_default() += d.valor;
        }
        if let Some(d) = n.datos.get(AREA_KEY) {
            *area.entry(n.family.clone()).or_default() += d.valor;
        }
    }
    let mut filas = Vec::new();
    for (familia, v) in vol {
        filas.push(Fila {
            grupo: "volumen".into(),
            clave: familia.clone(),
            unidad: "m3",
            cantidad: v,
            fuente: "modelo".into(),
            medida: None,
            cantidad_planta: None,
        });
    }
    for (familia, a) in area {
        filas.push(Fila {
            grupo: "area".into(),
            clave: familia,
            unidad: "m2",
            cantidad: a,
            fuente: "modelo".into(),
            medida: None,
            cantidad_planta: None,
        });
    }
    filas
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
/// declared density, or why there is none.
pub fn node_weight(n: &Node) -> Option<Result<Weight, &'static str>> {
    let volume = n.datos.get(VOLUME_KEY)?;
    Some(weight_of(volume.valor, n.datos.get(DENSITY_KEY)))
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
        let Some(declarado) = n.datos.get(VOLUME_KEY) else {
            continue;
        };
        let es_del_modelo = declarado.fuente.starts_with("modelo:");
        if es_del_modelo || medido <= 0.0 || !declarado.valor.is_finite() {
            continue;
        }
        let desvio = (declarado.valor - medido) / medido * 100.0;
        if desvio.abs() > tolerancia_pct {
            out.push(Discrepancia {
                codigo: n.code.clone(),
                familia: n.family.clone(),
                declarado: declarado.valor,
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
            schema: "redes.biblioteca/1".into(),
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
}
