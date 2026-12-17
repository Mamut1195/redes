use super::*;
use crate::model::Project;
use crate::terrain::VerticalDatum;

const E0: f64 = 500_000.0;
const N0: f64 = 9_700_000.0;

/// A survey JSON over a 200 m square: a point every `step` metres on a gentle slope, `extra`
/// points appended, an optional hole in the grid where no point was taken and a boundary ring of
/// the four corners.
struct Fixture {
    points: Vec<(String, f64, f64, f64, &'static str)>,
    breaklines: Vec<Vec<String>>,
    boundary: Vec<String>,
}

fn ground(x: f64, y: f64) -> f64 {
    2400.0 + 0.05 * x + 0.02 * y
}

impl Fixture {
    fn grid(step: f64, skip: impl Fn(f64, f64) -> bool) -> Fixture {
        Fixture::grid_over(200.0, step, skip)
    }

    /// Like [`Fixture::grid`] over a `side` metre square.
    fn grid_over(side: f64, step: f64, skip: impl Fn(f64, f64) -> bool) -> Fixture {
        let mut points = Vec::new();
        let n = (side / step) as i32;
        for j in 0..=n {
            for i in 0..=n {
                let (x, y) = (f64::from(i) * step, f64::from(j) * step);
                if skip(x, y) {
                    continue;
                }
                points.push((
                    format!("{}", points.len() + 1),
                    x,
                    y,
                    ground(x, y),
                    "terreno",
                ));
            }
        }
        Fixture {
            points,
            breaklines: Vec::new(),
            boundary: Vec::new(),
        }
    }

    fn add(&mut self, number: &str, x: f64, y: f64, z: f64, class: &'static str) {
        self.points.push((number.into(), x, y, z, class));
    }

