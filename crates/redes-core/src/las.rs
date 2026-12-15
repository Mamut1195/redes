//! ASPRS LAS point clouds as terrain (F21-06d): versions 1.2 to 1.4, point formats 0 to 10.
//!
//! The cloud comes classified by whoever produced it: Redes keeps the points of the classes asked
//! for (2, ground, by default) and never classifies one (D18). Only the ASPRS standard is read:
//! LAZ is decompressed outside, following the skill (references/topografia.md), because no LAZ
//! decoder is in the workspace (D21). Thinning is never silent: only with `--paso`, and the
//! envelope and `fuentes` say so.

use crate::error::RedesError;
use crate::redes_err;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;

use crate::crs::Crs;
use crate::ingest::SourceCrs;
use crate::sources::Fuentes;
use crate::survey_points::SurveyPoints;
use crate::terrain::{PointClass, SurveyPoint, VerticalDatum};

pub const GROUND_CLASS: u8 = 2;

/// What the command line asks of a LAS cloud and the point of each `--paso` cell that stays: in
/// `base`, since `importar_topografia` carries them (F15-14d).
pub use crate::base::{LasOptions, ThinningRule};

impl LasOptions {
    fn classes(&self) -> Vec<u8> {
        let mut classes = self.classes.clone().unwrap_or_else(|| vec![GROUND_CLASS]);
        classes.sort_unstable();
        classes.dedup();
        classes
    }
}

/// `true` for a `.las`/`.laz` file or one that starts with the LAS signature.
pub fn is_las(fuentes: &dyn Fuentes, path: &Path) -> bool {
    let by_extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| e == "las" || e == "laz");
    by_extension || starts_with_signature(fuentes, path)
}

fn starts_with_signature(fuentes: &dyn Fuentes, path: &Path) -> bool {
    let mut head = [0u8; 4];
    fuentes
        .abrir(path)
        .is_ok_and(|mut f| f.read_exact(&mut head).is_ok() && &head == b"LASF")
}

/// The points kept from a cloud, in file order, ready to be a survey's points.
#[derive(Debug)]
pub struct LasCloud {
    pub points: SurveyPoints,
    /// The CRS the import uses: the file's, or `--crs` when the file has none or the same one.
    pub crs: String,
    /// `--crs`, unless the file declared the same CRS (then it is the file's).
    pub given: SourceCrs,
    pub vertical_datum: VerticalDatum,
    /// The coordinate epoch of a WKT 2 `COORDINATEMETADATA[…,EPOCH[…]]` (RD-T10b); `None` when
    /// the file does not say it.
    pub epoch: Option<f64>,
    pub source: String,
    pub report: LasReport,
    pub warnings: Vec<String>,
}

/// What the envelope says of the cloud (`topografia.las`).
#[derive(Clone, Debug, Default, Serialize)]
pub struct LasReport {
    pub version: String,
    pub formato_puntos: u8,
    pub software: String,
    pub puntos_archivo: u64,
    pub por_clase: Vec<ClassCount>,
    pub clases_pedidas: Vec<u8>,
    /// Points flagged «withheld»: the standard says they are deleted, so none is kept.
    pub retenidos: u64,
    /// Points flagged «overlap» (LAS 1.4, formats 6 to 10), of any class: they are valid
    /// returns of a flight line that overlaps another, and stay unless `--sin-solape`.
    pub solape: u64,
    /// Overlap points of the asked classes left out by `--sin-solape`.
    pub solape_excluidos: u64,
    pub conservados: usize,
    pub descartados: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aligerado: Option<Thinning>,
    /// Extent of the kept points, in the file's CRS: `[min, max]`.
    pub limites: Extent,
    pub crs_origen: String,
    pub datum_vertical_origen: String,
}

impl LasReport {
    /// What the overlap flag did, for the import's line: nothing when no point carries it.
    fn overlap_note(&self) -> String {
        match (self.solape, self.solape_excluidos) {
            (0, _) => String::new(),
            (all, 0) => format!("; {all} con la bandera de solape, que se conservan"),
            (all, out) => format!(
                "; {all} con la bandera de solape, {out} de las clases pedidas fuera (--sin-solape)"
            ),
        }
    }

