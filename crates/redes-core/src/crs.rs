//! Coordinate reference systems and the reprojection done once at import or export (F21-10, D25).
//!
//! Pure Rust, no PROJ: an embedded table of the EPSG codes the region uses, PROJ strings and WKT 1
//! for the rest, Transverse Mercator by the Krüger series to sixth order (sub-millimetre inside a
//! zone) and datum shifts only by the Helmert parameters EPSG publishes. A datum shift is never
//! guessed: where EPSG publishes several (PSAD56) the delivery must name one.

use crate::error::RedesError;
use crate::redes_err;
use std::f64::consts::PI;

/// Semi-major axis and inverse flattening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipsoid {
    pub a: f64,
    pub inv_f: f64,
}

impl Ellipsoid {
    pub const WGS84: Ellipsoid = Ellipsoid {
        a: 6_378_137.0,
        inv_f: 298.257_223_563,
    };
    pub const GRS80: Ellipsoid = Ellipsoid {
        a: 6_378_137.0,
        inv_f: 298.257_222_101,
    };
    pub const INTERNATIONAL_1924: Ellipsoid = Ellipsoid {
        a: 6_378_388.0,
        inv_f: 297.0,
    };

    fn flattening(self) -> f64 {
        1.0 / self.inv_f
    }

    fn e2(self) -> f64 {
        let f = self.flattening();
        f * (2.0 - f)
    }
}

/// The datums of the embedded table. All but PSAD56 are tied to WGS 84 by a null transformation
/// that EPSG publishes with its accuracy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatumId {
    Wgs84,
    Sirgas2000,
    Sirgas1995,
    MagnaSirgas,
    MagnaSirgas2018,
    Psad56,
}

/// A null transformation EPSG publishes from a SIRGAS-family datum to WGS 84.
#[derive(Clone, Copy, Debug)]
struct NullLink {
    code: u32,
    name: &'static str,
    accuracy_m: f64,
}

impl DatumId {
    pub fn name(self) -> &'static str {
        match self {
            DatumId::Wgs84 => "WGS 84",
            DatumId::Sirgas2000 => "SIRGAS 2000",
            DatumId::Sirgas1995 => "SIRGAS 1995",
            DatumId::MagnaSirgas => "MAGNA-SIRGAS",
            DatumId::MagnaSirgas2018 => "MAGNA-SIRGAS 2018",
            DatumId::Psad56 => "PSAD56",
        }
    }

    pub fn ellipsoid(self) -> Ellipsoid {
        match self {
            DatumId::Wgs84 => Ellipsoid::WGS84,
            DatumId::Psad56 => Ellipsoid::INTERNATIONAL_1924,
            _ => Ellipsoid::GRS80,
        }
    }

    /// `Some` for the datums that are WGS 84 within the published accuracy; WGS 84 itself links
    /// with code 0 (no step).
    fn null_link(self) -> Option<NullLink> {
        let link = |code, name, accuracy_m| {
            Some(NullLink {
                code,
                name,
                accuracy_m,
            })
        };
        match self {
            DatumId::Wgs84 => link(0, "", 0.0),
            DatumId::Sirgas2000 => link(15894, "SIRGAS 2000 a WGS 84 (1)", 1.0),
            DatumId::Sirgas1995 => link(1581, "SIRGAS 1995 a WGS 84 (1)", 2.0),
            DatumId::MagnaSirgas => link(15738, "MAGNA-SIRGAS a WGS 84 (1)", 1.0),
            DatumId::MagnaSirgas2018 => link(10149, "MAGNA-SIRGAS 2018 a WGS 84 (1)", 1.0),
            DatumId::Psad56 => None,
        }
    }
}

/// How the rotations of a Helmert transformation are signed (EPSG methods 9606 and 9607).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotationConvention {
    PositionVector,
    CoordinateFrame,
}

/// Seven-parameter Helmert transformation: metres, arc-seconds and parts per million.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helmert {
    pub tx: f64,
    pub ty: f64,
    pub tz: f64,
    pub rx: f64,
    pub ry: f64,
    pub rz: f64,
    pub ds_ppm: f64,
    pub convention: RotationConvention,
}

impl Helmert {
    const fn translation(tx: f64, ty: f64, tz: f64) -> Helmert {
        Helmert {
            tx,
            ty,
            tz,
            rx: 0.0,
            ry: 0.0,
            rz: 0.0,
            ds_ppm: 0.0,
            convention: RotationConvention::PositionVector,
        }
    }

    /// The EPSG small-angle formula (GN 7-2, §4.4.3). The reverse solves that same linear system
    /// exactly, so an export and its import come back to the same point; reversing the signs, as
    /// EPSG allows, would drift 1–2 cm with the IGM Ecuador rotations.
    pub fn apply(&self, point: [f64; 3], reverse: bool) -> [f64; 3] {
        let m = self.matrix();
        let t = [self.tx, self.ty, self.tz];
        if !reverse {
            return std::array::from_fn(|i| {
                m[i][0] * point[0] + m[i][1] * point[1] + m[i][2] * point[2] + t[i]
            });
        }
        let b: [f64; 3] = std::array::from_fn(|i| point[i] - t[i]);
        solve3(m, b)
    }

    fn matrix(&self) -> [[f64; 3]; 3] {
        let arcsec = PI / (180.0 * 3600.0);
        let frame = match self.convention {
            RotationConvention::PositionVector => arcsec,
            RotationConvention::CoordinateFrame => -arcsec,
        };
        let (rx, ry, rz) = (self.rx * frame, self.ry * frame, self.rz * frame);
        let s = 1.0 + self.ds_ppm * 1e-6;
        [
            [s, -s * rz, s * ry],
            [s * rz, s, -s * rx],
            [-s * ry, s * rx, s],
        ]
    }
}

