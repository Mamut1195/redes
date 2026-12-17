//! What the inspector lists of one object (F18-03, D63): every attribute of its family with its
//! unit and its source, the link's own fields, and the link's lengths with where each one comes
//! from. It reads the design: nothing is computed but the geometry of the declared vertices, and
//! a value the delivery did not bring stays `None` (shown `—`), never filled (D4).

use std::collections::BTreeMap;
use std::path::Path;

use crate::biblioteca::Entrada;
use crate::families::{AttrDef, Unit, Value, family};
use crate::model::{
    DECLARED_LENGTH_KEY, Dato, GRID_OF_PROJECT_CRS, LENGTH_KEY, Link, Node, Project, SIN_DATO,
};
use crate::recipe_params::EXTRAS_PREFIX;

/// One line of the sheet. `value` carries its unit; `None` when the delivery did not bring it.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetRow {
    /// Stable name of the row: the attribute's key, or the field's.
    pub key: String,
    pub label: String,
    pub value: Option<String>,
    /// Where the value comes from; `None` when there is no value.
    pub source: Option<String>,
}

impl SheetRow {
    /// The value as the inspector writes it: `—` when there is none.
    pub fn value_text(&self) -> String {
        self.value.clone().unwrap_or_else(|| SIN_DATO.to_string())
    }
}

/// Source of a declared attribute when the project holds more than one network delivery, or none:
/// the model keeps no per-attribute provenance, so the app does not guess which file it was (D63).
pub const SOME_DELIVERY: &str = "la entrega (ver Procedencia del proyecto)";
/// Where the 3D length comes from: the declared vertices, nothing else (D30).
pub const FROM_DECLARED_VERTICES_3D: &str = "3D de los vértices declarados";
/// Where the plan length comes from.
pub const FROM_DECLARED_VERTICES_PLAN: &str = "planta de los vértices declarados";
/// Label of a length the delivery declared; shown beside the measured ones, never corrected.
pub const DECLARED_LENGTH: &str = "longitud declarada";

/// The inputs that are not a network: a survey, a cloud, a catalogue or an orthophoto.
const NOT_A_NETWORK: [&str; 4] = ["topografia", "las", "catalogo", "ortofoto"];
/// Where a delivery may declare a link's length: its family attribute and two data keys, the same
/// places `redes validar` reads ([`Link::declared_length`]).
const DECLARED_LENGTH_DATA: [&str; 2] = [LENGTH_KEY, DECLARED_LENGTH_KEY];
const LENGTH_ATTRIBUTE: &str = LENGTH_KEY;

/// The delivery a declared attribute came from (D63): the only network delivery of the project,
/// as `App (archivo)` like a `Dato` source, or [`SOME_DELIVERY`] when there are several or none.
pub fn delivery_source(p: &Project) -> String {
    let mut networks = p
        .fuentes
        .iter()
        .filter(|f| !NOT_A_NETWORK.contains(&f.formato.as_str()));
    match (networks.next(), networks.next()) {
        (Some(f), None) => format!("{} ({})", f.app, file_name(&f.archivo)),
        _ => SOME_DELIVERY.to_string(),
    }
}

/// What the inspector's «Procedencia» lists (RD-T13): each delivery's file under its app and,
/// below it, how its surface was triangulated when the import says so (a grid alone: two
/// triangles per cell, split by the fixed north-west–south-east diagonal).
pub fn provenance_rows(p: &Project) -> Vec<SheetRow> {
    p.fuentes
        .iter()
        .flat_map(|f| {
            let file = SheetRow {
                key: "fuente".into(),
                label: f.app.clone(),
                value: Some(f.archivo.clone()),
                source: None,
            };
            let triangulation = f.triangulation.as_ref().map(|t| SheetRow {
                key: "triangulacion".into(),
                label: "triangulación".into(),
                value: Some(t.clone()),
                source: Some(f.app.clone()),
            });
            std::iter::once(file).chain(triangulation)
        })
        .collect()
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
        .to_string()
}