    /// The line `fuentes[].aligerado` keeps: the thinning and the overlap points left out, the
    /// two ways a cloud loses points on request. Never silent.
    pub fn source_note(&self) -> Option<String> {
        let notes: Vec<String> = self
            .aligerado
            .as_ref()
            .map(Thinning::source_note)
            .into_iter()
            .chain((self.solape_excluidos > 0).then(|| {
                format!(
                    "--sin-solape: {} puntos de solape de las clases pedidas fuera",
                    self.solape_excluidos
                )
            }))
            .collect();
        (!notes.is_empty()).then(|| notes.join("; "))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ClassCount {
    pub clase: u8,
    pub nombre: &'static str,
    pub puntos: u64,
    pub conservada: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Thinning {
    pub paso_m: f64,
    pub regla: &'static str,
    pub antes: u64,
    pub despues: usize,
}

impl Thinning {
    /// The line `fuentes[].aligerado` keeps.
    pub fn source_note(&self) -> String {
        format!(
            "--paso {} m: {} de {} puntos de las clases pedidas ({})",
            self.paso_m, self.despues, self.antes, self.regla
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Extent {
    pub e: [f64; 2],
    pub n: [f64; 2],
    pub z: [f64; 2],
}

/// ASPRS standard class names (LAS 1.4 R15, table 17); 1.2 and 1.3 share 0 to 12.
pub fn class_name(class: u8) -> &'static str {
    match class {
        0 => "nunca clasificado",
        1 => "sin clasificar",
        2 => "suelo",
        3 => "vegetación baja",
        4 => "vegetación media",
        5 => "vegetación alta",
        6 => "edificación",
        7 => "punto bajo (ruido)",
        8 => "reservado (punto clave en LAS 1.2)",
        9 => "agua",
        10 => "ferrocarril",
        11 => "superficie de vía",
        12 => "reservado (solape en LAS 1.2)",
        13 => "protector de cable",
        14 => "conductor de cable",
        15 => "torre de transmisión",
        16 => "conector de cable",
        17 => "tablero de puente",
        18 => "ruido alto",
        19..=63 => "reservado",
        _ => "definida por el usuario",
    }
}

fn fmt_error(why: impl std::fmt::Display) -> RedesError {
    redes_err!(LasFormat, "{why}")
}

/// Bytes of a point record of each format, without extra bytes (LAS 1.4 R15, §2.6).
const RECORD_LEN: [u16; 11] = [20, 28, 26, 34, 57, 63, 30, 36, 38, 59, 67];
const HEADER_LEN_12: usize = 227;
const VLR_HEADER_LEN: usize = 54;
const EVLR_HEADER_LEN: usize = 60;
const PROJECTION_USER: &str = "LASF_Projection";
const WKT_RECORD: u16 = 2112;
const GEOKEY_RECORD: u16 = 34735;
const LASZIP_USER: &str = "laszip encoded";
const WKT_BIT: u16 = 1 << 4;
const CHUNK_POINTS: usize = 65_536;

#[derive(Clone, Debug)]
struct Header {
    version: (u8, u8),
    header_size: u16,
    offset_to_points: u32,
    vlr_count: u32,
    format: u8,
    record_len: u16,
    count: u64,
    scale: [f64; 3],
    offset: [f64; 3],
    software: String,
    global_encoding: u16,
    evlr_start: u64,
    evlr_count: u32,
}

/// The `N` bytes at `at`; every caller reads inside a buffer of fixed, already-checked length.
fn bytes_at<const N: usize>(b: &[u8], at: usize) -> [u8; N] {
    std::array::from_fn(|i| b[at + i])
}
fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes_at(b, at))
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes_at(b, at))
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes_at(b, at))
}
fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(bytes_at(b, at))
}
fn f64_at(b: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(bytes_at(b, at))
}
fn text_at(b: &[u8], at: usize, len: usize) -> String {
    let raw = &b[at..at + len];
    let end = raw.iter().position(|&c| c == 0).unwrap_or(len);
    String::from_utf8_lossy(&raw[..end]).trim().to_string()
}

fn read_header(file: &mut impl Read, file_len: u64) -> Result<Header, RedesError> {
    let mut b = vec![0u8; HEADER_LEN_12];
    file.read_exact(&mut b)
        .map_err(|_| fmt_error("el archivo es más corto que una cabecera LAS"))?;
    if &b[0..4] != b"LASF" {
        return Err(fmt_error(
            "no empieza por «LASF»: no es una nube LAS (ASPRS)",
        ));
    }
    let version = (b[24], b[25]);
    if version.0 != 1 || !(2..=4).contains(&version.1) {
        return Err(fmt_error(format!(
            "versión LAS {}.{}; Redes lee las versiones 1.2, 1.3 y 1.4 del estándar ASPRS: conviértala con PDAL o LAStools (references/topografia.md)",
            version.0, version.1
        )));
    }
    let header_size = u16_at(&b, 94);
    if usize::from(header_size) < HEADER_LEN_12 {
        return Err(fmt_error(format!(
            "la cabecera dice medir {header_size} bytes y la de LAS 1.2 ya mide {HEADER_LEN_12}"
        )));
    }
    let extra = usize::from(header_size) - HEADER_LEN_12;
    let mut rest = vec![0u8; extra];
    file.read_exact(&mut rest)
        .map_err(|_| fmt_error("cabecera cortada"))?;
    b.extend_from_slice(&rest);
    let raw_format = b[104];
    let mut header = Header {
        version,
        header_size,
        offset_to_points: u32_at(&b, 96),
        vlr_count: u32_at(&b, 100),
        format: raw_format,
        record_len: u16_at(&b, 105),
        count: u64::from(u32_at(&b, 107)),
        scale: [f64_at(&b, 131), f64_at(&b, 139), f64_at(&b, 147)],
        offset: [f64_at(&b, 155), f64_at(&b, 163), f64_at(&b, 171)],
        software: text_at(&b, 58, 32),
        global_encoding: u16_at(&b, 6),
        evlr_start: 0,
        evlr_count: 0,
    };
    if version.1 >= 4 {
        if b.len() < 375 {
            return Err(fmt_error(format!(
                "una cabecera LAS 1.4 mide 375 bytes y esta {}",
                b.len()
            )));
        }
        header.evlr_start = u64_at(&b, 235);
        header.evlr_count = u32_at(&b, 243);
        let count = u64_at(&b, 247);
        if count > 0 {
            header.count = count;
        }
    }
    check_header(&header, file_len)?;
    Ok(header)
}