/// `m · x = b` by Cramer's rule: the Helmert matrix is the identity to a few parts per million.
fn solve3(m: [[f64; 3]; 3], b: [f64; 3]) -> [f64; 3] {
    let det = |a: [[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
            - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let d = det(m);
    std::array::from_fn(|col| {
        let mut with_b = m;
        for row in 0..3 {
            with_b[row][col] = b[row];
        }
        det(with_b) / d
    })
}

/// A datum shift to the WGS 84 family published by EPSG.
#[derive(Clone, Copy, Debug)]
pub struct Transformation {
    pub code: u32,
    pub name: &'static str,
    pub from: DatumId,
    pub to: DatumId,
    pub helmert: Helmert,
    pub accuracy_m: f64,
    /// Who published the parameters, as EPSG cites it.
    pub authority: &'static str,
    pub area: &'static str,
}

/// The PSAD56 transformations of the region. The parameters are those of the EPSG dataset (v12 as
/// shipped with PROJ 9.8); the choice among them belongs to the delivery.
pub const TRANSFORMATIONS: &[Transformation] = &[
    Transformation {
        code: 3990,
        name: "PSAD56 a WGS 84 (14)",
        from: DatumId::Psad56,
        to: DatumId::Wgs84,
        helmert: Helmert {
            tx: -60.31,
            ty: 245.935,
            tz: 31.008,
            rx: -12.324,
            ry: -3.755,
            rz: 7.37,
            ds_ppm: 0.447,
            convention: RotationConvention::CoordinateFrame,
        },
        accuracy_m: 5.0,
        authority: "IGM Ecuador",
        area: "Ecuador continental",
    },
    Transformation {
        code: 3971,
        name: "PSAD56 a SIRGAS 1995 (1)",
        from: DatumId::Psad56,
        to: DatumId::Sirgas1995,
        helmert: Helmert {
            tx: -60.31,
            ty: 245.935,
            tz: 31.008,
            rx: -12.324,
            ry: -3.755,
            rz: 7.37,
            ds_ppm: 0.447,
            convention: RotationConvention::CoordinateFrame,
        },
        accuracy_m: 5.0,
        authority: "IGM Ecuador",
        area: "Ecuador continental",
    },
    Transformation {
        code: 1206,
        name: "PSAD56 a WGS 84 (6)",
        from: DatumId::Psad56,
        to: DatumId::Wgs84,
        helmert: Helmert::translation(-278.0, 171.0, -367.0),
        accuracy_m: 7.0,
        authority: "DMA (Ecuador)",
        area: "Ecuador continental",
    },
    Transformation {
        code: 1208,
        name: "PSAD56 a WGS 84 (8)",
        from: DatumId::Psad56,
        to: DatumId::Wgs84,
        helmert: Helmert::translation(-279.0, 175.0, -379.0),
        accuracy_m: 16.0,
        authority: "DMA (Perú)",
        area: "Perú continental",
    },
    Transformation {
        code: 1205,
        name: "PSAD56 a WGS 84 (5)",
        from: DatumId::Psad56,
        to: DatumId::Wgs84,
        helmert: Helmert::translation(-282.0, 169.0, -371.0),
        accuracy_m: 26.0,
        authority: "DMA (Colombia)",
        area: "Colombia continental",
    },
    Transformation {
        code: 1201,
        name: "PSAD56 a WGS 84 (1)",
        from: DatumId::Psad56,
        to: DatumId::Wgs84,
        helmert: Helmert::translation(-288.0, 175.0, -376.0),
        accuracy_m: 42.0,
        authority: "DMA (media de Sudamérica)",
        area: "Bolivia, Chile, Ecuador, Guyana, Perú y Venezuela",
    },
];

/// The datum of a CRS: one of the table, or one a PROJ string or WKT spells out.
#[derive(Clone, Debug, PartialEq)]
pub enum Datum {
    Known(DatumId),
    Custom {
        name: String,
        ellipsoid: Ellipsoid,
        /// `+towgs84` or `TOWGS84[...]` as declared; without it the datum cannot be shifted.
        to_wgs84: Option<Helmert>,
    },
}

impl Datum {
    pub fn name(&self) -> String {
        match self {
            Datum::Known(d) => d.name().to_string(),
            Datum::Custom { name, .. } => name.clone(),
        }
    }

    fn ellipsoid(&self) -> Ellipsoid {
        match self {
            Datum::Known(d) => d.ellipsoid(),
            Datum::Custom { ellipsoid, .. } => *ellipsoid,
        }
    }
}

/// Transverse Mercator parameters, degrees and metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TmParams {
    pub lat0: f64,
    pub lon0: f64,
    pub k0: f64,
    pub false_e: f64,
    pub false_n: f64,
}

impl TmParams {
    fn utm(zone: u32, south: bool) -> TmParams {
        TmParams {
            lat0: 0.0,
            lon0: -183.0 + 6.0 * zone as f64,
            k0: 0.9996,
            false_e: 500_000.0,
            false_n: if south { 10_000_000.0 } else { 0.0 },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Longitude and latitude in decimal degrees: x = longitude, y = latitude.
    Geographic,
    TransverseMercator(TmParams),
}

/// A coordinate reference system, as Redes can use it.
#[derive(Clone, Debug, PartialEq)]
pub struct Crs {
    /// What the delivery declared, normalised: `EPSG:24877`, or the PROJ string or WKT as given.
    pub id: String,
    pub name: String,
    pub datum: Datum,
    pub projection: Projection,
}

/// The supported list, for messages and docs.
pub const SUPPORTED: &str = "EPSG:4326 y 32601–32660/32701–32760 (WGS 84 y WGS 84 / UTM); 4674, 31965–31976 (SIRGAS 2000 / UTM 11N–22N) y 31977–31985 (17S–25S); 4170 y 31992 (SIRGAS 1995 / UTM 17S); 4686 y 3114–3118 (MAGNA-SIRGAS: orígenes Oeste Oeste, Oeste, Bogotá, Este Central y Este); 20046, 9377 (MAGNA-SIRGAS 2018 / Origen-Nacional) y 11114–11118 (MAGNA-SIRGAS 2018: los cinco orígenes); 4248, 24817–24821 (PSAD56 / UTM 17N–21N) y 24877–24882 (17S–22S). Cualquier otro: cadena PROJ (+proj=tmerc|utm|longlat con +datum=WGS84 o +towgs84) o WKT 1";

impl Crs {
    /// Reads an EPSG code (`EPSG:32717` or `32717`), a PROJ string or a WKT 1. Errors are `E_CRS`.
    pub fn parse(text: &str) -> Result<Crs, RedesError> {
        let t = text.trim();
        if t.is_empty() {
            return Err(redes_err!(Crs, "sin sistema de coordenadas declarado"));
        }
        if t.starts_with('+') {
            return parse_proj(t);
        }
        if let Some(code) = epsg_code(t) {
            return Crs::from_epsg(code);
        }
        let head = t
            .split(['[', '('])
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        if matches!(
            head.as_str(),
            "PROJCS" | "GEOGCS" | "PROJCRS" | "GEOGCRS" | "GEODCRS" | "PROJECTEDCRS"
        ) {
            return parse_wkt(t);
        }
        Err(redes_err!(
            Crs,
            "CRS ilegible «{}»; se espera un código EPSG, una cadena PROJ o un WKT. Admitidos: {SUPPORTED}",
            short(t)
        ))
    }

    /// The project's CRS: like [`Crs::parse`], but it must be projected and in metres.
    pub fn parse_projected(text: &str) -> Result<Crs, RedesError> {
        let crs = Crs::parse(text)?;
        if crs.is_geographic() {
            return Err(redes_err!(
                Crs,
                "{} ({}) es geográfico, en grados; el proyecto trabaja en metros: elija un CRS proyectado (UTM, un origen MAGNA-SIRGAS, una transversa local…)",
                crs.id,
                crs.name
            ));
        }
        Ok(crs)
    }

    pub fn from_epsg(code: u32) -> Result<Crs, RedesError> {
        let (name, datum, projection) = table_entry(code).ok_or_else(|| {
            redes_err!(
                Crs,
                "EPSG:{code} no está en la tabla de Redes. Admitidos: {SUPPORTED}"
            )
        })?;
        Ok(Crs {
            id: format!("EPSG:{code}"),
            name,
            datum: Datum::Known(datum),
            projection,
        })
    }

    pub fn is_geographic(&self) -> bool {
        self.projection == Projection::Geographic
    }

    pub fn epsg(&self) -> Option<u32> {
        epsg_code(&self.id)
    }

    /// Longitude and latitude (degrees) on this CRS's own datum.
    pub fn to_geographic(&self, x: f64, y: f64) -> (f64, f64) {
        match self.projection {
            Projection::Geographic => (x, y),
            Projection::TransverseMercator(tm) => {
                TransverseMercator::new(self.datum.ellipsoid(), tm).inverse(x, y)
            }
        }
    }

    pub fn from_geographic(&self, lon: f64, lat: f64) -> (f64, f64) {
        match self.projection {
            Projection::Geographic => (lon, lat),
            Projection::TransverseMercator(tm) => {
                TransverseMercator::new(self.datum.ellipsoid(), tm).forward(lon, lat)
            }
        }
    }

    fn label(&self) -> String {
        if self.id.len() > 60 {
            self.name.clone()
        } else if self.id.starts_with("EPSG:") {
            format!("{} ({})", self.id, self.name)
        } else {
            self.id.clone()
        }
    }
}

fn short(t: &str) -> String {
    let mut s: String = t.chars().take(60).collect();
    if t.chars().count() > 60 {
        s.push('…');
    }
    s
}

/// An EPSG code written as `EPSG:32717` or `32717`.
pub fn epsg_code(text: &str) -> Option<u32> {
    let t = text.trim();
    let digits = match t.get(..5) {
        Some(prefix) if prefix.eq_ignore_ascii_case("EPSG:") => &t[5..],
        _ => t,
    };
    digits.trim().parse().ok()
}

/// The UTM zone and hemisphere (`true`: south) of a UTM code of the table.
fn utm_zone_of(code: u32) -> Option<(u32, bool)> {
    match code {
        32601..=32660 => Some((code - 32600, false)),
        32701..=32760 => Some((code - 32700, true)),
        31965..=31976 => Some((code - 31965 + 11, false)),
        31977..=31985 => Some((code - 31977 + 17, true)),
        31992 => Some((17, true)),
        24817..=24821 => Some((code - 24817 + 17, false)),
        24877..=24882 => Some((code - 24877 + 17, true)),
        _ => None,
    }
}

/// Where a CRS may be used, in degrees on its own datum: a longitude band around a central
/// meridian and a latitude range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AreaOfUse {
    pub central_lon: f64,
    pub half_width_lon: f64,
    pub south: f64,
    pub north: f64,
}

/// Latitude limits of UTM in the EPSG area of use of its zones: 84°N, 80°S (UPS beyond).
const UTM_NORTH_LIMIT: f64 = 84.0;
const UTM_SOUTH_LIMIT: f64 = -80.0;

impl AreaOfUse {
    /// The EPSG area of use of a UTM zone: «between X°W and Y°W, {northern hemisphere between
    /// equator and 84°N | southern hemisphere between 80°S and equator}» (EPSG:326NN, 327NN).
    /// SIRGAS and PSAD56 zones publish the same band and hemisphere, restricted to their region:
    /// this is the band, so it never refuses what EPSG allows.
    fn utm(zone: u32, south: bool) -> AreaOfUse {
        let (lo, hi) = if south {
            (UTM_SOUTH_LIMIT, 0.0)
        } else {
            (0.0, UTM_NORTH_LIMIT)
        };
        AreaOfUse {
            central_lon: TmParams::utm(zone, south).lon0,
            half_width_lon: 3.0,
            south: lo,
            north: hi,
        }
    }

    /// `lon`, `lat` inside the area widened by `margin_deg` to the west, the east and across the
    /// equator; never past the polar limits, where UTM is not defined.
    pub fn contains_with_margin(&self, lon: f64, lat: f64, margin_deg: f64) -> bool {
        if !(lon.is_finite() && lat.is_finite()) {
            return false;
        }
        let from_centre = (lon - self.central_lon + 540.0).rem_euclid(360.0) - 180.0;
        let south = if self.south == 0.0 {
            -margin_deg
        } else {
            self.south
        };
        let north = if self.north == 0.0 {
            margin_deg
        } else {
            self.north
        };
        from_centre.abs() <= self.half_width_lon + margin_deg && (south..=north).contains(&lat)
    }

    /// For messages: `84°O–78°O, hemisferio sur (80°S–ecuador)`.
    pub fn describe(&self) -> String {
        let lon = |l: f64| {
            if l < 0.0 {
                format!("{}°O", -l)
            } else {
                format!("{l}°E")
            }
        };
        let band = format!(
            "{}–{}",
            lon(self.central_lon - self.half_width_lon),
            lon(self.central_lon + self.half_width_lon)
        );
        if self.north == 0.0 {
            format!("{band}, hemisferio sur ({}°S–ecuador)", -self.south)
        } else {
            format!("{band}, hemisferio norte (ecuador–{}°N)", self.north)
        }
    }
}

impl Crs {
    /// The EPSG area of use, for the UTM codes of the table (RD-T4). `None` for the rest: a
    /// geographic CRS, a MAGNA-SIRGAS origin, a PROJ string or a WKT carry no area here.
    pub fn area_of_use(&self) -> Option<AreaOfUse> {
        let (zone, south) = utm_zone_of(self.epsg()?)?;
        Some(AreaOfUse::utm(zone, south))
    }
}

fn table_entry(code: u32) -> Option<(String, DatumId, Projection)> {
    use DatumId::*;
    if let Some((zone, south)) = utm_zone_of(code) {
        let datum = match code {
            32601..=32760 => Wgs84,
            31965..=31985 => Sirgas2000,
            31992 => Sirgas1995,
            _ => Psad56,
        };
        let name = format!(
            "{} / UTM zone {zone}{}",
            datum.name(),
            if south { 'S' } else { 'N' }
        );
        let projection = Projection::TransverseMercator(TmParams::utm(zone, south));
        return Some((name, datum, projection));
    }
    let geographic = |name: &str| (name.to_string(), Projection::Geographic);
    let (datum, (name, projection)) = match code {
        4326 => (Wgs84, geographic("WGS 84")),
        4674 => (Sirgas2000, geographic("SIRGAS 2000")),
        4170 => (Sirgas1995, geographic("SIRGAS 1995")),
        4686 => (MagnaSirgas, geographic("MAGNA-SIRGAS")),
        3114..=3118 => (MagnaSirgas, magna_origin(code - 3114, false)),
        20046 => (MagnaSirgas2018, geographic("MAGNA-SIRGAS 2018")),
        11114..=11118 => (MagnaSirgas2018, magna_origin(code - 11114, true)),
        9377 => (
            MagnaSirgas2018,
            (
                "MAGNA-SIRGAS 2018 / Origen-Nacional".to_string(),
                Projection::TransverseMercator(TmParams {
                    lat0: 4.0,
                    lon0: -73.0,
                    k0: 0.9992,
                    false_e: 5_000_000.0,
                    false_n: 2_000_000.0,
                }),
            ),
        ),
        4248 => (Psad56, geographic("PSAD56")),
        _ => return None,
    };
    Some((name, datum, projection))
}

/// The five Colombian origins, west to east, three degrees apart. EPSG gives the origin of
/// MAGNA-SIRGAS 2018 a few hundredths of a second from that of MAGNA-SIRGAS.
fn magna_origin(index: u32, realisation_2018: bool) -> (String, Projection) {
    const ZONES: [&str; 5] = ["Far West", "West", "Bogota", "East Central", "East"];
    let dms = |d: f64, m: f64, s: f64| d + m / 60.0 + s / 3600.0;
    let (lat0, lon0_west_of_far_west, datum) = if realisation_2018 {
        (
            dms(4.0, 35.0, 46.3316),
            dms(80.0, 4.0, 39.02797),
            "MAGNA-SIRGAS 2018",
        )
    } else {
        (
            dms(4.0, 35.0, 46.3215),
            dms(80.0, 4.0, 39.0285),
            "MAGNA-SIRGAS",
        )
    };
    (
        format!("{datum} / Colombia {} zone", ZONES[index as usize]),
        Projection::TransverseMercator(TmParams {
            lat0,
            lon0: -lon0_west_of_far_west + 3.0 * index as f64,
            k0: 1.0,
            false_e: 1_000_000.0,
            false_n: 1_000_000.0,
        }),
    )
}

// ---------------------------------------------------------------------------------------------
// PROJ strings

fn parse_proj(text: &str) -> Result<Crs, RedesError> {
    let mut params: Vec<(String, Option<String>)> = Vec::new();
    for token in text.split_whitespace() {
        let Some(body) = token.strip_prefix('+') else {
            return Err(redes_err!(
                Crs,
                "cadena PROJ con «{token}», que no empieza por «+»"
            ));
        };
        match body.split_once('=') {
            Some((k, v)) => params.push((k.to_ascii_lowercase(), Some(v.to_string()))),
            None => params.push((body.to_ascii_lowercase(), None)),
        }
    }
    let get = |key: &str| {
        params
            .iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, v)| v.clone())
    };
    let has = |key: &str| params.iter().any(|(k, _)| k == key);
    let number = |key: &str, default: f64| -> Result<f64, RedesError> {
        match get(key) {
            None => Ok(default),
            Some(v) => v
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .ok_or_else(|| redes_err!(Crs, "+{key}={v} no es un número")),
        }
    };
    if let Some(units) = get("units")
        && units != "m"
    {
        return Err(redes_err!(
            Crs,
            "+units={units}; Redes trabaja en metros (+units=m)"
        ));
    }
    let datum = proj_datum(&get, &number)?;
    let kind = get("proj").unwrap_or_default();
    let projection = match kind.as_str() {
        "longlat" | "latlong" | "lonlat" | "latlon" => Projection::Geographic,
        "utm" => {
            let zone = get("zone")
                .and_then(|z| z.parse::<u32>().ok())
                .filter(|z| (1..=60).contains(z))
                .ok_or_else(|| redes_err!(Crs, "+proj=utm sin +zone=1…60"))?;
            Projection::TransverseMercator(TmParams::utm(zone, has("south")))
        }
        "tmerc" | "etmerc" => Projection::TransverseMercator(TmParams {
            lat0: number("lat_0", 0.0)?,
            lon0: number("lon_0", 0.0)?,
            k0: match get("k_0") {
                Some(_) => number("k_0", 1.0)?,
                None => number("k", 1.0)?,
            },
            false_e: number("x_0", 0.0)?,
            false_n: number("y_0", 0.0)?,
        }),
        other => {
            return Err(redes_err!(
                Crs,
                "+proj={other} no se admite; Redes lee transversa de Mercator (tmerc, utm) y geográficas (longlat)"
            ));
        }
    };
    Ok(Crs {
        id: text.split_whitespace().collect::<Vec<_>>().join(" "),
        name: match projection {
            Projection::Geographic => format!("geográfico {} (PROJ)", datum.name()),
            Projection::TransverseMercator(_) => {
                format!("transversa de Mercator {} (PROJ)", datum.name())
            }
        },
        datum,
        projection,
    })
}

