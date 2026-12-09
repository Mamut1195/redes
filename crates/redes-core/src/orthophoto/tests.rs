use super::*;
use crate::scratch::scratch_dir;
use crate::sources::{FuentesDisco, FuentesMemoria};

/// The import as the CLI runs it: read from the disk and, unless `dry`, its tiles written beside
/// `project` as the save does, then opened from there.
fn import_orthophoto(
    p: &mut Project,
    project: &Path,
    req: &OrthoRequest,
    dry: bool,
) -> Result<OrthoReport, RedesError> {
    if dry {
        return super::import_orthophoto(&mut p.clone(), &FuentesDisco, req);
    }
    let mut report = super::import_orthophoto(p, &FuentesDisco, req)?;
    let photo = p.ortofoto.as_mut().expect("imported");
    let built = photo.pending.take().expect("tiles not saved yet");
    photo.data = ortho_file::store(&crate::storage::DiskStorage, project, &built)?;
    photo.open_beside(&crate::storage::DiskStorage, project);
    report.file = Some(photo.data.file.clone());
    Ok(report)
}

fn world_file_beside(image: &Path) -> Option<PathBuf> {
    super::world_file_beside(&FuentesDisco, image)
}

fn read_geotiff_tags(path: &Path) -> Result<GeoTiffTags, RedesError> {
    super::read_geotiff_tags(&FuentesDisco, path)
}

#[test]
fn an_orthophoto_imports_from_memory_without_the_disk() {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let fuentes = FuentesMemoria::new()
        .con("entrega/foto.png", png)
        .con("entrega/foto.pgw", "1\n0\n0\n-1\n500000.5\n9800000.5\n");
    let mut p = Project::new("orto", "EPSG:32717");
    let req = request(Path::new("entrega/foto.png"), Some("EPSG:32717"));
    let report = super::import_orthophoto(&mut p, &fuentes, &req).unwrap();
    assert_eq!((report.width_px, report.height_px), (4, 4));
    assert_eq!(report.georeference, "world file foto.pgw");
    assert!(report.file.is_none(), "nothing is written by the import");
    let photo = p.ortofoto.as_ref().unwrap();
    assert!(photo.pending.is_some() && photo.store.is_none());
    assert_eq!(photo.data.blake3.len(), 64);
}

#[test]
fn the_save_writes_the_tiles_an_import_left_in_memory() {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let fuentes = FuentesMemoria::new()
        .con("foto.png", png)
        .con("foto.pgw", "1\n0\n0\n-1\n500000.5\n9800000.5\n");
    let mut p = Project::new("orto", "EPSG:32717");
    super::import_orthophoto(
        &mut p,
        &fuentes,
        &request(Path::new("foto.png"), Some("EPSG:32717")),
    )
    .unwrap();
    let path = scratch_dir("guardar-pendiente").join("p.redes");
    crate::project_io::save(&p, &path).unwrap();
    let hash = p.ortofoto.as_ref().unwrap().data.blake3.clone();
    assert!(
        ortho_file::path_beside(&path, &hash).is_file(),
        "the save wrote the tiles"
    );
    let opened = crate::project_io::load(&path).unwrap();
    let photo = opened.ortofoto.as_ref().unwrap();
    assert!(
        photo.store.is_some() && photo.problem.is_none(),
        "{:?}",
        photo.problem
    );
    assert_eq!(photo.data.file, ortho_file::file_name(&path, &hash));
}

fn request(image: &Path, crs: Option<&str>) -> OrthoRequest {
    OrthoRequest {
        image: image.to_path_buf(),
        world: None,
        crs: SourceCrs {
            crs: crs.map(str::to_string),
            ..Default::default()
        },
        note: None,
    }
}

fn write_world(path: &Path, g: &Georef) {
    let text = [g.a, g.d, g.b, g.e, g.c, g.f]
        .map(|v| format!("{v:.10}"))
        .join("\n");
    std::fs::write(path, text).unwrap();
}

/// A colour that says where in the project it is: 20 m squares of a checkerboard.
fn checker(e: f64, n: f64) -> [u8; 4] {
    let dark = ((e / 20.0).floor() as i64 + (n / 20.0).floor() as i64) % 2 == 0;
    if dark {
        [40, 60, 30, 255]
    } else {
        [220, 200, 150, 255]
    }
}

