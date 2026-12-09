//! Accuracy against published examples (EPSG Guidance Note 7-2, Ordnance Survey) and against
//! PROJ 9.8.1 with the same EPSG parameters, where no published control point was at hand.

use super::*;

const SUB_MM: f64 = 0.000_5;

fn dms(d: f64, m: f64, s: f64) -> f64 {
    d + m / 60.0 + s / 3600.0
}

fn close(got: (f64, f64), want: (f64, f64), tol: f64) {
    assert!(
        (got.0 - want.0).abs() <= tol && (got.1 - want.1).abs() <= tol,
        "got ({:.4}, {:.4}), want ({:.4}, {:.4}) ± {tol}",
        got.0,
        got.1,
        want.0,
        want.1
    );
}

fn project(code: u32, lon: f64, lat: f64) -> (f64, f64) {
    Crs::from_epsg(code).unwrap().from_geographic(lon, lat)
}

#[test]
fn transverse_mercator_matches_the_ordnance_survey_worked_example_to_the_millimetre() {
    // OS «A guide to coordinate systems in Great Britain», annex C: Caister water tower.
    let airy = Ellipsoid {
        a: 6_377_563.396,
        inv_f: 299.324_964_6,
    };
    let national_grid = TmParams {
        lat0: 49.0,
        lon0: -2.0,
        k0: 0.999_601_271_7,
        false_e: 400_000.0,
        false_n: -100_000.0,
    };
    let tm = TransverseMercator::new(airy, national_grid);
    let (lon, lat) = (dms(1.0, 43.0, 4.5177), dms(52.0, 39.0, 27.2531));
    close(tm.forward(lon, lat), (651_409.903, 313_177.270), 0.001);
    let back = tm.inverse(651_409.903, 313_177.270);
    close(back, (lon, lat), 1e-8);
}

#[test]
fn geographic_and_projected_go_round_trip_below_a_tenth_of_a_millimetre() {
    for code in [32717, 32618, 24877, 31977, 3116, 3114, 9377, 11118] {
        let crs = Crs::from_epsg(code).unwrap();
        let TmParams { lon0, .. } = match crs.projection {
            Projection::TransverseMercator(tm) => tm,
            Projection::Geographic => unreachable!(),
        };
        for (dlon, lat) in [(-2.9, -2.9), (0.0, 0.0), (2.5, 4.6), (1.0, 11.0)] {
            let (x, y) = crs.from_geographic(lon0 + dlon, lat);
            let (lon, lat2) = crs.to_geographic(x, y);
            let again = crs.from_geographic(lon, lat2);
            close(again, (x, y), 0.000_1);
            close((lon, lat2), (lon0 + dlon, lat), 1e-9);
        }
    }
}

#[test]
fn utm_and_the_magna_origins_match_proj() {
    close(
        project(32717, -78.5, -0.2),
        (778_274.630_7, 9_977_872.787_8),
        SUB_MM,
    );
    close(
        project(32618, -74.0, 4.6),
        (610_924.517_5, 508_526.806_3),
        SUB_MM,
    );
    close(
        project(3114, -80.0, 4.6),
        (1_008_600.537_3, 1_000_420.629_8),
        SUB_MM,
    );
    close(
        project(3116, -74.08, 4.6),
        (999_723.470_2, 1_000_420.163_8),
        SUB_MM,
    );
    close(
        project(3118, -68.0, 4.6),
        (1_008_600.537_3, 1_000_420.629_8),
        SUB_MM,
    );
    close(
        project(11116, -74.08, 4.6),
        (999_723.453_9, 1_000_419.853_5),
        SUB_MM,
    );
    close(
        project(9377, -74.08, 4.6),
        (4_880_248.454_1, 2_066_385.761_5),
        SUB_MM,
    );
}

