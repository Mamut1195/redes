use crate::error::RedesError;
use std::path::PathBuf;

use super::*;
use crate::demo_las::{LasCrs, LasLayout, LasSite, WKT_32717, write_site_las};
use crate::scratch::scratch_dir;

/// A point as the test writes it: raw X, Y, Z, class and withheld flag.
type Raw = (i32, i32, i32, u8, bool);

/// Bytes of a minimal record of each format (ASPRS LAS 1.4 R15, tables 7 to 16), written here
/// apart from the reader so a wrong offset there is caught.
const MIN_RECORD: [u16; 11] = [20, 28, 26, 34, 57, 63, 30, 36, 38, 59, 67];

struct TestLas {
    minor: u8,
    format: u8,
    extra_bytes: u16,
    scale: f64,
    offset: [f64; 3],
    vlr: Option<(u16, Vec<u8>)>,
    points: Vec<Raw>,
    /// Indices of the points written with the overlap flag (formats 6 to 10).
    overlap: Vec<usize>,
}

impl TestLas {
    fn new(minor: u8, format: u8, points: Vec<Raw>) -> TestLas {
        TestLas {
            minor,
            format,
            extra_bytes: 0,
            scale: 0.01,
            offset: [700_000.0, 9_800_000.0, 0.0],
            vlr: Some((34735, geokeys(32717))),
            points,
            overlap: Vec::new(),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let header_len: u16 = match self.minor {
            2 => 227,
            3 => 235,
            _ => 375,
        };
        let vlr = self.vlr.as_ref().map(|(id, data)| {
            let mut v = vec![0u8; 54];
            v[2..17].copy_from_slice(b"LASF_Projection");
            v[18..20].copy_from_slice(&id.to_le_bytes());
            v[20..22].copy_from_slice(&(data.len() as u16).to_le_bytes());
            v.extend_from_slice(data);
            v
        });
        let offset = u32::from(header_len) + vlr.as_ref().map_or(0, |v| v.len() as u32);
        let record_len = MIN_RECORD[usize::from(self.format)] + self.extra_bytes;
        let mut h = vec![0u8; usize::from(header_len)];
        h[0..4].copy_from_slice(b"LASF");
        h[24] = 1;
        h[25] = self.minor;
        h[58..62].copy_from_slice(b"test");
        h[94..96].copy_from_slice(&header_len.to_le_bytes());
        h[96..100].copy_from_slice(&offset.to_le_bytes());
        h[100..104].copy_from_slice(&u32::from(vlr.is_some()).to_le_bytes());
        h[104] = self.format;
        h[105..107].copy_from_slice(&record_len.to_le_bytes());
        h[107..111].copy_from_slice(&(self.points.len() as u32).to_le_bytes());
        for k in 0..3 {
            h[131 + 8 * k..139 + 8 * k].copy_from_slice(&self.scale.to_le_bytes());
            h[155 + 8 * k..163 + 8 * k].copy_from_slice(&self.offset[k].to_le_bytes());
        }
        let mut out = h;
        if let Some(v) = vlr {
            out.extend(v);
        }
        for (k, &(x, y, z, class, withheld)) in self.points.iter().enumerate() {
            let mut r = vec![0u8; usize::from(record_len)];
            r[0..4].copy_from_slice(&x.to_le_bytes());
            r[4..8].copy_from_slice(&y.to_le_bytes());
            r[8..12].copy_from_slice(&z.to_le_bytes());
            if self.format >= 6 {
                let overlap = if self.overlap.contains(&k) { 0x08 } else { 0 };
                r[15] = if withheld { 0x04 } else { 0 } | overlap | 0x01;
                r[16] = class;
            } else {
                r[15] = class | if withheld { 0x80 } else { 0x20 };
            }
            out.extend(r);
        }
        out
    }

    fn write(&self, dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, self.bytes()).unwrap();
        path
    }
}

fn geokeys(epsg: u16) -> Vec<u8> {
    [1u16, 1, 0, 2, 1024, 0, 1, 1, 3072, 0, 1, epsg]
        .iter()
        .flat_map(|k| k.to_le_bytes())
        .collect()
}

