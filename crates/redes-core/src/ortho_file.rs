//! The orthophoto's own file next to the `.redes` (F21-03), presentation only (D21).
//!
//! `<stem>.<hash16>.redes-ortofoto` (`redes.ortofoto/1`) holds the image already placed north-up
//! in the project's CRS, cut into a pyramid of tiles: level 0 at the delivered resolution, each
//! next level halving it until the whole image fits one tile. Every tile is stored with a border
//! of [`BORDER_PX`] pixels taken from its neighbours, so filtering across tiles shows no seams.
//! Layout, little-endian:
//!
//! - header: magic `REDESORT`, format version, reserved, index length and the BLAKE3 hash of the
//!   index (the `.redes` cites that hash);
//! - index: placement (west, north, metres per pixel across and down), the levels and, for every
//!   tile, where its bytes are, its codec and the first 16 bytes of their BLAKE3 hash;
//! - payloads: JPEG for an opaque tile, PNG for one with transparent pixels, nothing for an empty
//!   one.
//!
//! The index covers the tiles' hashes, so the cited hash covers the whole content while the app
//! reads only the index at opening and each tile when it needs it: a 20 000 × 20 000 image never
//! sits in memory. Written by temporary and rename, like the terrain's file.

use crate::error::RedesError;
use crate::redes_err;
use crate::storage::{Storage, StoredFile, folder_of};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use image::ImageEncoder;
use serde::{Deserialize, Serialize};

/// The pixel types of the tiles, for the app (which does not depend on `image` itself).
pub use image::{Rgba, RgbaImage};

pub const ORTHO_FORMAT: &str = "redes.ortofoto/1";
const MAGIC: &[u8; 8] = b"REDESORT";
const FORMAT_VERSION: u32 = 1;
const EXT: &str = "redes-ortofoto";
const HEADER_BYTES: usize = 8 + 4 + 4 + 8 + 32;
/// Inner side of a tile, in pixels of its level.
pub const TILE_PX: u32 = 256;
/// Pixels of the neighbours each tile carries on every side.
pub const BORDER_PX: u32 = 4;
/// Side of a stored tile: the inner tile and its border.
pub const SLOT_PX: u32 = TILE_PX + 2 * BORDER_PX;
const JPEG_QUALITY: u8 = 90;
/// An index larger than this is not an orthophoto's (a 100 000-pixel image has ~200 000 tiles).
const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
const TILE_ENTRY_BYTES: usize = 8 + 4 + 1 + 16;

/// What the `.redes` says of its orthophoto file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrthoDataRef {
    #[serde(rename = "formato")]
    pub format: String,
    #[serde(rename = "archivo", serialize_with = "serialize_file_name")]
    pub file: String,
    /// BLAKE3 of the file's index, which carries the hash of every tile.
    pub blake3: String,
    #[serde(rename = "niveles")]
    pub levels: u32,
    #[serde(rename = "teselas")]
    pub tiles: u32,
    pub bytes: u64,
}

thread_local! {
    /// The file name a save on this thread gives the orthophoto (the project's stem may change).
    static SAVED_NAME: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Runs `serialize` with `name` as the orthophoto file the project cites.
pub(crate) fn naming<R>(name: Option<String>, serialize: impl FnOnce() -> R) -> R {
    SAVED_NAME.with(|c| *c.borrow_mut() = name);
    let out = serialize();
    SAVED_NAME.with(|c| *c.borrow_mut() = None);
    out
}

fn serialize_file_name<S: serde::Serializer>(file: &str, s: S) -> Result<S::Ok, S::Error> {
    match SAVED_NAME.with(|c| c.borrow().clone()) {
        Some(name) => s.serialize_str(&name),
        None => s.serialize_str(file),
    }
}

fn invalid(what: impl std::fmt::Display) -> RedesError {
    redes_err!(OrthophotoInvalid, "{what}")
}

fn io_error(path: &Path, e: std::io::Error) -> RedesError {
    RedesError::io_at(path, &e)
}

fn stem_of(project: &Path) -> String {
    project
        .file_stem()
        .map_or_else(|| "proyecto".into(), |s| s.to_string_lossy().into_owned())
}

/// The file name of the orthophoto with index hash `hash` beside `project`.
pub fn file_name(project: &Path, hash: &str) -> String {
    format!("{}.{}.{EXT}", stem_of(project), short_hash(hash))
}

/// The first 16 characters of `hash`, which names its file; the whole text when it is shorter or
/// the cut would fall inside a character (a hash read from a `.redes` is not trusted, SEG-01).
fn short_hash(hash: &str) -> &str {
    hash.get(..16).unwrap_or(hash)
}

/// Where the orthophoto with index hash `hash` lives beside `project`.
pub fn path_beside(project: &Path, hash: &str) -> PathBuf {
    project.with_file_name(file_name(project, hash))
}

// ---------------------------------------------------------------------------------------------
// Placement and tiles

/// Where level 0 lies in the project's CRS: north-up, its first pixel's north-west corner and
/// the metres a pixel spans across (east) and down (south).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub west: f64,
    pub north: f64,
    pub px_x: f64,
    pub px_y: f64,
}