fn check_header(h: &Header, file_len: u64) -> Result<(), RedesError> {
    if h.format & 0xC0 != 0 {
        return Err(laz_error());
    }
    let max_format = match h.version.1 {
        2 => 3,
        3 => 5,
        _ => 10,
    };
    if h.format > max_format {
        return Err(fmt_error(format!(
            "formato de punto {} en LAS 1.{}; el estándar admite del 0 al {max_format} en esa versión",
            h.format, h.version.1
        )));
    }
    let minimum = RECORD_LEN[usize::from(h.format)];
    if h.record_len < minimum {
        return Err(fmt_error(format!(
            "registros de {} bytes y el formato {} necesita al menos {minimum}",
            h.record_len, h.format
        )));
    }
    if let Some(bad) = h.scale.iter().find(|s| !(s.is_finite() && **s != 0.0)) {
        return Err(fmt_error(format!(
            "factor de escala {bad}; debe ser finito y no nulo"
        )));
    }
    if h.offset.iter().any(|o| !o.is_finite()) {
        return Err(fmt_error("desplazamiento (offset) no finito"));
    }
    // The count comes from the file: a product past 64 bits is a cut file too (audit SEG-03).
    let needed = h
        .count
        .checked_mul(u64::from(h.record_len))
        .and_then(|records| records.checked_add(u64::from(h.offset_to_points)));
    if needed.is_none_or(|needed| needed > file_len) {
        let bytes = needed.map_or_else(|| "más de 2^64".to_string(), |n| n.to_string());
        return Err(fmt_error(format!(
            "la cabecera anuncia {} puntos desde el byte {} ({bytes} bytes) y el archivo mide {file_len}: está cortado",
            h.count, h.offset_to_points
        )));
    }
    Ok(())
}

fn laz_error() -> RedesError {
    redes_err!(
        LasCompressed,
        "nube LAZ (comprimida): Redes lee LAS sin comprimir; descomprímala fuera (`pdal translate nube.laz nube.las` o `laszip -i nube.laz -o nube.las`, references/topografia.md) e importe el .las"
    )
}

/// What the variable-length records say: CRS and vertical datum, and whether it is LAZ.
#[derive(Default)]
struct Records {
    wkt: Option<String>,
    geokeys: Option<Vec<u16>>,
    laszip: bool,
}

impl Records {
    fn take(&mut self, user: &str, record: u16, data: Vec<u8>) {
        if user == LASZIP_USER {
            self.laszip = true;
        }
        if user != PROJECTION_USER {
            return;
        }
        match record {
            WKT_RECORD => {
                let end = data.iter().position(|&c| c == 0).unwrap_or(data.len());
                let text = String::from_utf8_lossy(&data[..end]).trim().to_string();
                if !text.is_empty() {
                    self.wkt = Some(text);
                }
            }
            GEOKEY_RECORD => {
                self.geokeys = Some(data.chunks_exact(2).map(|c| u16_at(c, 0)).collect());
            }
            _ => {}
        }
    }
}

