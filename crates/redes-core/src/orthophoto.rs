//! An orthophoto draped on the terrain (F21-03), presentation only (D21, D4).
//!
//! The user brings a georeferenced image: a PNG or JPEG with its world file (`.pgw`, `.jgw`,
//! `.wld`…), or a GeoTIFF whose tags say where it lies. Its CRS is declared (the GeoTIFF's keys
//! or `--crs`), never assumed (D25). The import places the image north-up in the project's CRS:
//! untouched when it already is (same CRS, no rotation), else resampled once through a grid of
//! exactly reprojected control points. The import reads only through [`Fuentes`] and keeps the
//! tiles in memory; the save writes them to their own file beside the `.redes`
//! ([`crate::ortho_file`], F15-14d). The views draw it over the terrain and nothing else reads it: heights,
//! the profile, `validar`, quantities and exports do not change.

use crate::error::RedesError;
use crate::redes_err;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::RgbaImage;
use serde::Serialize;

use crate::crs::{Crs, Reprojection};
use crate::geom::P2;
use crate::ingest::SourceCrs;
use crate::model::{Fuente, Project};
use crate::ortho_file::{self, Placement};
use crate::sources::Fuentes;

/// Largest image the import decodes, in pixels: 600 M (≈ 24 500 × 24 500) take ~4 GB while the
/// pyramid is cut, inside the 6 GB of the reference machine.
pub const MAX_PIXELS: u64 = 600_000_000;
/// Control points of the resampling: one every this many output pixels, reprojected exactly.
pub const CONTROL_STEP_PX: u32 = 16;
/// Side, in pixels, of the coarse image the painter samples.
pub const PAINTER_SIDE_PX: u32 = 2048;

// ---------------------------------------------------------------------------------------------
// Georeference

/// Pixel to map, as a world file says it: `x = a·col + b·row + c`, `y = d·col + e·row + f`,
/// with (`col`, `row`) the centre of a pixel counted from the upper-left one (whose centre is
/// (`c`, `f`)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Georef {
    pub a: f64,
    pub d: f64,
    pub b: f64,
    pub e: f64,
    pub c: f64,
    pub f: f64,
}

impl Georef {
    /// The six numbers of a world file, one per line, in its order: A, D, B, E, C, F.
    pub fn parse_world_file(text: &str) -> Result<Georef, RedesError> {
        let numbers: Vec<f64> = text
            .split_whitespace()
            .map(|t| t.replace(',', ".").parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| georef_error("el world file no son seis números"))?;
        let [a, d, b, e, c, f] = numbers[..] else {
            return Err(georef_error(format!(
                "el world file trae {} números y son seis (A, D, B, E, C, F)",
                numbers.len()
            )));
        };
        Georef { a, d, b, e, c, f }.checked()
    }

    fn checked(self) -> Result<Georef, RedesError> {
        let all = [self.a, self.d, self.b, self.e, self.c, self.f];
        if !all.iter().all(|v| v.is_finite()) {
            return Err(georef_error("la georreferencia trae valores no finitos"));
        }
        if self.det().abs() < 1e-18 {
            return Err(georef_error(
                "el tamaño de píxel es nulo o degenerado (A·E − B·D = 0)",
            ));
        }
        Ok(self)
    }

    fn det(&self) -> f64 {
        self.a * self.e - self.b * self.d
    }

    /// Map coordinates of the image point (`u`, `v`), in pixels from the upper-left corner of
    /// the image (the first pixel's centre is (0.5, 0.5)).
    pub fn to_map(&self, u: f64, v: f64) -> (f64, f64) {
        let (col, row) = (u - 0.5, v - 0.5);
        (
            self.a * col + self.b * row + self.c,
            self.d * col + self.e * row + self.f,
        )
    }

    /// The image point of map coordinates (`x`, `y`): the inverse of [`Georef::to_map`].
    pub fn to_image(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = (x - self.c, y - self.f);
        let det = self.det();
        let col = (self.e * dx - self.b * dy) / det;
        let row = (self.a * dy - self.d * dx) / det;
        (col + 0.5, row + 0.5)
    }

    /// North-up with square or rectangular pixels: no rotation and rows going south.
    pub fn is_north_up(&self) -> bool {
        self.b == 0.0 && self.d == 0.0 && self.a > 0.0 && self.e < 0.0
    }
}

/// The map coordinates of the four outer corners of a `w` × `h` image.
fn image_corners(georef: &Georef, w: u32, h: u32) -> [(f64, f64); 4] {
    let (w, h) = (f64::from(w), f64::from(h));
    [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(u, v)| georef.to_map(u, v))
}

fn georef_error(what: impl std::fmt::Display) -> RedesError {
    redes_err!(OrthophotoGeoref, "{what}")
}

fn image_error(what: impl std::fmt::Display) -> RedesError {
    redes_err!(Orthophoto, "{what}")
}

/// The world file of `image`, if one sits beside it: `.pgw`/`.jgw`/`.tfw` (first and last
/// letter of the extension and `w`), the extension plus `w` (`.pngw`, `.jpgw`), or `.wld`.
pub fn world_file_beside(fuentes: &dyn Fuentes, image: &Path) -> Option<PathBuf> {
    let ext = image.extension()?.to_string_lossy().to_ascii_lowercase();
    let mut candidates = Vec::new();
    if let (Some(first), Some(last)) = (ext.chars().next(), ext.chars().last()) {
        candidates.push(format!("{first}{last}w"));
    }
    candidates.push(format!("{ext}w"));
    candidates.push("wld".into());
    candidates
        .into_iter()
        .flat_map(|c| [c.clone(), c.to_ascii_uppercase()])
        .map(|c| image.with_extension(c))
        .find(|p| fuentes.existe(p))
}