fn near_a_checker_edge(e: f64, n: f64, margin: f64) -> bool {
    let off = |v: f64| {
        let r = v.rem_euclid(20.0);
        r < margin || r > 20.0 - margin
    };
    off(e) || off(n)
}

#[test]
fn a_world_file_reads_its_six_numbers_in_order() {
    let g = Georef::parse_world_file("0.5\n0\n0\n-0,5\n758000.25\n9797999.75\n").unwrap();
    assert_eq!((g.a, g.e, g.c, g.f), (0.5, -0.5, 758_000.25, 9_797_999.75));
    assert!(g.is_north_up());
    assert_eq!(
        g.to_map(0.0, 0.0),
        (758_000.0, 9_798_000.0),
        "the first pixel's corner"
    );
    let (u, v) = g.to_image(758_010.0, 9_797_990.0);
    assert!((u - 20.0).abs() < 1e-9 && (v - 20.0).abs() < 1e-9);
    for bad in ["1 2 3", "a b c d e f", "1 0 0 0 5 6", "1 0 0 -1 5 6 7"] {
        let e = Georef::parse_world_file(bad).unwrap_err();
        assert_eq!(
            e.code(),
            crate::error::ErrorCode::OrthophotoGeoref,
            "{bad}: {e}"
        );
    }
    let rotated = Georef {
        a: 0.4,
        d: 0.3,
        b: 0.3,
        e: -0.4,
        c: 10.0,
        f: 20.0,
    };
    assert!(!rotated.is_north_up());
    let (x, y) = rotated.to_map(7.25, 3.5);
    let (u, v) = rotated.to_image(x, y);
    assert!((u - 7.25).abs() < 1e-9 && (v - 3.5).abs() < 1e-9);
}

#[test]
fn the_world_file_is_found_beside_the_image() {
    let dir = scratch_dir("world");
    let png = dir.join("foto.png");
    std::fs::write(&png, b"").unwrap();
    assert_eq!(world_file_beside(&png), None);
    std::fs::write(dir.join("foto.pgw"), "1\n0\n0\n-1\n0\n0\n").unwrap();
    assert_eq!(world_file_beside(&png), Some(dir.join("foto.pgw")));
    let jpg = dir.join("otra.jpeg");
    std::fs::write(dir.join("otra.wld"), "1\n0\n0\n-1\n0\n0\n").unwrap();
    assert_eq!(world_file_beside(&jpg), Some(dir.join("otra.wld")));
}

/// Same CRS and north-up: the delivered pixels go in as they are, where the world file says.
#[test]
fn a_north_up_image_in_the_projects_crs_goes_in_untouched() {
    let dir = scratch_dir("directa");
    let mut p = crate::demo_city::ciudad().unwrap();
    let b = p.terrain.as_ref().unwrap().bbox;
    let px = 2.0;
    let (w, h) = (
        (b.width() / px).ceil() as u32,
        (b.height() / px).ceil() as u32,
    );
    let g = Georef {
        a: px,
        d: 0.0,
        b: 0.0,
        e: -px,
        c: b.xmin + 1.0,
        f: b.ymax - 1.0,
    };
    let image = RgbaImage::from_fn(w, h, |x, y| {
        let (e, n) = g.to_map(f64::from(x) + 0.5, f64::from(y) + 0.5);
        image::Rgba(checker(e, n))
    });
    let png = dir.join("orto.png");
    image.save(&png).unwrap();
    write_world(&png.with_extension("pgw"), &g);
    let project = dir.join("ciudad.redes");
    let report =
        import_orthophoto(&mut p, &project, &request(&png, Some("EPSG:32717")), false).unwrap();
    assert_eq!(report.resampling_error_px, None);
    assert!(report.resampling.starts_with("ninguno"));
    assert_eq!((report.width_px, report.height_px), (w, h));
    assert_eq!(report.metres_per_px, [2.0, 2.0]);
    assert_eq!(report.extent[0], b.xmin);
    assert_eq!(report.extent[3], b.ymax);
    assert_eq!(report.terrain_coverage, Some(1.0));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let photo = p.ortofoto.as_ref().expect("recorded");
    let store = photo.store.as_ref().expect("opened");
    let full = store.coarse(u32::MAX).unwrap();
    assert_eq!(
        full.image.as_raw(),
        image.as_raw(),
        "level 0 is the delivery, pixel for pixel"
    );
    let source = p.fuentes.last().unwrap();
    assert_eq!(source.formato, "ortofoto");
    assert!(
        !source.archivo.contains(['/', '\\']),
        "only the file name, never the delivery's folder: {}",
        source.archivo
    );
}