fn read(path: &Path, options: &LasOptions) -> Result<LasCloud, RedesError> {
    read_cloud(
        &crate::sources::FuentesDisco,
        path,
        options,
        &SourceCrs::default(),
    )
}

/// F15-08: the reader takes the bytes; no file in between.
fn read_bytes(bytes: &[u8], options: &LasOptions) -> Result<LasCloud, RedesError> {
    let len = bytes.len() as u64;
    let mut source = std::io::Cursor::new(bytes);
    read_cloud_from(&mut source, len, false, options, &SourceCrs::default())
}

fn code(e: &RedesError) -> &'static str {
    e.code().as_str()
}

fn three_points() -> Vec<Raw> {
    vec![
        (1000, 2000, 250_000, 2, false),
        (1500, 2600, 250_150, 2, false),
        (900, 2400, 251_000, 5, false),
    ]
}

/// Every point format of every version reads X, Y, Z with scale and offset and the class from
/// its own byte, whatever extra bytes follow the record.
#[test]
fn every_point_format_reads_coordinates_and_class() {
    for (minor, formats) in [(2u8, 0..=3u8), (3, 0..=5), (4, 0..=10)] {
        for format in formats {
            for extra in [0u16, 3] {
                let mut las = TestLas::new(minor, format, three_points());
                las.extra_bytes = extra;
                if format >= 6 {
                    las.vlr = Some((2112, WKT_32717.as_bytes().to_vec()));
                }
                let cloud = read_bytes(&las.bytes(), &LasOptions::default())
                    .unwrap_or_else(|e| panic!("1.{minor} formato {format}: {e}"));
                assert_eq!(cloud.points.len(), 2, "1.{minor} formato {format}");
                let q = cloud.points.get(1);
                assert!((q.e - 700_015.0).abs() < 1e-6, "{}", q.e);
                assert!((q.n - 9_800_026.0).abs() < 1e-6, "{}", q.n);
                assert!((q.z - 2501.5).abs() < 1e-6, "{}", q.z);
                assert_eq!(q.number, "2");
                assert_eq!(q.class, PointClass::Ground);
                assert_eq!(cloud.report.formato_puntos, format);
                assert_eq!(
                    cloud.crs,
                    if format >= 6 {
                        WKT_32717.to_string()
                    } else {
                        "EPSG:32717".into()
                    }
                );
            }
        }
    }
}

#[test]
fn a_version_or_format_outside_the_standard_is_refused() {
    let dir = scratch_dir("version");
    let old = TestLas::new(1, 1, three_points()).write(&dir, "v11.las");
    let e = read(&old, &LasOptions::default()).unwrap_err();
    assert_eq!(code(&e), "E_LAS_FORMATO", "{e}");
    assert!(e.to_string().contains("1.1"), "{e}");
    let wrong = TestLas::new(2, 6, three_points()).write(&dir, "v12f6.las");
    let e = read(&wrong, &LasOptions::default()).unwrap_err();
    assert_eq!(code(&e), "E_LAS_FORMATO", "{e}");
    let mut short = TestLas::new(2, 3, three_points()).bytes();
    short.truncate(short.len() - 10);
    let cut = dir.join("cortado.las");
    std::fs::write(&cut, short).unwrap();
    let e = read(&cut, &LasOptions::default()).unwrap_err();
    assert_eq!(code(&e), "E_LAS_FORMATO", "{e}");
    assert!(e.to_string().contains("cortado"), "{e}");
}

