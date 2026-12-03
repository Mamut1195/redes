//! Synthetic LAS clouds of the bench site (F21-06d): the ground of `demo_terrain` as class 2 plus
//! what a real flight brings and the import must leave out (vegetation 3–5, roofs 6, low noise 7
//! and withheld returns), in LAS 1.2 format 3 with GeoTIFF keys or LAS 1.4 format 6 with WKT.
//!
//! Only tests, the bench and the captures write these files; no product command writes LAS.
//! Every point comes from a hash of `(seed, cell)`: the same site gives the same bytes anywhere.

use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use crate::demo_terrain::{SITE_E0, SITE_HEIGHT, SITE_N0, SITE_WIDTH, ground_height, unit};

/// Record layout of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LasLayout {
    V12Format3,
    V14Format6,
}

/// How the file declares its CRS (EPSG:32717 with EGM2008 heights).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LasCrs {
    Wkt,
    GeoKeys,
    Missing,
}

#[derive(Clone, Debug)]
pub struct LasSite {
    pub ground_points: usize,
    pub seed: u64,
    pub layout: LasLayout,
    pub crs: LasCrs,
    /// West, south, east, north in metres from the site's south-west corner.
    pub extent: [f64; 4],
}

impl LasSite {
    pub fn whole(ground_points: usize, layout: LasLayout, crs: LasCrs) -> LasSite {
        LasSite {
            ground_points,
            seed: crate::demo_terrain::BENCH_SEED,
            layout,
            crs,
            extent: [0.0, 0.0, SITE_WIDTH, SITE_HEIGHT],
        }
    }
}

/// What was written, to check the import against.
#[derive(Clone, Debug, PartialEq)]
pub struct LasWritten {
    pub records: u64,
    pub by_class: Vec<(u8, u64)>,
    /// Ground-class records flagged withheld (written 30 m above the ground).
    pub withheld: u64,
}

const SCALE: f64 = 0.001;
const OFFSET: [f64; 3] = [SITE_E0, SITE_N0, 0.0];
const VILLAGE: [f64; 4] = [2200.0, 1200.0, 3400.0, 1900.0];
const HOUSE_SPACING_M: f64 = 30.0;
const HOUSE_SIZE_M: [f64; 2] = [12.0, 10.0];
const FORESTS: [[f64; 4]; 2] = [
    [400.0, 2400.0, 1600.0, 3000.0],
    [4400.0, 400.0, 5800.0, 1400.0],
];
const WITHHELD_SHARE: f64 = 0.001;
const NOISE_SHARE: f64 = 0.0005;

pub const WKT_32717: &str = r#"PROJCS["WGS 84 / UTM zone 17S",GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563,AUTHORITY["EPSG","7030"]],AUTHORITY["EPSG","6326"]],PRIMEM["Greenwich",0,AUTHORITY["EPSG","8901"]],UNIT["degree",0.0174532925199433,AUTHORITY["EPSG","9122"]],AUTHORITY["EPSG","4326"]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",0],PARAMETER["central_meridian",-81],PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",500000],PARAMETER["false_northing",10000000],UNIT["metre",1,AUTHORITY["EPSG","9001"]],AXIS["Easting",EAST],AXIS["Northing",NORTH],AUTHORITY["EPSG","32717"]]"#;

fn compound_wkt() -> String {
    format!(
        r#"COMPD_CS["WGS 84 / UTM zone 17S + EGM2008 height",{WKT_32717},VERT_CS["EGM2008 height",VERT_DATUM["EGM2008 geoid",2005,AUTHORITY["EPSG","1027"]],UNIT["metre",1,AUTHORITY["EPSG","9001"]],AXIS["Gravity-related height",UP],AUTHORITY["EPSG","3855"]]]"#
    )
}

fn inside(r: [f64; 4], x: f64, y: f64) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}

/// Roof height at a site position, if a house stands there.
fn roof(x: f64, y: f64) -> Option<f64> {
    if !inside(VILLAGE, x, y) {
        return None;
    }
    let (u, v) = (
        (x - VILLAGE[0]) % HOUSE_SPACING_M,
        (y - VILLAGE[1]) % HOUSE_SPACING_M,
    );
    if u >= HOUSE_SIZE_M[0] || v >= HOUSE_SIZE_M[1] {
        return None;
    }
    let (cx, cy) = (x - u, y - v);
    let eaves = ground_height(SITE_E0 + cx, SITE_N0 + cy) + 4.0;
    let half = HOUSE_SIZE_M[0] / 2.0;
    Some(eaves + 1.5 * (1.0 - ((u - half) / half).abs()))
}

struct Writer<W: Write> {
    out: W,
    layout: LasLayout,
    records: u64,
    by_class: [u64; 256],
    withheld: u64,
    min: [f64; 3],
    max: [f64; 3],
}

