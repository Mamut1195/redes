//! Paridad CLI–app (ticket 07, CA-17): one table of ranges for `vista_terreno`. An order's look is
//! refused outside it; a `.redes` read is brought into it, as before.

use super::*;

/// A look with one field set to `v`, by the field's `vista_terreno` name.
fn with(field: &str, v: f64) -> TerrainLook {
    let mut l = TerrainLook::default();
    match field {
        "luz_azimut_grados" => l.light_azimuth_deg = v,
        "luz_altura_grados" => l.light_altitude_deg = v,
        "rampa_cota_min" => l.ramp_min = Some(v),
        "rampa_cota_max" => l.ramp_max = Some(v),
        "rampa_opacidad" => l.ramp_opacity = v,
        "curvas.intervalo_m" => l.contours.interval_m = v,
        "curvas.maestra_cada" => l.contours.index_every = v as u32,
        "densidad.lado_max_m" => l.density.max_edge_m = v,
        "ortofoto.opacidad" => l.photo.opacity = v,
        other => panic!("{other} is not a field of the table"),
    }
    l
}

#[test]
fn ca_17_the_default_look_is_admitted() {
    assert_eq!(
        TerrainLook::default().validated(),
        Ok(TerrainLook::default())
    );
}

#[test]
fn ca_17_out_of_range_is_refused_naming_the_field_and_its_range() {
    for (field, v, admitted) in [
        ("rampa_opacidad", 1.5, "de 0 a 1"),
        ("rampa_opacidad", -0.1, "de 0 a 1"),
        ("ortofoto.opacidad", 1.5, "de 0 a 1"),
        ("curvas.intervalo_m", 0.0, "0.1 o más"),
        ("curvas.maestra_cada", 0.0, "de 1 a 100"),
        ("curvas.maestra_cada", 101.0, "de 1 a 100"),
        ("luz_altura_grados", 4.0, "de 5 a 90"),
        ("luz_altura_grados", 91.0, "de 5 a 90"),
        ("luz_azimut_grados", 360.0, "de 0 a menos de 360"),
        ("luz_azimut_grados", -1.0, "de 0 a menos de 360"),
        ("densidad.lado_max_m", 0.0, "mayor que 0"),
        ("rampa_cota_min", f64::NAN, "un número finito"),
        ("rampa_cota_max", f64::INFINITY, "un número finito"),
        ("rampa_opacidad", f64::NAN, "de 0 a 1"),
    ] {
        let refused = with(field, v).validated().unwrap_err();
        assert_eq!(refused.field, field, "{field} = {v}");
        assert_eq!(refused.admitted, admitted, "{field} = {v}");
        assert!(refused.to_string().contains(admitted), "{refused}");
    }
}

#[test]
fn ca_17_the_bounds_of_each_range_are_admitted() {
    for (field, v) in [
        ("rampa_opacidad", 0.0),
        ("rampa_opacidad", 1.0),
        ("ortofoto.opacidad", 0.0),
        ("curvas.intervalo_m", 0.1),
        ("curvas.maestra_cada", 1.0),
        ("curvas.maestra_cada", 100.0),
        ("luz_altura_grados", 5.0),
        ("luz_altura_grados", 90.0),
        ("luz_azimut_grados", 0.0),
        ("luz_azimut_grados", 359.9),
        ("densidad.lado_max_m", 0.01),
        ("rampa_cota_min", -12.5),
    ] {
        let look = with(field, v);
        assert_eq!(look.validated(), Ok(look), "{field} = {v}");
    }
}

#[test]
fn ca_17_a_ramp_whose_lowest_end_is_above_its_highest_is_refused() {
    let look = TerrainLook {
        ramp_min: Some(2500.0),
        ramp_max: Some(2400.0),
        ..TerrainLook::default()
    };
    let refused = look.validated().unwrap_err();
    assert_eq!(refused.field, "rampa_cota_min");
    assert!(refused.admitted.contains("rampa_cota_max"), "{refused}");
    let level = TerrainLook {
        ramp_min: Some(2400.0),
        ramp_max: Some(2400.0),
        ..TerrainLook::default()
    };
    assert!(level.validated().is_ok());
}

/// The one table: what the saneo of a `.redes` leaves is what an order may ask, and a look inside
/// the table is not touched by the saneo.
#[test]
fn the_saneo_brings_a_read_look_into_the_ranges_an_order_is_held_to() {
    for range in LOOK_RANGES {
        for v in [
            -1e9,
            -1.0,
            -1e-14,
            -1e-300,
            0.0,
            0.05,
            0.5,
            1.5,
            4.0,
            45.0,
            85.0,
            95.0,
            359.0,
            360.0,
            1e9,
            f64::NAN,
        ] {
            let read = with(range.field, v);
            let sanitised = read.sanitised();
            assert!(
                sanitised.validated().is_ok(),
                "{} = {v} sanitised to {sanitised:?}",
                range.field
            );
            if read.validated().is_ok() {
                assert_eq!(sanitised, read, "{} = {v}", range.field);
            }
        }
    }
}

/// Revisar, ronda 1, B1: `rem_euclid` of an azimuth a hair under 0 rounds to exactly 360, which the
/// range leaves out; the saneo of a read `.redes` gives 0 instead, so what it leaves is admitted.
#[test]
fn an_azimuth_a_hair_under_zero_or_at_360_is_read_as_zero() {
    for v in [-1e-14, -1e-300, -f64::MIN_POSITIVE, -5e-324, 360.0, 720.0] {
        let read = with("luz_azimut_grados", v).sanitised();
        assert_eq!(read.light_azimuth_deg, 0.0, "{v}");
        assert!(read.validated().is_ok(), "{v} sanitised to {read:?}");
    }
    let kept = with("luz_azimut_grados", 359.999_999_999_999_9).sanitised();
    assert_eq!(kept.light_azimuth_deg, 359.999_999_999_999_9);
}

#[test]
fn every_field_of_the_table_is_named_as_in_the_project() {
    let saved = serde_json::to_value(TerrainLook {
        ramp_min: Some(1.0),
        ramp_max: Some(2.0),
        contours: ContourSettings {
            shown: true,
            ..ContourSettings::default()
        },
        density: DensitySettings {
            shown: true,
            ..DensitySettings::default()
        },
        photo: PhotoSettings {
            shown: false,
            ..PhotoSettings::default()
        },
        ..TerrainLook::default()
    })
    .unwrap();
    for range in LOOK_RANGES {
        let pointer = format!("/{}", range.field.replace('.', "/"));
        assert!(saved.pointer(&pointer).is_some(), "{pointer} in {saved}");
    }
}