fn read_records(file: &mut (impl Read + Seek), h: &Header) -> Result<Records, RedesError> {
    let mut records = Records::default();
    file.seek(SeekFrom::Start(u64::from(h.header_size)))
        .map_err(fmt_error)?;
    let mut at = u64::from(h.header_size);
    for k in 0..h.vlr_count {
        let mut head = [0u8; VLR_HEADER_LEN];
        let len_ok = at + VLR_HEADER_LEN as u64 <= u64::from(h.offset_to_points);
        if !len_ok || file.read_exact(&mut head).is_err() {
            return Err(fmt_error(format!(
                "el registro variable {} de {} se sale de la cabecera",
                k + 1,
                h.vlr_count
            )));
        }
        let len = usize::from(u16_at(&head, 20));
        at += (VLR_HEADER_LEN + len) as u64;
        if at > u64::from(h.offset_to_points) {
            return Err(fmt_error(format!(
                "el registro variable {} de {} se sale de la cabecera",
                k + 1,
                h.vlr_count
            )));
        }
        let mut data = vec![0u8; len];
        file.read_exact(&mut data).map_err(fmt_error)?;
        records.take(&text_at(&head, 2, 16), u16_at(&head, 18), data);
    }
    if h.evlr_count > 0 && h.evlr_start > 0 {
        file.seek(SeekFrom::Start(h.evlr_start))
            .map_err(fmt_error)?;
        for _ in 0..h.evlr_count {
            let mut head = [0u8; EVLR_HEADER_LEN];
            if file.read_exact(&mut head).is_err() {
                return Err(fmt_error("registro variable extendido cortado"));
            }
            let len = u64_at(&head, 20);
            let (user, record) = (text_at(&head, 2, 16), u16_at(&head, 18));
            let wanted =
                user == PROJECTION_USER && (record == WKT_RECORD || record == GEOKEY_RECORD);
            if wanted && len <= 1 << 20 {
                let mut data = vec![0u8; len as usize];
                file.read_exact(&mut data).map_err(fmt_error)?;
                records.take(&user, record, data);
            } else {
                file.seek(SeekFrom::Current(len as i64))
                    .map_err(fmt_error)?;
            }
        }
    }
    Ok(records)
}

const MODEL_TYPE_KEY: u16 = 1024;
const GEOGRAPHIC_CS_KEY: u16 = 2048;
const PROJECTED_CS_KEY: u16 = 3072;
const VERTICAL_CS_KEY: u16 = 4096;
const USER_DEFINED: u16 = 32767;
const EPSG_EGM2008_HEIGHT: u32 = 3855;
const EPSG_EGM96_HEIGHT: u32 = 5773;

/// The value of a GeoTIFF key stored in the directory itself (`TIFFTagLocation` 0).
fn geokey(keys: &[u16], id: u16) -> Option<u16> {
    keys.get(4..)?
        .chunks_exact(4)
        .find(|k| k[0] == id && k[1] == 0)
        .map(|k| k[3])
        .filter(|&v| v != 0 && v != USER_DEFINED)
}

/// The CRS and vertical datum code a file declares, and where it says so.
#[derive(Debug, Default, PartialEq)]
struct Declared {
    crs: Option<String>,
    vertical_code: Option<u32>,
    epoch: Option<f64>,
    origin: &'static str,
}

fn declared(h: &Header, r: &Records) -> Declared {
    let wkt_first = h.global_encoding & WKT_BIT != 0 || h.format >= 6;
    let from_wkt = || {
        r.wkt.as_deref().map(|w| {
            let (crs, epoch) = split_coordinate_metadata(w);
            let (horizontal, vertical) = split_compound(crs);
            Declared {
                crs: horizontal,
                vertical_code: vertical,
                epoch,
                origin: "archivo (WKT)",
            }
        })
    };
    let from_keys = || {
        r.geokeys.as_deref().map(|k| {
            let projected = geokey(k, PROJECTED_CS_KEY);
            let geographic = (geokey(k, MODEL_TYPE_KEY) == Some(2))
                .then(|| geokey(k, GEOGRAPHIC_CS_KEY))
                .flatten();
            Declared {
                crs: projected.or(geographic).map(|c| format!("EPSG:{c}")),
                vertical_code: geokey(k, VERTICAL_CS_KEY).map(u32::from),
                epoch: None,
                origin: "archivo (claves GeoTIFF)",
            }
        })
    };
    let found = if wkt_first {
        from_wkt().or_else(from_keys)
    } else {
        from_keys().or_else(from_wkt)
    };
    found.unwrap_or_default()
}

const COORDINATE_METADATA: &str = "COORDINATEMETADATA";

/// A WKT 2 `COORDINATEMETADATA[<crs>,EPOCH[<year>]]` (ISO 19162:2019), split into the CRS it
/// wraps and its coordinate epoch; any other WKT is the CRS as it is, without an epoch. The
/// `FRAMEEPOCH` of a dynamic datum is the frame's reference epoch, not the coordinates', and is
/// not read (RD-T10b).
fn split_coordinate_metadata(wkt: &str) -> (&str, Option<f64>) {
    let trimmed = wkt.trim();
    let upper = trimmed.to_ascii_uppercase();
    if keyword_positions(&upper, COORDINATE_METADATA).first() != Some(&0) {
        return (trimmed, None);
    }
    let Some(body) = bracketed(trimmed, 0) else {
        return (trimmed, None);
    };
    let inner_start = COORDINATE_METADATA.len() + 1;
    let inner = body[inner_start..body.len() - 1].trim_start();
    let crs = bracketed(inner, 0).unwrap_or(inner);
    let rest = &inner[crs.len()..];
    let epoch = keyword_positions(&rest.to_ascii_uppercase(), "EPOCH")
        .first()
        .and_then(|&at| bracketed(rest, at))
        .and_then(|node| node.get(node.find('[')? + 1..node.len() - 1))
        .and_then(|value| value.trim().parse::<f64>().ok());
    (crs, epoch)
}