fn proj_datum(
    get: &dyn Fn(&str) -> Option<String>,
    number: &dyn Fn(&str, f64) -> Result<f64, RedesError>,
) -> Result<Datum, RedesError> {
    if let Some(d) = get("datum") {
        return match d.to_ascii_uppercase().as_str() {
            "WGS84" => Ok(Datum::Known(DatumId::Wgs84)),
            other => Err(redes_err!(
                Crs,
                "+datum={other} no se conoce; declare +ellps y +towgs84 con los parámetros publicados"
            )),
        };
    }
    let (ellipsoid, ellps_name) = match get("ellps") {
        Some(e) => match e.to_ascii_lowercase().as_str() {
            "wgs84" => (Ellipsoid::WGS84, "WGS84"),
            "grs80" => (Ellipsoid::GRS80, "GRS80"),
            "intl" => (Ellipsoid::INTERNATIONAL_1924, "intl"),
            other => {
                return Err(redes_err!(Crs, "+ellps={other} no se conoce; use +a y +rf"));
            }
        },
        None => {
            let a = number("a", f64::NAN)?;
            let rf = number("rf", f64::NAN)?;
            if !(a > 0.0 && rf > 0.0) {
                return Err(redes_err!(
                    Crs,
                    "la cadena PROJ no dice el elipsoide (+datum, +ellps o +a y +rf)"
                ));
            }
            (Ellipsoid { a, inv_f: rf }, "a/rf")
        }
    };
    let to_wgs84 = match get("towgs84") {
        None => None,
        Some(v) => Some(towgs84(&v)?),
    };
    Ok(Datum::Custom {
        name: format!(
            "+ellps={ellps_name}{}",
            if to_wgs84.is_some() { " +towgs84" } else { "" }
        ),
        ellipsoid,
        to_wgs84,
    })
}