/// Where a node's height comes from: its declared elevations, never its piece.
pub const FROM_DESIGN_ELEVATIONS: &str = "cotas del diseño";
/// Where a library piece's size comes from: the box of its own mesh.
pub const FROM_PIECE_MESH: &str = "medida en su .glb (largo × ancho × alto)";

/// The node's measures under «Geometría», each label saying where the figure comes from: the
/// height between its declared elevations and, when it is drawn with a library piece, the box of
/// that piece's mesh. A unit drawn with a baked piece showed the elevations' difference as its
/// «Altura» beside the piece, which is another size (2.15 m against the 2.45 m the FAFA of the
/// chain demo is baked); no figure of the fallback piece is shown here.
pub fn node_measures(n: &Node, piece: Option<&Entrada>) -> Vec<SheetRow> {
    let label = if n.cota_tapa().is_none() && n.cota_terreno().is_some() {
        "Altura terreno − solera"
    } else {
        "Altura tapa − solera"
    };
    let height = n.altura_dato().map(|h| format!("{h:.2} m"));
    let mut rows = vec![SheetRow {
        key: "altura".into(),
        label: label.into(),
        source: height.as_ref().map(|_| FROM_DESIGN_ELEVATIONS.to_string()),
        value: height,
    }];
    rows.extend(piece.and_then(piece_box_row));
    rows
}

/// The box of a library piece's mesh, or `None` for a piece without a measured one.
fn piece_box_row(piece: &Entrada) -> Option<SheetRow> {
    let [l, w, h] = piece.dimensiones_m;
    if ![l, w, h].iter().all(|d| d.is_finite() && *d > 0.0) {
        return None;
    }
    let baked = piece.extras.contains_key(&format!("{EXTRAS_PREFIX}clave"));
    let label = if baked {
        "Pieza horneada"
    } else {
        "Pieza de biblioteca"
    };
    Some(SheetRow {
        key: "caja_pieza".into(),
        label: label.into(),
        value: Some(format!("{l:.2} × {w:.2} × {h:.2} m")),
        source: Some(FROM_PIECE_MESH.into()),
    })
}

/// Every attribute of the node's family, the declared ones first; then any the delivery brought
/// that the registry does not list. The heights the model keeps in its own fields are read there.
pub fn node_attributes(p: &Project, n: &Node) -> Vec<SheetRow> {
    attribute_rows(p, &n.family, &n.attrs, |key| node_field(n, key))
}

/// Every attribute of the link's family, like [`node_attributes`].
pub fn link_attributes(p: &Project, l: &Link) -> Vec<SheetRow> {
    attribute_rows(p, &l.family, &l.attrs, |key| link_field(l, key))
}

/// The attributes the model stores in a field of its own and not in `attrs`.
pub(crate) fn node_field(n: &Node, key: &str) -> Option<Option<f64>> {
    match key {
        "cota_terreno" => Some(n.cota_terreno()),
        "cota_tapa" => Some(n.cota_tapa()),
        "cota_solera" => Some(n.cota_solera()),
        _ => None,
    }
}

pub(crate) fn link_field(l: &Link, key: &str) -> Option<Option<f64>> {
    (key == "diametro_nominal").then(|| l.dn().map(f64::from))
}

fn attribute_rows(
    p: &Project,
    family_key: &str,
    attrs: &BTreeMap<String, Value>,
    field: impl Fn(&str) -> Option<Option<f64>>,
) -> Vec<SheetRow> {
    let source = delivery_source(p);
    let defs = family(family_key).map_or(&[][..], |f| f.attrs.as_slice());
    let mut rows: Vec<SheetRow> = defs
        .iter()
        .map(|a| {
            let value = match field(a.key) {
                Some(stored) => stored.map(|v| number_with_unit(v, a)),
                None => attrs.get(a.key).map(|v| value_with_unit(v, a)),
            };
            row(a.key, a.label, value, &source)
        })
        .collect();
    rows.extend(
        attrs
            .iter()
            .filter(|(k, _)| !defs.iter().any(|a| a.key == k.as_str()))
            .map(|(k, v)| row(k, k, Some(plain(v)), &source)),
    );
    rows.sort_by_key(|r| r.value.is_none());
    rows
}

