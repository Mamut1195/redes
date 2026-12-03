use super::*;
use crate::terrain::constrained_delaunay_with;

/// A deterministic stream of numbers in [0, 1).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

const E0: f64 = 712_000.0;
const N0: f64 = 9_500_000.0;

/// `n` points spread over 800 × 500 m (none cocircular), a gully across the whole site and a road
/// south of it, as breaklines that do not cross.
fn survey(n: usize, seed: u64) -> (Vec<SurfacePoint>, Vec<[u32; 2]>) {
    let mut rng = Rng(seed);
    let mut points = Vec::new();
    let mut constraints = Vec::new();
    let mut chain = |points: &mut Vec<SurfacePoint>, line: &[(f64, f64)]| {
        let first = points.len() as u32;
        for &(x, y) in line {
            points.push(SurfacePoint::new(E0 + x, N0 + y, 100.0 + 0.01 * x));
        }
        for k in first..points.len() as u32 - 1 {
            constraints.push([k, k + 1]);
        }
    };
    let gully: Vec<(f64, f64)> = (0..=80)
        .map(|k| (10.0 * k as f64, 250.0 + 60.0 * (k as f64 / 9.0).sin()))
        .collect();
    chain(&mut points, &gully);
    let road: Vec<(f64, f64)> = (0..=50)
        .map(|k| (100.0 + 7.0 * k as f64 + 0.37, 20.0 + 2.6 * k as f64))
        .collect();
    chain(&mut points, &road);
    for _ in 0..n {
        let (x, y) = (rng.next() * 800.0, rng.next() * 500.0);
        points.push(SurfacePoint::new(E0 + x, N0 + y, 100.0 + 5.0 * rng.next()));
    }
    (points, constraints)
}

fn normalised(tris: &[[u32; 3]]) -> Vec<[u32; 3]> {
    let mut out: Vec<[u32; 3]> = tris
        .iter()
        .map(|t| {
            let k = (0..3).min_by_key(|&k| t[k]).expect("three corners");
            [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]
        })
        .collect();
    out.sort_unstable();
    out
}