/// `+towgs84` and WKT 1 `TOWGS84` share one convention: position vector, arc-seconds, ppm.
fn towgs84(values: &str) -> Result<Helmert, RedesError> {
    let v: Vec<f64> = values
        .split(',')
        .map(|s| s.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| redes_err!(Crs, "towgs84 ilegible «{values}»"))?;
    let at = |i: usize| v.get(i).copied().unwrap_or(0.0);
    if v.len() != 3 && v.len() != 7 {
        return Err(redes_err!(
            Crs,
            "towgs84 lleva 3 o 7 parámetros, no {}",
            v.len()
        ));
    }
    Ok(Helmert {
        tx: at(0),
        ty: at(1),
        tz: at(2),
        rx: at(3),
        ry: at(4),
        rz: at(5),
        ds_ppm: at(6),
        convention: RotationConvention::PositionVector,
    })
}

// ---------------------------------------------------------------------------------------------
// WKT

#[derive(Debug)]
enum WktArg {
    Text(String),
    Word(String),
    Node(WktNode),
}

#[derive(Debug)]
struct WktNode {
    keyword: String,
    args: Vec<WktArg>,
}

impl WktNode {
    fn child(&self, keyword: &str) -> Option<&WktNode> {
        self.children().find(|n| n.keyword == keyword)
    }
    fn children(&self) -> impl Iterator<Item = &WktNode> {
        self.args.iter().filter_map(|a| match a {
            WktArg::Node(n) => Some(n),
            _ => None,
        })
    }
    fn text(&self, i: usize) -> Option<&str> {
        match self.args.get(i)? {
            WktArg::Text(s) | WktArg::Word(s) => Some(s),
            WktArg::Node(_) => None,
        }
    }
    fn number(&self, i: usize) -> Option<f64> {
        self.text(i)?.parse().ok()
    }
    fn numbers(&self) -> Vec<f64> {
        (0..self.args.len())
            .filter_map(|i| self.number(i))
            .collect()
    }
}