#[test]
fn a_compressed_cloud_asks_to_be_decompressed() {
    let dir = scratch_dir("laz");
    let mut las = TestLas::new(2, 3, three_points());
    las.format = 3;
    let mut bytes = las.bytes();
    bytes[104] |= 0x80;
    let path = dir.join("nube.laz");
    std::fs::write(&path, &bytes).unwrap();
    let e = read(&path, &LasOptions::default()).unwrap_err();
    assert_eq!(code(&e), "E_LAS_LAZ", "{e}");
    assert!(e.to_string().contains("pdal translate"), "{e}");
    let junk = dir.join("otra.laz");
    std::fs::write(&junk, b"not a cloud at all").unwrap();
    assert_eq!(
        code(&read(&junk, &LasOptions::default()).unwrap_err()),
        "E_LAS_LAZ"
    );
    assert!(is_las(&crate::sources::FuentesDisco, &junk));
}

/// F15-08: the reader takes bytes; what is not a cloud is refused by its signature, and called
/// `.laz` it asks to be decompressed.
#[test]
fn bytes_without_the_las_signature_are_refused_without_a_file() {
    let junk = b"not a cloud at all";
    let e = read_bytes(junk, &LasOptions::default()).unwrap_err();
    assert_eq!(code(&e), "E_LAS_FORMATO", "{e}");
    assert!(e.to_string().contains("LASF"), "{e}");
    let mut source = std::io::Cursor::new(&junk[..]);
    let len = junk.len() as u64;
    let e = read_cloud_from(
        &mut source,
        len,
        true,
        &LasOptions::default(),
        &SourceCrs::default(),
    )
    .unwrap_err();
    assert_eq!(code(&e), "E_LAS_LAZ", "{e}");
}

#[test]
fn only_the_asked_classes_enter_and_withheld_points_never() {
    let dir = scratch_dir("clases");
    let points = vec![
        (0, 0, 100_000, 2, false),
        (100, 0, 100_000, 2, true),
        (0, 100, 100_000, 9, false),
        (100, 100, 105_000, 6, false),
        (50, 50, 90_000, 7, false),
    ];
    let path = TestLas::new(4, 6, points).write(&dir, "clases.las");
    let ground = read(&path, &LasOptions::default()).unwrap();
    assert_eq!(ground.points.len(), 1);
    assert_eq!(ground.report.retenidos, 1);
    assert_eq!(ground.report.conservados, 1);
    assert_eq!(ground.report.descartados, 4);
    let classes: Vec<(u8, u64, bool)> = ground
        .report
        .por_clase
        .iter()
        .map(|c| (c.clase, c.puntos, c.conservada))
        .collect();
    assert_eq!(
        classes,
        vec![(2, 2, true), (6, 1, false), (7, 1, false), (9, 1, false)]
    );
    let with_water = LasOptions {
        classes: Some(vec![9, 2]),
        ..LasOptions::default()
    };
    let cloud = read(&path, &with_water).unwrap();
    let numbers: Vec<&str> = cloud.points.iter().map(|q| q.number).collect();
    assert_eq!(numbers, ["1", "3"]);
    assert_eq!(cloud.points.get(1).description, "LAS clase 9 (agua)");
    assert_eq!(cloud.report.clases_pedidas, vec![2, 9]);
}

#[test]
fn a_cloud_without_the_classes_says_what_it_has() {
    let dir = scratch_dir("sin-suelo");
    let path =
        TestLas::new(2, 1, vec![(0, 0, 0, 1, false), (5, 5, 0, 1, false)]).write(&dir, "sin.las");
    let e = read(&path, &LasOptions::default()).unwrap_err();
    assert_eq!(code(&e), "E_LAS_SIN_CLASES", "{e}");
    assert!(e.to_string().contains("1 (sin clasificar): 2"), "{e}");
    assert!(e.to_string().contains("no clasifica"), "{e}");
}

/// Two 1 m cells, with a scale of 0.25 m so every distance is exact. Cell 0: points 1 and 2 at
/// the same distance from the centre, 2 and 4 equally low, 4 on the centre. Cell 1: points 3 and
/// 6 at the same distance from the centre, 6 the lower. Point 5 is a building.
fn thinning_cloud(dir: &Path) -> PathBuf {
    let points = vec![
        (1, 1, 20, 2, false),
        (3, 3, 16, 2, false),
        (6, 1, 28, 2, false),
        (2, 2, 16, 2, false),
        (6, 6, 12, 6, false),
        (6, 3, 26, 2, false),
    ];
    let mut las = TestLas::new(2, 0, points);
    las.scale = 0.25;
    las.write(dir, "paso.las")
}