/// The usual Ecuadorian delivery, a photo in WGS 84 / UTM 17S on a project in SIRGAS 2000 /
/// UTM 17S: only EPSG's null transformations between them, so the pixels go in as delivered and
/// the tiles are the same as in a WGS 84 project (F21-03g).
#[test]
fn a_photo_across_a_null_transformation_goes_in_untouched() {
    let image = RgbaImage::from_fn(64, 48, |x, y| {
        image::Rgba([(x * 4) as u8, (y * 5) as u8, 90, 255])
    });
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let fuentes = FuentesMemoria::new()
        .con("foto.png", png)
        .con("foto.pgw", "0.3\n0\n0\n-0.3\n758000.15\n9797999.85\n");
    let import_into = |crs: &str| {
        let mut p = Project::new("orto", crs);
        let report = super::import_orthophoto(
            &mut p,
            &fuentes,
            &request(Path::new("foto.png"), Some("EPSG:32717")),
        )
        .unwrap();
        (report, p.ortofoto.unwrap().data.blake3)
    };
    let (sirgas, sirgas_tiles) = import_into("EPSG:31977");
    let (wgs84, wgs84_tiles) = import_into("EPSG:32717");
    assert!(sirgas.reprojection.is_some(), "the null step is recorded");
    assert!(
        sirgas.resampling.starts_with("ninguno"),
        "{}",
        sirgas.resampling
    );
    assert_eq!(sirgas.resampling_error_px, None);
    assert_eq!((sirgas.width_px, sirgas.height_px), (64, 48));
    assert_eq!(sirgas.extent, wgs84.extent);
    assert_eq!(sirgas_tiles, wgs84_tiles, "the same tiles byte for byte");
}

/// Another CRS: resampled through the control grid within a hundredth of a pixel, and the
/// checkerboard lands on the project's coordinates.
#[test]
fn an_image_in_another_crs_is_reprojected_onto_the_project() {
    let dir = scratch_dir("reproyectada");
    let mut p = crate::demo_city::ciudad().unwrap();
    let b = p.terrain.as_ref().unwrap().bbox;
    let to_18 = Reprojection::new(
        &Crs::parse("EPSG:32717").unwrap(),
        &Crs::parse("EPSG:32718").unwrap(),
        None,
    )
    .unwrap();
    let from_18 = Reprojection::new(
        &Crs::parse("EPSG:32718").unwrap(),
        &Crs::parse("EPSG:32717").unwrap(),
        None,
    )
    .unwrap();
    let corners = [
        to_18.apply(b.xmin, b.ymin),
        to_18.apply(b.xmax, b.ymin),
        to_18.apply(b.xmin, b.ymax),
        to_18.apply(b.xmax, b.ymax),
    ];
    let (x0, x1) = corners
        .iter()
        .fold((f64::MAX, f64::MIN), |a, c| (a.0.min(c.0), a.1.max(c.0)));
    let (y0, y1) = corners
        .iter()
        .fold((f64::MAX, f64::MIN), |a, c| (a.0.min(c.1), a.1.max(c.1)));
    let px = 2.0;
    let g = Georef {
        a: px,
        d: 0.0,
        b: 0.0,
        e: -px,
        c: x0 + 1.0,
        f: y1 - 1.0,
    };
    let (w, h) = (
        ((x1 - x0) / px).ceil() as u32,
        ((y1 - y0) / px).ceil() as u32,
    );
    let image = RgbaImage::from_fn(w, h, |x, y| {
        let (sx, sy) = g.to_map(f64::from(x) + 0.5, f64::from(y) + 0.5);
        let (e, n) = from_18.apply(sx, sy);
        image::Rgba(checker(e, n))
    });
    let png = dir.join("orto18.png");
    image.save(&png).unwrap();
    write_world(&png.with_extension("pgw"), &g);
    let report = import_orthophoto(
        &mut p,
        &dir.join("ciudad.redes"),
        &request(&png, Some("EPSG:32718")),
        false,
    )
    .unwrap();
    let error = report.resampling_error_px.expect("resampled");
    assert!(error < 0.01, "control grid error {error} px");
    assert!(report.reprojection.is_some());
    assert_eq!(report.declared_crs, "EPSG:32718");
    let store = p.ortofoto.as_ref().unwrap().store.clone().unwrap();
    let full = store.coarse(u32::MAX).unwrap();
    let (mut checked, mut wrong) = (0, 0);
    for i in 0..40 {
        for j in 0..40 {
            let e = b.xmin + (f64::from(i) + 0.37) / 40.0 * b.width();
            let n = b.ymin + (f64::from(j) + 0.61) / 40.0 * b.height();
            if near_a_checker_edge(e, n, 5.0) {
                continue;
            }
            let got = full.sample(e, n);
            let want = checker(e, n);
            checked += 1;
            if (got[0] - crate::ortho_file::srgb_to_linear(want[0])).abs() > 0.02 {
                wrong += 1;
            }
        }
    }
    assert!(
        checked > 300 && wrong == 0,
        "{wrong} of {checked} points off"
    );
}