/// What a GeoTIFF says of itself: its georeference and, if it names one, its CRS.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoTiffTags {
    pub georef: Option<Georef>,
    pub crs: Option<String>,
    /// The `GDAL_NODATA` value: pixels whose every colour band holds it are no image (RD-T7).
    pub nodata: Option<f64>,
}

const PROJECTED_CS_KEY: u16 = 3072;
const GEOGRAPHIC_CS_KEY: u16 = 2048;
const MODEL_TYPE_KEY: u16 = 1024;
const RASTER_TYPE_KEY: u16 = 1025;
const USER_DEFINED: u16 = 32767;
const PIXEL_IS_POINT: u16 = 2;

/// Reads the GeoTIFF tags of `path`: `ModelTransformation`, or `ModelPixelScale` with
/// `ModelTiepoint`, and the EPSG code of its `GeoKeyDirectory` (a user-defined CRS gives none:
/// declare it with `--crs`).
pub fn read_geotiff_tags(fuentes: &dyn Fuentes, path: &Path) -> Result<GeoTiffTags, RedesError> {
    use tiff::tags::Tag;
    let mut dec = tiff::decoder::Decoder::new(fuentes.abrir(path)?)
        .map_err(|e| image_error(format!("TIFF ilegible: {e}")))?;
    let mut f64s =
        |tag: Tag| -> Option<Vec<f64>> { dec.find_tag(tag).ok().flatten()?.into_f64_vec().ok() };
    let scale = f64s(Tag::ModelPixelScaleTag);
    let tie = f64s(Tag::ModelTiepointTag);
    let matrix = f64s(Tag::ModelTransformationTag);
    let keys: Vec<u16> = dec
        .find_tag(Tag::GeoKeyDirectoryTag)
        .ok()
        .flatten()
        .and_then(|v| v.into_u16_vec().ok())
        .unwrap_or_default();
    let key = |id: u16| {
        keys.get(4..)?
            .chunks_exact(4)
            .find(|k| k[0] == id && k[1] == 0)
            .map(|k| k[3])
    };
    // PixelIsPoint: the tie point is a pixel's centre, not its corner.
    let shift = if key(RASTER_TYPE_KEY) == Some(PIXEL_IS_POINT) {
        0.5
    } else {
        0.0
    };
    let georef = match (matrix, scale, tie) {
        (Some(m), _, _) if m.len() >= 8 => Some(Georef {
            a: m[0],
            b: m[1],
            c: m[0] * (0.5 - shift) + m[1] * (0.5 - shift) + m[3],
            d: m[4],
            e: m[5],
            f: m[4] * (0.5 - shift) + m[5] * (0.5 - shift) + m[7],
        }),
        (_, Some(s), Some(t)) if s.len() >= 2 && t.len() >= 6 => Some(Georef {
            a: s[0],
            b: 0.0,
            c: t[3] + (0.5 - shift - t[0]) * s[0],
            d: 0.0,
            e: -s[1],
            f: t[4] - (0.5 - shift - t[1]) * s[1],
        }),
        _ => None,
    };
    let georef = georef.map(Georef::checked).transpose()?;
    let projected = key(PROJECTED_CS_KEY).filter(|&c| c != 0 && c != USER_DEFINED);
    let geographic = (key(MODEL_TYPE_KEY) == Some(2))
        .then(|| key(GEOGRAPHIC_CS_KEY))
        .flatten()
        .filter(|&c| c != 0 && c != USER_DEFINED);
    let nodata = match dec.find_tag(Tag::GdalNodata).ok().flatten() {
        None => None,
        Some(value) => Some(parse_nodata(&value.into_string().unwrap_or_default())?),
    };
    Ok(GeoTiffTags {
        georef,
        crs: projected.or(geographic).map(|c| format!("EPSG:{c}")),
        nodata,
    })
}

/// The `GDAL_NODATA` text: one number for every band, as GDAL writes it. A value that is not a
/// number is refused rather than ignored: the border would show as image.
fn parse_nodata(text: &str) -> Result<f64, RedesError> {
    let trimmed = text.trim().trim_end_matches('\0').trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "nan" => Ok(f64::NAN),
        _ => trimmed.parse::<f64>().map_err(|_| {
            image_error(format!(
                "la etiqueta GDAL_NODATA vale «{trimmed}» y no es un número; corríjala en origen (gdal_edit -a_nodata) o quítela (gdal_edit -unsetnodata)"
            ))
        }),
    }
}

/// Clears the pixels whose every colour band holds `nodata` (GDAL's nodata on each band): they
/// are where the delivery has no image, not black ground. Returns how many there were.
fn clear_nodata(decoded: &image::DynamicImage, rgba: &mut RgbaImage, nodata: f64) -> u64 {
    let bands = usize::from(decoded.color().channel_count());
    let colour_bands = bands - usize::from(decoded.color().has_alpha());
    let is_nodata = |v: f64| v == nodata || (nodata.is_nan() && v.is_nan());
    if let Some(s) = decoded.as_flat_samples_u8() {
        clear_where(s.samples, bands, colour_bands, rgba, |v| {
            is_nodata(f64::from(v))
        })
    } else if let Some(s) = decoded.as_flat_samples_u16() {
        clear_where(s.samples, bands, colour_bands, rgba, |v| {
            is_nodata(f64::from(v))
        })
    } else if let Some(s) = decoded.as_flat_samples_f32() {
        clear_where(s.samples, bands, colour_bands, rgba, |v| {
            is_nodata(f64::from(v))
        })
    } else {
        0
    }
}