fn kept(cloud: &LasCloud) -> Vec<(&str, f64)> {
    cloud.points.iter().map(|q| (q.number, q.z)).collect()
}

/// RD-T5: `--paso` keeps the point nearest each cell's centre (ties: the first in the file), in
/// file order, and the count before and after.
#[test]
fn thinning_keeps_the_point_nearest_the_cell_centre() {
    let dir = scratch_dir("paso-centro");
    let path = thinning_cloud(&dir);
    let options = LasOptions {
        step_m: Some(1.0),
        ..LasOptions::default()
    };
    let cloud = read(&path, &options).unwrap();
    assert_eq!(kept(&cloud), vec![("3", 7.0), ("4", 4.0)]);
    let t = cloud.report.aligerado.as_ref().unwrap();
    assert_eq!((t.antes, t.despues, t.paso_m), (5, 2, 1.0));
    assert!(t.source_note().contains("más cercano al centro"));
    assert_eq!(
        cloud.report.source_note().as_deref(),
        Some(t.source_note().as_str())
    );
    let bad = LasOptions {
        step_m: Some(0.0),
        ..LasOptions::default()
    };
    assert_eq!(code(&read(&path, &bad).unwrap_err()), "E_ARG_INVALID");
}

/// RD-T5: the lowest point of each cell only when asked (`--paso-mas-bajo`), and never without
/// `--paso`.
#[test]
fn thinning_keeps_the_lowest_point_only_when_asked() {
    let dir = scratch_dir("paso-bajo");
    let path = thinning_cloud(&dir);
    let lowest = LasOptions {
        step_m: Some(1.0),
        thinning_rule: ThinningRule::Lowest,
        ..LasOptions::default()
    };
    let cloud = read(&path, &lowest).unwrap();
    assert_eq!(kept(&cloud), vec![("2", 4.0), ("6", 6.5)]);
    let t = cloud.report.aligerado.unwrap();
    assert!(t.source_note().contains("más bajo"), "{}", t.source_note());
    let without_step = LasOptions {
        thinning_rule: ThinningRule::Lowest,
        ..LasOptions::default()
    };
    let e = read(&path, &without_step).unwrap_err();
    assert_eq!(code(&e), "E_ARG_INVALID", "{e}");
}

/// RD-T6: points flagged «overlap» are counted in the envelope and stay, unless
/// `--sin-solape` leaves out those of the asked classes (said in `fuentes`).
#[test]
fn overlap_points_are_counted_and_left_out_on_request() {
    let dir = scratch_dir("solape");
    let points = vec![
        (0, 0, 100_000, 2, false),
        (100, 0, 100_000, 2, false),
        (0, 100, 100_000, 2, false),
        (100, 100, 105_000, 6, false),
    ];
    let mut las = TestLas::new(4, 6, points);
    las.vlr = Some((2112, WKT_32717.as_bytes().to_vec()));
    las.overlap = vec![1, 3];
    let path = las.write(&dir, "solape.las");

    let all = read(&path, &LasOptions::default()).unwrap();
    assert_eq!(all.points.len(), 3);
    assert_eq!((all.report.solape, all.report.solape_excluidos), (2, 0));
    assert_eq!(all.report.source_note(), None);
    assert!(
        all.warnings
            .iter()
            .any(|w| w.contains("2 con la bandera de solape, que se conservan")),
        "{:?}",
        all.warnings
    );

    let without = LasOptions {
        exclude_overlap: true,
        ..LasOptions::default()
    };
    let cloud = read(&path, &without).unwrap();
    let numbers: Vec<&str> = cloud.points.iter().map(|q| q.number).collect();
    assert_eq!(numbers, ["1", "3"]);
    assert_eq!((cloud.report.solape, cloud.report.solape_excluidos), (2, 1));
    assert_eq!(cloud.report.descartados, 2);
    let note = cloud.report.source_note().unwrap();
    assert!(note.contains("--sin-solape: 1 puntos"), "{note}");

    let old = TestLas::new(2, 3, three_points()).write(&dir, "sin-bandera.las");
    let cloud = read(&old, &without).unwrap();
    assert_eq!((cloud.report.solape, cloud.points.len()), (0, 2));
}