const COMPOUND_KEYWORDS: [&str; 2] = ["COMPD_CS", "COMPOUNDCRS"];
const HORIZONTAL_KEYWORDS: [&str; 8] = [
    "PROJCS",
    "GEOGCS",
    "PROJCRS",
    "PROJECTEDCRS",
    "GEOGCRS",
    "GEOGRAPHICCRS",
    "GEODCRS",
    "GEODETICCRS",
];
const VERTICAL_KEYWORDS: [&str; 3] = ["VERT_CS", "VERTCRS", "VERTICALCRS"];

/// A compound WKT, `COMPD_CS` (WKT 1) or `COMPOUNDCRS` (WKT 2, RD-T12), split into its horizontal
/// CRS and the EPSG code of its vertical CRS; any other WKT is horizontal as it is.
fn split_compound(wkt: &str) -> (Option<String>, Option<u32>) {
    let trimmed = wkt.trim();
    let upper = trimmed.to_ascii_uppercase();
    if !COMPOUND_KEYWORDS.iter().any(|k| upper.starts_with(k)) {
        return (Some(trimmed.to_string()), None);
    }
    let first_of = |keywords: &[&str]| {
        keywords
            .iter()
            .filter_map(|k| keyword_positions(&upper, k).first().copied())
            .min()
    };
    let horizontal = first_of(&HORIZONTAL_KEYWORDS)
        .and_then(|start| bracketed(trimmed, start))
        .map(str::to_string);
    let vertical = first_of(&VERTICAL_KEYWORDS)
        .and_then(|start| bracketed(trimmed, start))
        .and_then(last_epsg_id);
    (horizontal, vertical)
}