struct WktReader<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl WktReader<'_> {
    fn skip_space(&mut self) {
        while self.chars.peek().is_some_and(|c| c.is_whitespace()) {
            self.chars.next();
        }
    }

    fn node(&mut self) -> Option<WktNode> {
        self.skip_space();
        let keyword = self.word();
        self.body(keyword)
    }

    fn word(&mut self) -> String {
        let mut word = String::new();
        while let Some(&c) = self.chars.peek() {
            if matches!(c, ',' | '[' | ']' | '(' | ')' | '"') || c.is_whitespace() {
                break;
            }
            word.push(c);
            self.chars.next();
        }
        word
    }

    fn quoted(&mut self) -> Option<String> {
        self.chars.next();
        let mut s = String::new();
        loop {
            let c = self.chars.next()?;
            if c == '"' {
                if self.chars.peek() == Some(&'"') {
                    self.chars.next();
                    s.push('"');
                    continue;
                }
                return Some(s);
            }
            s.push(c);
        }
    }

    fn body(&mut self, keyword: String) -> Option<WktNode> {
        self.skip_space();
        let close = match self.chars.next()? {
            '[' => ']',
            '(' => ')',
            _ => return None,
        };
        let mut args = Vec::new();
        loop {
            self.skip_space();
            match *self.chars.peek()? {
                c if c == close => {
                    self.chars.next();
                    return Some(WktNode {
                        keyword: keyword.to_ascii_uppercase(),
                        args,
                    });
                }
                ',' => {
                    self.chars.next();
                }
                '"' => args.push(WktArg::Text(self.quoted()?)),
                _ => {
                    let word = self.word();
                    self.skip_space();
                    if matches!(self.chars.peek(), Some('[') | Some('(')) {
                        args.push(WktArg::Node(self.body(word)?));
                    } else if word.is_empty() {
                        return None;
                    } else {
                        args.push(WktArg::Word(word));
                    }
                }
            }
        }
    }
}

fn parse_wkt(text: &str) -> Result<Crs, RedesError> {
    let root = WktReader {
        chars: text.chars().peekable(),
    }
    .node()
    .ok_or_else(|| redes_err!(Crs, "WKT ilegible «{}»", short(text)))?;
    let authority = root
        .child("AUTHORITY")
        .or_else(|| root.child("ID"))
        .filter(|a| a.text(0).is_some_and(|s| s.eq_ignore_ascii_case("EPSG")))
        .and_then(|a| a.text(1).and_then(|c| c.parse::<u32>().ok()));
    if let Some(code) = authority {
        return Crs::from_epsg(code);
    }
    let (geogcs, projection) = match root.keyword.as_str() {
        "GEOGCS" => (&root, Projection::Geographic),
        "PROJCS" => (
            root.child("GEOGCS")
                .ok_or_else(|| redes_err!(Crs, "WKT PROJCS sin GEOGCS"))?,
            wkt_projection(&root)?,
        ),
        _ => {
            return Err(redes_err!(
                Crs,
                "un WKT 2 sin ID[\"EPSG\",…] no se interpreta; declare el código EPSG o un WKT 1 (el .prj de un Shapefile)"
            ));
        }
    };
    let datum = wkt_datum(geogcs)?;
    Ok(Crs {
        id: text.trim().to_string(),
        name: root.text(0).unwrap_or("WKT").to_string(),
        datum,
        projection,
    })
}

fn wkt_projection(projcs: &WktNode) -> Result<Projection, RedesError> {
    let method = projcs
        .child("PROJECTION")
        .and_then(|p| p.text(0))
        .unwrap_or("")
        .to_ascii_lowercase()
        .replace(' ', "_");
    if method != "transverse_mercator" {
        return Err(redes_err!(
            Crs,
            "proyección «{method}» no se admite; Redes lee transversa de Mercator"
        ));
    }
    if let Some(unit) = projcs.child("UNIT")
        && unit.number(1) != Some(1.0)
    {
        return Err(redes_err!(
            Crs,
            "unidad «{}» del WKT; Redes trabaja en metros",
            unit.text(0).unwrap_or("?")
        ));
    }
    let parameter = |names: &[&str]| -> Result<f64, RedesError> {
        projcs
            .children()
            .filter(|n| n.keyword == "PARAMETER")
            .find(|n| {
                n.text(0)
                    .is_some_and(|s| names.iter().any(|w| s.eq_ignore_ascii_case(w)))
            })
            .and_then(|n| n.number(1))
            .ok_or_else(|| redes_err!(Crs, "al WKT le falta el parámetro {}", names[0]))
    };
    Ok(Projection::TransverseMercator(TmParams {
        lat0: parameter(&["latitude_of_origin"])?,
        lon0: parameter(&["central_meridian", "longitude_of_origin"])?,
        k0: parameter(&["scale_factor"])?,
        false_e: parameter(&["false_easting"])?,
        false_n: parameter(&["false_northing"])?,
    }))
}