fn row(key: &str, label: &str, value: Option<String>, source: &str) -> SheetRow {
    SheetRow {
        key: key.to_string(),
        label: label.to_string(),
        source: value.as_ref().map(|_| source.to_string()),
        value,
    }
}

fn value_with_unit(v: &Value, a: &AttrDef) -> String {
    match v {
        Value::Num(x) => number_with_unit(*x, a),
        Value::Int(i) if is_elevation(a) => elevation(*i as f64),
        Value::Int(_) => with_unit(&plain(v), a),
        _ => plain(v),
    }
}

fn number_with_unit(x: f64, a: &AttrDef) -> String {
    if is_elevation(a) {
        elevation(x)
    } else {
        with_unit(&number(x), a)
    }
}

/// An attribute that is an elevation: a `cota…` in metres (D65).
fn is_elevation(a: &AttrDef) -> bool {
    a.unit == Unit::M && a.key.starts_with("cota")
}

/// An elevation to the millimetre, `3028.570 m`: the one form the inspector writes an elevation
/// in, in «Geometría», in «Atributos» and in the link's inverts (D65).
pub fn elevation(z: f64) -> String {
    format!("{z:.3} m")
}

fn with_unit(number: &str, a: &AttrDef) -> String {
    match a.unit.symbol() {
        "" => number.to_string(),
        unit => format!("{number} {unit}"),
    }
}

fn plain(v: &Value) -> String {
    match v {
        Value::Num(x) => number(*x),
        Value::Int(i) => i.to_string(),
        Value::Bool(true) => "sí".to_string(),
        Value::Bool(false) => "no".to_string(),
        Value::Text(t) => t.clone(),
    }
}

/// The imported data of an object, each with its own source and written like an attribute
/// (F18-03h): an elevation to the millimetre (D65) and any other number as declared (D72);
/// before, two fixed decimals wrote a 0.0367 m wall as «0.04 m».
pub fn imported_data(datos: &BTreeMap<String, Dato>) -> Vec<SheetRow> {
    datos
        .iter()
        .map(|(key, d)| SheetRow {
            key: key.clone(),
            label: key.clone(),
            value: Some(datum_with_unit(key, d)),
            source: Some(d.fuente.clone()),
        })
        .collect()
}

fn datum_with_unit(key: &str, d: &Dato) -> String {
    if d.unidad == Unit::M.symbol() && key.starts_with("cota") {
        return elevation(d.valor);
    }
    match d.unidad.as_str() {
        "" => number(d.valor),
        unit => format!("{} {unit}", number(d.valor)),
    }
}