#[test]
fn the_crs_is_declared_never_assumed() {
    let dir = scratch_dir("sin-crs");
    let mut p = crate::demo_city::ciudad().unwrap();
    let png = dir.join("a.png");
    RgbaImage::from_pixel(10, 10, image::Rgba([1, 2, 3, 255]))
        .save(&png)
        .unwrap();
    write_world(
        &png.with_extension("pgw"),
        &Georef {
            a: 1.0,
            d: 0.0,
            b: 0.0,
            e: -1.0,
            c: 758_000.0,
            f: 9_797_000.0,
        },
    );
    let err =
        import_orthophoto(&mut p, &dir.join("p.redes"), &request(&png, None), false).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::Crs, "{err}");
    assert!(p.ortofoto.is_none());
    std::fs::remove_file(png.with_extension("pgw")).unwrap();
    let err = import_orthophoto(
        &mut p,
        &dir.join("p.redes"),
        &request(&png, Some("EPSG:32717")),
        false,
    )
    .unwrap_err();
    assert_eq!(
        err.code(),
        crate::error::ErrorCode::OrthophotoGeoref,
        "{err}"
    );
    std::fs::write(dir.join("b.png"), b"no es una imagen").unwrap();
    write_world(
        &dir.join("b.pgw"),
        &Georef {
            a: 1.0,
            d: 0.0,
            b: 0.0,
            e: -1.0,
            c: 0.0,
            f: 0.0,
        },
    );
    let err = import_orthophoto(
        &mut p,
        &dir.join("p.redes"),
        &request(&dir.join("b.png"), Some("EPSG:32717")),
        false,
    )
    .unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::Orthophoto, "{err}");
}

/// RD-T4: a photo whose world file holds 17N numbers is not placed under 17S.
#[test]
fn a_photo_outside_the_area_of_use_of_its_crs_is_refused() {
    let dir = scratch_dir("fuera-de-area");
    let mut p = crate::demo_city::ciudad().unwrap();
    let png = dir.join("norte.png");
    RgbaImage::from_pixel(10, 10, image::Rgba([1, 2, 3, 255]))
        .save(&png)
        .unwrap();
    write_world(
        &png.with_extension("pgw"),
        &Georef {
            a: 1.0,
            d: 0.0,
            b: 0.0,
            e: -1.0,
            c: 758_000.0,
            f: 97_000.0,
        },
    );
    let err = import_orthophoto(
        &mut p,
        &dir.join("p.redes"),
        &request(&png, Some("EPSG:32717")),
        false,
    )
    .unwrap_err();
    assert!(err.to_string().starts_with("E_CRS_FUERA_DE_AREA:"), "{err}");
    assert!(err.to_string().contains("esquina de la imagen"), "{err}");
    assert!(p.ortofoto.is_none());
}

fn write_geotiff(path: &Path, epsg: u16, west: f64, north: f64, px: f64) {
    let (w, h) = (40u32, 30u32);
    let data: Vec<u8> = (0..w * h).flat_map(|i| [(i % 200) as u8, 90, 60]).collect();
    write_geotiff_pixels(path, epsg, (west, north, px), (w, h), &data, None);
}

