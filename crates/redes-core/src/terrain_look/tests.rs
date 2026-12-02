use super::*;

const RANGE: (f64, f64) = (2_400.0, 2_600.0);

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5)
}

fn unit(n: [f64; 3]) -> [f64; 3] {
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    n.map(|v| v / l)
}

#[test]
fn the_ramp_is_fitted_to_the_terrain_and_clamped_outside() {
    let look = TerrainLook::default();
    let first = look.ramp.stops()[0].1;
    let last = look.ramp.stops().last().unwrap().1;
    assert_eq!(look.ramp_fraction(2_400.0, RANGE), 0.0);
    assert_eq!(look.ramp_fraction(2_500.0, RANGE), 0.5);
    assert_eq!(look.ramp_fraction(2_600.0, RANGE), 1.0);
    assert!(
        close(look.base_colour(2_000.0, RANGE), first),
        "below the minimum"
    );
    assert!(
        close(look.base_colour(3_000.0, RANGE), last),
        "above the maximum"
    );
    assert!(close(look.base_colour(f64::NAN, RANGE), first));
}

#[test]
fn the_user_sets_the_ramp_ends() {
    let look = TerrainLook {
        ramp_min: Some(2_450.0),
        ramp_max: Some(2_550.0),
        ..TerrainLook::default()
    };
    assert_eq!(look.ramp_range(RANGE), (2_450.0, 2_550.0));
    assert_eq!(look.ramp_fraction(2_450.0, RANGE), 0.0);
    assert_eq!(look.ramp_fraction(2_500.0, RANGE), 0.5);
    assert_eq!(look.ramp_fraction(2_420.0, RANGE), 0.0, "clamped below");
    assert_eq!(look.ramp_fraction(2_590.0, RANGE), 1.0, "clamped above");
    let only_max = TerrainLook {
        ramp_max: Some(2_500.0),
        ..TerrainLook::default()
    };
    assert_eq!(only_max.ramp_range(RANGE), (2_400.0, 2_500.0));
    let flat = TerrainLook::default().ramp_range((10.0, 10.0));
    assert!(flat.1 > flat.0, "a flat terrain still has a ramp: {flat:?}");
}

#[test]
fn hand_edited_settings_are_brought_into_range() {
    let look = TerrainLook {
        light_azimuth_deg: -45.0,
        light_altitude_deg: 120.0,
        ramp_min: Some(2_600.0),
        ramp_max: Some(2_400.0),
        ramp_opacity: 3.0,
        ..TerrainLook::default()
    }
    .sanitised();
    assert_eq!(look.light_azimuth_deg, 315.0);
    assert_eq!(look.light_altitude_deg, 90.0);
    assert_eq!(
        (look.ramp_min, look.ramp_max),
        (Some(2_400.0), Some(2_600.0))
    );
    assert_eq!(look.ramp_opacity, 1.0);
    let nan = TerrainLook {
        light_azimuth_deg: f64::NAN,
        light_altitude_deg: f64::NAN,
        ramp_min: Some(f64::INFINITY),
        ramp_opacity: f64::NAN,
        ..TerrainLook::default()
    }
    .sanitised();
    assert_eq!(nan.light_azimuth_deg, DEFAULT_AZIMUTH_DEG);
    assert_eq!(nan.light_altitude_deg, DEFAULT_ALTITUDE_DEG);
    assert_eq!(nan.ramp_min, None);
    assert_eq!(nan.ramp_opacity, 1.0);
}

#[test]
fn ramp_colours_are_linear_between_stops() {
    let r = Ramp::GreenOchre;
    let mid = r.colour_at(0.5);
    let want = [
        (0.26 + 0.60) / 2.0,
        (0.40 + 0.56) / 2.0,
        (0.26 + 0.32) / 2.0,
    ];
    assert!(close(mid, want), "{mid:?}");
    let h = Ramp::Hypsometric;
    assert!(close(h.colour_at(0.25), h.stops()[1].1));
    for ramp in Ramp::ALL {
        assert_eq!(Ramp::from_name(ramp.name()), Some(ramp));
        assert!(ramp.stops().len() <= MAX_STOPS);
    }
    assert_eq!(Ramp::from_name("arcoiris"), None);
}

#[test]
fn opacity_fades_the_ramp_into_the_single_colour() {
    let half = TerrainLook {
        ramp_opacity: 0.5,
        ..TerrainLook::default()
    };
    let full = TerrainLook::default().base_colour(2_600.0, RANGE);
    let got = half.base_colour(2_600.0, RANGE);
    let want = [0, 1, 2].map(|k| (full[k] + SINGLE_COLOUR[k]) / 2.0);
    assert!(close(got, want), "{got:?}");
    let none = TerrainLook {
        ramp_opacity: 0.0,
        ..TerrainLook::default()
    };
    assert!(close(none.base_colour(2_600.0, RANGE), SINGLE_COLOUR));
}

#[test]
fn the_light_comes_from_the_north_west_at_45_degrees() {
    let l = TerrainLook::default().light();
    let h = std::f64::consts::FRAC_1_SQRT_2;
    assert!((l[0] + 0.5).abs() < 1e-9 && (l[1] - 0.5).abs() < 1e-9 && (l[2] - h).abs() < 1e-9);
    let east = light_direction(90.0, 0.0);
    assert!(east[0] > 0.99 && east[2] > 0.0, "never under the horizon");
}