fn clear_where<T: Copy>(
    samples: &[T],
    bands: usize,
    colour_bands: usize,
    rgba: &mut RgbaImage,
    is_nodata: impl Fn(T) -> bool,
) -> u64 {
    let mut cleared = 0;
    for (pixel, out) in samples.chunks_exact(bands).zip(rgba.pixels_mut()) {
        if pixel[..colour_bands].iter().all(|&v| is_nodata(v)) {
            out.0 = [0; 4];
            cleared += 1;
        }
    }
    cleared
}

fn is_tiff(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| e == "tif" || e == "tiff")
}

// ---------------------------------------------------------------------------------------------
// The project's record

pub use crate::ortho_file::Orthophoto;

impl Orthophoto {
    /// The line the legend and the inspector show: source, resolution and CRS.
    pub fn summary(&self) -> String {
        format!(
            "{} · {} m/px · {}",
            self.source,
            fmt_resolution(self.metres_per_px[0].max(self.metres_per_px[1])),
            self.crs
        )
    }
}

/// A resolution with the decimals that matter: 0.25, 0.1, 1.5…
pub fn fmt_resolution(m: f64) -> String {
    let s = format!("{m:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

/// How the views draw the orthophoto (`vista_terreno.ortofoto`): in `base` with the rest of the
/// look (F15-14c).
pub use crate::base::PhotoSettings;

/// The ground's colour with the photo over it: the photo (linear RGB, coverage) mixed over the
/// terrain's `base` by its coverage times the opacity; with shading the hillshade's brightness
/// darkens both, without it only the terrain under the photo. The GPU's `terrain_colour` does
/// the same.
pub fn colour_with_photo(
    base: [f32; 3],
    brightness: f32,
    photo: [f32; 4],
    settings: &PhotoSettings,
) -> [f32; 3] {
    let a = (photo[3] * settings.opacity as f32).clamp(0.0, 1.0);
    std::array::from_fn(|k| {
        let c = if settings.shading {
            (base[k] + (photo[k] - base[k]) * a) * brightness
        } else {
            base[k] * brightness * (1.0 - a) + photo[k] * a
        };
        c.min(1.0)
    })
}

// ---------------------------------------------------------------------------------------------
// Import

/// What `redes importar ortofoto` asks for.
#[derive(Clone, Debug)]
pub struct OrthoRequest {
    pub image: PathBuf,
    /// The world file; `None`: beside the image, or the GeoTIFF's tags.
    pub world: Option<PathBuf>,
    pub crs: SourceCrs,
    /// What the project should say of the image (a synthetic one says so).
    pub note: Option<String>,
}

/// The import's report, for the envelope.
#[derive(Clone, Debug, Serialize)]
pub struct OrthoReport {
    #[serde(rename = "fuente")]
    pub source: String,
    #[serde(rename = "formato_origen")]
    pub source_format: String,
    #[serde(rename = "georreferencia")]
    pub georeference: String,
    #[serde(rename = "crs_declarado")]
    pub declared_crs: String,
    #[serde(rename = "crs_proyecto")]
    pub project_crs: String,
    #[serde(rename = "reproyeccion")]
    pub reprojection: Option<String>,
    #[serde(rename = "remuestreo")]
    pub resampling: String,
    /// Largest distance, in pixels, between the control grid and the exact reprojection at the
    /// centre of its cells; `None` when nothing was resampled.
    #[serde(rename = "error_remuestreo_px")]
    pub resampling_error_px: Option<f64>,
    #[serde(rename = "ancho_px_entrega")]
    pub source_width_px: u32,
    #[serde(rename = "alto_px_entrega")]
    pub source_height_px: u32,
    /// The GeoTIFF's `GDAL_NODATA`, when it declares one (RD-T7); `NaN` serialises as `null`.
    #[serde(rename = "sin_dato", skip_serializing_if = "Option::is_none")]
    pub nodata: Option<f64>,
    /// Delivered pixels left transparent because every colour band held `GDAL_NODATA`.
    #[serde(rename = "px_sin_dato")]
    pub nodata_px: u64,
    #[serde(rename = "ancho_px")]
    pub width_px: u32,
    #[serde(rename = "alto_px")]
    pub height_px: u32,
    #[serde(rename = "m_por_px")]
    pub metres_per_px: [f64; 2],
    #[serde(rename = "extension")]
    pub extent: [f64; 4],
    #[serde(rename = "niveles")]
    pub levels: u32,
    #[serde(rename = "teselas")]
    pub tiles: u32,
    #[serde(rename = "bytes_archivo")]
    pub file_bytes: u64,
    #[serde(rename = "archivo")]
    pub file: Option<String>,
    /// Share of the terrain (sampled on a 64 × 64 grid over its surface) the photo covers;
    /// `None` without terrain.
    #[serde(rename = "cobertura_terreno")]
    pub terrain_coverage: Option<f64>,
    /// Network points (nodes and vertices of the links) off the photo, and the first codes.
    #[serde(rename = "red_fuera")]
    pub network_outside: usize,
    #[serde(rename = "red_fuera_codigos")]
    pub network_outside_codes: Vec<String>,
    #[serde(rename = "reemplaza")]
    pub replaces: Option<String>,
    #[serde(rename = "segundos")]
    pub seconds: f64,
    #[serde(skip)]
    pub warnings: Vec<(&'static str, String)>,
}

/// Warning codes of the import, for `redes esquema`.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[
    (
        "W_ORTOFOTO_NO_CUBRE_TERRENO",
        "importar ortofoto: la imagen no cubre todo el terreno; lo que queda fuera se ve con el color del terreno",
        0,
    ),
    (
        "W_ORTOFOTO_NO_CUBRE_RED",
        "importar ortofoto: puntos de la red (nodos o vértices de tramos) caen fuera de la imagen o donde es transparente",
        0,
    ),
    (
        "W_ORTOFOTO_SIN_TERRENO",
        "importar ortofoto: el proyecto no tiene terreno; la ortofoto se dibuja sobre el terreno y no se verá hasta importar la topografía",
        0,
    ),
];

/// Imports the orthophoto of `req` into `p`, reading the image and its world file through
/// `fuentes`. The tiles stay in memory until the project is saved, which writes them beside the
/// `.redes` (F15-14d); the journal entry is `aplicar`'s. Errors: `E_ORTOFOTO`,
/// `E_ORTOFOTO_GEORREF`, `E_ORTOFOTO_GRANDE`, `E_CRS`, `E_IO_NOT_FOUND`.
pub fn import_orthophoto(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    req: &OrthoRequest,
) -> Result<OrthoReport, RedesError> {
    let started = std::time::Instant::now();
    if !fuentes.existe(&req.image) {
        return Err(redes_err!(
            IoNotFound,
            "no existe la imagen {}",
            req.image.display()
        ));
    }
    let source_name = req
        .image
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (georef, declared_in_file, georeference) = source_georef(fuentes, req)?;
    let given = SourceCrs {
        keep_project_crs: true,
        ..req.crs.clone()
    };
    let declared = resolve_declaration(declared_in_file.as_deref(), given.crs.as_deref())?;
    let incoming = crate::ingest::incoming_crs(
        p,
        declared.as_deref().unwrap_or(""),
        "",
        None,
        &SourceCrs {
            crs: None,
            ..given.clone()
        },
        "la ortofoto",
    )?;
    let nodata = if is_tiff(&req.image) {
        read_geotiff_tags(fuentes, &req.image)?.nodata
    } else {
        None
    };
    let (source_image, nodata_px, conversion) = decode_image(fuentes, &req.image, nodata)?;
    let (source_w, source_h) = source_image.dimensions();
    let corners = image_corners(&georef, source_w, source_h);
    crate::ingest::check_area_of_use(
        &incoming.reprojection.source,
        || corners.iter().map(|&(e, n)| ("esquina de la imagen", e, n)),
        "la ortofoto",
    )?;
    let reprojection = &incoming.reprojection;
    let placed = place_image(source_image, &georef, reprojection, req)?;
    let (width, height) = placed.image.dimensions();
    let coverage = terrain_coverage(p, &placed);
    let (outside, outside_codes) = network_outside(p, &placed);
    let placement = placed.placement;
    let built = ortho_file::build_pyramid(placed.image, placement)?;
    let data = ortho_file::unsaved_ref(&built);
    let extent = built.index.extent();
    let warnings = import_warnings(p, &incoming, coverage, outside, &outside_codes);
    let resolution = [placement.px_x, placement.px_y];
    let report = OrthoReport {
        source: source_name.clone(),
        source_format: source_format(&req.image, &georeference, conversion),
        georeference,
        declared_crs: reprojection.source.id.clone(),
        project_crs: incoming.project_crs.clone(),
        reprojection: incoming.record(),
        resampling: placed.resampling.clone(),
        resampling_error_px: placed.error_px,
        source_width_px: source_w,
        source_height_px: source_h,
        nodata,
        nodata_px,
        width_px: width,
        height_px: height,
        metres_per_px: resolution,
        extent,
        levels: built.index.levels.len() as u32,
        tiles: built.index.tile_count() as u32,
        file_bytes: built.file_bytes(),
        file: None,
        terrain_coverage: coverage,
        network_outside: outside,
        network_outside_codes: outside_codes,
        replaces: p.ortofoto.as_ref().map(|o| o.source.clone()),
        seconds: started.elapsed().as_secs_f64(),
        warnings,
    };
    let photo = Orthophoto {
        source: source_name.clone(),
        source_format: report.source_format.clone(),
        crs: reprojection.source.id.clone(),
        reprojection: incoming.record(),
        resampling: placed.resampling,
        extent,
        metres_per_px: resolution,
        width_px: width,
        height_px: height,
        note: req.note.clone(),
        data,
        store: None,
        pending: Some(Arc::new(built)),
        problem: None,
    };
    p.fuentes.push(Fuente {
        app: "ortofoto".into(),
        archivo: source_name,
        formato: "ortofoto".into(),
        importado_en: p.import_date(),
        crs: Some(reprojection.source.id.clone()),
        reprojection: incoming.record(),
        epoch: incoming.epoch,
        ..Default::default()
    });
    p.ortofoto = Some(photo);
    Ok(report)
}

/// The image as it is: already north up in the project's CRS; otherwise resampled into it.
fn place_image(
    source_image: RgbaImage,
    georef: &Georef,
    reprojection: &Reprojection,
    req: &OrthoRequest,
) -> Result<Placed, RedesError> {
    if georef.is_north_up() {
        let placement = Placement {
            west: georef.c - georef.a * 0.5,
            north: georef.f - georef.e * 0.5,
            px_x: georef.a,
            px_y: -georef.e,
        };
        if reprojection.is_identity() {
            return Ok(Placed {
                image: source_image,
                placement,
                resampling: "ninguno: la imagen ya está al norte en el CRS del proyecto".into(),
                error_px: None,
            });
        }
        if let Some(shift_px) = invisible_shift_px(&source_image, georef, reprojection) {
            return Ok(Placed {
                image: source_image,
                placement,
                resampling: format!(
                    "ninguno: la reproyección al CRS del proyecto mueve la imagen {shift_px:.1e} px como mucho (en sus esquinas, los medios de sus lados y su centro)"
                ),
                error_px: None,
            });
        }
    }
    let inverse = Reprojection::new(
        &reprojection.target,
        &reprojection.source,
        req.crs.transformation.as_deref(),
    )?;
    resample(&source_image, georef, reprojection, &inverse)
}

/// The most a pixel may move for the image to go in as delivered: resampling it would blur it
/// for a shift nobody can see.
const NULL_SHIFT_TOLERANCE_PX: f64 = 0.01;

/// How far, in pixels, the reprojection moves the image's corners, edge midpoints and centre,
/// when that is under [`NULL_SHIFT_TOLERANCE_PX`]: only a null transformation between datums of
/// the WGS 84 family in the same projection does (F21-03g). `None` otherwise.
fn invisible_shift_px(
    image: &RgbaImage,
    georef: &Georef,
    reprojection: &Reprojection,
) -> Option<f64> {
    let (w, h) = (f64::from(image.width()), f64::from(image.height()));
    let px = georef.a.abs().min(georef.e.abs());
    let shift_px = [0.0, 0.5, 1.0]
        .into_iter()
        .flat_map(|s| [0.0, 0.5, 1.0].map(|t| (s * w, t * h)))
        .map(|(u, v)| {
            let (x, y) = georef.to_map(u, v);
            let (moved_x, moved_y) = reprojection.apply(x, y);
            (moved_x - x).hypot(moved_y - y) / px
        })
        .fold(0.0f64, f64::max);
    (shift_px.is_finite() && shift_px < NULL_SHIFT_TOLERANCE_PX).then_some(shift_px)
}

/// What the engineer should know about the image: no terrain to drape it on, terrain or network
/// it does not cover, and a mix of epochs.
fn import_warnings(
    p: &Project,
    incoming: &crate::ingest::IncomingCrs,
    coverage: Option<f64>,
    outside: usize,
    outside_codes: &[String],
) -> Vec<(&'static str, String)> {
    let mut warnings = Vec::new();
    if p.terrain.is_none() {
        warnings.push((
            "W_ORTOFOTO_SIN_TERRENO",
            "El proyecto no tiene terreno: la ortofoto se dibuja sobre él y no se verá hasta importar la topografía.".to_string(),
        ));
    }
    if let Some(c) = coverage.filter(|c| *c < 0.999) {
        warnings.push((
            "W_ORTOFOTO_NO_CUBRE_TERRENO",
            format!(
                "La imagen cubre el {:.1} % del terreno; el resto se ve con el color del terreno.",
                100.0 * c
            ),
        ));
    }
    if outside > 0 {
        warnings.push((
            "W_ORTOFOTO_NO_CUBRE_RED",
            format!(
                "{outside} puntos de la red caen fuera de la imagen o donde es transparente ({}).",
                outside_codes.join(", ")
            ),
        ));
    }
    for message in incoming.epoch_mix(p) {
        warnings.push((crate::ingest::EPOCH_MIX, message));
    }
    warnings
}

/// One declaration, from the GeoTIFF or from `--crs`; both and different is an error, not a
/// choice (the same CRS written two ways is the same).
fn resolve_declaration(
    in_file: Option<&str>,
    given: Option<&str>,
) -> Result<Option<String>, RedesError> {
    let given = given.map(str::trim).filter(|s| !s.is_empty());
    match (in_file, given) {
        (Some(f), Some(g)) => {
            let same = matches!((Crs::parse(f), Crs::parse(g)), (Ok(a), Ok(b)) if a == b);
            if same {
                Ok(Some(g.to_string()))
            } else {
                Err(redes_err!(
                    Crs,
                    "la ortofoto declara el CRS «{f}» en sus etiquetas GeoTIFF y la orden pide «{g}»; quite una de las dos"
                ))
            }
        }
        (f, g) => Ok(g.map(str::to_string).or(f.map(str::to_string))),
    }
}

/// The georeference of the delivery, the CRS its file declares and how it was read.
fn source_georef(
    fuentes: &dyn Fuentes,
    req: &OrthoRequest,
) -> Result<(Georef, Option<String>, String), RedesError> {
    let read_world = |path: &Path| -> Result<Georef, RedesError> {
        let text = fuentes
            .leer_texto(path)
            .map_err(|e| georef_error(format!("no se pudo leer {}: {e}", path.display())))?;
        Georef::parse_world_file(&text)
    };
    let tags = if is_tiff(&req.image) {
        Some(read_geotiff_tags(fuentes, &req.image)?)
    } else {
        None
    };
    let file_crs = tags.as_ref().and_then(|t| t.crs.clone());
    if let Some(world) = &req.world {
        let name = world.file_name().map(|n| n.to_string_lossy().into_owned());
        return Ok((
            read_world(world)?,
            file_crs,
            format!("world file {}", name.unwrap_or_default()),
        ));
    }
    if let Some(g) = tags.as_ref().and_then(|t| t.georef) {
        return Ok((g, file_crs, "etiquetas GeoTIFF".into()));
    }
    if let Some(world) = world_file_beside(fuentes, &req.image) {
        let name = world.file_name().map(|n| n.to_string_lossy().into_owned());
        return Ok((
            read_world(&world)?,
            file_crs,
            format!("world file {}", name.unwrap_or_default()),
        ));
    }
    Err(georef_error(format!(
        "{} no trae georreferencia: falta su world file (.pgw, .jgw, .tfw, .wld) junto a la imagen o en --world, o las etiquetas GeoTIFF; Redes no la supone",
        req.image.display()
    )))
}

fn source_format(image: &Path, georeference: &str, conversion: Option<&str>) -> String {
    let ext = image
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let format = if georeference.starts_with("etiquetas") {
        "geotiff".into()
    } else {
        format!("{ext} + world file")
    };
    match conversion {
        Some(c) => format!("{format}; {c}"),
        None => format,
    }
}

/// What the import did to the delivered pixels to make them 8-bit RGB (RD-T8): said in the
/// source format, never silent.
const FROM_JPEG_YCBCR: &str = "YCbCr con compresión JPEG, pasado a RGB (JFIF, ITU-T T.871)";
const FROM_16_BITS: &str =
    "16 bits por canal, llevados a 8 a escala completa (valor / 257), sin estirar";

/// The delivered image as RGBA, with its `GDAL_NODATA` pixels transparent, how many those were
/// and how its pixels were converted, if they were. One larger than [`MAX_PIXELS`] is refused
/// before decoding.
fn decode_image(
    fuentes: &dyn Fuentes,
    path: &Path,
    nodata: Option<f64>,
) -> Result<(RgbaImage, u64, Option<&'static str>), RedesError> {
    if is_tiff(path)
        && let Some(rgb) = decode_jpeg_ycbcr_tiff(fuentes, path)?
    {
        let (rgba, cleared) = to_rgba(image::DynamicImage::ImageRgb8(rgb), nodata);
        return Ok((rgba, cleared, Some(FROM_JPEG_YCBCR)));
    }
    let decoded = decode_with_image_crate(fuentes, path)?;
    let conversion = (decoded.color().bytes_per_pixel() == 2 * decoded.color().channel_count())
        .then_some(FROM_16_BITS);
    let (rgba, cleared) = to_rgba(decoded, nodata);
    Ok((rgba, cleared, conversion))
}

fn to_rgba(decoded: image::DynamicImage, nodata: Option<f64>) -> (RgbaImage, u64) {
    let Some(nodata) = nodata else {
        return (decoded.into_rgba8(), 0);
    };
    let mut rgba = decoded.to_rgba8();
    let cleared = clear_nodata(&decoded, &mut rgba, nodata);
    (rgba, cleared)
}

/// A TIFF in YCbCr, which the `image` crate does not read: the 8-bit JPEG-compressed one GDAL
/// writes with `PHOTOMETRIC=YCBCR` is decoded here and turned into RGB; any other YCbCr is
/// refused with the way out. `None` when the TIFF is not YCbCr.
fn decode_jpeg_ycbcr_tiff(
    fuentes: &dyn Fuentes,
    path: &Path,
) -> Result<Option<image::RgbImage>, RedesError> {
    use tiff::tags::Tag;
    let unreadable = |e: tiff::TiffError| image_error(format!("TIFF ilegible: {e}"));
    let mut dec = tiff::decoder::Decoder::new(std::io::BufReader::new(fuentes.abrir(path)?))
        .map_err(unreadable)?;
    let tiff::ColorType::YCbCr(bits) = dec.colortype().map_err(unreadable)? else {
        return Ok(None);
    };
    let jpeg = dec
        .find_tag_unsigned::<u16>(Tag::Compression)
        .ok()
        .flatten()
        == Some(JPEG_COMPRESSION);
    if bits != 8 || !jpeg {
        return Err(image_error(format!(
            "{} es un TIFF YCbCr de {bits} bits por canal {}; Redes lee el YCbCr de 8 bits con compresión JPEG (el de GDAL con PHOTOMETRIC=YCBCR). Pásela a RGB fuera de la app: gdal_translate -co PHOTOMETRIC=RGB",
            path.display(),
            if jpeg {
                "con compresión JPEG"
            } else {
                "sin compresión JPEG"
            }
        )));
    }
    let (w, h) = dec.dimensions().map_err(unreadable)?;
    check_size(w, h)?;
    let mut dec = dec.with_limits(tiff::decoder::Limits::unlimited());
    let tiff::decoder::DecodingResult::U8(samples) = dec.read_image().map_err(unreadable)? else {
        return Err(image_error(format!(
            "{}: el TIFF YCbCr no dio muestras de 8 bits",
            path.display()
        )));
    };
    let rgb = samples.chunks_exact(3).flat_map(ycbcr_to_rgb).collect();
    image::RgbImage::from_raw(w, h, rgb)
        .map(Some)
        .ok_or_else(|| {
            image_error(format!(
                "{}: el TIFF YCbCr no trae {w} × {h} píxeles",
                path.display()
            ))
        })
}

/// TIFF compression 7, «new-style» JPEG.
const JPEG_COMPRESSION: u16 = 7;

/// Full-range YCbCr to RGB as JFIF defines it (ITU-T T.871 §7): what a JPEG stream holds.
fn ycbcr_to_rgb(p: &[u8]) -> [u8; 3] {
    let (y, cb, cr) = (
        f64::from(p[0]),
        f64::from(p[1]) - 128.0,
        f64::from(p[2]) - 128.0,
    );
    let channel = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    [
        channel(y + 1.402 * cr),
        channel(y - 0.344_136 * cb - 0.714_136 * cr),
        channel(y + 1.772 * cb),
    ]
}

fn decode_with_image_crate(
    fuentes: &dyn Fuentes,
    path: &Path,
) -> Result<image::DynamicImage, RedesError> {
    let open = || -> Result<_, RedesError> {
        Ok(image::ImageReader::new(std::io::BufReader::new(
            fuentes.abrir(path)?,
        )))
    };
    let reader = open()?
        .with_guessed_format()
        .map_err(|e| image_error(format!("imagen ilegible: {e}")))?;
    if reader.format().is_none() {
        return Err(image_error(format!(
            "{} no es PNG, JPEG ni TIFF; conviértala fuera de la app (p. ej. gdal_translate) o con la skill de ingesta",
            path.display()
        )));
    }
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| image_error(format!("imagen ilegible: {e}")))?;
    check_size(w, h)?;
    let mut reader = open()?
        .with_guessed_format()
        .map_err(|e| image_error(format!("imagen ilegible: {e}")))?;
    reader.no_limits();
    reader.decode().map_err(|e| {
        image_error(format!(
            "imagen ilegible o en un formato de píxel no admitido (PNG, JPEG o TIFF de 8 o 16 bits por canal): {e}"
        ))
    })
}

fn check_size(w: u32, h: u32) -> Result<(), RedesError> {
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(redes_err!(
            OrthophotoTooLarge,
            "{w} × {h} píxeles pasan de {MAX_PIXELS} (≈ 24 500 × 24 500); pártala en hojas o bájele la resolución fuera de la app (gdal_translate -outsize) e impórtela de nuevo"
        ));
    }
    Ok(())
}