/// Where the WKT keyword `keyword[` starts as a whole word: `GEOGCRS` inside `BASEGEOGCRS`, or
/// `ID` inside `GRID`, is not it.
fn keyword_positions(upper: &str, keyword: &str) -> Vec<usize> {
    let pattern = format!("{keyword}[");
    upper
        .match_indices(&pattern)
        .map(|(i, _)| i)
        .filter(|&i| {
            !upper[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .collect()
}

/// The keyword at `start` with its bracketed body, brackets balanced.
fn bracketed(text: &str, start: usize) -> Option<&str> {
    let open = start + text[start..].find('[')?;
    let mut depth = 0usize;
    for (i, c) in text[open..].char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[start..=open + i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The code of the last EPSG identifier of a WKT node, `AUTHORITY["EPSG","…"]` (WKT 1) or
/// `ID["EPSG",…]` (WKT 2, the code unquoted): its own, after its children's.
fn last_epsg_id(node: &str) -> Option<u32> {
    let upper = node.to_ascii_uppercase();
    let at = ["AUTHORITY", "ID"]
        .iter()
        .filter_map(|k| keyword_positions(&upper, k).last().copied())
        .max()?;
    let body = bracketed(node, at)?;
    let inner = body.get(body.find('[')? + 1..body.len() - 1)?;
    let mut fields = inner.split(',').map(|f| f.trim().trim_matches('"'));
    match (fields.next(), fields.next()) {
        (Some(authority), Some(code)) if authority.eq_ignore_ascii_case("EPSG") => {
            code.parse().ok()
        }
        _ => None,
    }
}

fn vertical_datum_of(code: u32) -> Option<VerticalDatum> {
    match code {
        EPSG_EGM2008_HEIGHT => Some(VerticalDatum::Egm2008),
        EPSG_EGM96_HEIGHT => Some(VerticalDatum::Egm96),
        _ => None,
    }
}

/// The file's CRS against `--crs`: one of them, or both if they are the same system. Both and
/// different is an error, not a choice (as for every delivery, D25).
fn resolve_crs(
    declared: &Declared,
    given: &SourceCrs,
    warnings: &mut Vec<String>,
) -> Result<(String, SourceCrs, String), RedesError> {
    let given_crs = given
        .crs
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (&declared.crs, given_crs) {
        (Some(file), None) => Ok((file.clone(), given.clone(), declared.origin.to_string())),
        (None, _) => Ok((String::new(), given.clone(), "--crs".into())),
        (Some(file), Some(asked)) => {
            let asked_crs = Crs::parse(asked)?;
            let Ok(file_crs) = Crs::parse(file) else {
                warnings.push(format!(
                    "el CRS que declara la nube ({}) no se pudo interpretar; se usa el de --crs ({asked})",
                    declared.origin
                ));
                return Ok((String::new(), given.clone(), "--crs".into()));
            };
            if file_crs.datum == asked_crs.datum && file_crs.projection == asked_crs.projection {
                let without = SourceCrs {
                    crs: None,
                    ..given.clone()
                };
                return Ok((
                    file.clone(),
                    without,
                    format!("{} = --crs", declared.origin),
                ));
            }
            Err(redes_err!(
                Crs,
                "la nube LAS declara {} ({}) y la orden pide {asked}; quite --crs o corrija el archivo",
                file_crs.id,
                declared.origin
            ))
        }
    }
}

/// The vertical datum: the file's (EGM2008 or EGM96 by EPSG code) or `--datum-vertical`; both and
/// different is `E_DATUM`. Neither: undeclared, and the import warns as for any survey.
fn resolve_vertical(
    declared: &Declared,
    asked: Option<VerticalDatum>,
    warnings: &mut Vec<String>,
) -> Result<(VerticalDatum, String), RedesError> {
    let from_file = declared.vertical_code.and_then(vertical_datum_of);
    if let (Some(code), None) = (declared.vertical_code, from_file) {
        warnings.push(format!(
            "la nube declara el datum vertical EPSG:{code}, que Redes no nombra (egm2008 es 3855, egm96 es 5773); dígalo con --datum-vertical"
        ));
    }
    match (from_file, asked) {
        (Some(f), Some(a)) if f != a => Err(redes_err!(
            Datum,
            "la nube LAS declara cotas en {} y la orden pide {}; quite --datum-vertical o corrija el archivo",
            f.label(),
            a.label()
        )),
        (Some(f), _) => Ok((
            f,
            format!(
                "{} EPSG:{}",
                declared.origin,
                declared.vertical_code.unwrap_or(0)
            ),
        )),
        (None, Some(a)) => Ok((a, "--datum-vertical".into())),
        (None, None) => Ok((VerticalDatum::Undeclared, "no declarado".into())),
    }
}

/// One decoded record.
#[derive(Clone, Copy)]
struct Record {
    e: f64,
    n: f64,
    z: f64,
    class: u8,
    withheld: bool,
    overlap: bool,
}

/// Classification flags of formats 6 to 10 (LAS 1.4 R15, table 15): bit 2 withheld, bit 3
/// overlap. Formats 0 to 5 have no overlap flag (LAS 1.2 used class 12 for it).
const WITHHELD_FLAG: u8 = 0x04;
const OVERLAP_FLAG: u8 = 0x08;

fn decode(raw: &[u8], h: &Header) -> Record {
    let (class, withheld, overlap) = if h.format >= 6 {
        (
            raw[16],
            raw[15] & WITHHELD_FLAG != 0,
            raw[15] & OVERLAP_FLAG != 0,
        )
    } else {
        (raw[15] & 0x1F, raw[15] & 0x80 != 0, false)
    };
    Record {
        e: f64::from(i32_at(raw, 0)) * h.scale[0] + h.offset[0],
        n: f64::from(i32_at(raw, 4)) * h.scale[1] + h.offset[1],
        z: f64::from(i32_at(raw, 8)) * h.scale[2] + h.offset[2],
        class,
        withheld,
        overlap,
    }
}

/// Calls `each` with every record in file order, read in chunks: a cloud is never held whole.
fn for_each_record(
    file: &mut (impl Read + Seek),
    h: &Header,
    mut each: impl FnMut(u64, Record),
) -> Result<(), RedesError> {
    file.seek(SeekFrom::Start(u64::from(h.offset_to_points)))
        .map_err(fmt_error)?;
    let len = usize::from(h.record_len);
    let mut buffer = vec![0u8; CHUNK_POINTS * len];
    let mut index = 0u64;
    while index < h.count {
        let n = (h.count - index).min(CHUNK_POINTS as u64) as usize;
        let chunk = &mut buffer[..n * len];
        file.read_exact(chunk).map_err(fmt_error)?;
        for raw in chunk.chunks_exact(len) {
            each(index, decode(raw, h));
            index += 1;
        }
    }
    Ok(())
}

/// The point each cell keeps so far, by its file index (`--paso`).
struct OnePerCell {
    step: f64,
    rule: ThinningRule,
    cells: HashMap<(i64, i64), (u64, Record)>,
}

impl OnePerCell {
    fn offer(&mut self, index: u64, r: Record) {
        let (cx, cy) = ((r.e / self.step).floor(), (r.n / self.step).floor());
        let centre = ((cx + 0.5) * self.step, (cy + 0.5) * self.step);
        let rule = self.rule;
        let beats = move |new: &Record, kept: &Record| match rule {
            ThinningRule::Lowest => new.z < kept.z,
            ThinningRule::NearestCentre => {
                let d2 = |q: &Record| (q.e - centre.0).powi(2) + (q.n - centre.1).powi(2);
                d2(new) < d2(kept)
            }
        };
        self.cells
            .entry((cx as i64, cy as i64))
            .and_modify(|kept| {
                if beats(&r, &kept.1) {
                    *kept = (index, r);
                }
            })
            .or_insert((index, r));
    }

    fn in_file_order(self) -> Vec<(u64, Record)> {
        let mut kept: Vec<(u64, Record)> = self.cells.into_values().collect();
        kept.sort_unstable_by_key(|(i, _)| *i);
        kept
    }
}

/// Reads a LAS cloud and keeps the points of the classes asked for: each one becomes a `terreno`
/// survey point numbered by its record in the file (1, 2, …), described by its class.
pub fn read_cloud(
    fuentes: &dyn Fuentes,
    path: &Path,
    options: &LasOptions,
    given: &SourceCrs,
) -> Result<LasCloud, RedesError> {
    check_options(options)?;
    let mut file = fuentes.abrir(path)?;
    let file_len = file
        .seek(SeekFrom::End(0))
        .and_then(|len| file.seek(SeekFrom::Start(0)).map(|_| len))
        .map_err(|e| RedesError::io(&e))?;
    let named_laz = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("laz"));
    read_cloud_from(&mut file, file_len, named_laz, options, given)
}

/// [`read_cloud`] of a cloud already open: `source` holds its `len` bytes from the start, and
/// `named_laz` says the delivery was called `.laz` (F15-08: the reader opens no file).
pub fn read_cloud_from(
    source: &mut (impl Read + Seek),
    len: u64,
    named_laz: bool,
    options: &LasOptions,
    given: &SourceCrs,
) -> Result<LasCloud, RedesError> {
    check_options(options)?;
    let mut head = [0u8; 4];
    source.read_exact(&mut head).ok();
    if &head != b"LASF" {
        return Err(if named_laz {
            laz_error()
        } else {
            fmt_error("no empieza por «LASF»: no es una nube LAS (ASPRS)")
        });
    }
    read_cloud_body(source, len, options, given)
}

fn check_options(options: &LasOptions) -> Result<(), RedesError> {
    if let Some(step) = options.step_m
        && !(step.is_finite() && step > 0.0)
    {
        return Err(redes_err!(
            ArgInvalid,
            "--paso {step}; debe ser un lado de celda en metros mayor que 0"
        ));
    }
    if options.thinning_rule == ThinningRule::Lowest && options.step_m.is_none() {
        return Err(redes_err!(
            ArgInvalid,
            "--paso-mas-bajo elige el punto de cada celda de --paso; sin --paso no se aligera"
        ));
    }
    Ok(())
}

fn read_cloud_body(
    mut file: &mut (impl Read + Seek),
    file_len: u64,
    options: &LasOptions,
    given: &SourceCrs,
) -> Result<LasCloud, RedesError> {
    file.seek(SeekFrom::Start(0)).map_err(fmt_error)?;
    let header = read_header(&mut file, file_len)?;
    let records = read_records(&mut file, &header)?;
    if records.laszip {
        return Err(laz_error());
    }
    let mut warnings = Vec::new();
    let declared = declared(&header, &records);
    let (crs, given, crs_origin) = resolve_crs(&declared, given, &mut warnings)?;
    let (vertical_datum, vertical_origin) =
        resolve_vertical(&declared, options.vertical_datum, &mut warnings)?;
    refuse_step_in_degrees(options, &crs, &given)?;

    let classes = options.classes();
    let selection = select_records(&mut file, &header, options, &classes)?;
    let names: Vec<String> = classes
        .iter()
        .map(|c| format!("{c} ({})", class_name(*c)))
        .collect();
    if selection.kept.is_empty() {
        return Err(no_points_of_classes(&names, &header, &selection));
    }
    let (points, extent) = survey_points(&selection.kept);
    let version = format!("{}.{}", header.version.0, header.version.1);
    let source = if header.software.is_empty() {
        format!("LAS {version}")
    } else {
        format!("LAS {version} ({})", header.software)
    };
    let kept_count = points.len();
    let Selection {
        by_class,
        wanted,
        withheld,
        overlap,
        overlap_left_out,
        thinned,
        kept,
    } = selection;
    drop(kept);
    let report = LasReport {
        version,
        formato_puntos: header.format,
        software: header.software.clone(),
        puntos_archivo: header.count,
        por_clase: (0..=255u8)
            .filter(|&c| by_class[usize::from(c)] > 0)
            .map(|c| ClassCount {
                clase: c,
                nombre: class_name(c),
                puntos: by_class[usize::from(c)],
                conservada: wanted[usize::from(c)],
            })
            .collect(),
        clases_pedidas: classes,
        retenidos: withheld,
        solape: overlap,
        solape_excluidos: overlap_left_out,
        conservados: kept_count,
        descartados: header.count - kept_count as u64,
        aligerado: thinned,
        limites: extent,
        crs_origen: crs_origin,
        datum_vertical_origen: vertical_origin,
    };
    warnings.push(format!(
        "nube LAS: {kept_count} de {} puntos entran como terreno (clase {}){}{}",
        header.count,
        names.join(", "),
        report
            .aligerado
            .as_ref()
            .map(|t| format!(", aligerados con --paso {} m", t.paso_m))
            .unwrap_or_default(),
        report.overlap_note()
    ));
    Ok(LasCloud {
        points,
        crs,
        given,
        vertical_datum,
        epoch: declared.epoch,
        source,
        report,
        warnings,
    })
}

/// `--paso` is a side in metres: a cloud in degrees cannot be thinned with it.
fn refuse_step_in_degrees(
    options: &LasOptions,
    crs: &str,
    given: &SourceCrs,
) -> Result<(), RedesError> {
    if options.step_m.is_none() {
        return Ok(());
    }
    let in_degrees = [crs, given.crs.as_deref().unwrap_or("")]
        .iter()
        .filter(|c| !c.is_empty())
        .filter_map(|c| Crs::parse(c).ok())
        .any(|c| c.is_geographic());
    if in_degrees {
        return Err(redes_err!(
            ArgInvalid,
            "--paso es un lado en metros y la nube viene en grados; reproyéctela en origen o importe sin --paso"
        ));
    }
    Ok(())
}

/// The records of the asked classes, thinned with `--paso`, and the counts of the whole file.
struct Selection {
    by_class: [u64; 256],
    wanted: [bool; 256],
    withheld: u64,
    overlap: u64,
    overlap_left_out: u64,
    kept: Vec<(u64, Record)>,
    thinned: Option<Thinning>,
}

fn select_records(
    mut file: &mut (impl Read + Seek),
    header: &Header,
    options: &LasOptions,
    classes: &[u8],
) -> Result<Selection, RedesError> {
    let mut wanted = [false; 256];
    for &c in classes {
        wanted[usize::from(c)] = true;
    }
    let mut by_class = [0u64; 256];
    let mut withheld = 0u64;
    let mut overlap = 0u64;
    let mut overlap_left_out = 0u64;
    let mut of_classes = 0u64;
    let mut kept: Vec<(u64, Record)> = Vec::new();
    let mut thinning = options.step_m.map(|step| OnePerCell {
        step,
        rule: options.thinning_rule,
        cells: HashMap::new(),
    });
    for_each_record(&mut file, header, |index, r| {
        by_class[usize::from(r.class)] += 1;
        if r.withheld {
            withheld += 1;
            return;
        }
        if r.overlap {
            overlap += 1;
        }
        if !wanted[usize::from(r.class)] {
            return;
        }
        if r.overlap && options.exclude_overlap {
            overlap_left_out += 1;
            return;
        }
        of_classes += 1;
        match &mut thinning {
            Some(cells) => cells.offer(index, r),
            None => kept.push((index, r)),
        }
    })?;
    let thinned = thinning.map(|cells| {
        kept = cells.in_file_order();
        Thinning {
            paso_m: options.step_m.unwrap_or_default(),
            regla: options.thinning_rule.describe(),
            antes: of_classes,
            despues: kept.len(),
        }
    });
    Ok(Selection {
        by_class,
        wanted,
        withheld,
        overlap,
        overlap_left_out,
        kept,
        thinned,
    })
}

/// Redes does not classify the cloud: without points of the asked classes it says which the
/// file has.
fn no_points_of_classes(names: &[String], header: &Header, selection: &Selection) -> RedesError {
    let by_class = &selection.by_class;
    let present: Vec<String> = (0..=255u8)
        .filter(|&c| by_class[usize::from(c)] > 0)
        .map(|c| format!("{c} ({}): {}", class_name(c), by_class[usize::from(c)]))
        .collect();
    redes_err!(
        LasNoClasses,
        "ningún punto de la clase {} entre los {} del archivo (retenidos {}); el archivo trae {}. Redes no clasifica la nube: clasifíquela en origen (PDAL, LAStools) o pida otras clases con --clases",
        names.join(", "),
        header.count,
        selection.withheld,
        if present.is_empty() {
            "ninguno".into()
        } else {
            present.join("; ")
        }
    )
}

/// The kept records as ground points numbered by their place in the file, and their extent.
fn survey_points(kept: &[(u64, Record)]) -> (SurveyPoints, Extent) {
    let mut points = SurveyPoints::with_capacity(kept.len());
    let mut number = String::new();
    let descriptions: Vec<String> = (0..=255u8)
        .map(|c| format!("LAS clase {c} ({})", class_name(c)))
        .collect();
    let mut extent = Extent {
        e: [f64::INFINITY, f64::NEG_INFINITY],
        n: [f64::INFINITY, f64::NEG_INFINITY],
        z: [f64::INFINITY, f64::NEG_INFINITY],
    };
    for (index, r) in kept {
        number.clear();
        let _ = write!(number, "{}", index + 1);
        for (range, v) in [
            (&mut extent.e, r.e),
            (&mut extent.n, r.n),
            (&mut extent.z, r.z),
        ] {
            range[0] = range[0].min(v);
            range[1] = range[1].max(v);
        }
        points.push(SurveyPoint {
            number: &number,
            e: r.e,
            n: r.n,
            z: r.z,
            description: &descriptions[usize::from(r.class)],
            class: PointClass::Ground,
        });
    }
    (points, extent)
}

#[cfg(test)]
mod tests;
