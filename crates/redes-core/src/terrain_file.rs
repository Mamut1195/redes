//! The terrain's own files next to the `.redes` (F21-06).
//!
//! - `<stem>.<hash16>.redes-terreno` (`redes.terreno/1`): points, triangles, constraint edges and
//!   the survey record, in little-endian binary. Header: magic `REDESTIN`, format version, body
//!   length and the BLAKE3 hash of the body; the `.redes` cites the file name and the hash.
//! - `<stem>.<hash16>.redes-teselas` (`redes.teselas/1`): the level-of-detail pyramid built for
//!   that terrain (same hash), a cache: if it is missing or does not fit, it is built again.
//!
//! The name carries the hash, so saving writes the new file beside the old one and the `.redes`
//! switches to it with its own atomic rename: a crash leaves the old pair or the new one, never a
//! `.redes` pointing at a half-written terrain. Files of the same stem that the saved `.redes` no
//! longer cites are removed after it is renamed.
//!
//! Every count is checked against the bytes left before anything is allocated, so a corrupt or
//! hostile file fails with `E_TIN_INVALIDO` instead of exhausting memory.

use crate::error::RedesError;
use crate::redes_err;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::storage::{Storage, StoredFile, folder_of};
use crate::survey_points::{FileChain, NumberList};
use crate::terrain::lod::{Bounds3, NodeMesh, TerrainPyramid, TileLayout, TileMesh, TileNode};
use crate::terrain::{
    GridUse, PointClass, SurfacePoint, Survey, SurveyChain, SurveyPoint, SurveyPoints, Terrain,
};

pub const TERRAIN_FORMAT: &str = "redes.terreno/1";
const TERRAIN_MAGIC: &[u8; 8] = b"REDESTIN";
const PYRAMID_MAGIC: &[u8; 8] = b"REDESLOD";
const FORMAT_VERSION: u32 = 1;
const TERRAIN_EXT: &str = "redes-terreno";
const PYRAMID_EXT: &str = "redes-teselas";
const HEADER_BYTES: u64 = 8 + 4 + 4 + 8 + 32;

/// Most TIN vertices a project opens or imports. 50 M points take ~6 GB to triangulate, what the
/// reference machine can give; past that a file is taken as corrupt or hostile.
pub const MAX_TIN_POINTS: usize = 50_000_000;
/// Most TIN triangles: a planar triangulation of `n` points has fewer than `2n` triangles, so
/// the cap follows from [`MAX_TIN_POINTS`] and a file with more is not a TIN.
pub const MAX_TIN_TRIANGLES: usize = 2 * MAX_TIN_POINTS;

pub use crate::terrain::citation::TerrainDataRef;
pub(crate) use crate::terrain::citation::citing;

fn invalid(what: impl std::fmt::Display) -> RedesError {
    redes_err!(TinInvalid, "{what}")
}

fn io_error(path: &Path, e: std::io::Error) -> RedesError {
    RedesError::io_at(path, &e)
}

fn stem_of(project: &Path) -> String {
    project
        .file_stem()
        .map_or_else(|| "proyecto".into(), |s| s.to_string_lossy().into_owned())
}

fn sibling(project: &Path, name: &str) -> PathBuf {
    project.with_file_name(name)
}

fn short_hash(hash: &str) -> &str {
    hash.get(..16).unwrap_or(hash)
}

fn terrain_file_name(project: &Path, hash: &str) -> String {
    format!("{}.{}.{TERRAIN_EXT}", stem_of(project), short_hash(hash))
}

fn pyramid_file_name(project: &Path, hash: &str) -> String {
    format!("{}.{}.{PYRAMID_EXT}", stem_of(project), short_hash(hash))
}

// ---------------------------------------------------------------------------------------------
// Writing

/// Writes the terrain file of `t` next to `project` (if that content is not there yet) and the
/// pyramid cache if `t` has its pyramid. Returns what the `.redes` must cite.
pub fn store(
    storage: &dyn Storage,
    project: &Path,
    t: &Terrain,
) -> Result<TerrainDataRef, RedesError> {
    let mut hasher = blake3::Hasher::new();
    let body_len = {
        let mut counting = Counting::new(&mut hasher);
        write_terrain_body(&mut counting, t).map_err(|e| io_error(project, e))?;
        counting.bytes
    };
    let hash = hasher.finalize();
    let hex = hash.to_hex().to_string();
    let name = terrain_file_name(project, &hex);
    let path = sibling(project, &name);
    if !matches_hash(storage, &path, TERRAIN_MAGIC, body_len, hash.as_bytes()) {
        storage
            .write_with(&path, &mut |mut w: &mut dyn Write| {
                write_header(&mut w, TERRAIN_MAGIC, body_len, hash.as_bytes())?;
                write_terrain_body(&mut w, t)
            })
            .map_err(|e| io_error(&path, e))?;
    }
    let stored = TerrainDataRef {
        format: TERRAIN_FORMAT.into(),
        file: name,
        blake3: hex,
        points: t.points.len() as u64,
        triangles: t.tris.len() as u64,
    };
    if let Some(pyramid) = t.pyramid() {
        store_pyramid(storage, project, &stored, pyramid)?;
    }
    Ok(stored)
}