/// The image placed in the project's CRS, north-up.
struct Placed {
    image: RgbaImage,
    placement: Placement,
    resampling: String,
    error_px: Option<f64>,
}

/// Resamples the delivered image north-up in the project's CRS: the footprint is the image's
/// outline reprojected, the pixel keeps the delivered area, and each output pixel takes the
/// bilinear colour of the delivered image at the point a grid of exactly reprojected control
/// points ([`CONTROL_STEP_PX`]) gives for it.
fn resample(
    source: &RgbaImage,
    georef: &Georef,
    forward: &Reprojection,
    inverse: &Reprojection,
) -> Result<Placed, RedesError> {
    let (sw, sh) = (f64::from(source.width()), f64::from(source.height()));
    let to_project = |u: f64, v: f64| {
        let (x, y) = georef.to_map(u, v);
        forward.apply(x, y)
    };
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    let steps = 64;
    for i in 0..=steps {
        let t = f64::from(i) / f64::from(steps);
        for (u, v) in [(t * sw, 0.0), (t * sw, sh), (0.0, t * sh), (sw, t * sh)] {
            let (x, y) = to_project(u, v);
            lo = [lo[0].min(x), lo[1].min(y)];
            hi = [hi[0].max(x), hi[1].max(y)];
        }
    }
    let (cu, cv) = (sw * 0.5, sh * 0.5);
    let o = to_project(cu, cv);
    let du = to_project(cu + 1.0, cv);
    let dv = to_project(cu, cv + 1.0);
    let area = ((du.0 - o.0) * (dv.1 - o.1) - (du.1 - o.1) * (dv.0 - o.0)).abs();
    let px = area.sqrt();
    if !(px.is_finite() && px > 0.0 && lo.iter().chain(&hi).all(|v| v.is_finite())) {
        return Err(georef_error(
            "la imagen no se puede llevar al CRS del proyecto (¿coordenadas fuera del CRS declarado?)",
        ));
    }
    let width = ((hi[0] - lo[0]) / px).ceil().max(1.0) as u32;
    let height = ((hi[1] - lo[1]) / px).ceil().max(1.0) as u32;
    check_size(width, height)?;
    let placement = Placement {
        west: lo[0],
        north: hi[1],
        px_x: px,
        px_y: px,
    };
    let to_source = |x: f64, y: f64| {
        let (sx, sy) = inverse.apply(x, y);
        georef.to_image(sx, sy)
    };
    let step = CONTROL_STEP_PX;
    let gw = width.div_ceil(step) + 1;
    let gh = height.div_ceil(step) + 1;
    let node = |gx: u32, gy: u32| {
        let x = placement.west + f64::from(gx * step) * px;
        let y = placement.north - f64::from(gy * step) * px;
        to_source(x, y)
    };
    let grid: Vec<(f64, f64)> = (0..gh)
        .flat_map(|gy| (0..gw).map(move |gx| (gx, gy)))
        .map(|(gx, gy)| node(gx, gy))
        .collect();
    let interpolate = |x: f64, y: f64| -> (f64, f64) {
        let gx = (x / f64::from(step))
            .floor()
            .min(f64::from(gw - 2))
            .max(0.0);
        let gy = (y / f64::from(step))
            .floor()
            .min(f64::from(gh - 2))
            .max(0.0);
        let (fx, fy) = (x / f64::from(step) - gx, y / f64::from(step) - gy);
        let at = |i: u32, j: u32| grid[(j * gw + i) as usize];
        let (i, j) = (gx as u32, gy as u32);
        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
        (
            a.0 * (1.0 - fx) * (1.0 - fy)
                + b.0 * fx * (1.0 - fy)
                + c.0 * (1.0 - fx) * fy
                + d.0 * fx * fy,
            a.1 * (1.0 - fx) * (1.0 - fy)
                + b.1 * fx * (1.0 - fy)
                + c.1 * (1.0 - fx) * fy
                + d.1 * fx * fy,
        )
    };
    let mut error_px = 0.0f64;
    for gy in 0..gh - 1 {
        for gx in 0..gw - 1 {
            let (x, y) = (
                (f64::from(gx) + 0.5) * f64::from(step),
                (f64::from(gy) + 0.5) * f64::from(step),
            );
            let exact = to_source(placement.west + x * px, placement.north - y * px);
            let approx = interpolate(x, y);
            error_px = error_px.max((exact.0 - approx.0).hypot(exact.1 - approx.1));
        }
    }
    let mut out = RgbaImage::new(width, height);
    let rows_per = (height as usize).div_ceil(
        std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .max(1),
    );
    let row_bytes = width as usize * 4;
    std::thread::scope(|scope| {
        for (chunk, rows) in out.chunks_mut(rows_per * row_bytes).enumerate() {
            let interpolate = &interpolate;
            scope.spawn(move || {
                for (r, row) in rows.chunks_mut(row_bytes).enumerate() {
                    let y = (chunk * rows_per + r) as f64 + 0.5;
                    for (c, px) in row.chunks_mut(4).enumerate() {
                        let (u, v) = interpolate(c as f64 + 0.5, y);
                        px.copy_from_slice(&bilinear(source, u, v));
                    }
                }
            });
        }
    });
    Ok(Placed {
        image: out,
        placement,
        resampling: format!(
            "bilineal en el CRS del proyecto, rejilla de control reproyectada cada {step} px (error máximo {error_px:.3} px)"
        ),
        error_px: Some(error_px),
    })
}