#[test]
fn geocentric_matches_the_epsg_guidance_note_example() {
    // GN 7-2, method 9602: WGS 84, 53°48′33.820″N 2°07′46.380″E, h = 73 m.
    let xyz = geocentric(
        Ellipsoid::WGS84,
        dms(2.0, 7.0, 46.38),
        dms(53.0, 48.0, 33.82),
        73.0,
    );
    let want = [3_771_793.968, 140_253.342, 5_124_304.349];
    for i in 0..3 {
        assert!((xyz[i] - want[i]).abs() < 0.001, "{xyz:?}");
    }
    let (lon, lat, h) = geographic(Ellipsoid::WGS84, want);
    assert!((lon - dms(2.0, 7.0, 46.38)).abs() < 1e-8);
    assert!((lat - dms(53.0, 48.0, 33.82)).abs() < 1e-8);
    assert!((h - 73.0).abs() < 0.001);
}

#[test]
fn helmert_matches_the_epsg_guidance_note_example_in_both_conventions() {
    // GN 7-2, methods 9606 and 9607: WGS 72 → WGS 84.
    let source = [3_657_660.66, 255_768.55, 5_201_382.11];
    let want = [3_657_660.78, 255_778.43, 5_201_387.75];
    for (rz, convention) in [
        (0.554, RotationConvention::PositionVector),
        (-0.554, RotationConvention::CoordinateFrame),
    ] {
        let h = Helmert {
            tx: 0.0,
            ty: 0.0,
            tz: 4.5,
            rx: 0.0,
            ry: 0.0,
            rz,
            ds_ppm: 0.219,
            convention,
        };
        let out = h.apply(source, false);
        for i in 0..3 {
            assert!((out[i] - want[i]).abs() < 0.01, "{convention:?}: {out:?}");
        }
        let back = h.apply(out, true);
        for i in 0..3 {
            assert!((back[i] - source[i]).abs() < 0.001, "reverse {back:?}");
        }
    }
}

fn reproject(from: &str, to: &str, declared: Option<&str>, x: f64, y: f64) -> (f64, f64) {
    let r = Reprojection::new(
        &Crs::parse(from).unwrap(),
        &Crs::parse(to).unwrap(),
        declared,
    )
    .unwrap();
    r.apply(x, y)
}

#[test]
fn psad56_to_wgs84_with_the_igm_ecuador_parameters_matches_proj() {
    // EPSG:3990 (IGM Ecuador, 7 parameters, coordinate frame), as PROJ 9.8.1 applies it.
    let at = |e, n| reproject("EPSG:24877", "EPSG:32717", Some("EPSG:3990"), e, n);
    close(
        at(500_000.0, 9_978_000.0),
        (499_750.911_5, 9_977_636.577_1),
        0.001,
    );
    close(
        at(722_000.0, 9_680_000.0),
        (721_748.580_2, 9_679_634.982_0),
        0.001,
    );
    // EPSG:1206 (DMA, 3 parameters) lands elsewhere by metres: the choice matters.
    let dma = reproject(
        "EPSG:24877",
        "EPSG:32717",
        Some("EPSG:1206"),
        722_000.0,
        9_680_000.0,
    );
    close(dma, (721_750.282_2, 9_679_635.344_9), 0.001);
    let back = reproject(
        "EPSG:32717",
        "EPSG:24877",
        Some("EPSG:3990"),
        721_748.580_2,
        9_679_634.982_0,
    );
    close(back, (722_000.0, 9_680_000.0), 0.001);
}

#[test]
fn psad56_without_a_declared_transformation_stops_and_names_the_options() {
    let err = Reprojection::new(
        &Crs::from_epsg(24877).unwrap(),
        &Crs::from_epsg(32717).unwrap(),
        None,
    )
    .unwrap_err();
    assert!(err.to_string().starts_with("E_CRS:"), "{err}");
    assert!(
        err.to_string().contains("EPSG:3990") && err.to_string().contains("IGM Ecuador"),
        "{err}"
    );
}