/// Writes the pyramid cache for the terrain `stored` describes, unless it is there already.
pub fn store_pyramid(
    storage: &dyn Storage,
    project: &Path,
    stored: &TerrainDataRef,
    pyramid: &TerrainPyramid,
) -> Result<(), RedesError> {
    let key = parse_hex(&stored.blake3).ok_or_else(|| invalid("hash del terreno ilegible"))?;
    let path = sibling(project, &pyramid_file_name(project, &stored.blake3));
    if pyramid_cached(storage, &path, &key) {
        return Ok(());
    }
    let mut hasher = blake3::Hasher::new();
    let body_len = {
        let mut counting = Counting::new(&mut hasher);
        write_pyramid_body(&mut counting, &key, pyramid).map_err(|e| io_error(&path, e))?;
        counting.bytes
    };
    let hash = hasher.finalize();
    storage
        .write_with(&path, &mut |mut w: &mut dyn Write| {
            write_header(&mut w, PYRAMID_MAGIC, body_len, hash.as_bytes())?;
            write_pyramid_body(&mut w, &key, pyramid)
        })
        .map_err(|e| io_error(&path, e))
}

/// Removes the terrain and pyramid files of `project`'s stem that `keep` does not cite.
pub fn remove_stale(storage: &dyn Storage, project: &Path, keep: &[TerrainDataRef]) {
    let Ok(entries) = storage.entries(folder_of(project)) else {
        return;
    };
    let stem = stem_of(project);
    let kept: Vec<&str> = keep.iter().map(|k| short_hash(&k.blake3)).collect();
    for entry in entries {
        let name = entry
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(hash) = sidecar_hash(&name, &stem) else {
            continue;
        };
        if !kept.contains(&hash) {
            let _ = storage.remove(&entry);
        }
    }
}

/// The 16-hex hash in `<stem>.<hash>.redes-terreno|redes-teselas`, if `name` is one of those.
fn sidecar_hash<'a>(name: &'a str, stem: &str) -> Option<&'a str> {
    let rest = name.strip_prefix(stem)?.strip_prefix('.')?;
    let (hash, ext) = rest.split_once('.')?;
    let ours = ext == TERRAIN_EXT || ext == PYRAMID_EXT;
    (ours && hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hash)
}

/// The file at `path` is this content: its header says so and its length is the header's plus the
/// body's, so a partial copy with a good header is written again (audit DAT-06).
fn matches_hash(
    storage: &dyn Storage,
    path: &Path,
    magic: &[u8; 8],
    body_len: u64,
    hash: &[u8; 32],
) -> bool {
    if storage.len(path).ok() != Some(HEADER_BYTES + body_len) {
        return false;
    }
    let Ok(mut f) = storage.open(path) else {
        return false;
    };
    let mut header = [0u8; HEADER_BYTES as usize];
    f.read_exact(&mut header).is_ok() && &header[..8] == magic && &header[24..56] == hash
}

/// A pyramid file for this terrain is there (its body starts with the terrain's hash).
fn pyramid_cached(storage: &dyn Storage, path: &Path, key: &[u8; 32]) -> bool {
    let Ok(mut f) = storage.open(path) else {
        return false;
    };
    let mut start = [0u8; HEADER_BYTES as usize + 32];
    f.read_exact(&mut start).is_ok()
        && &start[..8] == PYRAMID_MAGIC
        && &start[HEADER_BYTES as usize..] == key
}

fn write_header(
    w: &mut impl Write,
    magic: &[u8; 8],
    body_len: u64,
    hash: &[u8; 32],
) -> std::io::Result<()> {
    w.write_all(magic)?;
    w.write_all(&FORMAT_VERSION.to_le_bytes())?;
    w.write_all(&0u32.to_le_bytes())?;
    w.write_all(&body_len.to_le_bytes())?;
    w.write_all(hash)
}

/// A writer that counts what goes through it (the body length goes in the header).
struct Counting<'a, W: Write> {
    inner: &'a mut W,
    bytes: u64,
}

impl<'a, W: Write> Counting<'a, W> {
    fn new(inner: &'a mut W) -> Self {
        Counting { inner, bytes: 0 }
    }
}

impl<W: Write> Write for Counting<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.bytes += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// The survey's chains (by point number) and grid, as JSON inside the binary body.
#[derive(Deserialize)]
struct SurveyMeta {
    #[serde(rename = "fuente")]
    source: String,
    #[serde(rename = "quiebres")]
    breaklines: Vec<FileChain>,
    #[serde(rename = "contorno")]
    boundary: NumberList,
    #[serde(rename = "huecos")]
    holes: Vec<FileChain>,
    #[serde(rename = "malla")]
    grid: Option<GridUse>,
}

fn class_code(c: PointClass) -> u8 {
    match c {
        PointClass::Ground => 0,
        PointClass::Breakline => 1,
        PointClass::Boundary => 2,
        PointClass::Excluded => 3,
    }
}

fn class_of(code: u8) -> Option<PointClass> {
    Some(match code {
        0 => PointClass::Ground,
        1 => PointClass::Breakline,
        2 => PointClass::Boundary,
        3 => PointClass::Excluded,
        _ => return None,
    })
}

fn write_u32(w: &mut impl Write, v: u32) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn write_u64(w: &mut impl Write, v: u64) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn write_f64(w: &mut impl Write, v: f64) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn write_str(w: &mut impl Write, s: &str) -> std::io::Result<()> {
    write_u32(w, s.len() as u32)?;
    w.write_all(s.as_bytes())
}

fn write_u32s(w: &mut impl Write, values: &[u32]) -> std::io::Result<()> {
    write_u64(w, values.len() as u64)?;
    values.iter().try_for_each(|v| write_u32(w, *v))
}