fn write_geotiff_pixels(
    path: &Path,
    epsg: u16,
    (west, north, px): (f64, f64, f64),
    (w, h): (u32, u32),
    data: &[u8],
    nodata: Option<&str>,
) {
    use tiff::encoder::{TiffEncoder, colortype::RGB8};
    use tiff::tags::Tag;
    let mut enc = TiffEncoder::new(std::fs::File::create(path).unwrap()).unwrap();
    let mut img = enc.new_image::<RGB8>(w, h).unwrap();
    img.encoder()
        .write_tag(Tag::ModelPixelScaleTag, &[px, px, 0.0][..])
        .unwrap();
    img.encoder()
        .write_tag(
            Tag::ModelTiepointTag,
            &[0.0, 0.0, 0.0, west, north, 0.0][..],
        )
        .unwrap();
    img.encoder()
        .write_tag(
            Tag::GeoKeyDirectoryTag,
            &[1u16, 1, 0, 2, 1024, 0, 1, 1, 3072, 0, 1, epsg][..],
        )
        .unwrap();
    if let Some(text) = nodata {
        img.encoder().write_tag(Tag::GdalNodata, text).unwrap();
    }
    img.write_data(data).unwrap();
}

/// RD-T7: a GeoTIFF with `GDAL_NODATA` has no image where every band holds it: its border is
/// transparent, and a dark pixel with one band at the value stays.
#[test]
fn the_nodata_of_a_geotiff_is_transparent() {
    let dir = scratch_dir("nodata");
    let (w, h) = (20u32, 16u32);
    let border = |x: u32, y: u32| x < 2 || y < 2 || x >= w - 2 || y >= h - 2;
    let data: Vec<u8> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .flat_map(|(x, y)| match (border(x, y), (x, y)) {
            (true, _) => [0, 0, 0],
            (false, (5, 5)) => [0, 0, 40],
            _ => [120, 90, 60],
        })
        .collect();
    let tif = dir.join("orto.tif");
    let place = (758_100.0, 9_797_200.0, 1.0);
    write_geotiff_pixels(&tif, 32717, place, (w, h), &data, Some("0"));
    assert_eq!(read_geotiff_tags(&tif).unwrap().nodata, Some(0.0));

    let mut p = crate::demo_city::ciudad().unwrap();
    let report =
        import_orthophoto(&mut p, &dir.join("p.redes"), &request(&tif, None), false).unwrap();
    let border_px = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| border(x, y))
        .count() as u64;
    assert_eq!(report.nodata, Some(0.0));
    assert_eq!(report.nodata_px, border_px);
    let photo = p.ortofoto.as_ref().unwrap();
    let full = photo.store.as_ref().unwrap().coarse(u32::MAX).unwrap();
    assert_eq!(full.image.get_pixel(0, 0).0, [0, 0, 0, 0]);
    assert_eq!(full.image.get_pixel(w - 1, h / 2).0[3], 0);
    assert_eq!(full.image.get_pixel(5, 5).0, [0, 0, 40, 255]);
    assert_eq!(full.image.get_pixel(8, 8).0, [120, 90, 60, 255]);

    let plain = dir.join("sin.tif");
    write_geotiff_pixels(&plain, 32717, place, (w, h), &data, None);
    let report =
        import_orthophoto(&mut p, &dir.join("p.redes"), &request(&plain, None), false).unwrap();
    assert_eq!((report.nodata, report.nodata_px), (None, 0));
    let full = p.ortofoto.as_ref().unwrap().store.as_ref().unwrap();
    let full = full.coarse(u32::MAX).unwrap();
    assert_eq!(full.image.get_pixel(0, 0).0, [0, 0, 0, 255]);

    let bad = dir.join("mala.tif");
    write_geotiff_pixels(&bad, 32717, place, (w, h), &data, Some("negro"));
    let e = read_geotiff_tags(&bad).unwrap_err();
    assert!(e.to_string().contains("GDAL_NODATA"), "{e}");
}

#[test]
fn a_geotiff_says_where_it_lies_and_its_crs() {
    let dir = scratch_dir("geotiff");
    let tif = dir.join("orto.tif");
    write_geotiff(&tif, 32717, 758_100.0, 9_797_200.0, 0.5);
    let tags = read_geotiff_tags(&tif).unwrap();
    assert_eq!(tags.crs.as_deref(), Some("EPSG:32717"));
    let g = tags.georef.unwrap();
    assert_eq!(
        g.to_map(0.0, 0.0),
        (758_100.0, 9_797_200.0),
        "tie point at the corner"
    );
    let mut p = crate::demo_city::ciudad().unwrap();
    let err = import_orthophoto(
        &mut p,
        &dir.join("p.redes"),
        &request(&tif, Some("EPSG:32718")),
        false,
    )
    .unwrap_err();
    assert!(
        err.code() == crate::error::ErrorCode::Crs && err.to_string().contains("GeoTIFF"),
        "{err}"
    );
    let report =
        import_orthophoto(&mut p, &dir.join("p.redes"), &request(&tif, None), false).unwrap();
    assert_eq!(report.source_format, "geotiff");
    assert_eq!(report.declared_crs, "EPSG:32717");
    assert_eq!(report.extent[0], 758_100.0);
    let again = import_orthophoto(
        &mut p,
        &dir.join("p.redes"),
        &request(&tif, Some("EPSG:32717")),
        false,
    )
    .unwrap();
    assert_eq!(again.replaces.as_deref(), Some("orto.tif"));
}