/// RD-T3: a cloud goes through the same height check as any survey.
#[test]
fn a_ground_point_with_an_impossible_height_is_e_topo_cota() {
    let dir = scratch_dir("cota");
    let mut points = three_points();
    points.push((1200, 2200, 100_000_000, 2, false));
    let path = TestLas::new(4, 6, points).write(&dir, "cota.las");
    let mut p = crate::model::Project::new("las", "EPSG:32717");
    let err = crate::survey::import_terrain(
        &mut p,
        &crate::sources::FuentesDisco,
        &path,
        &SourceCrs::default(),
        &Default::default(),
        &Default::default(),
        &LasOptions::default(),
    )
    .unwrap_err();
    assert_eq!(code(&err), "E_TOPO_COTA", "{err}");
    assert!(err.to_string().contains("z 1000000"), "{err}");
}

#[test]
fn the_crs_comes_from_the_wkt_or_the_geotiff_keys_with_the_vertical_datum() {
    let dir = scratch_dir("crs");
    for (crs, origin) in [
        (LasCrs::Wkt, "archivo (WKT)"),
        (LasCrs::GeoKeys, "archivo (claves GeoTIFF)"),
    ] {
        let layout = if crs == LasCrs::Wkt {
            LasLayout::V14Format6
        } else {
            LasLayout::V12Format3
        };
        let mut site = LasSite::whole(2_000, layout, crs);
        site.extent = [2000.0, 1000.0, 2300.0, 1300.0];
        let path = dir.join(format!("{origin}.las").replace([' ', '(', ')'], ""));
        write_site_las(&path, &site).unwrap();
        let cloud = read(&path, &LasOptions::default()).unwrap();
        assert_eq!(Crs::parse(&cloud.crs).unwrap().id, "EPSG:32717", "{origin}");
        assert_eq!(cloud.report.crs_origen, origin);
        assert_eq!(cloud.vertical_datum, VerticalDatum::Egm2008, "{origin}");
        assert!(cloud.report.datum_vertical_origen.ends_with("EPSG:3855"));
    }
}

#[test]
fn the_crs_of_the_file_and_of_the_command_line_must_agree() {
    let dir = scratch_dir("crs-orden");
    let path = TestLas::new(2, 0, three_points()).write(&dir, "c.las");
    let same = SourceCrs {
        crs: Some(WKT_32717.into()),
        ..SourceCrs::default()
    };
    let cloud = read_cloud(
        &crate::sources::FuentesDisco,
        &path,
        &LasOptions::default(),
        &same,
    )
    .unwrap();
    assert_eq!(cloud.crs, "EPSG:32717");
    assert_eq!(cloud.given.crs, None);
    assert_eq!(cloud.report.crs_origen, "archivo (claves GeoTIFF) = --crs");
    let other = SourceCrs {
        crs: Some("EPSG:32718".into()),
        ..SourceCrs::default()
    };
    let e = read_cloud(
        &crate::sources::FuentesDisco,
        &path,
        &LasOptions::default(),
        &other,
    )
    .unwrap_err();
    assert_eq!(code(&e), "E_CRS", "{e}");
    let mut bare = TestLas::new(2, 0, three_points());
    bare.vlr = None;
    let path = bare.write(&dir, "sin-crs.las");
    let cloud = read_cloud(
        &crate::sources::FuentesDisco,
        &path,
        &LasOptions::default(),
        &other,
    )
    .unwrap();
    assert_eq!(
        (cloud.crs.as_str(), cloud.report.crs_origen.as_str()),
        ("", "--crs")
    );
    assert_eq!(cloud.given.crs.as_deref(), Some("EPSG:32718"));
    assert_eq!(cloud.vertical_datum, VerticalDatum::Undeclared);
}