fn write_terrain_body(w: &mut impl Write, t: &Terrain) -> std::io::Result<()> {
    write_u64(w, t.points.len() as u64)?;
    for p in &t.points {
        write_f64(w, p.e)?;
        write_f64(w, p.n)?;
        write_f64(w, p.z)?;
    }
    write_u64(w, t.tris.len() as u64)?;
    for tri in &t.tris {
        tri.iter().try_for_each(|v| write_u32(w, *v))?;
    }
    write_u64(w, t.constraints.len() as u64)?;
    for e in &t.constraints {
        e.iter().try_for_each(|v| write_u32(w, *v))?;
    }
    let Some(survey) = &t.survey else {
        return w.write_all(&[0]);
    };
    w.write_all(&[1])?;
    let meta = SurveyMetaOut::of(survey);
    let mut sink = std::io::sink();
    let mut meta_len = Counting::new(&mut sink);
    serde_json::to_writer(&mut meta_len, &meta)?;
    write_u64(w, meta_len.bytes)?;
    serde_json::to_writer(&mut *w, &meta)?;
    // Descriptions repeat ("TN", "borde"): one table, an index per point.
    let points = &survey.points;
    let table = points.descriptions();
    write_u64(w, table.len() as u64)?;
    table.iter().try_for_each(|s| write_str(w, s))?;
    write_u64(w, points.len() as u64)?;
    for (i, q) in points.iter().enumerate() {
        write_f64(w, q.e)?;
        write_f64(w, q.n)?;
        write_f64(w, q.z)?;
        w.write_all(&[class_code(q.class)])?;
        write_u32(w, points.description_index(i))?;
        write_str(w, q.number)?;
    }
    Ok(())
}

/// The first point with each number the chains cite. Only those few numbers are looked up: an
/// index of every point's number would cost more than the rest of the opening (F21-06c).
fn point_of_each_cited_number<'m>(
    meta: &'m SurveyMeta,
    points: &SurveyPoints,
) -> std::collections::HashMap<&'m str, Option<u32>> {
    let mut at: std::collections::HashMap<&str, Option<u32>> = meta
        .breaklines
        .iter()
        .chain(&meta.holes)
        .flat_map(|c| c.points.iter())
        .chain(meta.boundary.iter())
        .map(|number| (number, None))
        .collect();
    if at.is_empty() {
        return at;
    }
    for i in 0..points.len() {
        if let Some(slot @ None) = at.get_mut(points.number(i)) {
            *slot = Some(i as u32);
        }
    }
    at
}

/// [`SurveyMeta`] as written: the chains by point number, straight from the survey.
#[derive(Serialize)]
struct SurveyMetaOut<'a> {
    #[serde(rename = "fuente")]
    source: &'a str,
    #[serde(rename = "quiebres")]
    breaklines: Vec<ChainOut<'a>>,
    #[serde(rename = "contorno")]
    boundary: NumbersOut<'a>,
    #[serde(rename = "huecos")]
    holes: Vec<ChainOut<'a>>,
    #[serde(rename = "malla")]
    grid: &'a Option<GridUse>,
}

#[derive(Serialize)]
struct ChainOut<'a> {
    #[serde(rename = "descripcion")]
    description: &'a str,
    #[serde(rename = "puntos")]
    points: NumbersOut<'a>,
}

struct NumbersOut<'a> {
    indices: &'a [u32],
    points: &'a SurveyPoints,
}

impl Serialize for NumbersOut<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.indices.iter().map(|&i| self.points.number(i as usize)))
    }
}

impl<'a> SurveyMetaOut<'a> {
    fn of(survey: &'a Survey) -> SurveyMetaOut<'a> {
        let numbers = |indices: &'a [u32]| NumbersOut {
            indices,
            points: &survey.points,
        };
        let chain = |c: &'a SurveyChain| ChainOut {
            description: &c.description,
            points: numbers(&c.points),
        };
        SurveyMetaOut {
            source: &survey.source,
            breaklines: survey.breaklines.iter().map(chain).collect(),
            boundary: numbers(&survey.boundary),
            holes: survey.holes.iter().map(chain).collect(),
            grid: &survey.grid,
        }
    }
}