/// A photo over part of the site: the report says how much terrain it covers and which network
/// points fall off it.
#[test]
fn a_photo_that_misses_part_of_the_site_says_so() {
    let dir = scratch_dir("parcial");
    let mut p = crate::demo_city::ciudad().unwrap();
    let b = p.terrain.as_ref().unwrap().bbox;
    let half_w = b.width() / 2.0;
    let px = 4.0;
    let g = Georef {
        a: px,
        d: 0.0,
        b: 0.0,
        e: -px,
        c: b.xmin + px / 2.0,
        f: b.ymax - px / 2.0,
    };
    let png = dir.join("mitad.png");
    RgbaImage::from_pixel(
        (half_w / px) as u32,
        (b.height() / px) as u32,
        image::Rgba([9, 9, 9, 255]),
    )
    .save(&png)
    .unwrap();
    write_world(&png.with_extension("pgw"), &g);
    let report = import_orthophoto(
        &mut p,
        &dir.join("p.redes"),
        &request(&png, Some("EPSG:32717")),
        true,
    )
    .unwrap();
    let coverage = report.terrain_coverage.unwrap();
    assert!((0.3..0.7).contains(&coverage), "{coverage}");
    assert!(report.network_outside > 0 && !report.network_outside_codes.is_empty());
    let codes: Vec<&str> = report.warnings.iter().map(|w| w.0).collect();
    assert_eq!(
        codes,
        ["W_ORTOFOTO_NO_CUBRE_TERRENO", "W_ORTOFOTO_NO_CUBRE_RED"]
    );
    assert!(p.ortofoto.is_none(), "--dry-run changes nothing");
    assert!(report.file.is_none());
    let written = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().ends_with("redes-ortofoto"));
    assert!(!written, "--dry-run writes nothing");
}

#[test]
fn the_photo_mixes_over_the_terrain_as_the_settings_say() {
    let base = [0.4, 0.5, 0.3];
    let photo = [0.8, 0.2, 0.1, 1.0];
    let alone = PhotoSettings::default();
    assert!(!alone.shading);
    assert_eq!(colour_with_photo(base, 0.5, photo, &alone), [0.8, 0.2, 0.1]);
    let shaded = PhotoSettings {
        shading: true,
        ..alone
    };
    let c = colour_with_photo(base, 0.5, photo, &shaded);
    assert!((c[0] - 0.4).abs() < 1e-6 && (c[1] - 0.1).abs() < 1e-6 && (c[2] - 0.05).abs() < 1e-6);
    let none = [0.0, 0.0, 0.0, 0.0];
    assert_eq!(
        colour_with_photo(base, 0.5, none, &alone),
        [0.2, 0.25, 0.15]
    );
    let half = PhotoSettings {
        opacity: 0.5,
        ..alone
    };
    let c = colour_with_photo(base, 1.0, photo, &half);
    assert!((c[0] - 0.6).abs() < 1e-6 && (c[1] - 0.35).abs() < 1e-6);
    assert_eq!(fmt_resolution(0.25), "0,25");
    assert_eq!(fmt_resolution(2.0), "2");
}

/// The city with a photo of one colour over all of its terrain, imported beside `dir/p.redes`.
fn city_with_photo(dir: &Path, colour: [u8; 4]) -> Project {
    let mut p = crate::demo_city::ciudad().unwrap();
    let b = p.terrain.as_ref().unwrap().bbox;
    let px = 4.0;
    let png = dir.join("toda.png");
    RgbaImage::from_pixel(
        (b.width() / px).ceil() as u32,
        (b.height() / px).ceil() as u32,
        image::Rgba(colour),
    )
    .save(&png)
    .unwrap();
    write_world(
        &png.with_extension("pgw"),
        &Georef {
            a: px,
            d: 0.0,
            b: 0.0,
            e: -px,
            c: b.xmin + px / 2.0,
            f: b.ymax - px / 2.0,
        },
    );
    import_orthophoto(
        &mut p,
        &dir.join("p.redes"),
        &request(&png, Some("EPSG:32717")),
        false,
    )
    .unwrap();
    p
}