impl<W: Write> Writer<W> {
    fn point(&mut self, x: f64, y: f64, z: f64, class: u8, withheld: bool) -> io::Result<()> {
        let p = [SITE_E0 + x, SITE_N0 + y, z];
        let mut raw = [0u8; 30];
        for k in 0..3 {
            let v = ((p[k] - OFFSET[k]) / SCALE).round() as i32;
            raw[4 * k..4 * k + 4].copy_from_slice(&v.to_le_bytes());
            let stored = f64::from(v) * SCALE + OFFSET[k];
            self.min[k] = self.min[k].min(stored);
            self.max[k] = self.max[k].max(stored);
        }
        raw[12..14].copy_from_slice(&1000u16.to_le_bytes());
        match self.layout {
            LasLayout::V12Format3 => {
                raw[14] = 0b0000_1001;
                raw[15] = class | if withheld { 0x80 } else { 0 };
                self.out.write_all(&raw[..20])?;
                self.out.write_all(&(self.records as f64).to_le_bytes())?;
                self.out.write_all(&[0u8; 6])?;
            }
            LasLayout::V14Format6 => {
                raw[14] = 0x11;
                raw[15] = if withheld { 0x04 } else { 0 };
                raw[16] = class;
                raw[22..30].copy_from_slice(&(self.records as f64).to_le_bytes());
                self.out.write_all(&raw)?;
            }
        }
        self.records += 1;
        self.by_class[usize::from(class)] += 1;
        if withheld {
            self.withheld += 1;
        }
        Ok(())
    }
}

fn record_len(layout: LasLayout) -> u16 {
    match layout {
        LasLayout::V12Format3 => 34,
        LasLayout::V14Format6 => 30,
    }
}

fn header_len(layout: LasLayout) -> u16 {
    match layout {
        LasLayout::V12Format3 => 227,
        LasLayout::V14Format6 => 375,
    }
}

/// The CRS record: user, record id and data.
fn crs_record(site: &LasSite) -> Option<(u16, Vec<u8>)> {
    match site.crs {
        LasCrs::Missing => None,
        LasCrs::Wkt => {
            let mut text = compound_wkt().into_bytes();
            text.push(0);
            Some((2112, text))
        }
        LasCrs::GeoKeys => {
            let keys: [u16; 20] = [
                1, 1, 0, 4, //
                1024, 0, 1, 1, // projected model
                1025, 0, 1, 1, // pixel is area
                3072, 0, 1, 32717, //
                4096, 0, 1, 3855,
            ];
            Some((34735, keys.iter().flat_map(|k| k.to_le_bytes()).collect()))
        }
    }
}

fn vlr_bytes(record: u16, data: &[u8]) -> Vec<u8> {
    let mut v = vec![0u8; 54];
    v[2..2 + 15].copy_from_slice(b"LASF_Projection");
    v[18..20].copy_from_slice(&record.to_le_bytes());
    v[20..22].copy_from_slice(&(data.len() as u16).to_le_bytes());
    v.extend_from_slice(data);
    v
}

fn header_bytes(
    site: &LasSite,
    vlrs: u32,
    offset_to_points: u32,
    w: &Writer<impl Write>,
) -> Vec<u8> {
    let layout = site.layout;
    let mut h = vec![0u8; usize::from(header_len(layout))];
    h[0..4].copy_from_slice(b"LASF");
    let wkt = layout == LasLayout::V14Format6 && site.crs == LasCrs::Wkt;
    let encoding: u16 = if wkt { 0x10 } else { 0 };
    h[6..8].copy_from_slice(&encoding.to_le_bytes());
    h[24] = 1;
    h[25] = if layout == LasLayout::V14Format6 {
        4
    } else {
        2
    };
    h[26..26 + 17].copy_from_slice(b"Redes demo F21-06");
    h[58..58 + 14].copy_from_slice(b"redes demo_las");
    h[90..92].copy_from_slice(&337u16.to_le_bytes());
    h[92..94].copy_from_slice(&2026u16.to_le_bytes());
    h[94..96].copy_from_slice(&header_len(layout).to_le_bytes());
    h[96..100].copy_from_slice(&offset_to_points.to_le_bytes());
    h[100..104].copy_from_slice(&vlrs.to_le_bytes());
    h[104] = if layout == LasLayout::V14Format6 {
        6
    } else {
        3
    };
    h[105..107].copy_from_slice(&record_len(layout).to_le_bytes());
    let legacy = if layout == LasLayout::V14Format6 {
        0
    } else {
        w.records as u32
    };
    h[107..111].copy_from_slice(&legacy.to_le_bytes());
    h[111..115].copy_from_slice(&legacy.to_le_bytes());
    for k in 0..3 {
        h[131 + 8 * k..139 + 8 * k].copy_from_slice(&SCALE.to_le_bytes());
        h[155 + 8 * k..163 + 8 * k].copy_from_slice(&OFFSET[k].to_le_bytes());
        h[179 + 16 * k..187 + 16 * k].copy_from_slice(&w.max[k].to_le_bytes());
        h[187 + 16 * k..195 + 16 * k].copy_from_slice(&w.min[k].to_le_bytes());
    }
    if layout == LasLayout::V14Format6 {
        h[247..255].copy_from_slice(&w.records.to_le_bytes());
        h[255..263].copy_from_slice(&w.records.to_le_bytes());
    }
    h
}