/// The colour of `image` at image point (`u`, `v`) (pixel centres at +0.5), bilinear; off the
/// image, transparent.
fn bilinear(image: &RgbaImage, u: f64, v: f64) -> [u8; 4] {
    let (w, h) = (i64::from(image.width()), i64::from(image.height()));
    if !(u >= 0.0 && v >= 0.0 && u <= w as f64 && v <= h as f64) {
        return [0; 4];
    }
    let (x, y) = (u - 0.5, v - 0.5);
    let (x0, y0) = (x.floor() as i64, y.floor() as i64);
    let (fx, fy) = (x - x0 as f64, y - y0 as f64);
    let mut acc = [0f64; 4];
    for (dx, dy, wgt) in [
        (0, 0, (1.0 - fx) * (1.0 - fy)),
        (1, 0, fx * (1.0 - fy)),
        (0, 1, (1.0 - fx) * fy),
        (1, 1, fx * fy),
    ] {
        let px = image
            .get_pixel(
                (x0 + dx).clamp(0, w - 1) as u32,
                (y0 + dy).clamp(0, h - 1) as u32,
            )
            .0;
        let a = f64::from(px[3]);
        for k in 0..3 {
            acc[k] += f64::from(px[k]) * a * wgt;
        }
        acc[3] += a * wgt;
    }
    if acc[3] < 0.5 {
        return [0; 4];
    }
    [
        (acc[0] / acc[3]).round() as u8,
        (acc[1] / acc[3]).round() as u8,
        (acc[2] / acc[3]).round() as u8,
        acc[3].round() as u8,
    ]
}