fn terrain_fills(p: &Project, look: crate::terrain_look::TerrainLook) -> Vec<[f32; 4]> {
    let mut cam = crate::view::Camera::default();
    cam.fit(p);
    let layers = crate::view::Layers {
        terreno: true,
        ..Default::default()
    };
    let opts = crate::view::Opciones {
        terrain_look: Some(look),
        ..Default::default()
    };
    let scene = crate::view::build_with_library(
        p,
        p.terrain.as_ref(),
        &cam,
        layers,
        None,
        &opts,
        &crate::view::ModelPieces::new(),
        &Default::default(),
    );
    scene
        .prims
        .iter()
        .filter_map(|prim| match prim {
            crate::view::Prim::Poly { fill, .. } => Some(*fill),
            _ => None,
        })
        .collect()
}

/// F21-03: the painter draws the coarse photo over its triangles; off, the terrain's colour.
#[test]
fn the_painter_drapes_the_coarse_photo() {
    let dir = scratch_dir("pintor");
    let p = city_with_photo(&dir, [220, 40, 40, 255]);
    let flat = crate::terrain_look::TerrainLook {
        shading: false,
        ..Default::default()
    };
    let reddish = |fills: &[[f32; 4]]| fills.iter().filter(|f| f[0] > 2.0 * f[1]).count();
    let on = terrain_fills(&p, flat);
    assert!(
        reddish(&on) > on.len() / 2,
        "{} of {}",
        reddish(&on),
        on.len()
    );
    let off = terrain_fills(
        &p,
        crate::terrain_look::TerrainLook {
            photo: PhotoSettings {
                shown: false,
                ..Default::default()
            },
            ..flat
        },
    );
    assert_eq!(reddish(&off), 0);
}

/// The photo goes with the project: saved and opened again it draws, a copy saved elsewhere
/// takes its file along, and without the file the project opens and says why.
#[test]
fn the_photo_survives_save_load_and_a_copy_elsewhere() {
    let dir = scratch_dir("guardar");
    let p = city_with_photo(&dir, [10, 200, 10, 255]);
    let path = dir.join("p.redes");
    crate::project_io::save(&p, &path).unwrap();
    let loaded = crate::project_io::load(&path).unwrap();
    let photo = loaded.ortofoto.as_ref().expect("recorded");
    assert!(photo.store.is_some() && photo.problem.is_none());
    assert_eq!(photo.summary(), "toda.png · 4 m/px · EPSG:32717");
    let elsewhere = scratch_dir("guardar-otro").join("q.redes");
    crate::project_io::save(&loaded, &elsewhere).unwrap();
    let copy = crate::project_io::load(&elsewhere).unwrap();
    assert!(
        copy.ortofoto.as_ref().unwrap().store.is_some(),
        "the file went along"
    );
    std::fs::remove_file(crate::ortho_file::path_beside(&path, &photo.data.blake3)).unwrap();
    let orphan = crate::project_io::load(&path).unwrap();
    let problem = orphan.ortofoto.as_ref().unwrap().problem.clone().unwrap();
    assert!(problem.starts_with("E_ORTOFOTO_INVALIDA"), "{problem}");
}