#[test]
fn a_transformation_that_is_not_needed_or_not_known_is_refused() {
    let wgs = Crs::from_epsg(32717).unwrap();
    let sirgas = Crs::from_epsg(31977).unwrap();
    let psad = Crs::from_epsg(24877).unwrap();
    assert!(Reprojection::new(&sirgas, &wgs, Some("EPSG:3990")).is_err());
    assert!(Reprojection::new(&psad, &Crs::from_epsg(24878).unwrap(), Some("3990")).is_err());
    let unknown = Reprojection::new(&psad, &wgs, Some("EPSG:1234")).unwrap_err();
    assert!(
        unknown.to_string().contains("no está en la tabla"),
        "{unknown}"
    );
}

#[test]
fn sirgas_and_magna_reach_wgs84_by_the_published_null_transformations() {
    let r = Reprojection::new(
        &Crs::from_epsg(31977).unwrap(),
        &Crs::from_epsg(32717).unwrap(),
        None,
    )
    .unwrap();
    close(
        r.apply(722_000.0, 9_680_000.0),
        (722_000.0, 9_680_000.0),
        0.001,
    );
    assert!(r.description.contains("EPSG:15894"), "{}", r.description);
    assert_eq!(r.accuracy_m, Some(1.0));
    let magna = Reprojection::new(
        &Crs::from_epsg(3116).unwrap(),
        &Crs::from_epsg(31977).unwrap(),
        None,
    )
    .unwrap();
    assert!(
        magna.description.contains("EPSG:15738")
            && magna.description.contains("inversa de EPSG:15894")
    );
    assert_eq!(magna.accuracy_m, Some(2.0));
}

#[test]
fn the_same_crs_is_the_identity() {
    let r = Reprojection::new(
        &Crs::parse("EPSG:32717").unwrap(),
        &Crs::parse("+proj=utm +zone=17 +south +datum=WGS84 +units=m").unwrap(),
        None,
    )
    .unwrap();
    assert!(r.is_identity());
    assert_eq!(r.apply(1.5, 2.5), (1.5, 2.5));
}

#[test]
fn degrees_give_the_same_point_as_utm() {
    let from_degrees = reproject("EPSG:4326", "EPSG:32717", None, -78.5, -0.2);
    close(from_degrees, (778_274.630_7, 9_977_872.787_8), SUB_MM);
    let to_degrees = reproject(
        "EPSG:32717",
        "EPSG:4326",
        None,
        778_274.630_7,
        9_977_872.787_8,
    );
    close(to_degrees, (-78.5, -0.2), 1e-8);
}

#[test]
fn a_local_transverse_grid_such_as_tmq_comes_as_a_proj_string() {
    // TMQ is in no EPSG table: the delivery gives its parameters. These are the ones commonly
    // cited for TMQ-WGS 84; the value checked is PROJ 9.8.1's for the same string.
    let tmq = "+proj=tmerc +lat_0=0 +lon_0=-78.5 +k=1.0004584 +x_0=500000 +y_0=10000000 +datum=WGS84 +units=m";
    close(
        reproject("EPSG:32717", tmq, None, 778_000.0, 9_978_000.0),
        (499_725.377_3, 9_978_002.164_3),
        SUB_MM,
    );
    close(
        reproject("EPSG:4326", tmq, None, -78.5, -0.2),
        (500_000.0, 9_977_875.006_5),
        SUB_MM,
    );
}

#[test]
fn proj_strings_need_a_datum_that_reaches_wgs84() {
    let bare = Crs::parse("+proj=tmerc +lon_0=-78.5 +ellps=GRS80").unwrap();
    let err = Reprojection::new(&bare, &Crs::from_epsg(32717).unwrap(), None).unwrap_err();
    assert!(
        err.to_string().contains("no dice cómo pasar a WGS 84"),
        "{err}"
    );
    let shifted =
        Crs::parse("+proj=utm +zone=17 +south +ellps=intl +towgs84=-278,171,-367").unwrap();
    let r = Reprojection::new(&shifted, &Crs::from_epsg(32717).unwrap(), None).unwrap();
    close(
        r.apply(722_000.0, 9_680_000.0),
        (721_750.282_2, 9_679_635.344_9),
        0.001,
    );
    assert_eq!(
        r.accuracy_m, None,
        "a declared towgs84 has no published accuracy"
    );
    let to_sirgas = Reprojection::new(&shifted, &Crs::from_epsg(31977).unwrap(), None).unwrap();
    assert!(
        to_sirgas.description.contains("EPSG:15894")
            && to_sirgas.description.contains("exactitud no publicada"),
        "{}",
        to_sirgas.description
    );
    assert_eq!(to_sirgas.accuracy_m, None, "not the null link's 1 m alone");
    assert!(Crs::parse("+proj=merc +datum=WGS84").is_err());
    assert!(Crs::parse("+proj=utm +zone=17 +datum=WGS84 +units=ft").is_err());
}