/// The value as declared, without trailing zeros, to the micrometre so float noise never shows
/// (D72): three decimals wrote a declared 0.0367 m wall as 0.037 m.
fn number(x: f64) -> String {
    let text = format!("{x:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_string()
}

/// The link's own fields: its ends, how many vertices its path declares and the inverts it
/// declares at each end (D27: not taken from the manholes).
pub fn link_fields(p: &Project, l: &Link) -> Vec<SheetRow> {
    let source = delivery_source(p);
    let code_of = |id| p.node(id).map(|n| n.code.clone());
    let metres = |z: Option<f64>| z.map(elevation);
    [
        ("desde", "desde", code_of(l.from)),
        ("hasta", "hasta", code_of(l.to)),
        ("vertices", "vértices", Some(l.path.len().to_string())),
        (
            "cota_solera_inicio",
            "solera inicio",
            metres(l.cota_solera_inicio),
        ),
        ("cota_solera_fin", "solera fin", metres(l.cota_solera_fin)),
    ]
    .into_iter()
    .map(|(key, label, value)| row(key, label, value, &source))
    .collect()
}

/// What the heights of the path are (D27), with its source on a line of its own like the other
/// rows: a long source no longer cuts the value (F18-03c).
pub fn height_reference_row(l: &Link) -> SheetRow {
    SheetRow {
        key: "referencia_z".into(),
        label: "referencia de Z".into(),
        value: l
            .height_reference
            .as_ref()
            .map(|r| r.value.key().to_string()),
        source: l.height_reference.as_ref().map(|r| r.source.clone()),
    }
}

/// What the measured lengths are: grid lengths, without a scale factor. Why a link has no 3D
/// length goes on that row's source line.
pub fn length_note() -> String {
    format!("longitudes medidas {GRID_OF_PROJECT_CRS}, sin factor de escala")
}

/// The link's lengths (D30, F18-03): the 3D one along the declared vertices when their heights
/// are data, the plan one, and every length the delivery declared, side by side and none
/// corrected. The measured one that is data goes first.
pub fn link_lengths(p: &Project, l: &Link) -> Vec<SheetRow> {
    let plan = SheetRow {
        key: "longitud_planta".into(),
        label: "longitud en planta".into(),
        value: Some(format!("{:.2} m", l.length_2d())),
        source: Some(FROM_DECLARED_VERTICES_PLAN.into()),
    };
    let mut rows = match l.length_3d_from_data() {
        Ok(length) => vec![
            measured_3d(Some(format!("{length:.2} m")), FROM_DECLARED_VERTICES_3D),
            plan,
        ],
        Err(why) => vec![plan, measured_3d(None, why)],
    };
    rows.extend(declared_lengths(p, l));
    rows
}

/// A missing 3D length still says why: its source line carries the reason.
fn measured_3d(value: Option<String>, source: &str) -> SheetRow {
    SheetRow {
        key: "longitud_3d".into(),
        label: "longitud 3D".into(),
        value,
        source: Some(source.into()),
    }
}

fn declared_lengths(p: &Project, l: &Link) -> Vec<SheetRow> {
    let attribute = l.num(LENGTH_ATTRIBUTE).map(|v| SheetRow {
        key: format!("attrs.{LENGTH_ATTRIBUTE}"),
        label: DECLARED_LENGTH.into(),
        value: Some(format!("{} m", number(v))),
        source: Some(delivery_source(p)),
    });
    let data = DECLARED_LENGTH_DATA.iter().filter_map(|key| {
        let d: &Dato = l.datos.get(*key)?;
        Some(SheetRow {
            key: format!("datos.{key}"),
            label: DECLARED_LENGTH.into(),
            value: Some(format!("{} {}", number(d.valor), d.unidad)),
            source: Some(d.fuente.clone()),
        })
    });
    attribute.into_iter().chain(data).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::P3;
    use crate::model::Fuente;

    fn chain() -> Project {
        crate::demo_cadena::cadena().unwrap()
    }

    fn a_manhole(p: &Project) -> Node {
        p.nodes
            .iter()
            .find(|n| crate::family_key::Family::Manhole.is(&n.family))
            .unwrap()
            .clone()
    }

    fn a_link(p: &Project) -> Link {
        p.links.iter().find(|l| !l.deleted).unwrap().clone()
    }

    #[test]
    fn imported_data_are_written_like_attributes_and_elevations_to_the_millimetre() {
        let datum = |valor: f64, unidad: &str| Dato {
            valor,
            unidad: unidad.into(),
            fuente: "SWMM (red.inp)".into(),
        };
        let datos = BTreeMap::from([
            ("espesor_pared".to_string(), datum(0.0367, "m")),
            ("cota_rebose".to_string(), datum(3028.57, "m")),
            ("caudal_diseno".to_string(), datum(12.0, "L/s")),
            ("numero_bombas".to_string(), datum(2.0, "")),
            ("tirante".to_string(), datum(0.1 + 0.2, "m")),
        ]);
        let rows = imported_data(&datos);
        let value = |key: &str| {
            rows.iter()
                .find(|r| r.key == key)
                .and_then(|r| r.value.clone())
                .unwrap()
        };
        assert_eq!(value("espesor_pared"), "0.0367 m");
        assert_eq!(value("cota_rebose"), "3028.570 m");
        assert_eq!(value("caudal_diseno"), "12 L/s");
        assert_eq!(value("tirante"), "0.3 m", "no float noise");
        assert_eq!(value("numero_bombas"), "2");
        assert!(
            rows.iter()
                .all(|r| r.source.as_deref() == Some("SWMM (red.inp)") && r.label == r.key)
        );
    }

    #[test]
    fn the_only_network_delivery_names_the_source_of_every_declared_attribute() {
        let mut p = chain();
        assert_eq!(delivery_source(&p), "Redes (cadena-demo.json)");
        p.fuentes.push(Fuente {
            app: "SWMM".into(),
            archivo: "C:/entregas/otra.inp".into(),
            formato: "swmm".into(),
            ..Default::default()
        });
        assert_eq!(delivery_source(&p), SOME_DELIVERY);
        p.fuentes.retain(|f| f.formato != "plan");
        assert_eq!(delivery_source(&p), "SWMM (otra.inp)");
    }

    #[test]
    fn every_registry_attribute_is_listed_declared_first_with_unit_and_source() {
        let p = chain();
        let mut n = a_manhole(&p);
        n.attrs.insert("espesor_pared".into(), Value::Num(0.15));
        n.attrs
            .insert("material".into(), Value::Text("hormigón".into()));
        n.attrs.insert("de_otra_app".into(), Value::Bool(true));
        let rows = node_attributes(&p, &n);
        let def = family(&n.family).unwrap();
        for a in &def.attrs {
            assert!(rows.iter().any(|r| r.key == a.key), "{} listed", a.key);
        }
        let outside_registry = n.attrs.keys().filter(|k| def.attr(k).is_none()).count();
        assert!(outside_registry >= 1);
        assert_eq!(rows.len(), def.attrs.len() + outside_registry);
        let declared = rows.iter().take_while(|r| r.value.is_some()).count();
        assert!(rows[declared..].iter().all(|r| r.value.is_none()));
        let by_key = |k: &str| rows.iter().find(|r| r.key == k).unwrap();
        assert_eq!(by_key("espesor_pared").value.as_deref(), Some("0.15 m"));
        assert_eq!(by_key("material").value.as_deref(), Some("hormigón"));
        assert_eq!(by_key("de_otra_app").value.as_deref(), Some("sí"));
        assert_eq!(
            by_key("espesor_pared").source.as_deref(),
            Some("Redes (cadena-demo.json)")
        );
        let missing = rows.iter().find(|r| r.value.is_none()).unwrap();
        assert_eq!(missing.source, None);
        assert_eq!(missing.value_text(), SIN_DATO);
    }

    #[test]
    fn the_heights_and_the_nominal_diameter_are_read_from_the_model_fields() {
        let p = chain();
        let mut n = a_manhole(&p);
        n.sin_dato = vec![crate::model::COTA_TAPA.into()];
        n.z_invert = 2500.125;
        n.attrs.insert("cota_solera".into(), Value::Num(1.0));
        let rows = node_attributes(&p, &n);
        let by_key = |k: &str| rows.iter().find(|r| r.key == k).unwrap();
        assert_eq!(by_key("cota_solera").value.as_deref(), Some("2500.125 m"));
        assert_eq!(
            by_key("cota_tapa").value,
            None,
            "a missing rim is not the drawing height"
        );
        let mut l = a_link(&p);
        l.d_mm = 160;
        l.sin_dato.clear();
        let rows = link_attributes(&p, &l);
        let dn = rows.iter().find(|r| r.key == "diametro_nominal").unwrap();
        assert_eq!(dn.value.as_deref(), Some("160 mm"));
        l.sin_dato.push(crate::model::DIAMETRO_NOMINAL.into());
        let rows = link_attributes(&p, &l);
        let dn = rows.iter().find(|r| r.key == "diametro_nominal").unwrap();
        assert_eq!(dn.value, None);
    }

    #[test]
    fn the_3d_length_is_measured_on_the_declared_vertices_and_the_declared_one_stays_beside() {
        let p = chain();
        let mut l = a_link(&p);
        l.sin_dato.clear();
        let start = l.path[0];
        l.path = vec![start, P3::new(start.x + 30.0, start.y, start.z - 4.0)];
        l.datos.insert(
            "longitud_origen".into(),
            Dato {
                valor: 31.5,
                unidad: "m".into(),
                fuente: "SWMM (cedros.inp)".into(),
            },
        );
        l.attrs.insert("longitud".into(), Value::Num(29.0));
        let rows = link_lengths(&p, &l);
        assert_eq!(rows[0].label, "longitud 3D");
        assert_eq!(rows[0].value.as_deref(), Some("30.27 m"));
        assert_eq!(rows[0].source.as_deref(), Some(FROM_DECLARED_VERTICES_3D));
        assert_eq!(rows[1].value.as_deref(), Some("30.00 m"));
        assert_eq!(rows[1].source.as_deref(), Some(FROM_DECLARED_VERTICES_PLAN));
        assert_eq!(rows[2].label, DECLARED_LENGTH);
        assert_eq!(rows[2].value.as_deref(), Some("29 m"));
        assert_eq!(rows[3].value.as_deref(), Some("31.5 m"));
        assert_eq!(rows[3].source.as_deref(), Some("SWMM (cedros.inp)"));
        assert_eq!(rows.len(), 4);

        l.sin_dato.push(crate::model::COTA_SOLERA.into());
        let rows = link_lengths(&p, &l);
        assert_eq!(rows[0].label, "longitud en planta");
        assert_eq!(rows[1].value, None);
        assert_eq!(
            rows[1].source.as_deref(),
            Some(crate::model::NO_DECLARED_HEIGHTS)
        );
    }

    #[test]
    fn the_link_fields_name_its_ends_and_its_declared_inverts() {
        let p = chain();
        let mut l = a_link(&p);
        l.cota_solera_inicio = Some(2500.5);
        l.cota_solera_fin = None;
        let rows = link_fields(&p, &l);
        let from = p.nodes.iter().find(|n| n.id == l.from).unwrap();
        assert_eq!(rows[0].value.as_deref(), Some(from.code.as_str()));
        assert_eq!(rows[2].value, Some(l.path.len().to_string()));
        assert_eq!(rows[3].value.as_deref(), Some("2500.500 m"));
        assert_eq!(rows[4].value, None);
        assert_eq!(rows[4].source, None);
    }

    #[test]
    fn an_elevation_is_written_to_the_millimetre_like_the_geometry_and_other_numbers_as_declared() {
        let p = chain();
        let mut n = a_manhole(&p);
        n.z_invert = 3028.57;
        n.attrs.insert("espesor_pared".into(), Value::Num(0.15));
        let rows = node_attributes(&p, &n);
        let by_key = |k: &str| rows.iter().find(|r| r.key == k).unwrap();
        assert_eq!(by_key("cota_solera").value.as_deref(), Some("3028.570 m"));
        assert_eq!(
            by_key("cota_solera").value,
            n.cota_solera().map(elevation),
            "the same text as «Geometría»"
        );
        assert_eq!(by_key("espesor_pared").value.as_deref(), Some("0.15 m"));
        let def = family(&n.family).unwrap();
        let tapa = def.attr("cota_tapa").unwrap();
        assert_eq!(value_with_unit(&Value::Int(3027), tapa), "3027.000 m");
        assert_eq!(value_with_unit(&Value::Num(3030.5), tapa), "3030.500 m");
        let wall = def.attr("espesor_pared").unwrap();
        assert_eq!(value_with_unit(&Value::Int(2), wall), "2 m");
        assert_eq!(elevation(2.0), "2.000 m");
    }

    /// RD-T13: a grid alone says, under its file, the diagonal its cells were split by.
    #[test]
    fn the_provenance_names_the_grid_diagonal_under_its_file() {
        let mut p = chain();
        p.fuentes.push(Fuente {
            app: "topografía".into(),
            archivo: "malla.topografia.json".into(),
            formato: "topografia".into(),
            triangulation: Some(
                "malla: dos triángulos por celda, diagonal noroeste–sureste".into(),
            ),
            ..Default::default()
        });
        let rows = provenance_rows(&p);
        assert_eq!(rows.len(), p.fuentes.len() + 1);
        let at = rows
            .iter()
            .position(|r| r.value.as_deref() == Some("malla.topografia.json"))
            .unwrap();
        assert_eq!(rows[at].label, "topografía");
        let diagonal = &rows[at + 1];
        assert_eq!(diagonal.key, "triangulacion");
        assert_eq!(
            diagonal.value.as_deref(),
            Some("malla: dos triángulos por celda, diagonal noroeste–sureste")
        );
        assert_eq!(diagonal.source.as_deref(), Some("topografía"));
    }

    fn baked_piece(dimensions: [f64; 3]) -> Entrada {
        Entrada {
            id: "saneamiento.sedimentador.septico_con_filtro-x".into(),
            familia: "saneamiento.sedimentador".into(),
            subtipo: Some("septico_con_filtro".into()),
            dn_mm: None,
            archivo: String::new(),
            escala: 1.0,
            triangulos: 0,
            dimensiones_m: dimensions,
            bytes: 0,
            volumen_m3: None,
            area_m2: None,
            cerrada: None,
            anclas: Default::default(),
            extras: [(format!("{EXTRAS_PREFIX}clave"), "3f308101e021".to_string())].into(),
            despiece: Vec::new(),
            sin_despiece: None,
            licencia: None,
            autor: None,
        }
    }

    /// A plant unit drawn with a baked piece: its «Altura» says it is the elevations' difference
    /// and the piece's own size is the box of its mesh, said so; no figure of the fallback piece.
    #[test]
    fn a_baked_unit_shows_its_piece_size_apart_from_its_elevations() {
        let p = chain();
        let unit = p.node_by_code("TF-001").unwrap();
        let rows = node_measures(unit, Some(&baked_piece([5.8, 1.6, 2.45])));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].label, "Altura tapa − solera");
        let elevations = unit.cota_tapa().unwrap() - unit.cota_solera().unwrap();
        assert_eq!(rows[0].value_text(), format!("{elevations:.2} m"));
        assert_eq!(rows[0].source.as_deref(), Some(FROM_DESIGN_ELEVATIONS));
        assert_eq!(rows[1].label, "Pieza horneada");
        assert_eq!(rows[1].value_text(), "5.80 × 1.60 × 2.45 m");
        assert_eq!(rows[1].source.as_deref(), Some(FROM_PIECE_MESH));
        let mut own = baked_piece([1.2, 1.2, 2.0]);
        own.extras.clear();
        assert_eq!(
            node_measures(unit, Some(&own))[1].label,
            "Pieza de biblioteca"
        );
    }

    /// Without a library piece there is only the height of the elevations; a piece with no box
    /// measured adds nothing; a node without a rim says its height is down from the terrain.
    #[test]
    fn without_a_piece_only_the_elevations_give_a_height() {
        let p = chain();
        let mut n = a_manhole(&p);
        assert_eq!(node_measures(&n, None).len(), 1);
        assert_eq!(
            node_measures(&n, Some(&baked_piece([0.0, 0.0, 0.0]))).len(),
            1
        );
        n.sin_dato = vec![crate::model::COTA_TAPA.to_string()];
        let rows = node_measures(&n, None);
        assert_eq!(rows[0].label, "Altura terreno − solera");
        n.sin_dato.push(crate::model::COTA_SOLERA.to_string());
        let rows = node_measures(&n, None);
        assert_eq!(rows[0].value, None);
        assert_eq!(rows[0].source, None);
    }

    #[test]
    fn numbers_are_written_as_declared_to_the_micrometre_without_trailing_zeros() {
        assert_eq!(number(1.2), "1.2");
        assert_eq!(number(160.0), "160");
        assert_eq!(number(0.0004), "0.0004");
        assert_eq!(number(-0.0000001), "0");
        assert_eq!(number(2.12345), "2.12345");
        assert_eq!(number(0.1 + 0.2), "0.3");
    }
}