/// A one-strip YCbCr TIFF of one colour, written by hand as GDAL writes `PHOTOMETRIC=YCBCR`:
/// compression 7 (JPEG) holds a JFIF stream, with the default 2 × 2 chroma subsampling.
fn ycbcr_tiff(w: u32, h: u32, rgb: [u8; 3], compression: u16) -> Vec<u8> {
    let pixels: Vec<u8> = (0..w * h).flat_map(|_| rgb).collect();
    let mut strip = Vec::new();
    if compression == 7 {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut strip, 100)
            .encode(&pixels, w, h, image::ExtendedColorType::Rgb8)
            .unwrap();
    } else {
        strip = pixels;
    }
    let entries: [(u16, u16, u32, u32); 11] = [
        (256, 4, 1, w),
        (257, 4, 1, h),
        (258, 3, 3, 0),
        (259, 3, 1, u32::from(compression)),
        (262, 3, 1, 6),
        (273, 4, 1, 0),
        (277, 3, 1, 3),
        (278, 4, 1, h),
        (279, 4, 1, strip.len() as u32),
        (284, 3, 1, 1),
        (530, 3, 2, 2 | (2 << 16)),
    ];
    let bits_at = 8 + 2 + 12 * entries.len() as u32 + 4;
    let strip_at = bits_at + 6;
    let mut out = b"II*\0".to_vec();
    out.extend(8u32.to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    for (tag, kind, count, value) in entries {
        let value = match tag {
            258 => bits_at,
            273 => strip_at,
            _ => value,
        };
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(value.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes());
    out.extend([8u16, 8, 8].iter().flat_map(|b| b.to_le_bytes()));
    out.extend(strip);
    out
}

const WORLD: &str = "1\n0\n0\n-1\n500000.5\n9800000.5\n";

/// RD-T8: the JPEG-YCbCr GeoTIFF GDAL writes enters as RGB and says so; a YCbCr TIFF without
/// JPEG is refused with the way out.
#[test]
fn a_jpeg_ycbcr_tiff_enters_as_rgb_and_other_ycbcr_is_refused_clearly() {
    let colour = [200u8, 100, 50];
    let fuentes = FuentesMemoria::new()
        .con("orto.tif", ycbcr_tiff(32, 24, colour, 7))
        .con("orto.tfw", WORLD)
        .con("cruda.tif", ycbcr_tiff(32, 24, colour, 1));
    let (rgba, _, conversion) = decode_image(&fuentes, Path::new("orto.tif"), None).unwrap();
    assert_eq!(rgba.dimensions(), (32, 24));
    assert_eq!(conversion, Some(FROM_JPEG_YCBCR));
    for px in [rgba.get_pixel(0, 0), rgba.get_pixel(17, 13)] {
        for k in 0..3 {
            assert!(px.0[k].abs_diff(colour[k]) <= 3, "{px:?} vs {colour:?}");
        }
        assert_eq!(px.0[3], 255);
    }
    let mut p = Project::new("orto", "EPSG:32717");
    let report = super::import_orthophoto(
        &mut p,
        &fuentes,
        &request(Path::new("orto.tif"), Some("EPSG:32717")),
    )
    .unwrap();
    assert_eq!(
        report.source_format,
        format!("tif + world file; {FROM_JPEG_YCBCR}")
    );
    let e = decode_image(&fuentes, Path::new("cruda.tif"), None).unwrap_err();
    assert_eq!(e.code().as_str(), "E_ORTOFOTO");
    assert!(
        e.to_string().contains("sin compresión JPEG") && e.to_string().contains("PHOTOMETRIC=RGB"),
        "{e}"
    );
}

/// RD-T8: a 16-bit PNG or TIFF enters, each channel brought to 8 bits over its full range (no
/// stretch), and the source format says so.
#[test]
fn a_16_bit_photo_enters_at_full_scale_and_says_so() {
    let image = image::ImageBuffer::<image::Rgb<u16>, Vec<u16>>::from_pixel(
        6,
        4,
        image::Rgb([51_400, 25_700, 12_850]),
    );
    let encoded = |format| {
        let mut bytes = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    };
    let fuentes = FuentesMemoria::new()
        .con("orto16.png", encoded(image::ImageFormat::Png))
        .con("orto16.pgw", WORLD)
        .con("orto16.tif", encoded(image::ImageFormat::Tiff));
    for name in ["orto16.png", "orto16.tif"] {
        let (rgba, _, conversion) = decode_image(&fuentes, Path::new(name), None).unwrap();
        assert_eq!(rgba.get_pixel(3, 2).0, [200, 100, 50, 255], "{name}");
        assert_eq!(conversion, Some(FROM_16_BITS), "{name}");
    }
    let mut p = Project::new("orto", "EPSG:32717");
    let report = super::import_orthophoto(
        &mut p,
        &fuentes,
        &request(Path::new("orto16.png"), Some("EPSG:32717")),
    )
    .unwrap();
    assert!(
        report.source_format.ends_with(FROM_16_BITS),
        "{}",
        report.source_format
    );
    let eight = FuentesMemoria::new().con("ocho.png", {
        let mut bytes = Vec::new();
        image::RgbImage::from_pixel(2, 2, image::Rgb([200, 100, 50]))
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    });
    let (_, _, conversion) = decode_image(&eight, Path::new("ocho.png"), None).unwrap();
    assert_eq!(conversion, None, "8 bits are not converted");
}