#[test]
fn wkt_with_an_epsg_authority_uses_the_table_and_an_esri_prj_is_read() {
    let with_id = r#"PROJCS["PSAD56 / UTM zone 17S",GEOGCS["PSAD56",DATUM["Provisional_South_American_Datum_1956",SPHEROID["International 1924",6378388,297]]],PROJECTION["Transverse_Mercator"],UNIT["metre",1],AUTHORITY["EPSG","24877"]]"#;
    assert_eq!(Crs::parse(with_id).unwrap().id, "EPSG:24877");
    let esri = r#"PROJCS["WGS_1984_UTM_Zone_17S",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",500000.0],PARAMETER["False_Northing",10000000.0],PARAMETER["Central_Meridian",-81.0],PARAMETER["Scale_Factor",0.9996],PARAMETER["Latitude_Of_Origin",0.0],UNIT["Meter",1.0]]"#;
    let crs = Crs::parse(esri).unwrap();
    assert_eq!(crs.datum, Datum::Known(DatumId::Wgs84));
    assert!(
        Reprojection::new(&crs, &Crs::from_epsg(32717).unwrap(), None)
            .unwrap()
            .is_identity()
    );
    let feet = esri.replace("UNIT[\"Meter\",1.0]", "UNIT[\"Foot_US\",0.3048006096]");
    assert!(
        Crs::parse(&feet)
            .unwrap_err()
            .to_string()
            .contains("metros")
    );
}

#[test]
fn unknown_codes_and_geographic_projects_are_refused_with_the_supported_list() {
    let err = Crs::parse("EPSG:3857").unwrap_err();
    assert!(
        err.to_string().starts_with("E_CRS:")
            && err.to_string().contains("24877")
            && err.to_string().contains("3114")
    );
    assert!(
        Crs::parse_projected("EPSG:4326")
            .unwrap_err()
            .to_string()
            .contains("geográfico")
    );
    assert!(Crs::parse_projected("EPSG:32717").is_ok());
    assert!(Crs::parse("").is_err());
    assert!(Crs::parse("no es un crs").is_err());
}

#[test]
fn the_inspector_gets_latitude_and_longitude_on_the_project_datum() {
    let (lat, lon, datum) =
        latitude_longitude("EPSG:32717", 778_274.630_7, 9_977_872.787_8).unwrap();
    assert!(
        (lat + 0.2).abs() < 1e-8 && (lon + 78.5).abs() < 1e-8,
        "{lat} {lon}"
    );
    assert_eq!(datum, "WGS 84");
    assert_eq!(
        latitude_longitude("EPSG:24877", 722_000.0, 9_680_000.0)
            .unwrap()
            .2,
        "PSAD56"
    );
    assert!(latitude_longitude("EPSG:4326", -78.5, -0.2).is_none());
    assert!(latitude_longitude("no es un crs", 0.0, 0.0).is_none());
}

#[test]
fn the_table_names_each_zone_as_epsg_does() {
    let name = |code| Crs::from_epsg(code).unwrap().name;
    assert_eq!(name(31971), "SIRGAS 2000 / UTM zone 17N");
    assert_eq!(name(31985), "SIRGAS 2000 / UTM zone 25S");
    assert_eq!(name(24821), "PSAD56 / UTM zone 21N");
    assert_eq!(name(24882), "PSAD56 / UTM zone 22S");
    assert_eq!(name(3118), "MAGNA-SIRGAS / Colombia East zone");
    assert_eq!(name(32760), "WGS 84 / UTM zone 60S");
    assert!(Crs::from_epsg(31986).is_err() && Crs::from_epsg(24883).is_err());
}