/// Writes the site's cloud to `path`: points are streamed and the header is written last.
pub fn write_site_las(path: &Path, site: &LasSite) -> io::Result<LasWritten> {
    let file = std::fs::File::create(path)?;
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let vlr = crs_record(site).map(|(id, data)| vlr_bytes(id, &data));
    let offset_to_points =
        u32::from(header_len(site.layout)) + vlr.as_ref().map_or(0, |v| v.len() as u32);
    out.write_all(&vec![0u8; usize::from(header_len(site.layout))])?;
    if let Some(v) = &vlr {
        out.write_all(v)?;
    }
    let mut w = Writer {
        out,
        layout: site.layout,
        records: 0,
        by_class: [0; 256],
        withheld: 0,
        min: [f64::INFINITY; 3],
        max: [f64::NEG_INFINITY; 3],
    };
    write_points(&mut w, site)?;
    let header = header_bytes(site, u32::from(vlr.is_some()), offset_to_points, &w);
    let mut out = w.out;
    out.seek(SeekFrom::Start(0))?;
    out.write_all(&header)?;
    out.flush()?;
    Ok(LasWritten {
        records: w.records,
        by_class: (0..=255u8)
            .filter(|&c| w.by_class[usize::from(c)] > 0)
            .map(|c| (c, w.by_class[usize::from(c)]))
            .collect(),
        withheld: w.withheld,
    })
}

/// One ground return per cell, jittered; a roof return where a house stands; under the forests a
/// low, a medium and a high vegetation return too; now and then a withheld or a low-noise return.
fn write_points(w: &mut Writer<impl Write>, site: &LasSite) -> io::Result<()> {
    let [x0, y0, x1, y1] = site.extent;
    let cell = ((x1 - x0) * (y1 - y0) / site.ground_points.max(1) as f64).sqrt();
    let nx = ((x1 - x0) / cell).floor() as u64;
    let ny = ((y1 - y0) / cell).floor() as u64;
    let seed = site.seed;
    for j in 0..ny {
        for i in 0..nx {
            let jitter = |k: u64| 0.05 + 0.9 * unit(seed, i, j, k);
            let x = x0 + (i as f64 + jitter(0)) * cell;
            let y = y0 + (j as f64 + jitter(1)) * cell;
            let ground = ground_height(SITE_E0 + x, SITE_N0 + y);
            match roof(x, y) {
                Some(z) => w.point(x, y, z, 6, false)?,
                None => w.point(x, y, ground, 2, false)?,
            }
            if FORESTS.iter().any(|f| inside(*f, x, y)) {
                for (k, (class, low, high)) in [(3u8, 0.1, 0.5), (4, 0.5, 2.0), (5, 2.0, 15.0)]
                    .into_iter()
                    .enumerate()
                {
                    let k = k as u64;
                    let (vx, vy) = (
                        x0 + (i as f64 + jitter(10 + 2 * k)) * cell,
                        y0 + (j as f64 + jitter(11 + 2 * k)) * cell,
                    );
                    let z = ground_height(SITE_E0 + vx, SITE_N0 + vy)
                        + low
                        + (high - low) * unit(seed, i, j, 20 + k);
                    w.point(vx, vy, z, class, false)?;
                }
            }
            if unit(seed, i, j, 30) < WITHHELD_SHARE {
                let (wx, wy) = (
                    x0 + (i as f64 + jitter(31)) * cell,
                    y0 + (j as f64 + jitter(32)) * cell,
                );
                w.point(
                    wx,
                    wy,
                    ground_height(SITE_E0 + wx, SITE_N0 + wy) + 30.0,
                    2,
                    true,
                )?;
            }
            if unit(seed, i, j, 40) < NOISE_SHARE {
                let (nxp, nyp) = (
                    x0 + (i as f64 + jitter(41)) * cell,
                    y0 + (j as f64 + jitter(42)) * cell,
                );
                w.point(
                    nxp,
                    nyp,
                    ground_height(SITE_E0 + nxp, SITE_N0 + nyp) - 15.0,
                    7,
                    false,
                )?;
            }
        }
    }
    Ok(())
}