#[test]
fn the_vertical_datum_of_the_file_and_of_the_command_line_must_agree() {
    let dir = scratch_dir("datum");
    let mut site = LasSite::whole(500, LasLayout::V12Format3, LasCrs::GeoKeys);
    site.extent = [2000.0, 1000.0, 2100.0, 1100.0];
    let path = dir.join("d.las");
    write_site_las(&path, &site).unwrap();
    let egm96 = LasOptions {
        vertical_datum: Some(VerticalDatum::Egm96),
        ..LasOptions::default()
    };
    assert_eq!(code(&read(&path, &egm96).unwrap_err()), "E_DATUM");
    let bare = TestLas::new(2, 0, three_points()).write(&dir, "bare.las");
    let cloud = read(&bare, &egm96).unwrap();
    assert_eq!(cloud.vertical_datum, VerticalDatum::Egm96);
    assert_eq!(cloud.report.datum_vertical_origen, "--datum-vertical");
}

#[test]
fn a_compound_wkt_splits_into_horizontal_and_vertical() {
    let compound = format!(
        r#"COMPD_CS["x",{WKT_32717},VERT_CS["EGM96 height",VERT_DATUM["EGM96 geoid",2005,AUTHORITY["EPSG","5171"]],UNIT["metre",1],AUTHORITY["EPSG","5773"]]]"#
    );
    let (h, v) = split_compound(&compound);
    assert_eq!(h.as_deref(), Some(WKT_32717));
    assert_eq!(v, Some(5773));
    assert_eq!(split_compound(WKT_32717), (Some(WKT_32717.into()), None));
}

/// WGS 84 / UTM 17S + EGM2008 height as WKT 2 (ISO 19162:2019), the way PDAL and LAStools write
/// it in LAS 1.4: the vertical datum carries its own ID before the vertical CRS's.
const WKT2_COMPOUND: &str = r#"COMPOUNDCRS["WGS 84 / UTM zone 17S + EGM2008 height",
    PROJCRS["WGS 84 / UTM zone 17S",
        BASEGEOGCRS["WGS 84",DATUM["World Geodetic System 1984",ELLIPSOID["WGS 84",6378137,298.257223563,LENGTHUNIT["metre",1]]],PRIMEM["Greenwich",0,ANGLEUNIT["degree",0.0174532925199433]],ID["EPSG",4326]],
        CONVERSION["UTM zone 17S",METHOD["Transverse Mercator",ID["EPSG",9807]],PARAMETER["Longitude of natural origin",-81,ANGLEUNIT["degree",0.0174532925199433],ID["EPSG",8802]]],
        CS[Cartesian,2],AXIS["(E)",east,ORDER[1],LENGTHUNIT["metre",1]],AXIS["(N)",north,ORDER[2],LENGTHUNIT["metre",1]],
        ID["EPSG",32717]],
    VERTCRS["EGM2008 height",
        VDATUM["EGM2008 geoid",ID["EPSG",1027]],
        CS[vertical,1],AXIS["gravity-related height (H)",up,LENGTHUNIT["metre",1]],
        ID["EPSG",3855]],
    ID["EPSG",9518]]"#;