/// RD-T4: the EPSG area of use of the UTM codes is the zone's band and its hemisphere; the rest
/// carry none.
#[test]
fn utm_codes_carry_the_epsg_band_and_hemisphere_of_their_zone() {
    let area = |code: u32| Crs::from_epsg(code).unwrap().area_of_use();
    for code in [32717, 31977, 31992, 24877] {
        let a = area(code).unwrap();
        assert_eq!((a.central_lon, a.half_width_lon), (-81.0, 3.0), "{code}");
        assert_eq!((a.south, a.north), (-80.0, 0.0), "{code}");
    }
    for code in [32617, 31971, 24817] {
        let a = area(code).unwrap();
        assert_eq!(
            (a.central_lon, a.south, a.north),
            (-81.0, 0.0, 84.0),
            "{code}"
        );
    }
    assert_eq!(area(32718).unwrap().central_lon, -75.0);
    assert_eq!(area(31985).unwrap().central_lon, -33.0);
    assert_eq!(area(24882).unwrap().central_lon, -51.0);
    assert_eq!(area(24821).unwrap().central_lon, -57.0);
    assert_eq!(area(31976).unwrap().central_lon, -51.0);
    for code in [4326, 4674, 3116, 9377, 11116] {
        assert!(area(code).is_none(), "{code}");
    }
    assert!(
        Crs::parse("+proj=utm +zone=17 +south +datum=WGS84")
            .unwrap()
            .area_of_use()
            .is_none()
    );
    assert_eq!(
        area(32717).unwrap().describe(),
        "84°O–78°O, hemisferio sur (80°S–ecuador)"
    );
    assert_eq!(
        area(32601).unwrap().describe(),
        "180°O–174°O, hemisferio norte (ecuador–84°N)"
    );
}

#[test]
fn the_margin_widens_the_band_and_the_equator_side_but_not_the_pole() {
    let south = Crs::from_epsg(32717).unwrap().area_of_use().unwrap();
    assert!(south.contains_with_margin(-84.0, -2.0, 0.0));
    assert!(!south.contains_with_margin(-84.01, -2.0, 0.0));
    assert!(!south.contains_with_margin(-77.99, -2.0, 0.0));
    assert!(
        south.contains_with_margin(-75.2, -2.0, 6.0),
        "Ecuador's east in 17S"
    );
    assert!(!south.contains_with_margin(-71.9, -2.0, 6.0));
    assert!(
        south.contains_with_margin(-80.0, 1.4, 6.0),
        "Ecuador's north in 17S"
    );
    assert!(!south.contains_with_margin(-80.0, 6.1, 6.0));
    assert!(south.contains_with_margin(-80.0, -80.0, 6.0));
    assert!(
        !south.contains_with_margin(-80.0, -80.1, 6.0),
        "no margin at the pole"
    );
    assert!(!south.contains_with_margin(f64::NAN, -2.0, 6.0));
    let north = Crs::from_epsg(32617).unwrap().area_of_use().unwrap();
    assert!(north.contains_with_margin(-80.0, 84.0, 6.0));
    assert!(!north.contains_with_margin(-80.0, 84.1, 6.0));
    assert!(north.contains_with_margin(-80.0, -5.9, 6.0));
    assert!(!north.contains_with_margin(-80.0, -6.1, 6.0));
    let zone_one = Crs::from_epsg(32601).unwrap().area_of_use().unwrap();
    assert!(
        zone_one.contains_with_margin(179.0, 10.0, 6.0),
        "across the antimeridian"
    );
    assert!(!zone_one.contains_with_margin(170.0, 10.0, 6.0));
}