fn write_pyramid_body(
    w: &mut impl Write,
    key: &[u8; 32],
    p: &TerrainPyramid,
) -> std::io::Result<()> {
    w.write_all(key)?;
    let l = &p.layout;
    write_f64(w, l.origin[0])?;
    write_f64(w, l.origin[1])?;
    write_f64(w, l.tile_width)?;
    write_f64(w, l.tile_height)?;
    write_u32(w, l.nx)?;
    write_u32(w, l.ny)?;
    w.write_all(&[l.depth])?;
    write_f64(w, l.spacing)?;
    write_u64(w, p.vertex_count as u64)?;
    write_u64(w, p.triangle_count as u64)?;
    write_u32s(w, &p.leaf_triangles)?;
    write_u64(w, p.root.map_or(u64::MAX, u64::from))?;
    write_u64(w, p.nodes.len() as u64)?;
    for n in &p.nodes {
        w.write_all(&[n.level])?;
        write_u32(w, n.ix)?;
        write_u32(w, n.iy)?;
        for v in n.bounds.min.iter().chain(&n.bounds.max) {
            write_f64(w, *v)?;
        }
        write_f64(w, n.geometric_error)?;
        write_u32s(w, &n.children)?;
        match &n.mesh {
            NodeMesh::Leaf { start, end } => {
                w.write_all(&[0])?;
                write_u32(w, *start)?;
                write_u32(w, *end)?;
            }
            NodeMesh::Simplified(mesh) => {
                w.write_all(&[1])?;
                write_u32s(w, &mesh.vertices)?;
                write_u32s(w, &mesh.indices)?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Reading

/// Reads the terrain file `t.stored` cites, next to `project`, into `t`; checks the header, the
/// hash, the counts and every index. The spatial index is rebuilt; the pyramid is attached from
/// its cache when there is one for this terrain.
pub fn load_into(storage: &dyn Storage, project: &Path, t: &mut Terrain) -> Result<(), RedesError> {
    let stored = t
        .stored
        .clone()
        .ok_or_else(|| invalid("el terreno no cita su archivo de datos (`datos`)"))?;
    if stored.format != TERRAIN_FORMAT {
        return Err(invalid(format!(
            "el archivo del terreno es `{}` y esta app solo lee `{TERRAIN_FORMAT}`",
            stored.format
        )));
    }
    // A drive or a stream (`C:x.redes-terreno`) leaves the folder too (audit SEG-02, SEG-08).
    let named_like_ours = crate::storage::stays_inside(&stored.file).is_ok()
        && (sidecar_hash(&stored.file, &stem_of(project)).is_some()
            || (!stored.file.contains(['/', '\\']) && stored.file.ends_with(TERRAIN_EXT)));
    if !named_like_ours {
        return Err(invalid(format!(
            "nombre de archivo de terreno no válido: {}",
            stored.file
        )));
    }
    let key = parse_hex(&stored.blake3).ok_or_else(|| invalid("hash del terreno ilegible"))?;
    let path = sibling(project, &stored.file);
    let file = storage.open(&path).map_err(|e| {
        invalid(format!(
            "falta el archivo del terreno {} ({e}); se copia junto al .redes",
            path.display()
        ))
    })?;
    let mut r = Body::open(file, TERRAIN_MAGIC, &path)?;
    if r.declared_hash != key {
        return Err(invalid(format!(
            "{} no es el terreno que cita el proyecto (otro hash)",
            path.display()
        )));
    }
    read_terrain_body(&mut r, t)?;
    r.finish()?;
    check_tin(t)?;
    t.reindexar();
    let pyramid_path = sibling(project, &pyramid_file_name(project, &stored.blake3));
    if let Ok(pyramid) = read_pyramid_file(storage, &pyramid_path, &key)
        && pyramid.is_consistent(t)
    {
        t.attach_pyramid(pyramid);
    }
    Ok(())
}

/// Indices in range, three different vertices per triangle, finite points and the caps.
pub fn check_tin(t: &Terrain) -> Result<(), RedesError> {
    if t.points.is_empty() {
        return Err(invalid("el terreno no tiene puntos"));
    }
    check_caps(t.points.len(), t.tris.len())?;
    let n = t.points.len();
    if let Some(q) = t.points.iter().find(|q| !q.is_finite()) {
        return Err(invalid(format!(
            "un punto del terreno no es finito ({}, {}, {})",
            q.e, q.n, q.z
        )));
    }
    for (i, tri) in t.tris.iter().enumerate() {
        if let Some(k) = tri.iter().find(|k| (**k as usize) >= n) {
            return Err(invalid(format!(
                "el triángulo {i} referencia el vértice {k} y solo hay {n}"
            )));
        }
        if tri[0] == tri[1] || tri[1] == tri[2] || tri[0] == tri[2] {
            return Err(invalid(format!("el triángulo {i} repite vértice")));
        }
    }
    if let Some(e) = t
        .constraints
        .iter()
        .find(|e| e.iter().any(|k| (*k as usize) >= n))
    {
        return Err(invalid(format!(
            "la arista de quiebre {}–{} referencia un vértice que no existe",
            e[0], e[1]
        )));
    }
    Ok(())
}

/// The point and triangle caps of a TIN, with what they are.
pub fn check_caps(points: usize, triangles: usize) -> Result<(), RedesError> {
    if points > MAX_TIN_POINTS {
        return Err(invalid(format!(
            "{points} puntos; el máximo es {MAX_TIN_POINTS}"
        )));
    }
    if triangles > MAX_TIN_TRIANGLES || triangles > 2 * points {
        return Err(invalid(format!(
            "{triangles} triángulos para {points} puntos: un TIN tiene menos de 2 por punto (máximo {MAX_TIN_TRIANGLES})"
        )));
    }
    Ok(())
}

fn read_pyramid_file(
    storage: &dyn Storage,
    path: &Path,
    key: &[u8; 32],
) -> Result<TerrainPyramid, RedesError> {
    let file = storage.open(path).map_err(|e| io_error(path, e))?;
    let mut r = Body::open(file, PYRAMID_MAGIC, path)?;
    let pyramid = read_pyramid_body(&mut r, key)?;
    r.finish()?;
    Ok(pyramid)
}

fn parse_hex(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

/// The body of a file after its header, hashed as it is read; never reads past its length.
struct Body {
    inner: BufReader<Box<dyn StoredFile>>,
    hasher: blake3::Hasher,
    left: u64,
    declared_hash: [u8; 32],
    path: PathBuf,
}

impl Body {
    fn open(
        mut file: Box<dyn StoredFile>,
        magic: &[u8; 8],
        path: &Path,
    ) -> Result<Body, RedesError> {
        let file_len = stream_len(&mut file).map_err(|e| io_error(path, e))?;
        let mut inner = BufReader::with_capacity(1 << 20, file);
        let mut header = [0u8; HEADER_BYTES as usize];
        inner
            .read_exact(&mut header)
            .map_err(|_| invalid(format!("{} está truncado", path.display())))?;
        if &header[..8] != magic {
            return Err(invalid(format!(
                "{} no es un archivo de Redes",
                path.display()
            )));
        }
        let version = u32::from_le_bytes(bytes_at(&header, 8));
        if version != FORMAT_VERSION {
            return Err(invalid(format!(
                "{} es de la versión {version} y esta app lee la {FORMAT_VERSION}",
                path.display()
            )));
        }
        let left = u64::from_le_bytes(bytes_at(&header, 16));
        if left != file_len.saturating_sub(HEADER_BYTES) {
            return Err(invalid(format!(
                "{} está truncado o tiene bytes de más",
                path.display()
            )));
        }
        Ok(Body {
            inner,
            hasher: blake3::Hasher::new(),
            left,
            declared_hash: bytes_at(&header, 24),
            path: path.to_path_buf(),
        })
    }

    fn truncated(&self) -> RedesError {
        invalid(format!("{} está truncado", self.path.display()))
    }

    fn bytes(&mut self, buf: &mut [u8]) -> Result<(), RedesError> {
        if buf.len() as u64 > self.left {
            return Err(self.truncated());
        }
        self.inner.read_exact(buf).map_err(|_| self.truncated())?;
        self.hasher.update(buf);
        self.left -= buf.len() as u64;
        Ok(())
    }

    fn u8(&mut self) -> Result<u8, RedesError> {
        let mut b = [0u8; 1];
        self.bytes(&mut b)?;
        Ok(b[0])
    }

    fn u32(&mut self) -> Result<u32, RedesError> {
        let mut b = [0u8; 4];
        self.bytes(&mut b)?;
        Ok(u32::from_le_bytes(b))
    }

    fn u64(&mut self) -> Result<u64, RedesError> {
        let mut b = [0u8; 8];
        self.bytes(&mut b)?;
        Ok(u64::from_le_bytes(b))
    }

    fn f64(&mut self) -> Result<f64, RedesError> {
        let mut b = [0u8; 8];
        self.bytes(&mut b)?;
        Ok(f64::from_le_bytes(b))
    }

    /// A count of items of at least `item_bytes` each: no more than the bytes left can hold.
    fn count(&mut self, item_bytes: u64, cap: usize) -> Result<usize, RedesError> {
        let n = self.u64()?;
        if n > cap as u64 || n.saturating_mul(item_bytes) > self.left {
            return Err(invalid(format!(
                "{}: una cuenta de {n} elementos no cabe en el archivo",
                self.path.display()
            )));
        }
        Ok(n as usize)
    }

    /// `count` fixed-size records, read a block at a time.
    fn records<const N: usize>(
        &mut self,
        count: usize,
        mut each: impl FnMut(&[u8; N]),
    ) -> Result<(), RedesError> {
        let mut block = vec![0u8; N * 8192];
        let mut left = count;
        while left > 0 {
            let n = left.min(8192);
            let buf = &mut block[..n * N];
            self.bytes(buf)?;
            for rec in buf.as_chunks::<N>().0 {
                each(rec);
            }
            left -= n;
        }
        Ok(())
    }

    fn string(&mut self) -> Result<String, RedesError> {
        let len = self.u32()? as u64;
        if len > self.left {
            return Err(self.truncated());
        }
        let mut buf = vec![0u8; len as usize];
        self.bytes(&mut buf)?;
        String::from_utf8(buf)
            .map_err(|_| invalid(format!("{}: texto no UTF-8", self.path.display())))
    }

    /// A string read into `out`, reusing its buffer (one per survey point number).
    fn string_into(&mut self, out: &mut String) -> Result<(), RedesError> {
        let len = self.u32()? as u64;
        if len > self.left {
            return Err(self.truncated());
        }
        let mut buf = std::mem::take(out).into_bytes();
        buf.clear();
        buf.resize(len as usize, 0);
        self.bytes(&mut buf)?;
        *out = String::from_utf8(buf)
            .map_err(|_| invalid(format!("{}: texto no UTF-8", self.path.display())))?;
        Ok(())
    }

    fn u32s(&mut self, cap: usize) -> Result<Vec<u32>, RedesError> {
        let n = self.count(4, cap)?;
        let mut out = Vec::with_capacity(n);
        self.records::<4>(n, |b| out.push(u32::from_le_bytes(*b)))?;
        Ok(out)
    }

    /// The whole body was read and its hash is the one in the header.
    fn finish(self) -> Result<(), RedesError> {
        if self.left != 0 {
            return Err(invalid(format!(
                "{} tiene {} bytes de más",
                self.path.display(),
                self.left
            )));
        }
        if self.hasher.finalize().as_bytes() != &self.declared_hash {
            return Err(invalid(format!(
                "{} está dañado: su hash no coincide",
                self.path.display()
            )));
        }
        Ok(())
    }
}

/// The length of a stored file, left at its start.
fn stream_len(file: &mut Box<dyn StoredFile>) -> std::io::Result<u64> {
    let len = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::Start(0))?;
    Ok(len)
}

/// The `N` bytes at `at` of a fixed-size header or record.
fn bytes_at<const N: usize>(b: &[u8], at: usize) -> [u8; N] {
    std::array::from_fn(|i| b[at + i])
}

fn f64_at(b: &[u8], i: usize) -> f64 {
    f64::from_le_bytes(bytes_at(b, 8 * i))
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(bytes_at(b, 4 * i))
}

fn read_terrain_body(r: &mut Body, t: &mut Terrain) -> Result<(), RedesError> {
    let n_points = r.count(24, MAX_TIN_POINTS)?;
    let mut points = Vec::with_capacity(n_points);
    r.records::<24>(n_points, |b| {
        points.push(SurfacePoint::new(f64_at(b, 0), f64_at(b, 1), f64_at(b, 2)))
    })?;
    let n_tris = r.count(12, MAX_TIN_TRIANGLES)?;
    check_caps(n_points, n_tris)?;
    let mut tris = Vec::with_capacity(n_tris);
    r.records::<12>(n_tris, |b| {
        tris.push([u32_at(b, 0), u32_at(b, 1), u32_at(b, 2)])
    })?;
    let n_constraints = r.count(8, MAX_TIN_TRIANGLES)?;
    let mut constraints = Vec::with_capacity(n_constraints);
    r.records::<8>(n_constraints, |b| {
        constraints.push([u32_at(b, 0), u32_at(b, 1)])
    })?;
    t.points = points;
    t.tris = tris;
    t.constraints = constraints;
    t.survey = match r.u8()? {
        0 => None,
        1 => Some(read_survey(r)?),
        other => {
            return Err(invalid(format!(
                "marca de levantamiento desconocida: {other}"
            )));
        }
    };
    Ok(())
}

fn read_survey(r: &mut Body) -> Result<Survey, RedesError> {
    let meta_len = r.count(1, usize::MAX)?;
    let mut meta = vec![0u8; meta_len];
    r.bytes(&mut meta)?;
    let meta: SurveyMeta = serde_json::from_slice(&meta)
        .map_err(|e| invalid(format!("levantamiento ilegible: {e}")))?;
    let n_descriptions = r.count(4, MAX_TIN_POINTS)?;
    let descriptions = (0..n_descriptions)
        .map(|_| r.string())
        .collect::<Result<Vec<_>, _>>()?;
    let n = r.count(8 * 3 + 1 + 4 + 4, MAX_TIN_POINTS)?;
    let mut points = SurveyPoints::with_capacity(n);
    let mut number = String::new();
    for _ in 0..n {
        let (e, north, z) = (r.f64()?, r.f64()?, r.f64()?);
        let class = class_of(r.u8()?).ok_or_else(|| invalid("clase de punto desconocida"))?;
        let description = descriptions
            .get(r.u32()? as usize)
            .ok_or_else(|| invalid("descripción de punto fuera de la tabla"))?;
        r.string_into(&mut number)?;
        points.push(SurveyPoint {
            number: &number,
            e,
            n: north,
            z,
            description,
            class,
        });
    }
    let at = point_of_each_cited_number(&meta, &points);
    let indices = |list: &NumberList| -> Result<Vec<u32>, RedesError> {
        list.iter()
            .map(|number| {
                at.get(number).copied().flatten().ok_or_else(|| {
                    invalid(format!(
                        "el levantamiento cita el punto «{number}», que no tiene"
                    ))
                })
            })
            .collect()
    };
    let chains = |list: &[FileChain]| -> Result<Vec<SurveyChain>, RedesError> {
        list.iter()
            .map(|c| {
                Ok(SurveyChain {
                    description: c.description.clone(),
                    points: indices(&c.points)?,
                })
            })
            .collect()
    };
    let breaklines = chains(&meta.breaklines)?;
    let holes = chains(&meta.holes)?;
    let boundary = indices(&meta.boundary)?;
    Ok(Survey {
        source: meta.source,
        points,
        breaklines,
        boundary,
        holes,
        grid: meta.grid,
    })
}

fn read_pyramid_body(r: &mut Body, key: &[u8; 32]) -> Result<TerrainPyramid, RedesError> {
    let mut stored_key = [0u8; 32];
    r.bytes(&mut stored_key)?;
    if &stored_key != key {
        return Err(invalid("las teselas son de otro terreno"));
    }
    let layout = TileLayout {
        origin: [r.f64()?, r.f64()?],
        tile_width: r.f64()?,
        tile_height: r.f64()?,
        nx: r.u32()?,
        ny: r.u32()?,
        depth: r.u8()?,
        spacing: r.f64()?,
    };
    let vertex_count = r.u64()? as usize;
    let triangle_count = r.u64()? as usize;
    let leaf_triangles = r.u32s(MAX_TIN_TRIANGLES)?;
    let root = match r.u64()? {
        u64::MAX => None,
        n => Some(u32::try_from(n).map_err(|_| invalid("raíz de teselas fuera de rango"))?),
    };
    let n_nodes = r.count(1 + 4 + 4 + 8 * 7 + 8 + 1, MAX_TIN_TRIANGLES)?;
    let mut nodes = Vec::with_capacity(n_nodes);
    for _ in 0..n_nodes {
        let (level, ix, iy) = (r.u8()?, r.u32()?, r.u32()?);
        let bounds = Bounds3 {
            min: [r.f64()?, r.f64()?, r.f64()?],
            max: [r.f64()?, r.f64()?, r.f64()?],
        };
        let geometric_error = r.f64()?;
        let children = r.u32s(4)?;
        let mesh = match r.u8()? {
            0 => NodeMesh::Leaf {
                start: r.u32()?,
                end: r.u32()?,
            },
            1 => NodeMesh::Simplified(TileMesh {
                vertices: r.u32s(MAX_TIN_POINTS)?,
                indices: r.u32s(3 * MAX_TIN_TRIANGLES)?,
            }),
            other => return Err(invalid(format!("tipo de tesela desconocido: {other}"))),
        };
        let triangle_count = match &mesh {
            NodeMesh::Leaf { start, end } => end.saturating_sub(*start) as usize,
            NodeMesh::Simplified(m) => m.triangle_count(),
        };
        nodes.push(TileNode {
            level,
            ix,
            iy,
            bounds,
            geometric_error,
            triangle_count,
            children,
            mesh,
        });
    }
    Ok(TerrainPyramid {
        layout,
        nodes,
        root,
        leaf_triangles,
        vertex_count,
        triangle_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_io::{load, save};
    use crate::scratch::scratch_dir;

    fn files_in(d: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn sidecar(d: &Path, ext: &str) -> PathBuf {
        let name = files_in(d)
            .into_iter()
            .find(|n| n.ends_with(ext))
            .unwrap_or_else(|| panic!("no .{ext} in {}", d.display()));
        d.join(name)
    }

    /// The chain demo has a survey with breaklines and a DEM grid: all of it comes back.
    #[test]
    fn the_terrain_and_its_survey_come_back_from_the_binary_file() {
        let d = scratch_dir("ida-vuelta");
        let path = d.join("cadena.redes");
        let p = crate::demo_cadena::cadena().unwrap();
        save(&p, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(TERRAIN_FORMAT) && !text.contains("\"tris\""));
        let q = load(&path).unwrap();
        let (a, b) = (p.terrain.as_ref().unwrap(), q.terrain.as_ref().unwrap());
        assert_eq!(a.points, b.points);
        assert_eq!(a.tris, b.tris);
        assert_eq!(a.constraints, b.constraints);
        assert_eq!(a.survey, b.survey);
        assert_eq!(a.boundary, b.boundary);
        assert_eq!(a.bbox, b.bbox);
        let corner = b.points[b.tris[b.tris.len() / 2][0] as usize];
        assert!(b.z_at(crate::geom::P2::new(corner.e, corner.n)).is_some());
    }

    /// The chains are written by point number and come back as the same points (F21-06c).
    #[test]
    fn the_survey_chains_come_back_by_point_number() {
        let d = scratch_dir("cadenas");
        let path = d.join("cadenas.redes");
        let mut p = crate::demo_cadena::cadena().unwrap();
        let t = p.terrain.as_mut().unwrap();
        let mut points = SurveyPoints::default();
        for (i, q) in t.points.iter().take(6).enumerate() {
            points.push(SurveyPoint {
                number: &format!("P-{}", 10 + i),
                e: q.e,
                n: q.n,
                z: q.z,
                description: "",
                class: PointClass::Breakline,
            });
        }
        t.survey = Some(Survey {
            source: "prueba".into(),
            points,
            breaklines: vec![SurveyChain {
                description: "borde".into(),
                points: vec![4, 1, 5],
            }],
            boundary: vec![0, 2, 3, 0],
            holes: Vec::new(),
            grid: None,
        });
        save(&p, &path).unwrap();
        let q = load(&path).unwrap();
        let back = q.terrain.unwrap().survey.unwrap();
        assert_eq!(back.breaklines[0].points, [4, 1, 5]);
        assert_eq!(back.boundary, [0, 2, 3, 0]);
        assert_eq!(Some(&back), p.terrain.as_ref().unwrap().survey.as_ref());
    }

    /// The pyramid travels in its own file and is attached on opening, not rebuilt.
    #[test]
    fn the_pyramid_is_cached_beside_the_project() {
        let d = scratch_dir("teselas");
        let path = d.join("ciudad.redes");
        let p = crate::demo_city::ciudad().unwrap();
        save(&p, &path).unwrap();
        assert!(load(&path).unwrap().terrain.unwrap().pyramid().is_none());
        let built = p.terrain.as_ref().unwrap().ensure_pyramid().clone();
        save(&p, &path).unwrap();
        assert_eq!(files_in(&d).len(), 3, "{:?}", files_in(&d));
        let q = load(&path).unwrap();
        assert_eq!(q.terrain.unwrap().pyramid(), Some(&built));
    }

    /// F15-08b: the terrain file and its pyramid cache are written and read back in a storage
    /// without the disk; a damaged copy does not open.
    #[test]
    fn the_terrain_files_live_in_a_storage_without_the_disk() {
        use crate::storage::MemoryStorage;
        let storage = MemoryStorage::new();
        let project = Path::new("obra/ciudad.redes");
        let p = crate::demo_city::ciudad().unwrap();
        let t = p.terrain.as_ref().unwrap();
        let built = t.ensure_pyramid().clone();
        let stored = store(&storage, project, t).unwrap();
        assert_eq!(storage.paths().len(), 2, "{:?}", storage.paths());
        let mut back = t.clone();
        back.points.clear();
        back.tris.clear();
        back.stored = Some(stored.clone());
        load_into(&storage, project, &mut back).unwrap();
        assert_eq!((&back.points, &back.tris), (&t.points, &t.tris));
        assert_eq!(back.pyramid(), Some(&built));
        let file = sibling(project, &stored.file);
        let mut bytes = storage.get(&file).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        let damaged = MemoryStorage::new().with(&file, bytes);
        let mut again = t.clone();
        again.stored = Some(stored);
        let err = load_into(&damaged, project, &mut again).unwrap_err();
        assert_eq!(err.code(), crate::error::ErrorCode::TinInvalid, "{err}");
    }

    /// Saving a changed terrain writes a new file and drops the old one; an unchanged terrain is
    /// not rewritten. A `.redes` never cites a file that is not there.
    #[test]
    fn a_new_terrain_replaces_the_old_file_and_an_unchanged_one_is_not_rewritten() {
        let d = scratch_dir("cambio");
        let path = d.join("p.redes");
        let mut p = crate::demo_city::ciudad().unwrap();
        save(&p, &path).unwrap();
        let first = sidecar(&d, TERRAIN_EXT);
        let written = std::fs::metadata(&first).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        save(&p, &path).unwrap();
        assert_eq!(
            std::fs::metadata(&first).unwrap().modified().unwrap(),
            written
        );
        p.terrain.as_mut().unwrap().points[0].z += 1.0;
        save(&p, &path).unwrap();
        assert_eq!(files_in(&d).len(), 2, "{:?}", files_in(&d));
        assert_ne!(sidecar(&d, TERRAIN_EXT), first);
        load(&path).unwrap();
    }

    fn corrupt_and_load(name: &str, damage: impl FnOnce(&Path)) -> String {
        let d = scratch_dir(name);
        let path = d.join("p.redes");
        save(&crate::demo_city::ciudad().unwrap(), &path).unwrap();
        damage(&sidecar(&d, TERRAIN_EXT));
        load(&path).unwrap_err().to_string()
    }

    #[test]
    fn a_damaged_missing_or_foreign_terrain_file_does_not_open() {
        let flipped = corrupt_and_load("dañado", |f| {
            let mut bytes = std::fs::read(f).unwrap();
            let last = bytes.len() - 100;
            bytes[last] ^= 0x40;
            std::fs::write(f, bytes).unwrap();
        });
        assert!(
            flipped.contains("E_TIN_INVALIDO") && flipped.contains("hash"),
            "{flipped}"
        );
        let missing = corrupt_and_load("falta", |f| std::fs::remove_file(f).unwrap());
        assert!(
            missing.contains("E_TIN_INVALIDO") && missing.contains("falta"),
            "{missing}"
        );
        let short = corrupt_and_load("corto", |f| {
            let bytes = std::fs::read(f).unwrap();
            std::fs::write(f, &bytes[..bytes.len() / 2]).unwrap();
        });
        assert!(short.contains("truncado"), "{short}");
        let foreign = corrupt_and_load("ajeno", |f| {
            let d = f.parent().unwrap();
            let mut other = crate::demo_city::ciudad().unwrap();
            other.terrain.as_mut().unwrap().points[0].z += 1.0;
            save(&other, &d.join("otro.redes")).unwrap();
            let theirs = files_in(d)
                .into_iter()
                .find(|n| n.starts_with("otro.") && n.ends_with(TERRAIN_EXT))
                .unwrap();
            std::fs::copy(d.join(theirs), f).unwrap();
        });
        assert!(foreign.contains("otro hash"), "{foreign}");
    }

    /// A header that claims more points than the file holds fails before allocating them.
    #[test]
    fn a_count_larger_than_the_file_is_rejected_before_allocating() {
        let err = corrupt_and_load("cuenta", |f| {
            let mut bytes = std::fs::read(f).unwrap();
            let at = HEADER_BYTES as usize;
            bytes[at..at + 8].copy_from_slice(&(40_000_000u64).to_le_bytes());
            std::fs::write(f, bytes).unwrap();
        });
        assert!(err.contains("no cabe en el archivo"), "{err}");
    }

    #[test]
    fn the_caps_follow_from_what_a_tin_can_be() {
        assert!(check_caps(MAX_TIN_POINTS, MAX_TIN_TRIANGLES - 10).is_ok());
        assert!(
            check_caps(5_000_000, 9_991_006).is_ok(),
            "the 5 M bench opens"
        );
        assert!(
            check_caps(20_000_000, 39_972_424).is_ok(),
            "the 20 M bench opens"
        );
        let points = check_caps(MAX_TIN_POINTS + 1, 10).unwrap_err();
        assert!(
            points.code() == crate::error::ErrorCode::TinInvalid
                && points.to_string().contains("50000000")
        );
        let tris = check_caps(1_000, 2_001).unwrap_err();
        assert!(tris.to_string().contains("menos de 2 por punto"), "{tris}");
    }

    /// The old NaN-on-save bug cannot come back through the binary file: a NaN written by
    /// hand into it is refused on opening.
    #[test]
    fn a_non_finite_point_in_the_terrain_file_is_refused() {
        let d = scratch_dir("nan");
        let path = d.join("p.redes");
        let mut p = crate::demo_city::ciudad().unwrap();
        save(&p, &path).unwrap();
        let t = p.terrain.as_mut().unwrap();
        t.points[3].z = f64::NAN;
        let stored = store(&crate::storage::DiskStorage, &path, t).unwrap();
        let mut doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        doc["terrain"]["datos"] = serde_json::to_value(&stored).unwrap();
        std::fs::write(&path, doc.to_string()).unwrap();
        let err = load(&path).unwrap_err();
        assert!(err.to_string().contains("no es finito"), "{err}");
        assert!(
            save(&p, &path)
                .unwrap_err()
                .to_string()
                .starts_with("E_VALOR_NO_FINITO")
        );
    }

    #[test]
    fn only_our_own_sidecar_names_are_recognised() {
        assert_eq!(
            sidecar_hash("obra.0123456789abcdef.redes-terreno", "obra"),
            Some("0123456789abcdef")
        );
        assert_eq!(
            sidecar_hash("obra.v2.0123456789abcdef.redes-terreno", "obra"),
            None
        );
        assert_eq!(sidecar_hash("obra.0123456789abcdef.redes", "obra"), None);
        assert_eq!(sidecar_hash("obra.xyz.redes-teselas", "obra"), None);
    }
}