#[test]
fn a_slope_facing_the_light_is_brighter_than_one_facing_away() {
    let look = TerrainLook::default();
    let facing = look.brightness(unit([-1.0, 1.0, 1.5]));
    let flat = look.brightness([0.0, 0.0, 1.0]);
    let away = look.brightness(unit([1.0, -1.0, 1.5]));
    assert!(facing > flat && flat > away, "{facing} {flat} {away}");
    assert!(
        (flat - 1.0).abs() < 0.05,
        "flat ground keeps its colour: {flat}"
    );
    assert!(
        away > 0.3,
        "the ambient light keeps a shadowed slope readable: {away}"
    );
    let off = TerrainLook {
        shading: false,
        ..look
    };
    assert_eq!(
        off.brightness(unit([-1.0, 1.0, 1.5])),
        off.brightness([0.0, 0.0, 1.0])
    );
}

/// The network is orange (sewers), blue (water) and bright green (selection): no ramp colour,
/// in light or in shadow, comes close to them.
#[test]
fn no_ramp_hides_the_network() {
    let network = [[0.87, 0.60, 0.31], [0.33, 0.63, 0.96], [0.36, 0.95, 0.56]];
    let normals = [
        [0.0, 0.0, 1.0],
        unit([-1.0, 1.0, 1.0]),
        unit([1.0, -1.0, 1.0]),
    ];
    for ramp in Ramp::ALL {
        let look = TerrainLook {
            ramp,
            ..TerrainLook::default()
        };
        for i in 0..=20 {
            let z = 2_400.0 + 10.0 * i as f64;
            for n in normals {
                let c = look.colour(n, z, RANGE);
                for w in network {
                    let d = ((c[0] - w[0]).powi(2) + (c[1] - w[1]).powi(2) + (c[2] - w[2]).powi(2))
                        .sqrt();
                    assert!(d > 0.2, "{ramp:?} at {z} is {c:?}, too close to {w:?}");
                }
            }
        }
    }
}

#[test]
fn the_legend_goes_from_the_top_down_and_only_with_a_ramp() {
    let look = TerrainLook::default();
    let legend = look.legend(RANGE, 5);
    assert_eq!(legend.len(), 5);
    assert_eq!(legend[0].0, 2_600.0);
    assert_eq!(legend[4].0, 2_400.0);
    assert!(close(legend[2].1, look.base_colour(2_500.0, RANGE)));
    let none = TerrainLook {
        ramp: Ramp::None,
        ..look
    };
    assert!(none.legend(RANGE, 5).is_empty());
}

/// What the GPU shader computes from the uniform (the same steps as its WGSL).
fn shader_colour(u: &[f32; GPU_UNIFORM_FLOATS], n: [f32; 3], z: f32) -> [f32; 3] {
    let t = ((z - u[4]) * u[5]).clamp(0.0, 1.0);
    let mut ramp = [u[16], u[17], u[18]];
    for i in 1..MAX_STOPS {
        let (a, b) = (16 + (i - 1) * 4, 16 + i * 4);
        if t > u[a + 3] {
            let f = ((t - u[a + 3]) / (u[b + 3] - u[a + 3]).max(1e-6)).clamp(0.0, 1.0);
            ramp = [0, 1, 2].map(|k| u[a + k] + (u[b + k] - u[a + k]) * f);
        }
    }
    let base = [0, 1, 2].map(|k| u[12 + k] + (ramp[k] - u[12 + k]) * u[6]);
    let hs = (n[0] * u[0] + n[1] * u[1] + n[2] * u[2]).max(0.0);
    let lit = u[8] * (0.7 + 0.3 * n[2].clamp(0.0, 1.0)) + u[9] * hs;
    let b = if u[3] > 0.5 { lit } else { u[10] };
    base.map(|c| (c * b).min(1.0))
}

#[test]
fn the_gpu_uniform_gives_the_painters_colour() {
    for ramp in Ramp::ALL {
        for shading in [true, false] {
            let look = TerrainLook {
                ramp,
                shading,
                light_azimuth_deg: 200.0,
                light_altitude_deg: 30.0,
                ramp_min: Some(2_450.0),
                ramp_opacity: 0.8,
                ..TerrainLook::default()
            };
            let u = look.gpu_uniform(RANGE);
            for i in 0..=24 {
                let z = 2_380.0 + 10.0 * i as f64;
                for n in [[0.0, 0.0, 1.0], unit([0.3, -0.6, 0.8])] {
                    let want = look.colour(n, z, RANGE);
                    let got = shader_colour(&u, n.map(|v| v as f32), z as f32);
                    let err = (0..3).map(|k| (want[k] - got[k]).abs()).fold(0.0, f32::max);
                    assert!(err < 1e-3, "{ramp:?} {shading} at {z}: {got:?} vs {want:?}");
                }
            }
        }
    }
}

#[test]
fn the_settings_keep_their_spanish_names_in_the_project() {
    let look = TerrainLook {
        ramp: Ramp::Greys,
        ramp_max: Some(2_500.5),
        ..TerrainLook::default()
    };
    let json = serde_json::to_value(look).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "sombreado": true,
            "luz_azimut_grados": 315.0,
            "luz_altura_grados": 45.0,
            "rampa": "grises",
            "rampa_cota_max": 2500.5,
            "rampa_opacidad": 1.0,
        })
    );
    let back: TerrainLook = serde_json::from_value(json).unwrap();
    assert_eq!(back, look);
    let unknown = serde_json::json!({
        "sombreado": true, "luz_azimut_grados": 0.0, "luz_altura_grados": 45.0,
        "rampa": "arcoiris", "rampa_opacidad": 1.0
    });
    assert!(serde_json::from_value::<TerrainLook>(unknown).is_err());
}