    fn json(&self) -> String {
        let points: Vec<String> = self
            .points
            .iter()
            .map(|(num, x, y, z, class)| {
                format!(
                    r#"{{"numero":"{num}","e":{:.3},"n":{:.3},"z":{z:.3},"descripcion":"TN","clase":"{class}"}}"#,
                    E0 + x,
                    N0 + y
                )
            })
            .collect();
        let chain = |c: &[String]| {
            c.iter()
                .map(|s| format!("\"{s}\""))
                .collect::<Vec<_>>()
                .join(",")
        };
        let breaklines: Vec<String> = self
            .breaklines
            .iter()
            .map(|c| format!(r#"{{"descripcion":"cuneta","puntos":[{}]}}"#, chain(c)))
            .collect();
        format!(
            r#"{{"schema":"redes.topografia/1","nombre":"calidad","crs":"EPSG:32717","datum_vertical":"egm2008","puntos":[{}],"quiebres":[{}],"contorno":[{}]}}"#,
            points.join(","),
            breaklines.join(","),
            chain(&self.boundary)
        )
    }

    fn import(&self) -> (Terrain, crate::survey::SurveyReport) {
        let p = Project::new("calidad", "EPSG:32717");
        crate::survey::survey_terrain(&p, &self.json(), std::path::Path::new("calidad.json"))
            .expect("the fixture imports")
    }

    /// Through the file import, with the user's thresholds.
    fn import_with(&self, opts: &QualityOptions, tag: &str) -> crate::survey::SurveyReport {
        let path = crate::scratch::scratch_dir(&format!("calidad-{tag}"))
            .join(format!("calidad-{tag}.json"));
        std::fs::write(&path, self.json()).unwrap();
        let mut p = Project::new("calidad", "EPSG:32717");
        let report = crate::survey::import_survey_with(
            &mut p,
            &crate::sources::FuentesDisco,
            &path,
            &Default::default(),
            opts,
        );
        let _ = std::fs::remove_file(&path);
        report.expect("the fixture imports")
    }

    /// The outer ring of the grid as the boundary, its points of class «contorno».
    fn with_boundary(mut self, step: f64) -> Fixture {
        let n = (200.0 / step) as i32;
        let side = |i: i32| f64::from(i) * step;
        let mut ring: Vec<(f64, f64)> = Vec::new();
        ring.extend((0..n).map(|i| (side(i), 0.0)));
        ring.extend((0..n).map(|j| (200.0, side(j))));
        ring.extend((0..n).map(|i| (200.0 - side(i), 200.0)));
        ring.extend((0..n).map(|j| (0.0, 200.0 - side(j))));
        for (x, y) in ring {
            let k = self
                .points
                .iter()
                .position(|p| p.1 == x && p.2 == y)
                .expect("the ring is on the grid");
            self.points[k].4 = "contorno";
            self.boundary.push(self.points[k].0.clone());
        }
        self
    }
}

fn codes(q: &SurveyQuality) -> Vec<String> {
    q.warnings().into_iter().map(|d| d.code).collect()
}

fn in_patch(x: f64, y: f64) -> bool {
    (60.0..=140.0).contains(&x) && (60.0..=140.0).contains(&y)
}

/// A 10 m survey with an 80 m patch nobody walked into.
fn sparse() -> Fixture {
    Fixture::grid(10.0, |x, y| {
        (60.0 + 1e-9..140.0 - 1e-9).contains(&x) && (60.0 + 1e-9..140.0 - 1e-9).contains(&y)
    })
}

#[test]
fn a_sparse_survey_warns_of_long_triangles_with_coordinates_in_the_gap() {
    let (_, report) = sparse().import();
    let q = &report.calidad;
    assert!(q.long_triangles.total > 0, "{q:?}");
    assert!(codes(q).contains(&"W_TOPO_TRIANGULOS_LARGOS".to_string()));
    for l in &q.long_triangles.locations {
        let (x, y) = (l.e - E0, l.n - N0);
        assert!(
            in_patch(x, y),
            "a long triangle outside the gap: ({x}, {y})"
        );
        assert!(l.value > DEFAULT_MAX_EDGE_M);
    }
    let warning = q
        .warnings()
        .into_iter()
        .find(|d| d.code == "W_TOPO_TRIANGULOS_LARGOS")
        .unwrap();
    assert!(warning.message.contains("50 m"), "{}", warning.message);
    assert!(
        warning
            .message
            .contains(&format!("{:.3}", q.long_triangles.locations[0].e))
    );
    assert_eq!(warning.severity, Severity::Warning);
    assert_eq!(
        warning.details.as_ref().unwrap()["total"].as_u64(),
        Some(q.long_triangles.total as u64)
    );
}

#[test]
fn a_dense_survey_has_no_quality_warnings() {
    let (_, report) = Fixture::grid(10.0, |_, _| false).import();
    assert!(report.calidad.warnings().is_empty(), "{:?}", report.calidad);
    let d = &report.calidad.density;
    // 10 m spacing: 100 points per hectare, a little more on the cells that hold a grid line.
    assert!(d.min.unwrap() >= 100.0 && d.max.unwrap() <= 121.0, "{d:?}");
}

#[test]
fn the_threshold_is_the_users() {
    let lax = QualityOptions {
        max_edge_m: 200.0,
        ..QualityOptions::default()
    };
    let report = sparse().import_with(&lax, "umbral");
    assert_eq!(report.calidad.long_triangles.total, 0);
    assert_eq!(report.calidad.options, Some(lax));
    let strict = QualityOptions {
        max_edge_m: 9.0,
        ..QualityOptions::default()
    };
    let report = sparse().import_with(&strict, "estricto");
    assert!(
        report.calidad.long_triangles.total > 500,
        "every 10 m diagonal"
    );
}

#[test]
fn duplicates_and_a_spike_are_warned_with_coordinates_and_numbers() {
    let mut f = Fixture::grid(10.0, |_, _| false);
    // The same shot twice, and a point 3 cm from another with 40 cm more height.
    f.add("dup", 30.0, 30.0, ground(30.0, 30.0), "terreno");
    f.add("casi", 50.03, 50.0, ground(50.0, 50.0) + 0.4, "terreno");
    // A rod height typed wrong: 3 m up, 2.3 m over the highest of its ring on this slope.
    let spike = f
        .points
        .iter()
        .position(|p| p.1 == 100.0 && p.2 == 100.0)
        .unwrap();
    f.points[spike].3 += 3.0;
    let spike_number = f.points[spike].0.clone();
    let (_, report) = f.import();
    let q = &report.calidad;

    assert_eq!(q.duplicates.total, 1, "{q:?}");
    let d = &q.duplicates.locations[0];
    assert_eq!((d.e - E0, d.n - N0), (30.0, 30.0));
    assert!(d.numbers.contains(&"dup".to_string()));

    assert_eq!(q.near_duplicates.total, 1, "{q:?}");
    let n = &q.near_duplicates.locations[0];
    assert!((n.value - 0.03).abs() < 1e-6 && (n.dz_m.unwrap().abs() - 0.4).abs() < 1e-6);
    assert!(n.numbers.contains(&"casi".to_string()), "{n:?}");

    assert_eq!(q.spikes.total, 1, "{q:?}");
    let s = &q.spikes.locations[0];
    assert_eq!((s.e - E0, s.n - N0), (100.0, 100.0));
    assert!(s.value > 2.0, "upwards: {s:?}");
    assert_eq!(s.numbers, vec![spike_number]);

    let all = codes(q);
    for code in [
        "W_TOPO_DUPLICADOS",
        "W_TOPO_CASI_COINCIDENTES",
        "W_TOPO_ESPIGAS",
    ] {
        assert!(all.contains(&code.to_string()), "{code} in {all:?}");
    }
    assert!(
        !report.avisos.iter().any(|a| a.contains("repiten planta")),
        "the repeated points are a W_ warning, not a loose line: {:?}",
        report.avisos
    );
}

#[test]
fn a_sink_is_a_spike_downwards_and_a_summit_on_a_slope_is_not() {
    let mut f = Fixture::grid(10.0, |_, _| false);
    let sink = f
        .points
        .iter()
        .position(|p| p.1 == 40.0 && p.2 == 160.0)
        .unwrap();
    f.points[sink].3 -= 3.0;
    let (_, report) = f.import();
    let s = &report.calidad.spikes;
    assert_eq!(s.total, 1, "{s:?}");
    assert!(s.locations[0].value < -2.0);

    // The slope's highest corner is above all its neighbours, but by less than the threshold.
    let (_, plain) = Fixture::grid(10.0, |_, _| false).import();
    assert_eq!(plain.calidad.spikes.total, 0);
}

#[test]
fn a_breakline_off_the_surface_is_warned() {
    let mut f = Fixture::grid(10.0, |_, _| false).with_boundary(10.0);
    // A ditch surveyed beyond the boundary: the surface stops at the boundary and ignores it.
    f.add("q1", 230.0, 50.0, 2400.0, "quiebre");
    f.add("q2", 230.0, 150.0, 2400.0, "quiebre");
    f.breaklines.push(vec!["q1".into(), "q2".into()]);
    let (_, report) = f.import();
    let b = &report.calidad.breaklines_off_surface;
    assert_eq!(b.total, 1, "{:?}", report.calidad);
    assert_eq!(
        b.locations[0].numbers,
        vec!["q1".to_string(), "q2".to_string()]
    );
    assert!(b.locations[0].line.as_deref().unwrap().contains("cuneta"));
    assert!(codes(&report.calidad).contains(&"W_TOPO_QUIEBRE_FUERA".to_string()));
}

#[test]
fn an_empty_hectare_is_warned_and_the_density_ranges() {
    // 10 m everywhere but a 160 m band where only a point every 80 m was taken.
    let f = Fixture::grid(10.0, |x, y| {
        (20.0..=180.0).contains(&x)
            && (20.0..=180.0).contains(&y)
            && !(x % 80.0 == 20.0 && y % 80.0 == 20.0)
    });
    let half_hectare = QualityOptions {
        density_cell_m: 50.0,
        ..QualityOptions::default()
    };
    let report = f.import_with(&half_hectare, "vacia");
    let d = &report.calidad.density;
    assert_eq!(d.cell_m, 50.0);
    assert_eq!(d.cells, 16);
    assert_eq!(d.min, Some(0.0));
    assert!(d.max.unwrap() > d.median.unwrap(), "{d:?}");
    assert_eq!(d.sparsest[0].value, 0.0);
    assert!(d.densest.as_ref().unwrap().value >= d.max.unwrap() - 1e-9);
    // The cells in the band with no point at all: (50–100, 50–100) and its east and north
    // neighbours; the one to the north-east holds the point at (100, 100).
    assert_eq!(d.empty.total, 3, "{d:?}");
    let centres: Vec<(f64, f64)> = d
        .empty
        .locations
        .iter()
        .map(|l| (l.e - E0, l.n - N0))
        .collect();
    assert!(centres.contains(&(75.0, 75.0)), "{centres:?}");
    assert!(codes(&report.calidad).contains(&"W_TOPO_ZONAS_SIN_PUNTOS".to_string()));
}

#[test]
fn the_mask_marks_the_gap_and_not_the_surveyed_ground() {
    let (t, _) = sparse().import();
    let origin = P2::new(E0, N0);
    let mask = SparseMask::build(&t, origin, DEFAULT_MAX_EDGE_M, 512);
    assert!(mask.long_triangles > 0);
    assert!(mask.is_sparse([100.0, 100.0]), "the middle of the gap");
    for p in [[20.0, 20.0], [180.0, 30.0], [30.0, 170.0], [100.0, 20.0]] {
        assert!(!mask.is_sparse(p), "surveyed ground at {p:?}");
    }
    assert!(!mask.is_sparse([-50.0, 100.0]), "off the terrain");
    // A larger threshold marks nothing; the mask knows what it was built for.
    let lax = SparseMask::build(&t, origin, 500.0, 512);
    assert!(lax.cells.iter().all(|c| *c == 0));
    assert!(mask.fits(&t, DEFAULT_MAX_EDGE_M) && !mask.fits(&t, 500.0));
    // Density at a point: ~100 points per hectare on the surveyed ground, few in the gap.
    let dense = mask.points_per_ha(P2::new(E0 + 30.0, N0 + 30.0)).unwrap();
    assert!((50.0..=121.0).contains(&dense), "{dense}");
    assert!(mask.points_per_ha(P2::new(E0 - 500.0, N0)).is_none());
}

/// A 1 km survey every 10 m with a 400 m square nobody walked into: hectares with no point at
/// all, inside the surface where long triangles cover them.
fn hectares_without_points() -> Terrain {
    let gap = |v: f64| (300.0 + 1e-9..700.0 - 1e-9).contains(&v);
    let (t, _) = Fixture::grid_over(1000.0, 10.0, |x, y| gap(x) && gap(y)).import();
    t
}

const COARSE_SIDE: u32 = 7;

/// Probes every 37 m from 100 m outside the terrain to 100 m beyond it.
fn probes_over(t: &Terrain) -> Vec<P2> {
    let mut out = Vec::new();
    let mut y = t.bbox.ymin - 100.0;
    while y <= t.bbox.ymax + 100.0 {
        let mut x = t.bbox.xmin - 100.0;
        while x <= t.bbox.xmax + 100.0 {
            out.push(P2::new(x, y));
            x += 37.0;
        }
        y += 37.0;
    }
    out
}

/// Paridad CLI–app (ticket 02): the density at a spot is the mask's, cell by cell, for a strict
/// and a lax threshold: surveyed hectares, empty ones a long triangle covers, empty ones it does
/// not, and off the surface.
#[test]
fn the_density_at_a_spot_is_the_masks() {
    let t = hectares_without_points();
    let origin = P2::new(E0, N0);
    let probes = probes_over(&t);
    for max_edge in [DEFAULT_MAX_EDGE_M, 500.0] {
        let mask = SparseMask::build(&t, origin, max_edge, SPARSE_MASK_SIDE);
        // A coarse mask, where the cell under a centroid is often not one whose centre the
        // triangle holds.
        let coarse = SparseMask::build(&t, origin, max_edge, COARSE_SIDE);
        let (mut zero, mut none) = (0, 0);
        for &p in &probes {
            let expected = mask.points_per_ha(p);
            assert_eq!(
                survey_density_at(&t, origin, max_edge, p),
                expected,
                "at ({}, {}) with {max_edge} m",
                p.x - E0,
                p.y - N0
            );
            assert_eq!(
                density_probe(&t, origin, max_edge, COARSE_SIDE, p).0,
                coarse.points_per_ha(p),
                "coarse, at ({}, {}) with {max_edge} m",
                p.x - E0,
                p.y - N0
            );
            zero += usize::from(expected == Some(0.0));
            none += usize::from(expected.is_none());
        }
        assert!(none > 0, "probes off the surface");
        if max_edge == DEFAULT_MAX_EDGE_M {
            assert!(zero > 0, "empty hectares the long triangles cover");
        } else {
            assert_eq!(zero, 0, "nothing is long at {max_edge} m");
        }
    }
}

/// Paridad CLI–app (ticket 02): asked about one cell, a triangle marks exactly the cells the mask
/// marks for it, also the one under the centroid of a sliver narrower than a cell.
#[test]
fn a_spot_is_marked_by_the_same_cells_as_the_mask() {
    let t = hectares_without_points();
    let origin = P2::new(E0, N0);
    let sliver = [[512.0, 512.0], [530.0, 512.5], [521.0, 513.0]];
    let wide = [[300.0, 300.0], [700.0, 320.0], [480.0, 690.0]];
    for corners in [sliver, wide] {
        let mut mask = SparseMask::build(&t, origin, f64::INFINITY, 64);
        assert!(mask.cells.iter().all(|c| *c == 0));
        mask.mark_triangle(corners);
        let grid = mask.grid();
        let mut marked = 0;
        for r in 0..grid.height {
            for k in 0..grid.width {
                let in_mask = mask.cells[grid.index(k, r)] == MARKED;
                assert_eq!(grid.marks(corners, k, r), in_mask, "cell ({k}, {r})");
                marked += usize::from(in_mask);
            }
        }
        assert!(marked > 0);
    }
}

/// Paridad CLI–app (ticket 02): on every node of the chain demo, which lies on its surveyed crop,
/// the density is the one the app's inspector reads from the «Densidad» layer.
#[test]
fn the_density_on_each_node_of_the_chain_is_the_inspectors() {
    let p = crate::demo_cadena::cadena().unwrap();
    let t = p.terrain.as_ref().expect("the chain lies on its crop");
    let origin = P2::new(p.origin.x, p.origin.y);
    for max_edge in [DEFAULT_MAX_EDGE_M, 10.0] {
        let mask = SparseMask::build(t, origin, max_edge, SPARSE_MASK_SIDE);
        for n in p.nodes.iter().filter(|n| !n.deleted) {
            let density = survey_density_at(t, origin, max_edge, n.pos);
            assert_eq!(density, mask.points_per_ha(n.pos), "{}", n.code);
            assert!(density.is_some(), "{} is on the crop", n.code);
        }
    }
    let far = P2::new(t.bbox.xmax + 1_000.0, t.bbox.ymax + 1_000.0);
    assert_eq!(survey_density_at(t, origin, DEFAULT_MAX_EDGE_M, far), None);
}

/// Paridad CLI–app (ticket 02, REN): an empty hectare is judged by the triangles around it, not
/// by every triangle of the surface.
#[test]
fn the_density_at_a_spot_looks_only_at_the_triangles_near_it() {
    let t = hectares_without_points();
    let origin = P2::new(E0, N0);
    let middle = P2::new(E0 + 450.0, N0 + 450.0);
    let (density, examined) =
        density_probe(&t, origin, DEFAULT_MAX_EDGE_M, SPARSE_MASK_SIDE, middle);
    assert_eq!(density, Some(0.0));
    assert!(examined > 0, "the long triangles over the gap");
    assert!(
        examined * 100 < t.tris.len(),
        "{examined} of {} triangles",
        t.tris.len()
    );
}

#[test]
fn the_mask_does_not_touch_the_heights() {
    let (t, _) = sparse().import();
    let probes: Vec<P2> = (0..40)
        .map(|k| P2::new(E0 + 5.0 * f64::from(k), N0 + 3.0 + 4.0 * f64::from(k)))
        .collect();
    let before: Vec<Option<f64>> = probes.iter().map(|p| t.z_at(*p)).collect();
    let mask = SparseMask::build(&t, P2::new(E0, N0), 20.0, 256);
    assert!(mask.long_triangles > 0);
    let after: Vec<Option<f64>> = probes.iter().map(|p| t.z_at(*p)).collect();
    assert_eq!(before, after);
}

#[test]
fn bad_thresholds_are_refused() {
    let bad = QualityOptions {
        spike_m: -1.0,
        ..QualityOptions::default()
    };
    assert!(
        bad.checked()
            .unwrap_err()
            .to_string()
            .starts_with("E_ARG_INVALID: --espiga")
    );
    assert!(QualityOptions::default().checked().is_ok());
}

#[test]
fn the_density_settings_are_sanitised() {
    let s = DensitySettings {
        shown: true,
        max_edge_m: f64::NAN,
    }
    .sanitised();
    assert_eq!(s.max_edge_m, DEFAULT_MAX_EDGE_M);
    assert!(DensitySettings::default().is_default());
    let _ = VerticalDatum::Egm2008;
}

#[test]
fn the_painter_marks_the_gap_and_leaves_the_rest_of_the_ground() {
    let (t, _) = sparse().import();
    let mut p = Project::new("calidad", "EPSG:32717");
    p.terrain = Some(t);
    p.center_origin();
    let mut cam = crate::view::Camera {
        viewport: [800.0, 600.0],
        ..Default::default()
    };
    cam.fit(&p);
    let origin = P2::new(p.origin.x, p.origin.y);
    let mask = std::sync::Arc::new(SparseMask::build(
        p.terrain.as_ref().unwrap(),
        origin,
        DEFAULT_MAX_EDGE_M,
        512,
    ));
    let tinted = |opts: &crate::view::Opciones| {
        let scene = crate::view::build_opts(
            &p,
            p.terrain.as_ref(),
            &cam,
            crate::view::Layers::default(),
            None,
            opts,
        );
        scene
            .prims
            .iter()
            .filter(|prim| match prim {
                crate::view::Prim::Poly { fill, .. } => fill[0] > fill[1] + 0.15,
                _ => false,
            })
            .count()
    };
    assert_eq!(tinted(&crate::view::Opciones::default()), 0);
    let marked = tinted(&crate::view::Opciones {
        density: Some(mask),
        ..Default::default()
    });
    let expected = p
        .terrain
        .as_ref()
        .unwrap()
        .tris
        .iter()
        .filter(|tri| longest_side(p.terrain.as_ref().unwrap(), tri) > DEFAULT_MAX_EDGE_M)
        .count();
    assert_eq!(marked, expected, "each long triangle and nothing else");
}

#[test]
fn the_density_layer_does_not_change_the_profile() {
    let p = crate::demo::project().unwrap();
    let codes: Vec<String> = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .take(1)
        .map(|l| l.code.clone())
        .collect();
    let before = crate::perfil::desde_tramos(&p, &codes, 1.0).expect("a profile");
    let t = p.terrain.as_ref().unwrap();
    let mask = std::sync::Arc::new(SparseMask::build(
        t,
        P2::new(p.origin.x, p.origin.y),
        5.0,
        512,
    ));
    assert!(
        mask.long_triangles > 0,
        "a threshold that marks the whole demo"
    );
    let mut cam = crate::view::Camera::default();
    cam.fit(&p);
    let _ = crate::view::build_opts(
        &p,
        p.terrain.as_ref(),
        &cam,
        crate::view::Layers::default(),
        None,
        &crate::view::Opciones {
            density: Some(mask),
            ..Default::default()
        },
    );
    let after = crate::perfil::desde_tramos(&p, &codes, 1.0).expect("a profile");
    assert_eq!(
        serde_json::to_string(&before).unwrap(),
        serde_json::to_string(&after).unwrap()
    );
}