/// Where a datum shift sends a projected point when the shift runs at ellipsoidal height `h`.
fn shifted_at_height(t: &Transformation, (e, n): (f64, f64), h: f64) -> (f64, f64) {
    let (from, to) = (
        Crs::from_epsg(24877).unwrap(),
        Crs::from_epsg(32717).unwrap(),
    );
    let (lon, lat) = from.to_geographic(e, n);
    let moved = t
        .helmert
        .apply(geocentric(t.from.ellipsoid(), lon, lat, h), false);
    let (lon, lat, _) = geographic(t.to.ellipsoid(), moved);
    to.from_geographic(lon, lat)
}

/// RD-T11: `Reprojection::apply` shifts the datum at ellipsoidal height 0 (the delivery's heights
/// keep their own vertical datum and do not enter the shift). This measures what that costs a
/// point at 3000 m in the Ecuadorian Andes (PSAD56 / UTM 17S → WGS 84 / UTM 17S, E 722 000,
/// N 9 680 000): the figure docs/04 quotes.
#[test]
fn the_datum_shift_at_height_zero_against_3000_m_in_ecuador() {
    let point = (722_000.0, 9_680_000.0);
    let psad = Crs::from_epsg(24877).unwrap();
    let wgs = Crs::from_epsg(32717).unwrap();
    // Measured: 0.0131 m with EPSG:3990 and 0.2078 m with EPSG:1206, against 5 m and 7 m of
    // published accuracy.
    for (code, measured) in [("EPSG:3990", 0.0131), ("EPSG:1206", 0.2078)] {
        let t = lookup_transformation(code).unwrap();
        let at_zero = shifted_at_height(&t, point, 0.0);
        let at_3000 = shifted_at_height(&t, point, 3000.0);
        let applied = Reprojection::new(&psad, &wgs, Some(code))
            .unwrap()
            .apply(point.0, point.1);
        close(applied, at_zero, 1e-6);
        let apart = (at_zero.0 - at_3000.0).hypot(at_zero.1 - at_3000.1);
        assert!((apart - measured).abs() < 0.000_5, "{code}: {apart} m");
    }
}

/// RD-T14: sample points run through PROJ 9.9 by the `topo crs` CLI of the sibling repo
/// mamut-topo, offline (D25 keeps PROJ out of Redes). The fixture says how it was generated.
const PROJ_ORACLE: &str = include_str!("../../tests/fixtures/crs_proj.oraculo.json");

/// Every point of the oracle where Redes lands farther than the fixture's tolerance.
fn oracle_misses() -> (usize, Vec<String>) {
    let oracle: serde_json::Value = serde_json::from_str(PROJ_ORACLE).unwrap();
    let metres = oracle["tolerancia_m"].as_f64().unwrap();
    let degrees = oracle["tolerancia_grados"].as_f64().unwrap();
    let (mut checked, mut misses) = (0, Vec::new());
    for case in oracle["casos"].as_array().unwrap() {
        let from = case["desde"].as_str().unwrap();
        let to = case["hasta"].as_str().unwrap();
        let target = Crs::parse(to).unwrap();
        let tol = if target.is_geographic() {
            degrees
        } else {
            case["tolerancia_m"].as_f64().unwrap_or(metres)
        };
        let source = Crs::parse(from).unwrap();
        let reprojection =
            Reprojection::new(&source, &target, case["transformacion"].as_str()).unwrap();
        for point in case["puntos"].as_array().unwrap() {
            let v: Vec<f64> = point
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c.as_f64().unwrap())
                .collect();
            let got = reprojection.apply(v[0], v[1]);
            checked += 1;
            if (got.0 - v[2]).abs() > tol || (got.1 - v[3]).abs() > tol {
                misses.push(format!(
                    "{from} → {to} at ({}, {}): got ({:.9}, {:.9}), PROJ ({:.9}, {:.9})",
                    v[0], v[1], got.0, got.1, v[2], v[3]
                ));
            }
        }
    }
    (checked, misses)
}

#[test]
fn every_sample_point_matches_proj_within_the_oracle_tolerance() {
    let (checked, misses) = oracle_misses();
    assert!(checked >= 40, "the oracle table lost points: {checked}");
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