/// A tile of the pyramid: its level (0 is the delivered resolution) and its column and row
/// (row 0 is the north).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PhotoTile {
    pub level: u8,
    pub tx: u32,
    pub ty: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TileCodec {
    /// Every pixel transparent: nothing is stored and nothing drawn.
    Empty = 0,
    Jpeg = 1,
    Png = 2,
}

impl TileCodec {
    fn from_byte(b: u8) -> Option<TileCodec> {
        Some(match b {
            0 => TileCodec::Empty,
            1 => TileCodec::Jpeg,
            2 => TileCodec::Png,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TileEntry {
    offset: u64,
    len: u32,
    codec: TileCodec,
    hash: [u8; 16],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelInfo {
    pub width: u32,
    pub height: u32,
    pub tiles_x: u32,
    pub tiles_y: u32,
    first: u32,
}

impl LevelInfo {
    fn new(width: u32, height: u32, first: u32) -> LevelInfo {
        LevelInfo {
            width,
            height,
            tiles_x: width.div_ceil(TILE_PX).max(1),
            tiles_y: height.div_ceil(TILE_PX).max(1),
            first,
        }
    }

    fn tile_count(&self) -> u32 {
        self.tiles_x * self.tiles_y
    }
}

/// The sizes of every level of an image of `width` × `height`: halving until it fits one tile.
fn level_sizes(width: u32, height: u32) -> Vec<(u32, u32)> {
    let mut sizes = vec![(width.max(1), height.max(1))];
    while let Some(&(w, h)) = sizes.last()
        && (w > TILE_PX || h > TILE_PX)
    {
        sizes.push((w.div_ceil(2), h.div_ceil(2)));
    }
    sizes
}

/// The table of contents of an orthophoto file: placement, levels and tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct OrthoIndex {
    pub placement: Placement,
    pub levels: Vec<LevelInfo>,
    tiles: Vec<TileEntry>,
}

impl OrthoIndex {
    pub fn width(&self) -> u32 {
        self.levels[0].width
    }

    pub fn height(&self) -> u32 {
        self.levels[0].height
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    /// The one tile of the coarsest level.
    pub fn root(&self) -> PhotoTile {
        PhotoTile {
            level: (self.levels.len() - 1) as u8,
            tx: 0,
            ty: 0,
        }
    }

    fn entry(&self, t: PhotoTile) -> Option<&TileEntry> {
        let l = self.levels.get(t.level as usize)?;
        if t.tx >= l.tiles_x || t.ty >= l.tiles_y {
            return None;
        }
        self.tiles.get((l.first + t.ty * l.tiles_x + t.tx) as usize)
    }

    pub fn exists(&self, t: PhotoTile) -> bool {
        self.entry(t).is_some()
    }

    /// Every pixel of the tile is transparent (and so are all its descendants').
    pub fn is_empty(&self, t: PhotoTile) -> bool {
        self.entry(t).is_none_or(|e| e.codec == TileCodec::Empty)
    }

    /// Metres one pixel of `level` spans (the larger of its two sides).
    pub fn texel_m(&self, level: u8) -> f64 {
        self.placement.px_x.max(self.placement.px_y) * f64::from(1u32 << level)
    }

    /// West, south, east and north of the whole image in the project's CRS.
    pub fn extent(&self) -> [f64; 4] {
        let p = self.placement;
        [
            p.west,
            p.north - p.px_y * f64::from(self.height()),
            p.west + p.px_x * f64::from(self.width()),
            p.north,
        ]
    }

    /// West, south, east and north of a tile's inner square, clipped to the image.
    pub fn tile_extent(&self, t: PhotoTile) -> [f64; 4] {
        let p = self.placement;
        let scale = f64::from(1u32 << t.level);
        let (w, h) = (f64::from(self.width()), f64::from(self.height()));
        let side = f64::from(TILE_PX) * scale;
        let x0 = (f64::from(t.tx) * side).min(w);
        let x1 = (f64::from(t.tx + 1) * side).min(w);
        let y0 = (f64::from(t.ty) * side).min(h);
        let y1 = (f64::from(t.ty + 1) * side).min(h);
        [
            p.west + x0 * p.px_x,
            p.north - y1 * p.px_y,
            p.west + x1 * p.px_x,
            p.north - y0 * p.px_y,
        ]
    }

    /// The tiles of the next finer level under `t` that exist.
    pub fn children(&self, t: PhotoTile) -> Vec<PhotoTile> {
        if t.level == 0 {
            return Vec::new();
        }
        let level = t.level - 1;
        let mut out = Vec::with_capacity(4);
        for ty in [2 * t.ty, 2 * t.ty + 1] {
            for tx in [2 * t.tx, 2 * t.tx + 1] {
                let c = PhotoTile { level, tx, ty };
                if self.exists(c) {
                    out.push(c);
                }
            }
        }
        out
    }

    pub fn parent(&self, t: PhotoTile) -> Option<PhotoTile> {
        ((t.level as usize) + 1 < self.levels.len()).then_some(PhotoTile {
            level: t.level + 1,
            tx: t.tx / 2,
            ty: t.ty / 2,
        })
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for v in [
            self.placement.west,
            self.placement.north,
            self.placement.px_x,
            self.placement.px_y,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(self.levels.len() as u32).to_le_bytes());
        for l in &self.levels {
            out.extend_from_slice(&l.width.to_le_bytes());
            out.extend_from_slice(&l.height.to_le_bytes());
        }
        for t in &self.tiles {
            out.extend_from_slice(&t.offset.to_le_bytes());
            out.extend_from_slice(&t.len.to_le_bytes());
            out.push(t.codec as u8);
            out.extend_from_slice(&t.hash);
        }
        out
    }

    /// Reads an index, checking every count against the bytes there are and every tile against
    /// the payloads' length.
    fn parse(bytes: &[u8], payload_len: u64) -> Result<OrthoIndex, RedesError> {
        let mut r = Cursor { bytes, at: 0 };
        let placement = Placement {
            west: r.f64()?,
            north: r.f64()?,
            px_x: r.f64()?,
            px_y: r.f64()?,
        };
        let finite = [
            placement.west,
            placement.north,
            placement.px_x,
            placement.px_y,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite || placement.px_x <= 0.0 || placement.px_y <= 0.0 {
            return Err(invalid("ubicación de la imagen no válida"));
        }
        let level_count = r.u32()? as usize;
        if level_count == 0 || level_count > 32 || level_count * 8 > r.left() {
            return Err(invalid("número de niveles no válido"));
        }
        let mut levels = Vec::with_capacity(level_count);
        let mut first = 0u64;
        for _ in 0..level_count {
            let (w, h) = (r.u32()?, r.u32()?);
            let level = LevelInfo::new(w, h, first as u32);
            first += u64::from(level.tile_count());
            levels.push(level);
        }
        let expected = level_sizes(levels[0].width, levels[0].height);
        if expected.len() != levels.len()
            || expected
                .iter()
                .zip(&levels)
                .any(|(&(w, h), l)| (w, h) != (l.width, l.height))
        {
            return Err(invalid("los niveles no son los de la imagen"));
        }
        if first as usize * TILE_ENTRY_BYTES != r.left() {
            return Err(invalid("la tabla de teselas no tiene el largo esperado"));
        }
        let mut tiles = Vec::with_capacity(first as usize);
        for _ in 0..first {
            let offset = r.u64()?;
            let len = r.u32()?;
            let codec =
                TileCodec::from_byte(r.u8()?).ok_or_else(|| invalid("códec desconocido"))?;
            let hash = r.array::<16>()?;
            let empty_ok = codec != TileCodec::Empty || len == 0;
            if !empty_ok || offset.saturating_add(u64::from(len)) > payload_len {
                return Err(invalid("una tesela cae fuera del archivo"));
            }
            tiles.push(TileEntry {
                offset,
                len,
                codec,
                hash,
            });
        }
        Ok(OrthoIndex {
            placement,
            levels,
            tiles,
        })
    }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn left(&self) -> usize {
        self.bytes.len() - self.at
    }
    fn take(&mut self, n: usize) -> Result<&[u8], RedesError> {
        if n > self.left() {
            return Err(invalid("índice truncado"));
        }
        let s = &self.bytes[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], RedesError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8, RedesError> {
        Ok(u8::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Result<u32, RedesError> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Result<u64, RedesError> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    fn f64(&mut self) -> Result<f64, RedesError> {
        Ok(f64::from_le_bytes(self.array()?))
    }
}

// ---------------------------------------------------------------------------------------------
// Building the pyramid

/// The pyramid built in memory: its index and every tile's bytes, ready to write.
pub struct BuiltPyramid {
    pub index: OrthoIndex,
    payloads: Vec<Vec<u8>>,
    pub hash: blake3::Hash,
}

impl std::fmt::Debug for BuiltPyramid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuiltPyramid")
            .field("hash", &self.hash.to_hex().as_str())
            .field("tiles", &self.payloads.len())
            .finish()
    }
}

impl BuiltPyramid {
    pub fn file_bytes(&self) -> u64 {
        (HEADER_BYTES + self.index.to_bytes().len()) as u64
            + self.payloads.iter().map(|p| p.len() as u64).sum::<u64>()
    }
}

/// Cuts `level0` (placed by `placement`) into the pyramid: each level is encoded on every core
/// and then halved into the next, so only one full level and the next sit in memory.
pub fn build_pyramid(level0: RgbaImage, placement: Placement) -> Result<BuiltPyramid, RedesError> {
    let sizes = level_sizes(level0.width(), level0.height());
    let mut levels = Vec::with_capacity(sizes.len());
    let mut first = 0u32;
    for &(w, h) in &sizes {
        let l = LevelInfo::new(w, h, first);
        first += l.tile_count();
        levels.push(l);
    }
    let mut tiles = Vec::with_capacity(first as usize);
    let mut payloads = Vec::with_capacity(first as usize);
    let mut offset = 0u64;
    let mut image = level0;
    for (k, level) in levels.iter().enumerate() {
        for (codec, bytes) in encode_level(&image, level)? {
            let mut hash = [0u8; 16];
            hash.copy_from_slice(&blake3::hash(&bytes).as_bytes()[..16]);
            tiles.push(TileEntry {
                offset,
                len: bytes.len() as u32,
                codec,
                hash,
            });
            offset += bytes.len() as u64;
            payloads.push(bytes);
        }
        if k + 1 < levels.len() {
            image = halve(&image);
        }
    }
    let index = OrthoIndex {
        placement,
        levels,
        tiles,
    };
    let hash = blake3::hash(&index.to_bytes());
    Ok(BuiltPyramid {
        index,
        payloads,
        hash,
    })
}

fn encode_level(
    image: &RgbaImage,
    level: &LevelInfo,
) -> Result<Vec<(TileCodec, Vec<u8>)>, RedesError> {
    let count = level.tile_count() as usize;
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(count)
        .max(1);
    let per = count.div_ceil(workers);
    std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..workers)
            .map(|w| {
                scope.spawn(move || {
                    (w * per..((w + 1) * per).min(count))
                        .map(|i| {
                            let (tx, ty) = (i as u32 % level.tiles_x, i as u32 / level.tiles_x);
                            encode_tile(&cut_tile(image, tx, ty))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|j| j.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    })
}

/// The stored square of tile (`tx`, `ty`): its inner pixels and the border from the
/// neighbours; what falls outside the image is transparent.
pub fn cut_tile(image: &RgbaImage, tx: u32, ty: u32) -> RgbaImage {
    let mut out = RgbaImage::new(SLOT_PX, SLOT_PX);
    let x0 = i64::from(tx * TILE_PX) - i64::from(BORDER_PX);
    let y0 = i64::from(ty * TILE_PX) - i64::from(BORDER_PX);
    let (w, h) = (i64::from(image.width()), i64::from(image.height()));
    for y in 0..SLOT_PX {
        let sy = y0 + i64::from(y);
        if sy < 0 || sy >= h {
            continue;
        }
        for x in 0..SLOT_PX {
            let sx = x0 + i64::from(x);
            if sx < 0 || sx >= w {
                continue;
            }
            out.put_pixel(x, y, *image.get_pixel(sx as u32, sy as u32));
        }
    }
    out
}

fn encode_tile(tile: &RgbaImage) -> Result<(TileCodec, Vec<u8>), RedesError> {
    let alphas = tile.pixels().map(|p| p.0[3]);
    let (mut any, mut all) = (false, true);
    for a in alphas {
        any |= a > 0;
        all &= a == 255;
    }
    if !any {
        return Ok((TileCodec::Empty, Vec::new()));
    }
    let mut bytes = Vec::new();
    if all {
        let rgb: Vec<u8> = tile
            .pixels()
            .flat_map(|p| [p.0[0], p.0[1], p.0[2]])
            .collect();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
            .write_image(
                &rgb,
                tile.width(),
                tile.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| invalid(format!("tesela JPEG: {e}")))?;
        Ok((TileCodec::Jpeg, bytes))
    } else {
        image::codecs::png::PngEncoder::new_with_quality(
            &mut bytes,
            image::codecs::png::CompressionType::Fast,
            image::codecs::png::FilterType::Adaptive,
        )
        .write_image(
            tile.as_raw(),
            tile.width(),
            tile.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| invalid(format!("tesela PNG: {e}")))?;
        Ok((TileCodec::Png, bytes))
    }
}

/// Half the image across and down: each pixel the average of its 2 × 2, its colour weighted by
/// alpha so the transparent edge does not darken the photo; a missing pixel past an odd edge
/// counts as transparent.
pub fn halve(image: &RgbaImage) -> RgbaImage {
    let (w, h) = (image.width(), image.height());
    let (nw, nh) = (w.div_ceil(2).max(1), h.div_ceil(2).max(1));
    let mut out = RgbaImage::new(nw, nh);
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (sx, sy) = (2 * x + dx, 2 * y + dy);
                if sx >= w || sy >= h {
                    continue;
                }
                let p = image.get_pixel(sx, sy).0;
                let a = u32::from(p[3]);
                for k in 0..3 {
                    sum[k] += u32::from(p[k]) * a;
                }
                sum[3] += a;
            }
            let mean = |c: u32| (c + sum[3] / 2).checked_div(sum[3]).unwrap_or(0) as u8;
            let px = [
                mean(sum[0]),
                mean(sum[1]),
                mean(sum[2]),
                ((sum[3] + 2) / 4) as u8,
            ];
            out.put_pixel(x, y, image::Rgba(px));
        }
    }
    out
}

/// What the project cites of a pyramid not saved yet: the save names its file after the
/// `.redes` it writes.
pub fn unsaved_ref(built: &BuiltPyramid) -> OrthoDataRef {
    let hex = built.hash.to_hex().to_string();
    OrthoDataRef {
        format: ORTHO_FORMAT.into(),
        file: file_name(Path::new(""), &hex),
        blake3: hex,
        levels: built.index.levels.len() as u32,
        tiles: built.index.tile_count() as u32,
        bytes: built.file_bytes(),
    }
}

/// Writes the pyramid beside `project` (unless that content is there already) and returns what
/// the `.redes` cites.
pub fn store(
    storage: &dyn Storage,
    project: &Path,
    built: &BuiltPyramid,
) -> Result<OrthoDataRef, RedesError> {
    let hex = built.hash.to_hex().to_string();
    let path = path_beside(project, &hex);
    if !header_matches(storage, &path, built.file_bytes(), built.hash.as_bytes()) {
        let index = built.index.to_bytes();
        storage
            .write_with(&path, &mut |w: &mut dyn Write| {
                w.write_all(MAGIC)?;
                w.write_all(&FORMAT_VERSION.to_le_bytes())?;
                w.write_all(&0u32.to_le_bytes())?;
                w.write_all(&(index.len() as u64).to_le_bytes())?;
                w.write_all(built.hash.as_bytes())?;
                w.write_all(&index)?;
                built.payloads.iter().try_for_each(|p| w.write_all(p))
            })
            .map_err(|e| io_error(&path, e))?;
    }
    Ok(OrthoDataRef {
        format: ORTHO_FORMAT.into(),
        file: file_name(project, &hex),
        blake3: hex,
        levels: built.index.levels.len() as u32,
        tiles: built.index.tile_count() as u32,
        bytes: built.file_bytes(),
    })
}

/// The file at `path` is this pyramid: its header says so and it has all its `bytes`, so a partial
/// copy with a good header is written again (audit DAT-06).
fn header_matches(storage: &dyn Storage, path: &Path, bytes: u64, hash: &[u8; 32]) -> bool {
    if storage.len(path).ok() != Some(bytes) {
        return false;
    }
    let Ok(mut f) = storage.open(path) else {
        return false;
    };
    let mut header = [0u8; HEADER_BYTES];
    f.read_exact(&mut header).is_ok() && &header[..8] == MAGIC && &header[24..56] == hash
}

/// Puts the orthophoto `cited` beside `project`: nothing if it is there, else a copy (by
/// temporary and rename) of `opened`, the file the project holds open, which still reads after a
/// save removed its name (undoing an import already saved, audit DAT-02). Returns the file name to
/// cite; `None` when the photo was already missing on opening (`problem` says so) and the `.redes`
/// keeps citing it as it was. A copy that fails is an error, so the `.redes` is not written citing
/// a file that is not there. An unreadable hash names no file: the photo is cited as it was, as it
/// opened (audit SEG-01, DAT-12).
pub fn place_beside(
    storage: &dyn Storage,
    project: &Path,
    cited: &OrthoDataRef,
    opened: Option<&OrthoStore>,
) -> Result<Option<String>, RedesError> {
    let Some(hash) = parse_hex(&cited.blake3) else {
        return Ok(None);
    };
    let target = path_beside(project, &cited.blake3);
    let name = file_name(project, &cited.blake3);
    if header_matches(storage, &target, cited.bytes, &hash) {
        return Ok(Some(name));
    }
    let Some(opened) = opened else {
        return Ok(None);
    };
    storage
        .write_with(&target, &mut |w: &mut dyn Write| opened.copy_whole(w))
        .map_err(|e| io_error(&target, e))?;
    if !header_matches(storage, &target, cited.bytes, &hash) {
        return Err(invalid(format!(
            "la copia de la ortofoto en {} no quedó completa; no se guarda el proyecto",
            target.display()
        )));
    }
    Ok(Some(name))
}

/// Removes the orthophoto files of `project`'s stem other than the one with hash `keep`. With an
/// unreadable `keep` none is removed: which file is the cited photo cannot be told (DAT-12).
pub fn remove_stale(storage: &dyn Storage, project: &Path, keep: Option<&str>) {
    if keep.is_some_and(|hash| parse_hex(hash).is_none()) {
        return;
    }
    let dir = folder_of(project);
    let Ok(entries) = storage.entries(dir) else {
        return;
    };
    let stem = stem_of(project);
    let kept = keep.map(short_hash);
    for entry in entries {
        let name = entry
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(rest) = name
            .strip_prefix(stem.as_str())
            .and_then(|r| r.strip_prefix('.'))
        else {
            continue;
        };
        let Some((hash, ext)) = rest.split_once('.') else {
            continue;
        };
        let ours = ext == EXT && hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        if ours && kept != Some(hash) {
            let _ = storage.remove(&entry);
        }
    }
}

fn parse_hex(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

// ---------------------------------------------------------------------------------------------
// Reading

/// An opened orthophoto file: its index in memory and each tile read when asked.
pub struct OrthoStore {
    pub path: PathBuf,
    pub index: OrthoIndex,
    payload_start: u64,
    file: Mutex<Box<dyn StoredFile>>,
    coarse: OnceLock<Option<Arc<CoarsePhoto>>>,
}

impl std::fmt::Debug for OrthoStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OrthoStore")
            .field("path", &self.path)
            .field("index", &self.index)
            .field("payload_start", &self.payload_start)
            .finish_non_exhaustive()
    }
}

impl OrthoStore {
    /// Writes the whole file, from its first byte, to `w`.
    fn copy_whole(&self, w: &mut dyn Write) -> std::io::Result<()> {
        let mut f = self
            .file
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f.seek(SeekFrom::Start(0))?;
        std::io::copy(&mut *f, w).map(|_| ())
    }

    /// Opens `path` and checks it is the file the project cites (`hash`): magic, version, the
    /// index's hash and every tile's place. The tiles' own hashes are checked as they are read.
    pub fn open(storage: &dyn Storage, path: &Path, hash: &str) -> Result<OrthoStore, RedesError> {
        let mut file = storage
            .open(path)
            .map_err(|e| invalid(format!("falta el archivo {}: {e}", path.display())))?;
        let total = file.seek(SeekFrom::End(0)).unwrap_or(0);
        file.seek(SeekFrom::Start(0))
            .map_err(|_| invalid("cabecera truncada"))?;
        let mut header = [0u8; HEADER_BYTES];
        file.read_exact(&mut header)
            .map_err(|_| invalid("cabecera truncada"))?;
        if &header[..8] != MAGIC {
            return Err(invalid("no es un archivo redes.ortofoto"));
        }
        let version = Cursor {
            bytes: &header,
            at: 8,
        }
        .u32()?;
        if version != FORMAT_VERSION {
            return Err(invalid(format!(
                "versión {version}; esta app lee la {FORMAT_VERSION}"
            )));
        }
        let index_len = Cursor {
            bytes: &header,
            at: 16,
        }
        .u64()?;
        if index_len > MAX_INDEX_BYTES || HEADER_BYTES as u64 + index_len > total {
            return Err(invalid("índice truncado o desmedido"));
        }
        let mut index = vec![0u8; index_len as usize];
        file.read_exact(&mut index)
            .map_err(|_| invalid("índice truncado"))?;
        let computed = blake3::hash(&index);
        if computed.as_bytes()[..] != header[24..56] {
            return Err(invalid("el índice no cuadra con su hash: archivo dañado"));
        }
        if computed.to_hex().as_str() != hash {
            return Err(invalid(
                "es de otra ortofoto (el hash no es el que cita el .redes)",
            ));
        }
        let payload_start = HEADER_BYTES as u64 + index_len;
        let index = OrthoIndex::parse(&index, total - payload_start)?;
        Ok(OrthoStore {
            path: path.to_path_buf(),
            index,
            payload_start,
            file: Mutex::new(file),
            coarse: OnceLock::new(),
        })
    }

    /// The stored square of tile `t` ([`SLOT_PX`] a side), or `None` for an empty tile.
    pub fn read_tile(&self, t: PhotoTile) -> Result<Option<RgbaImage>, RedesError> {
        let entry = *self
            .index
            .entry(t)
            .ok_or_else(|| invalid("tesela inexistente"))?;
        if entry.codec == TileCodec::Empty {
            return Ok(None);
        }
        let mut bytes = vec![0u8; entry.len as usize];
        {
            let mut f = self.file.lock().map_err(|_| invalid("archivo bloqueado"))?;
            f.seek(SeekFrom::Start(self.payload_start + entry.offset))
                .and_then(|_| f.read_exact(&mut bytes))
                .map_err(|e| invalid(format!("tesela ilegible: {e}")))?;
        }
        if blake3::hash(&bytes).as_bytes()[..16] != entry.hash {
            return Err(invalid("una tesela no cuadra con su hash: archivo dañado"));
        }
        let format = match entry.codec {
            TileCodec::Jpeg => image::ImageFormat::Jpeg,
            _ => image::ImageFormat::Png,
        };
        let decoded = image::load_from_memory_with_format(&bytes, format)
            .map_err(|e| invalid(format!("tesela ilegible: {e}")))?
            .into_rgba8();
        if decoded.dimensions() != (SLOT_PX, SLOT_PX) {
            return Err(invalid("tesela de otro tamaño"));
        }
        Ok(Some(decoded))
    }

    /// The whole image at the finest level no wider or taller than `max_side` pixels, for the
    /// painter (built once).
    pub fn coarse(&self, max_side: u32) -> Option<Arc<CoarsePhoto>> {
        self.coarse
            .get_or_init(|| self.compose_coarse(max_side).ok().map(Arc::new))
            .clone()
    }

    fn compose_coarse(&self, max_side: u32) -> Result<CoarsePhoto, RedesError> {
        let levels = &self.index.levels;
        let level = levels
            .iter()
            .position(|l| l.width.max(l.height) <= max_side.max(1))
            .unwrap_or(levels.len() - 1);
        let info = levels[level];
        let mut image = RgbaImage::new(info.width, info.height);
        for ty in 0..info.tiles_y {
            for tx in 0..info.tiles_x {
                let t = PhotoTile {
                    level: level as u8,
                    tx,
                    ty,
                };
                let Some(tile) = self.read_tile(t)? else {
                    continue;
                };
                for y in 0..TILE_PX {
                    for x in 0..TILE_PX {
                        let (ix, iy) = (tx * TILE_PX + x, ty * TILE_PX + y);
                        if ix < info.width && iy < info.height {
                            image.put_pixel(ix, iy, *tile.get_pixel(x + BORDER_PX, y + BORDER_PX));
                        }
                    }
                }
            }
        }
        let scale = f64::from(1u32 << level);
        let p = self.index.placement;
        Ok(CoarsePhoto {
            placement: Placement {
                px_x: p.px_x * scale,
                px_y: p.px_y * scale,
                ..p
            },
            image,
        })
    }
}

/// The whole orthophoto at one coarse level, for the painter.
#[derive(Debug)]
pub struct CoarsePhoto {
    pub placement: Placement,
    pub image: RgbaImage,
}

impl CoarsePhoto {
    /// The photo at (`e`, `n`) in the project's CRS, bilinear: linear RGB and coverage (0 off the
    /// image or where it is transparent).
    pub fn sample(&self, e: f64, n: f64) -> [f32; 4] {
        let p = self.placement;
        let u = (e - p.west) / p.px_x - 0.5;
        let v = (p.north - n) / p.px_y - 0.5;
        let (w, h) = (self.image.width() as i64, self.image.height() as i64);
        if !(u.is_finite() && v.is_finite()) || u < -0.5 || v < -0.5 {
            return [0.0; 4];
        }
        if u > w as f64 - 0.5 || v > h as f64 - 0.5 {
            return [0.0; 4];
        }
        let (x0, y0) = (u.floor() as i64, v.floor() as i64);
        let (fx, fy) = ((u - x0 as f64) as f32, (v - y0 as f64) as f32);
        let mut acc = [0f32; 4];
        for (dx, dy, wgt) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let (x, y) = ((x0 + dx).clamp(0, w - 1), (y0 + dy).clamp(0, h - 1));
            let px = self.image.get_pixel(x as u32, y as u32).0;
            let a = f32::from(px[3]) / 255.0;
            for k in 0..3 {
                acc[k] += srgb_to_linear(px[k]) * a * wgt;
            }
            acc[3] += a * wgt;
        }
        if acc[3] <= 1e-6 {
            return [0.0; 4];
        }
        [acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3], acc[3]]
    }
}

/// An 8-bit sRGB channel as linear light, as the GPU's `*Srgb` texture reads it.
pub fn srgb_to_linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// What the `.redes` keeps of its orthophoto (the pixels are in its own file).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Orthophoto {
    /// The delivered image's file name.
    #[serde(rename = "fuente")]
    pub source: String,
    /// `png + world file`, `jpg + world file`, `geotiff`…
    #[serde(rename = "formato_origen")]
    pub source_format: String,
    /// The CRS the image was declared in.
    pub crs: String,
    /// The reprojection to the project's CRS, when there was one.
    #[serde(
        rename = "reproyeccion",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub reprojection: Option<String>,
    /// How the pixels were placed: as delivered, or resampled (and how exactly).
    #[serde(rename = "remuestreo")]
    pub resampling: String,
    /// West, south, east and north in the project's CRS.
    #[serde(rename = "extension")]
    pub extent: [f64; 4],
    /// Metres a pixel spans across and down, in the project's CRS.
    #[serde(rename = "m_por_px")]
    pub metres_per_px: [f64; 2],
    #[serde(rename = "ancho_px")]
    pub width_px: u32,
    #[serde(rename = "alto_px")]
    pub height_px: u32,
    /// What the user should know of it (a synthetic image says so here).
    #[serde(rename = "nota", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(rename = "datos")]
    pub data: OrthoDataRef,
    /// The opened file, shared by every clone of the project; `None` until opened or when it is
    /// missing or damaged (then `problem` says why).
    #[serde(skip)]
    pub store: Option<Arc<OrthoStore>>,
    /// The tiles of an import not saved yet: the save writes them beside the `.redes`, since the
    /// import itself writes no file (F15-14d).
    #[serde(skip)]
    pub pending: Option<Arc<BuiltPyramid>>,
    #[serde(skip)]
    pub problem: Option<String>,
}

impl Orthophoto {
    /// Opens its file beside `project`; a missing or damaged one is recorded, not fatal: the
    /// project opens without the photo and says why.
    pub fn open_beside(&mut self, storage: &dyn Storage, project: &Path) {
        // The hash names the file: one that is not 64 hex digits is not cut into a name (audit
        // SEG-01).
        if parse_hex(&self.data.blake3).is_none() {
            self.store = None;
            self.problem = Some(invalid("hash de la ortofoto ilegible").to_string());
            return;
        }
        let path = path_beside(project, &self.data.blake3);
        // A file of another size than cited is not opened: a save into this folder would copy it
        // onto itself and refuse every later save as an incomplete copy (audit DAT-09).
        if let Ok(len) = storage.len(&path)
            && len != self.data.bytes
        {
            self.store = None;
            self.problem = Some(
                invalid(format!(
                    "el archivo {} mide {len} bytes y el .redes cita {} bytes",
                    path.display(),
                    self.data.bytes
                ))
                .to_string(),
            );
            return;
        }
        match OrthoStore::open(storage, &path, &self.data.blake3) {
            Ok(store) => {
                self.store = Some(Arc::new(store));
                self.problem = None;
            }
            Err(e) => {
                self.store = None;
                self.problem = Some(e.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests;