fn undirected(edges: &[[u32; 2]]) -> Vec<[u32; 2]> {
    let mut out: Vec<[u32; 2]> = edges.iter().map(|&[a, b]| [a.min(b), a.max(b)]).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The blocks' own answer: a block or the band that spade refuses would fall back to the whole
/// CDT and hide the fault, so here that is a failure.
fn by_blocks(points: &[SurfacePoint], constraints: &[[u32; 2]], block_points: usize) -> BlockTin {
    let edges: Vec<[usize; 2]> = constraints
        .iter()
        .map(|&[a, b]| [a as usize, b as usize])
        .collect();
    match triangulate(points, &edges, block_points) {
        Blocked::Done(tin) => tin,
        Blocked::Conflicts(c) => panic!("crossings {c:?}"),
        Blocked::Unsupported => panic!("the blocks fell back to the whole CDT"),
    }
}

#[test]
fn the_blocks_give_the_whole_cdt_triangle_for_triangle() {
    let (points, constraints) = survey(6_000, 7);
    let whole = constrained_delaunay_with(points.clone(), constraints.clone(), usize::MAX, 1)
        .expect("no crossings");
    assert_eq!(whole.points, points);
    for block_points in [400, 1_000, 2_500] {
        let blocks = by_blocks(&points, &constraints, block_points);
        assert_eq!(
            normalised(&blocks.tris),
            normalised(&whole.tris),
            "{block_points} points a block"
        );
        assert_eq!(
            undirected(&blocks.constraints),
            undirected(&whole.constraints)
        );
    }
}

#[test]
fn most_triangles_are_kept_by_their_block() {
    let (points, constraints) = survey(20_000, 11);
    let mut edges: Vec<[usize; 2]> = constraints
        .iter()
        .map(|&[a, b]| [a as usize, b as usize])
        .collect();
    edges.retain(|[a, b]| a != b);
    let blocks = layout(&points, 2_000);
    assert!(blocks.len() >= 9, "{} blocks", blocks.len());
    let results = run_blocks(&points, &edges, &blocks);
    let kept: usize = results
        .iter()
        .map(|r| r.as_ref().expect("block").tris.len())
        .sum();
    let total = 2 * points.len();
    assert!(
        kept * 10 > total * 8,
        "the blocks keep {kept} of ~{total} triangles: the band is too wide"
    );
}

#[test]
fn a_cut_through_cocircular_points_still_gives_a_delaunay_triangulation() {
    // A regular grid: every cell is four cocircular points, so any diagonal is Delaunay.
    let mut points = Vec::new();
    for j in 0..60 {
        for i in 0..90 {
            points.push(SurfacePoint::new(
                E0 + 2.0 * i as f64,
                N0 + 2.0 * j as f64,
                (i * j) as f64 * 0.01,
            ));
        }
    }
    let whole = constrained_delaunay_with(points.clone(), Vec::new(), usize::MAX, 1).unwrap();
    let blocks = by_blocks(&points, &[], 700);
    assert_eq!(blocks.tris.len(), whole.tris.len());
    let area = |tris: &[[u32; 3]]| -> f64 {
        tris.iter()
            .map(|tri| crate::terrain::tri_area(&points, *tri))
            .sum()
    };
    assert!((area(&blocks.tris) - area(&whole.tris)).abs() < 1e-6);
    let mut uses: HashMap<[u32; 2], u32> = HashMap::new();
    for tri in &blocks.tris {
        let [a, b, c] = tri.map(|v| points[v as usize]);
        let turn = (b.e - a.e) * (c.n - a.n) - (b.n - a.n) * (c.e - a.e);
        assert!(turn > 0.0, "every triangle counter-clockwise and not flat");
        for k in 0..3 {
            let (u, v) = (tri[k], tri[(k + 1) % 3]);
            *uses.entry([u.min(v), u.max(v)]).or_default() += 1;
        }
    }
    assert!(
        uses.values().all(|&n| n <= 2),
        "no edge has three triangles"
    );
}

#[test]
fn crossing_breaklines_in_another_block_are_reported() {
    let (mut points, mut constraints) = survey(4_000, 3);
    let first = points.len() as u32;
    for (x, y) in [
        (700.0, 400.0),
        (780.0, 480.0),
        (700.0, 480.0),
        (780.0, 400.0),
    ] {
        points.push(SurfacePoint::new(E0 + x, N0 + y, 101.0));
    }
    constraints.push([first, first + 1]);
    constraints.push([first + 2, first + 3]);
    let conflict = constrained_delaunay_with(points, constraints, 0, 500)
        .err()
        .expect("the two cross");
    assert_eq!(conflict.edges.len(), 1);
    let e = undirected(&conflict.edges)[0];
    assert!(e == [first, first + 1] || e == [first + 2, first + 3]);
}

#[test]
fn exact_duplicates_join_the_first_point_as_spade_does() {
    let (mut points, mut constraints) = survey(3_000, 5);
    let twin = points[10];
    points.push(twin);
    points.push(SurfacePoint::new(twin.e + 0.3, twin.n - 2.0, twin.z));
    let last = points.len() as u32 - 1;
    constraints.push([last - 1, last]);
    let whole =
        constrained_delaunay_with(points.clone(), constraints.clone(), usize::MAX, 1).unwrap();
    let blocks = constrained_delaunay_with(points, constraints, 0, 500).unwrap();
    assert_eq!(blocks.points, whole.points);
    assert_eq!(normalised(&blocks.tris), normalised(&whole.tris));
    // The twin is gone: the edge now starts at the first point, and the new point moved down one.
    let moved = last - 1;
    assert!(undirected(&blocks.constraints).contains(&[10, moved]));
}

#[test]
fn the_cuts_split_the_values_in_even_groups() {
    let values: Vec<f64> = (0..1000).map(|i| ((i * 7919) % 1000) as f64).collect();
    assert_eq!(quantile_cuts(values.clone(), 4), vec![250.0, 500.0, 750.0]);
    assert!(
        quantile_cuts(vec![5.0; 100], 4).len() <= 1,
        "repeated values cut once at most"
    );
}

#[test]
fn a_circle_touching_a_side_is_not_kept() {
    let region = Region {
        x0: 0.0,
        x1: 10.0,
        y0: f64::NEG_INFINITY,
        y1: f64::INFINITY,
    };
    let at = |x, y| Point2::new(x, y);
    assert!(circle_in(region, at(4.0, 0.0), at(6.0, 0.0), at(5.0, 1.0)));
    // Centre (5, 0), radius 5: the circle reaches both sides.
    assert!(!circle_in(
        region,
        at(0.0, 0.0),
        at(10.0, 0.0),
        at(5.0, 5.0)
    ));
    // Radius 4.9995: it misses both sides by half a millimetre, inside the clearance.
    assert!(!circle_in(
        region,
        at(0.0005, 0.0),
        at(9.9995, 0.0),
        at(5.0, 4.9995)
    ));
    assert!(!circle_in(region, at(0.0, 0.0), at(1.0, 0.0), at(2.0, 0.0)));
}

/// The bench survey of F21-00 (breaklines, peaks, uneven density) at 5 M, by blocks of 1 M and
/// whole: the same triangles, so the same height everywhere, surveyed points included. Slow and
/// ~3 GB: `cargo test -p redes-core --release -- --ignored five_million`.
#[test]
#[ignore]
fn five_million_bench_points_give_the_same_triangles_by_blocks() {
    let input =
        crate::demo_terrain::bench_survey(5_000_000, crate::demo_terrain::BENCH_SEED).tin_input();
    let whole = constrained_delaunay_with(
        input.points.clone(),
        input.constraints.clone(),
        usize::MAX,
        1,
    )
    .expect("no crossings");
    assert!(
        whole.points == input.points,
        "no repeated or non-finite points"
    );
    let whole_tris = normalised(&whole.tris);
    let whole_constraints = undirected(&whole.constraints);
    drop(whole);
    let blocks = by_blocks(&input.points, &input.constraints, BLOCK_POINTS);
    assert_eq!(normalised(&blocks.tris), whole_tris);
    assert_eq!(undirected(&blocks.constraints), whole_constraints);
}
/// Four cocircular corners: a block may keep the diagonal spade would not take. The band must
/// keep that diagonal (the rim goes in as constraints) and fill in only the other half.
#[test]
fn the_band_keeps_the_rim_where_spade_would_take_the_other_diagonal() {
    let points: Vec<SurfacePoint> = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
        .iter()
        .map(|&(x, y)| SurfacePoint::new(E0 + x, N0 + y, 100.0))
        .collect();
    let spade = constrained_delaunay_with(points.clone(), Vec::new(), usize::MAX, 1).unwrap();
    let spade_takes_0_2 = spade.tris.iter().any(|t| t.contains(&0) && t.contains(&2));
    let (kept, other): ([u32; 3], [u32; 3]) = if spade_takes_0_2 {
        ([1, 2, 3], [0, 1, 3])
    } else {
        ([0, 1, 2], [0, 2, 3])
    };
    let block = BlockResult {
        tris: vec![kept],
        constraints: Vec::new(),
        surrounded: Vec::new(),
        rim: (0..3).map(|k| [kept[k], kept[(k + 1) % 3]]).collect(),
        covered: Vec::new(),
        conflicts: Vec::new(),
    };
    let band = triangulate_band(&points, &[], &[block]).expect("the band follows the rim");
    assert_eq!(normalised(&band.tris), normalised(&[other]));
}