/// RD-T12: a WKT 2 `COMPOUNDCRS` gives its horizontal CRS and the vertical datum of its `VERTCRS`.
#[test]
fn a_wkt2_compound_crs_splits_into_horizontal_and_vertical() {
    let (h, v) = split_compound(WKT2_COMPOUND);
    let h = h.unwrap();
    assert!(
        h.starts_with("PROJCRS[") && h.ends_with("ID[\"EPSG\",32717]]"),
        "{h}"
    );
    assert_eq!(Crs::parse(&h).unwrap().id, "EPSG:32717");
    assert_eq!(v, Some(3855));
    assert_eq!(
        keyword_positions(r#"BASEGEOGCRS["A"],GEOGCRS["B"]"#, "GEOGCRS"),
        vec![17],
        "a keyword inside another is not it"
    );
    assert_eq!(
        last_epsg_id(r#"VERTCRS["x",VDATUM["y",ID["EPSG",1027]],ID["EPSG",5773]]"#),
        Some(5773)
    );
    assert_eq!(last_epsg_id(r#"VERTCRS["x",ID["ESRI",5773]]"#), None);
}

/// RD-T12: a LAS 1.4 cloud in memory whose WKT record is a WKT 2 compound CRS enters in that
/// CRS and on EGM2008.
#[test]
fn a_cloud_with_a_wkt2_compound_crs_gives_crs_and_vertical_datum() {
    let mut las = TestLas::new(4, 6, three_points());
    las.vlr = Some((WKT_RECORD, WKT2_COMPOUND.as_bytes().to_vec()));
    let cloud = read_bytes(&las.bytes(), &LasOptions::default()).unwrap();
    assert_eq!(Crs::parse(&cloud.crs).unwrap().id, "EPSG:32717");
    assert_eq!(cloud.report.crs_origen, "archivo (WKT)");
    assert_eq!(cloud.vertical_datum, VerticalDatum::Egm2008);
    assert_eq!(
        cloud.report.datum_vertical_origen,
        "archivo (WKT) EPSG:3855"
    );
}

/// RD-T10b: a WKT 2 `COORDINATEMETADATA` wraps the CRS and gives the coordinate epoch; the
/// `FRAMEEPOCH` of a dynamic datum is not the coordinates' epoch.
#[test]
fn a_wkt2_coordinate_metadata_gives_the_crs_and_its_epoch() {
    let wrapped = format!("COORDINATEMETADATA[{WKT2_COMPOUND},EPOCH[2016.43]]");
    let (crs, epoch) = split_coordinate_metadata(&wrapped);
    assert_eq!(crs, WKT2_COMPOUND);
    assert_eq!(epoch, Some(2016.43));
    assert_eq!(
        split_coordinate_metadata(WKT2_COMPOUND),
        (WKT2_COMPOUND, None)
    );
    let frame_only = r#"GEOGCRS["x",DYNAMIC[FRAMEEPOCH[2010]],ID["EPSG",4326]]"#;
    assert_eq!(split_coordinate_metadata(frame_only).1, None);

    let mut las = TestLas::new(4, 6, three_points());
    las.vlr = Some((WKT_RECORD, wrapped.into_bytes()));
    let cloud = read_bytes(&las.bytes(), &LasOptions::default()).unwrap();
    assert_eq!(Crs::parse(&cloud.crs).unwrap().id, "EPSG:32717");
    assert_eq!(cloud.vertical_datum, VerticalDatum::Egm2008);
    assert_eq!(cloud.epoch, Some(2016.43));
}

/// The synthetic site: the cloud keeps exactly the ground returns that are not withheld, and
/// none of them is a withheld one 30 m up, a roof or a low noise point.
#[test]
fn the_demo_site_keeps_its_ground_and_nothing_else() {
    let dir = scratch_dir("sitio");
    let mut site = LasSite::whole(20_000, LasLayout::V14Format6, LasCrs::Wkt);
    site.extent = [2100.0, 1100.0, 2700.0, 1700.0];
    let path = dir.join("sitio.las");
    let written = write_site_las(&path, &site).unwrap();
    let classes: Vec<u8> = written.by_class.iter().map(|c| c.0).collect();
    assert_eq!(classes, vec![2, 6, 7], "{written:?}");
    let cloud = read(&path, &LasOptions::default()).unwrap();
    let ground = written.by_class[0].1;
    assert_eq!(cloud.points.len() as u64, ground - written.withheld);
    assert_eq!(cloud.report.retenidos, written.withheld);
    assert!(written.withheld > 0);
    for q in cloud.points.iter() {
        let truth = crate::demo_terrain::ground_height(q.e, q.n);
        assert!(
            (q.z - truth).abs() < 0.002,
            "{} at {} {}: {} vs {truth}",
            q.number,
            q.e,
            q.n,
            q.z
        );
    }
}