fn alpha_at(placed: &Placed, at: P2) -> u8 {
    let p = placed.placement;
    let u = ((at.x - p.west) / p.px_x).floor();
    let v = ((p.north - at.y) / p.px_y).floor();
    let (w, h) = placed.image.dimensions();
    if !(u >= 0.0 && v >= 0.0 && u < f64::from(w) && v < f64::from(h)) {
        return 0;
    }
    placed.image.get_pixel(u as u32, v as u32).0[3]
}

/// Share of the terrain's surface the photo covers, on a 64 × 64 grid of points on the TIN.
fn terrain_coverage(p: &Project, placed: &Placed) -> Option<f64> {
    let t = p.terrain.as_ref()?;
    let b = t.bbox;
    let n = 64;
    let (mut on, mut covered) = (0usize, 0usize);
    for j in 0..n {
        for i in 0..n {
            let at = P2::new(
                b.xmin + (f64::from(i) + 0.5) / f64::from(n) * b.width(),
                b.ymin + (f64::from(j) + 0.5) / f64::from(n) * b.height(),
            );
            if t.z_at(at).is_none() {
                continue;
            }
            on += 1;
            if alpha_at(placed, at) > 0 {
                covered += 1;
            }
        }
    }
    (on > 0).then(|| covered as f64 / on as f64)
}

/// Network points off the photo: how many, and the codes of the first ten objects.
fn network_outside(p: &Project, placed: &Placed) -> (usize, Vec<String>) {
    let mut count = 0usize;
    let mut codes: Vec<String> = Vec::new();
    let mut note = |code: &str, at: P2| {
        if alpha_at(placed, at) == 0 {
            count += 1;
            if codes.len() < 10 && codes.last().map(String::as_str) != Some(code) {
                codes.push(code.to_string());
            }
        }
    };
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        note(&n.code, n.pos);
    }
    for l in p.links.iter().filter(|l| !l.deleted) {
        for q in &l.path {
            note(&l.code, q.p2());
        }
    }
    (count, codes)
}

#[cfg(test)]
mod tests;