fn wkt_datum(geogcs: &WktNode) -> Result<Datum, RedesError> {
    let datum = geogcs
        .child("DATUM")
        .ok_or_else(|| redes_err!(Crs, "WKT sin DATUM"))?;
    let name = datum.text(0).unwrap_or("").to_string();
    let to_wgs84 = match datum.child("TOWGS84") {
        Some(t) => Some(towgs84(
            &t.numbers()
                .iter()
                .map(f64::to_string)
                .collect::<Vec<_>>()
                .join(","),
        )?),
        None => None,
    };
    if to_wgs84.is_none()
        && let Some(known) = known_datum_name(&name)
    {
        return Ok(Datum::Known(known));
    }
    let spheroid = datum
        .child("SPHEROID")
        .or_else(|| datum.child("ELLIPSOID"))
        .ok_or_else(|| redes_err!(Crs, "WKT sin SPHEROID"))?;
    let (a, rf) = (spheroid.number(1), spheroid.number(2));
    let (Some(a), Some(rf)) = (a, rf) else {
        return Err(redes_err!(Crs, "SPHEROID del WKT ilegible"));
    };
    Ok(Datum::Custom {
        name,
        ellipsoid: Ellipsoid { a, inv_f: rf },
        to_wgs84,
    })
}

/// Datum names as WKT 1 and ESRI `.prj` files spell them.
fn known_datum_name(name: &str) -> Option<DatumId> {
    let n = name
        .to_ascii_lowercase()
        .replace([' ', '-'], "_")
        .trim_start_matches("d_")
        .to_string();
    Some(match n.as_str() {
        "wgs_1984" | "wgs84" | "world_geodetic_system_1984" => DatumId::Wgs84,
        "sirgas_2000" | "sistema_de_referencia_geocentrico_para_las_americas_2000" => {
            DatumId::Sirgas2000
        }
        "sirgas_1995" | "sirgas" => DatumId::Sirgas1995,
        "magna" | "magna_sirgas" | "marco_geocentrico_nacional_de_referencia" => {
            DatumId::MagnaSirgas
        }
        "provisional_south_american_datum_1956" | "provisional_s_american_1956" | "psad56" => {
            DatumId::Psad56
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// Transverse Mercator (Krüger series to n^6, as in Karney 2011 and PROJ's tmerc)

struct TransverseMercator {
    e: f64,
    scale: f64,
    alpha: [f64; 6],
    beta: [f64; 6],
    xi0: f64,
    tm: TmParams,
}

impl TransverseMercator {
    fn new(ell: Ellipsoid, tm: TmParams) -> TransverseMercator {
        let f = ell.flattening();
        let n = f / (2.0 - f);
        let (n2, n3, n4, n5, n6) = (n * n, n.powi(3), n.powi(4), n.powi(5), n.powi(6));
        let rectifying = ell.a / (1.0 + n) * (1.0 + n2 / 4.0 + n4 / 64.0 + n6 / 256.0);
        let alpha = [
            n / 2.0 - 2.0 * n2 / 3.0 + 5.0 * n3 / 16.0 + 41.0 * n4 / 180.0 - 127.0 * n5 / 288.0
                + 7891.0 * n6 / 37800.0,
            13.0 * n2 / 48.0 - 3.0 * n3 / 5.0 + 557.0 * n4 / 1440.0 + 281.0 * n5 / 630.0
                - 1_983_433.0 * n6 / 1_935_360.0,
            61.0 * n3 / 240.0 - 103.0 * n4 / 140.0
                + 15061.0 * n5 / 26880.0
                + 167_603.0 * n6 / 181_440.0,
            49561.0 * n4 / 161_280.0 - 179.0 * n5 / 168.0 + 6_601_661.0 * n6 / 7_257_600.0,
            34729.0 * n5 / 80640.0 - 3_418_889.0 * n6 / 1_995_840.0,
            212_378_941.0 * n6 / 319_334_400.0,
        ];
        let beta = [
            n / 2.0 - 2.0 * n2 / 3.0 + 37.0 * n3 / 96.0 - n4 / 360.0 - 81.0 * n5 / 512.0
                + 96199.0 * n6 / 604_800.0,
            n2 / 48.0 + n3 / 15.0 - 437.0 * n4 / 1440.0 + 46.0 * n5 / 105.0
                - 1_118_711.0 * n6 / 3_870_720.0,
            17.0 * n3 / 480.0 - 37.0 * n4 / 840.0 - 209.0 * n5 / 4480.0 + 5569.0 * n6 / 90720.0,
            4397.0 * n4 / 161_280.0 - 11.0 * n5 / 504.0 - 830_251.0 * n6 / 7_257_600.0,
            4583.0 * n5 / 161_280.0 - 108_847.0 * n6 / 3_991_680.0,
            20_648_693.0 * n6 / 638_668_800.0,
        ];
        let e = ell.e2().sqrt();
        let mut t = TransverseMercator {
            e,
            scale: tm.k0 * rectifying,
            alpha,
            beta,
            xi0: 0.0,
            tm,
        };
        let chi0 = conformal_tau(tm.lat0.to_radians().tan(), e).atan();
        t.xi0 = t.xi_eta(chi0, 0.0).0;
        t
    }

    /// Gauss-Krüger ξ, η from the conformal sphere's ξ′, η′.
    fn xi_eta(&self, xi1: f64, eta1: f64) -> (f64, f64) {
        let (mut xi, mut eta) = (xi1, eta1);
        for (j, a) in self.alpha.iter().enumerate() {
            let k = 2.0 * (j + 1) as f64;
            xi += a * (k * xi1).sin() * (k * eta1).cosh();
            eta += a * (k * xi1).cos() * (k * eta1).sinh();
        }
        (xi, eta)
    }

    fn forward(&self, lon: f64, lat: f64) -> (f64, f64) {
        let lambda = (lon - self.tm.lon0).to_radians();
        let tau1 = conformal_tau(lat.to_radians().tan(), self.e);
        let xi1 = tau1.atan2(lambda.cos());
        let eta1 = (lambda.sin() / tau1.hypot(lambda.cos())).asinh();
        let (xi, eta) = self.xi_eta(xi1, eta1);
        (
            self.tm.false_e + self.scale * eta,
            self.tm.false_n + self.scale * (xi - self.xi0),
        )
    }

    fn inverse(&self, x: f64, y: f64) -> (f64, f64) {
        let xi = (y - self.tm.false_n) / self.scale + self.xi0;
        let eta = (x - self.tm.false_e) / self.scale;
        let (mut xi1, mut eta1) = (xi, eta);
        for (j, b) in self.beta.iter().enumerate() {
            let k = 2.0 * (j + 1) as f64;
            xi1 -= b * (k * xi).sin() * (k * eta).cosh();
            eta1 -= b * (k * xi).cos() * (k * eta).sinh();
        }
        let tau1 = xi1.sin() / eta1.sinh().hypot(xi1.cos());
        let lambda = eta1.sinh().atan2(xi1.cos());
        let lat = geodetic_tau(tau1, self.e).atan();
        (self.tm.lon0 + lambda.to_degrees(), lat.to_degrees())
    }
}

/// τ′ = tan χ (conformal latitude) from τ = tan φ (Karney 2011, eq. 7).
fn conformal_tau(tau: f64, e: f64) -> f64 {
    let sigma = (e * (e * tau / tau.hypot(1.0)).atanh()).sinh();
    tau * sigma.hypot(1.0) - sigma * tau.hypot(1.0)
}

/// The inverse of [`conformal_tau`] by Newton's method (Karney 2011, eqs. 19–21).
fn geodetic_tau(tau1: f64, e: f64) -> f64 {
    let e2m = 1.0 - e * e;
    let mut tau = tau1;
    for _ in 0..8 {
        let t1 = conformal_tau(tau, e);
        let step = (tau1 - t1) / t1.hypot(1.0) * (1.0 + e2m * tau * tau) / (e2m * tau.hypot(1.0));
        tau += step;
        if step.abs() < 1e-15 * tau.abs().max(1.0) {
            break;
        }
    }
    tau
}

// ---------------------------------------------------------------------------------------------
// Geographic ↔ geocentric (EPSG method 9602)

pub fn geocentric(ell: Ellipsoid, lon: f64, lat: f64, h: f64) -> [f64; 3] {
    let (phi, lambda) = (lat.to_radians(), lon.to_radians());
    let e2 = ell.e2();
    let nu = ell.a / (1.0 - e2 * phi.sin().powi(2)).sqrt();
    [
        (nu + h) * phi.cos() * lambda.cos(),
        (nu + h) * phi.cos() * lambda.sin(),
        ((1.0 - e2) * nu + h) * phi.sin(),
    ]
}

/// Longitude, latitude (degrees) and ellipsoidal height of a geocentric point.
pub fn geographic(ell: Ellipsoid, [x, y, z]: [f64; 3]) -> (f64, f64, f64) {
    let e2 = ell.e2();
    let p = x.hypot(y);
    let mut phi = z.atan2(p * (1.0 - e2));
    let mut h = 0.0;
    for _ in 0..10 {
        let nu = ell.a / (1.0 - e2 * phi.sin().powi(2)).sqrt();
        h = p / phi.cos() - nu;
        phi = z.atan2(p * (1.0 - e2 * nu / (nu + h)));
    }
    (y.atan2(x).to_degrees(), phi.to_degrees(), h)
}

// ---------------------------------------------------------------------------------------------
// Reprojection

/// One datum step, in the geographic 2D domain: heights are not touched (the project's heights
/// keep their own vertical datum, F17-12).
#[derive(Clone, Debug)]
enum DatumStep {
    Helmert {
        from: Ellipsoid,
        to: Ellipsoid,
        helmert: Helmert,
        reverse: bool,
    },
}

/// From one CRS to another: built once, applied to every coordinate of a delivery.
#[derive(Clone, Debug)]
pub struct Reprojection {
    pub source: Crs,
    pub target: Crs,
    steps: Vec<DatumStep>,
    /// What was done, for `fuentes` and the report; empty when nothing changes.
    pub description: String,
    /// The published accuracy of the datum shift, metres; `None` when there is no shift or a
    /// step has none published (a declared `towgs84`, RD-T9).
    pub accuracy_m: Option<f64>,
}

impl Reprojection {
    /// `declared` is the transformation the delivery names (`EPSG:3990`…). It is required where
    /// EPSG publishes several (PSAD56) and refused where none is needed.
    pub fn new(
        source: &Crs,
        target: &Crs,
        declared: Option<&str>,
    ) -> Result<Reprojection, RedesError> {
        let declared = declared
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(lookup_transformation)
            .transpose()?;
        let plan = datum_plan(&source.datum, &target.datum, declared)?;
        let same_grid = source.projection == target.projection;
        let description = if plan.notes.is_empty() && same_grid {
            String::new()
        } else {
            let mut d = format!("{} → {}", source.label(), target.label());
            if !plan.notes.is_empty() {
                write_list(&mut d, &plan.notes);
            }
            d
        };
        Ok(Reprojection {
            source: source.clone(),
            target: target.clone(),
            steps: plan.steps,
            description,
            accuracy_m: plan.accuracy_m.filter(|_| !plan.unpublished_accuracy),
        })
    }

    pub fn is_identity(&self) -> bool {
        self.description.is_empty()
    }

    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        if self.is_identity() {
            return (x, y);
        }
        let (mut lon, mut lat) = self.source.to_geographic(x, y);
        for step in &self.steps {
            let DatumStep::Helmert {
                from,
                to,
                helmert,
                reverse,
            } = step;
            // At ellipsoidal height 0 (RD-T11): the heights keep their own vertical datum and
            // do not enter. At 3000 m in Ecuador that moves the point 0.013 m with EPSG:3990
            // and 0.21 m with EPSG:1206, well inside their published 5 m and 7 m.
            let shifted = helmert.apply(geocentric(*from, lon, lat, 0.0), *reverse);
            let (lo, la, _) = geographic(*to, shifted);
            (lon, lat) = (lo, la);
        }
        self.target.from_geographic(lon, lat)
    }
}

fn write_list(d: &mut String, notes: &[String]) {
    d.push_str(" con ");
    d.push_str(&notes.join(" y "));
}

pub fn lookup_transformation(text: &str) -> Result<Transformation, RedesError> {
    let list = || {
        TRANSFORMATIONS
            .iter()
            .map(|t| {
                format!(
                    "EPSG:{} {} ({}, {} m, {})",
                    t.code, t.name, t.authority, t.accuracy_m, t.area
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let code = epsg_code(text).ok_or_else(|| {
        redes_err!(
            Crs,
            "transformación ilegible «{text}»; se espera un código EPSG: {}",
            list()
        )
    })?;
    TRANSFORMATIONS
        .iter()
        .find(|t| t.code == code)
        .copied()
        .ok_or_else(|| {
            redes_err!(
                Crs,
                "la transformación EPSG:{code} no está en la tabla de Redes: {}",
                list()
            )
        })
}

struct DatumPlan {
    steps: Vec<DatumStep>,
    notes: Vec<String>,
    accuracy_m: Option<f64>,
    unpublished_accuracy: bool,
}

impl DatumPlan {
    fn add_accuracy(&mut self, metres: f64) {
        self.accuracy_m = Some(self.accuracy_m.unwrap_or(0.0) + metres);
    }

    fn null_step(&mut self, datum: DatumId, reverse: bool) {
        let Some(link) = datum.null_link().filter(|l| l.code != 0) else {
            return;
        };
        let inverse = if reverse { "inversa de " } else { "" };
        self.notes.push(format!(
            "{inverse}EPSG:{} {} (nula, exactitud {} m)",
            link.code, link.name, link.accuracy_m
        ));
        self.add_accuracy(link.accuracy_m);
    }

    fn helmert_step(&mut self, t: &Transformation, reverse: bool) {
        self.steps.push(DatumStep::Helmert {
            from: if reverse {
                t.to.ellipsoid()
            } else {
                t.from.ellipsoid()
            },
            to: if reverse {
                t.from.ellipsoid()
            } else {
                t.to.ellipsoid()
            },
            helmert: t.helmert,
            reverse,
        });
        let inverse = if reverse { "inversa de " } else { "" };
        self.notes.push(format!(
            "{inverse}EPSG:{} {} ({}, Helmert de {} parámetros, exactitud {} m)",
            t.code,
            t.name,
            t.authority,
            if t.helmert.rx == 0.0 && t.helmert.ds_ppm == 0.0 {
                3
            } else {
                7
            },
            t.accuracy_m
        ));
        self.add_accuracy(t.accuracy_m);
    }
}

/// The datum shifts from `source` to `target` through WGS 84: the null links EPSG publishes for
/// the SIRGAS family, a declared EPSG transformation for PSAD56, or the `towgs84` a custom CRS
/// declares. Anything else stops the import.
fn datum_plan(
    source: &Datum,
    target: &Datum,
    declared: Option<Transformation>,
) -> Result<DatumPlan, RedesError> {
    let mut plan = DatumPlan {
        steps: Vec::new(),
        notes: Vec::new(),
        accuracy_m: None,
        unpublished_accuracy: false,
    };
    if source == target {
        if let Some(t) = declared {
            return Err(redes_err!(
                Crs,
                "la transformación EPSG:{} sobra: la entrega y el proyecto están en el mismo datum ({})",
                t.code,
                source.name()
            ));
        }
        return Ok(plan);
    }
    let needs_declared = |d: &Datum| matches!(d, Datum::Known(DatumId::Psad56));
    if let Some(t) = declared
        && !needs_declared(source)
        && !needs_declared(target)
    {
        return Err(redes_err!(
            Crs,
            "la transformación EPSG:{} es de {} y aquí no hace falta: {} → {}",
            t.code,
            t.from.name(),
            source.name(),
            target.name()
        ));
    }
    let source_hub = to_hub(&mut plan, source, declared, false)?;
    let target_hub = hub_of(target, declared)?;
    if source_hub != target_hub {
        plan.null_step(source_hub, false);
        plan.null_step(target_hub, true);
    }
    to_hub(&mut plan, target, declared, true)?;
    Ok(plan)
}

/// The WGS 84 family datum a datum lands on.
fn hub_of(datum: &Datum, declared: Option<Transformation>) -> Result<DatumId, RedesError> {
    Ok(match datum {
        Datum::Known(DatumId::Psad56) => declared_for_psad56(declared)?.to,
        Datum::Known(d) => *d,
        Datum::Custom { .. } => DatumId::Wgs84,
    })
}

fn declared_for_psad56(declared: Option<Transformation>) -> Result<Transformation, RedesError> {
    let options = TRANSFORMATIONS
        .iter()
        .map(|t| {
            format!(
                "EPSG:{} ({}, {} m, {})",
                t.code, t.authority, t.accuracy_m, t.area
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    declared.ok_or_else(|| {
        redes_err!(Crs,
            "PSAD56 no se lleva a WGS 84/SIRGAS sin decir con qué parámetros: EPSG publica varios. Declare la transformación (`transformacion` en el archivo o --transformacion): {options}"
        )
    })
}

/// Adds the step between `datum` and its WGS 84 family datum: forward for the source, reversed
/// (from the family to the datum) for the target.
fn to_hub(
    plan: &mut DatumPlan,
    datum: &Datum,
    declared: Option<Transformation>,
    reverse: bool,
) -> Result<DatumId, RedesError> {
    match datum {
        Datum::Known(DatumId::Psad56) => {
            let t = declared_for_psad56(declared)?;
            plan.helmert_step(&t, reverse);
            Ok(t.to)
        }
        Datum::Known(d) => Ok(*d),
        Datum::Custom {
            name,
            ellipsoid,
            to_wgs84,
        } => {
            let helmert = to_wgs84.ok_or_else(|| {
                redes_err!(Crs,
                    "el datum «{name}» no dice cómo pasar a WGS 84; declare un código EPSG de la tabla o +towgs84/TOWGS84 con los parámetros publicados. Redes no supone ninguno"
                )
            })?;
            plan.steps.push(DatumStep::Helmert {
                from: if reverse {
                    Ellipsoid::WGS84
                } else {
                    *ellipsoid
                },
                to: if reverse {
                    *ellipsoid
                } else {
                    Ellipsoid::WGS84
                },
                helmert,
                reverse,
            });
            plan.unpublished_accuracy = true;
            plan.notes.push(format!(
                "{}TOWGS84 declarado en el CRS ({}, {}, {}, {}, {}, {}, {}; exactitud no publicada)",
                if reverse { "inversa del " } else { "" },
                helmert.tx,
                helmert.ty,
                helmert.tz,
                helmert.rx,
                helmert.ry,
                helmert.rz,
                helmert.ds_ppm
            ));
            Ok(DatumId::Wgs84)
        }
    }
}

/// Latitude and longitude (degrees) of a project point on the project's own datum, and that
/// datum's name, for the inspector. `None` when the project's CRS cannot be read.
pub fn latitude_longitude(project_crs: &str, e: f64, n: f64) -> Option<(f64, f64, String)> {
    let crs = Crs::parse_projected(project_crs).ok()?;
    let (lon, lat) = crs.to_geographic(e, n);
    Some((lat, lon, crs.datum.name()))
}

/// The reprojection from the project to the CRS an export asks for. A DXF must stay in metres;
/// a GeoJSON may go to degrees.
pub fn export_reprojection(
    project_crs: &str,
    asked: &str,
    transformation: Option<&str>,
    projected_only: bool,
) -> Result<Reprojection, RedesError> {
    let source = Crs::parse_projected(project_crs)?;
    let target = if projected_only {
        Crs::parse_projected(asked)?
    } else {
        Crs::parse(asked)?
    };
    Reprojection::new(&source, &target, transformation)
}

/// A copy of the project's network in another CRS, for an export: node positions, link paths and
/// zone polygons move; heights and every `Dato` stay. The terrain stays out (DXF and GeoJSON do
/// not carry it).
pub fn reproject_network(p: &crate::model::Project, r: &Reprojection) -> crate::model::Project {
    let mut out = p.clone();
    let xy = |x: f64, y: f64| r.apply(x, y);
    for n in &mut out.nodes {
        let (x, y) = xy(n.pos.x, n.pos.y);
        n.pos = crate::geom::P2::new(x, y);
    }
    for l in &mut out.links {
        for q in &mut l.path {
            (q.x, q.y) = xy(q.x, q.y);
        }
    }
    for v in out.zonas.iter_mut().flat_map(|z| z.polygon.iter_mut()) {
        let (x, y) = xy(v[0], v[1]);
        *v = [x, y];
    }
    let (ox, oy) = xy(p.origin.x, p.origin.y);
    out.origin = crate::geom::P2::new(ox, oy);
    out.terrain = None;
    out.crs = r.target.id.clone();
    out
}

#[cfg(test)]
mod tests;
