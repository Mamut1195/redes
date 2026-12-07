//! Constrained Delaunay triangulation by blocks (F21-06c): the same TIN as one spade CDT of the
//! whole survey, within a fixed memory. Spade's whole-survey CDT peaks at ~250 bytes a point
//! (4.9 GB at 20 M); here only a few blocks of [`BLOCK_POINTS`] are in spade at a time.
//!
//! 1. The plan is cut in rectangles of about the same number of points (columns by `x`, rows by
//!    `y` inside each column). The outer sides of the outer blocks are open: no point lies past
//!    them.
//! 2. Each block triangulates its own points plus the constraint edges that may reach it (with
//!    their far ends). A triangle whose circumcircle lies inside the block, clear of its sides, is
//!    a triangle of the whole CDT: every point and every constraint inside that circle is in the
//!    block, so the empty-circle test of the whole survey gives the same answer. Circles of
//!    different blocks never meet, so the kept triangles never overlap or share a vertex.
//! 3. What no block kept (a band along the cuts) is triangulated once more: every point not
//!    surrounded by kept triangles, with the edges of the kept region as constraints. A triangle of
//!    the whole CDT there sees only points of that band (the kept region's edges hide the rest), so
//!    the band's CDT has the same triangles. Its triangles inside the kept region are dropped.
//!
//! In general position the result is spade's whole-survey CDT, triangle for triangle (the tests
//! compare them). Where four or more points are cocircular any of the Delaunay choices is right
//! and the blocks may take another one than spade on the whole; heights at surveyed points are
//! the points' own either way. The order of the triangles differs (block by block).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use spade::handles::FixedVertexHandle;
use spade::{ConstrainedDelaunayTriangulation, HasPosition, Point2, Triangulation};

use crate::geom::P2;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct SurfacePoint {
    pub e: f64,
    pub n: f64,
    pub z: f64,
}

impl SurfacePoint {
    pub fn new(e: f64, n: f64, z: f64) -> Self {
        SurfacePoint { e, n, z }
    }
    pub(crate) fn p2(&self) -> P2 {
        P2::new(self.e, self.n)
    }
    pub(crate) fn is_finite(&self) -> bool {
        self.e.is_finite() && self.n.is_finite() && self.z.is_finite()
    }
}

impl HasPosition for SurfacePoint {
    type Scalar = f64;
    fn position(&self) -> Point2<f64> {
        Point2::new(self.e, self.n)
    }
}

/// Points per block: spade's peak for one block (~250 MB) times the workers stays well inside
/// the import's budget.
pub(crate) const BLOCK_POINTS: usize = 1_000_000;
/// Blocks triangulated at once, each on its own thread.
const MAX_WORKERS: usize = 4;
/// A circumcircle must clear the block's sides by this much (metres, plus a relative part) so a
/// rounding error in its centre never keeps a triangle whose true circle crosses a side.
const SIDE_CLEARANCE_M: f64 = 1e-3;
/// A constraint edge whose box comes this close to a block goes into the block.
const CONSTRAINT_REACH_M: f64 = 1.0;

type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

/// The triangles and constraint edges of the whole TIN, as indices into the points given.
pub(crate) struct BlockTin {
    pub tris: Vec<[u32; 3]>,
    pub constraints: Vec<[u32; 2]>,
}

/// What the blocks give back.
pub(crate) enum Blocked {
    Done(BlockTin),
    /// Constraint edges crossing another, as indices into the points given.
    Conflicts(Vec<[u32; 2]>),
    /// Spade refused a block or the band; the caller triangulates the whole survey instead.
    Unsupported,
}

/// A block of the plan; infinite sides are the outer ones.
#[derive(Clone, Copy, Debug)]
struct Region {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

impl Region {
    fn holds_circle(&self, center: P2, radius: f64) -> bool {
        let r = radius + SIDE_CLEARANCE_M + 1e-6 * radius;
        center.x - r > self.x0
            && center.x + r < self.x1
            && center.y - r > self.y0
            && center.y + r < self.y1
    }

    fn near_segment(&self, a: P2, b: P2) -> bool {
        a.x.max(b.x) >= self.x0 - CONSTRAINT_REACH_M
            && a.x.min(b.x) <= self.x1 + CONSTRAINT_REACH_M
            && a.y.max(b.y) >= self.y0 - CONSTRAINT_REACH_M
            && a.y.min(b.y) <= self.y1 + CONSTRAINT_REACH_M
    }
}

/// Triangulates `points` (finite, no two at the same place) with the constraint `edges` by
/// blocks of about `block_points`.
pub(crate) fn triangulate(
    points: &[SurfacePoint],
    edges: &[[usize; 2]],
    block_points: usize,
) -> Blocked {
    let blocks = layout(points, block_points.max(3));
    let results = run_blocks(points, edges, &blocks);
    let mut kept = Vec::with_capacity(results.len());
    let mut conflicts = Vec::new();
    for r in results {
        let Some(r) = r else {
            return Blocked::Unsupported;
        };
        conflicts.extend_from_slice(&r.conflicts);
        kept.push(r);
    }
    if !conflicts.is_empty() {
        conflicts.sort_unstable();
        conflicts.dedup();
        return Blocked::Conflicts(conflicts);
    }
    let Some(band) = triangulate_band(points, edges, &kept) else {
        return Blocked::Unsupported;
    };
    let total = kept.iter().map(|k| k.tris.len()).sum::<usize>() + band.tris.len();
    let mut tris = Vec::with_capacity(total);
    let mut constraints = Vec::new();
    for k in kept {
        tris.extend_from_slice(&k.tris);
        constraints.extend_from_slice(&k.constraints);
    }
    tris.extend_from_slice(&band.tris);
    constraints.extend_from_slice(&band.constraints);
    Blocked::Done(BlockTin { tris, constraints })
}

/// Rectangles of about `block_points` points each: columns cut at quantiles of `x`, then each
/// column at quantiles of `y`. Each block lists its points in ascending order.
fn layout(points: &[SurfacePoint], block_points: usize) -> Vec<(Region, Vec<u32>)> {
    let n = points.len();
    let count = n.div_ceil(block_points).max(1);
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in points {
        (xmin, xmax) = (xmin.min(p.e), xmax.max(p.e));
        (ymin, ymax) = (ymin.min(p.n), ymax.max(p.n));
    }
    let aspect = ((xmax - xmin) / (ymax - ymin).max(1e-9)).clamp(1e-6, 1e6);
    let columns = ((count as f64 * aspect).sqrt().round() as usize).clamp(1, count);
    let rows = count.div_ceil(columns);
    let x_cuts = quantile_cuts(points.iter().map(|p| p.e).collect(), columns);
    let mut by_column: Vec<Vec<u32>> = vec![Vec::new(); x_cuts.len() + 1];
    for (i, p) in points.iter().enumerate() {
        by_column[x_cuts.partition_point(|&c| c <= p.e)].push(i as u32);
    }
    let mut blocks = Vec::with_capacity(columns * rows);
    for (c, column) in by_column.into_iter().enumerate() {
        let x0 = if c == 0 {
            f64::NEG_INFINITY
        } else {
            x_cuts[c - 1]
        };
        let x1 = x_cuts.get(c).copied().unwrap_or(f64::INFINITY);
        let y_cuts = quantile_cuts(column.iter().map(|&i| points[i as usize].n).collect(), rows);
        let mut by_row: Vec<Vec<u32>> = vec![Vec::new(); y_cuts.len() + 1];
        for &i in &column {
            by_row[y_cuts.partition_point(|&c| c <= points[i as usize].n)].push(i);
        }
        for (r, members) in by_row.into_iter().enumerate() {
            let y0 = if r == 0 {
                f64::NEG_INFINITY
            } else {
                y_cuts[r - 1]
            };
            let y1 = y_cuts.get(r).copied().unwrap_or(f64::INFINITY);
            if !members.is_empty() {
                blocks.push((Region { x0, x1, y0, y1 }, members));
            }
        }
    }
    blocks
}

/// The values that cut `values` in `parts` groups of about the same size (strictly increasing;
/// fewer when many values repeat).
fn quantile_cuts(mut values: Vec<f64>, parts: usize) -> Vec<f64> {
    let mut cuts: Vec<f64> = Vec::with_capacity(parts.saturating_sub(1));
    let n = values.len();
    let mut rest: &mut [f64] = &mut values;
    let mut taken = 0;
    for k in 1..parts {
        let at = k * n / parts;
        if at <= taken || at >= n {
            continue;
        }
        let (_, cut, right) = rest.select_nth_unstable_by(at - taken, f64::total_cmp);
        let cut = *cut;
        if cuts.last().is_none_or(|&last| cut > last) {
            cuts.push(cut);
        }
        taken = at + 1;
        rest = right;
    }
    cuts
}

/// What one block keeps and what the band needs from it, in global indices.
struct BlockResult {
    tris: Vec<[u32; 3]>,
    constraints: Vec<[u32; 2]>,
    /// Points whose every triangle is kept: they are inside the kept region.
    surrounded: Vec<u32>,
    /// Edges of kept triangles with no kept triangle on the other side, kept side on the left.
    rim: Vec<[u32; 2]>,
    /// Constraint edges (indices into `edges`) that are an edge between two kept triangles.
    covered: Vec<u32>,
    conflicts: Vec<[u32; 2]>,
}

fn run_blocks(
    points: &[SurfacePoint],
    edges: &[[usize; 2]],
    blocks: &[(Region, Vec<u32>)],
) -> Vec<Option<BlockResult>> {
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<Option<BlockResult>>>> =
        blocks.iter().map(|_| Mutex::new(None)).collect();
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, MAX_WORKERS)
        .min(blocks.len());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let b = next.fetch_add(1, Ordering::Relaxed);
                    let Some((region, members)) = blocks.get(b) else {
                        break;
                    };
                    let result = run_block(points, edges, *region, members);
                    *slots[b].lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
                }
            });
        }
    });
    slots
        .into_iter()
        .map(|m| {
            m.into_inner()
                .unwrap_or_else(PoisonError::into_inner)
                .flatten()
        })
        .collect()
}

/// Local vertices of a CDT: given points first, then the far ends of constraint edges.
struct LocalPoints<'a> {
    members: &'a [u32],
    extra: Vec<u32>,
    extra_at: HashMap<u32, u32>,
}

impl<'a> LocalPoints<'a> {
    fn new(members: &'a [u32]) -> Self {
        LocalPoints {
            members,
            extra: Vec::new(),
            extra_at: HashMap::new(),
        }
    }

    /// The local index of global point `g`, added as an extra one if it is not a member.
    fn local(&mut self, g: u32) -> usize {
        if let Ok(i) = self.members.binary_search(&g) {
            return i;
        }
        let next = (self.members.len() + self.extra.len()) as u32;
        let at = *self.extra_at.entry(g).or_insert(next);
        if at == next {
            self.extra.push(g);
        }
        at as usize
    }

    fn global(&self, local: usize) -> u32 {
        match self.members.get(local) {
            Some(&g) => g,
            None => self.extra[local - self.members.len()],
        }
    }

    fn positions(&self, points: &[SurfacePoint]) -> Vec<Point2<f64>> {
        self.members
            .iter()
            .chain(&self.extra)
            .map(|&g| {
                let p = points[g as usize];
                Point2::new(p.e, p.n)
            })
            .collect()
    }

    fn len(&self) -> usize {
        self.members.len() + self.extra.len()
    }
}

fn run_block(
    points: &[SurfacePoint],
    edges: &[[usize; 2]],
    region: Region,
    members: &[u32],
) -> Option<BlockResult> {
    let mut local = LocalPoints::new(members);
    let plan = |g: usize| P2::new(points[g].e, points[g].n);
    let mut reaching: Vec<u32> = Vec::new();
    let mut local_edges: Vec<[usize; 2]> = Vec::new();
    for (k, &[a, b]) in edges.iter().enumerate() {
        if region.near_segment(plan(a), plan(b)) {
            reaching.push(k as u32);
            local_edges.push([local.local(a as u32), local.local(b as u32)]);
        }
    }
    let positions = local.positions(points);
    let mut conflicts = Vec::new();
    let cdt = Cdt::try_bulk_load_cdt(positions, local_edges.clone(), |e| {
        conflicts.push([local.global(e[0]), local.global(e[1])])
    })
    .ok()?;
    if cdt.num_vertices() != local.len() {
        return None;
    }
    let mut kept = vec![false; cdt.num_all_faces()];
    let mut tris = Vec::new();
    for f in cdt.inner_faces() {
        let [a, b, c] = f.vertices().map(|v| v.position());
        if circle_in(region, a, b, c) {
            kept[f.fix().index()] = true;
            tris.push(f.vertices().map(|v| local.global(v.fix().index())));
        }
    }
    let is_kept =
        |face: spade::handles::FaceHandle<'_, spade::handles::PossiblyOuterTag, _, _, _, _>| {
            face.as_inner().is_some_and(|f| kept[f.fix().index()])
        };
    let mut surrounded = Vec::new();
    for (v, &g) in members.iter().enumerate() {
        let vertex = cdt.vertex(FixedVertexHandle::from_index(v));
        if vertex.out_edge().is_some() && vertex.out_edges().all(|e| is_kept(e.face())) {
            surrounded.push(g);
        }
    }
    let mut rim = Vec::new();
    for f in cdt.inner_faces().filter(|f| kept[f.fix().index()]) {
        for e in f.adjacent_edges() {
            if !is_kept(e.rev().face()) {
                rim.push([
                    local.global(e.from().fix().index()),
                    local.global(e.to().fix().index()),
                ]);
            }
        }
    }
    let mut constraints = Vec::new();
    for e in cdt.undirected_edges().filter(|e| e.is_constraint_edge()) {
        let d = e.as_directed();
        if is_kept(d.face()) || is_kept(d.rev().face()) {
            constraints.push(e.vertices().map(|v| local.global(v.fix().index())));
        }
    }
    let mut covered = Vec::new();
    for (&k, &[a, b]) in reaching.iter().zip(&local_edges) {
        let edge = cdt.get_edge_from_neighbors(
            FixedVertexHandle::from_index(a),
            FixedVertexHandle::from_index(b),
        );
        if edge.is_some_and(|d| is_kept(d.face()) && is_kept(d.rev().face())) {
            covered.push(k);
        }
    }
    Some(BlockResult {
        tris,
        constraints,
        surrounded,
        rim,
        covered,
        conflicts,
    })
}

/// The circumcircle of `a b c` lies inside the region, clear of its sides. A nearly flat
/// triangle (a circle too large to compute well) never does.
fn circle_in(region: Region, a: Point2<f64>, b: Point2<f64>, c: Point2<f64>) -> bool {
    let (bx, by) = (b.x - a.x, b.y - a.y);
    let (cx, cy) = (c.x - a.x, c.y - a.y);
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let d = 2.0 * (bx * cy - by * cx);
    // Written so a NaN counts as flat too.
    let well_shaped = d.abs() > 1e-9 * (b2 + c2);
    if !well_shaped {
        return false;
    }
    let ux = (cy * b2 - by * c2) / d;
    let uy = (bx * c2 - cx * b2) / d;
    region.holds_circle(P2::new(a.x + ux, a.y + uy), ux.hypot(uy))
}

/// The CDT of what no block kept: the points not surrounded by kept triangles, the rim of the kept
/// region as constraint edges, and the constraint edges no block covered (with their ends).
fn triangulate_band(
    points: &[SurfacePoint],
    edges: &[[usize; 2]],
    blocks: &[BlockResult],
) -> Option<BlockTin> {
    let mut surrounded = vec![false; points.len()];
    for g in blocks.iter().flat_map(|b| &b.surrounded) {
        surrounded[*g as usize] = true;
    }
    let mut covered = vec![false; edges.len()];
    for k in blocks.iter().flat_map(|b| &b.covered) {
        covered[*k as usize] = true;
    }
    let members: Vec<u32> = (0..points.len() as u32)
        .filter(|&g| !surrounded[g as usize])
        .collect();
    drop(surrounded);
    let mut local = LocalPoints::new(&members);
    let mut rim_keys: HashSet<[usize; 2]> = HashSet::new();
    let mut rim_local: Vec<[usize; 2]> = Vec::new();
    for &[a, b] in blocks.iter().flat_map(|b| &b.rim) {
        let (la, lb) = (
            members.binary_search(&a).ok()?,
            members.binary_search(&b).ok()?,
        );
        rim_keys.insert([la.min(lb), la.max(lb)]);
        rim_local.push([la, lb]);
    }
    // In general position the band's own Delaunay already has every rim edge (a circle stays
    // empty when points are removed); among cocircular points it could take the other diagonal
    // and overlap a kept triangle, so the rim goes in as constraints.
    let mut band_edges = rim_local.clone();
    for (k, &[a, b]) in edges.iter().enumerate() {
        if !covered[k] {
            band_edges.push([local.local(a as u32), local.local(b as u32)]);
        }
    }
    drop(covered);
    let positions = local.positions(points);
    let mut conflicted = false;
    let cdt = Cdt::try_bulk_load_cdt(positions, band_edges, |_| conflicted = true).ok()?;
    if conflicted || cdt.num_vertices() != local.len() {
        return None;
    }
    let mut dropped = vec![false; cdt.num_all_faces()];
    let mut stack = Vec::new();
    for &[a, b] in &rim_local {
        let edge = cdt.get_edge_from_neighbors(
            FixedVertexHandle::from_index(a),
            FixedVertexHandle::from_index(b),
        )?;
        let inside = edge.face().as_inner()?;
        if !dropped[inside.fix().index()] {
            dropped[inside.fix().index()] = true;
            stack.push(inside.fix());
        }
    }
    let is_rim = |e: [usize; 2]| rim_keys.contains(&[e[0].min(e[1]), e[0].max(e[1])]);
    while let Some(f) = stack.pop() {
        for e in cdt.face(f).adjacent_edges() {
            let ends = [e.from().fix().index(), e.to().fix().index()];
            if is_rim(ends) {
                continue;
            }
            if let Some(next) = e.rev().face().as_inner()
                && !dropped[next.fix().index()]
            {
                dropped[next.fix().index()] = true;
                stack.push(next.fix());
            }
        }
    }
    let tris = cdt
        .inner_faces()
        .filter(|f| !dropped[f.fix().index()])
        .map(|f| f.vertices().map(|v| local.global(v.fix().index())))
        .collect();
    let in_band =
        |face: spade::handles::FaceHandle<'_, spade::handles::PossiblyOuterTag, _, _, _, _>| {
            face.as_inner().is_some_and(|f| !dropped[f.fix().index()])
        };
    let constraints = cdt
        .undirected_edges()
        .filter(|e| e.is_constraint_edge())
        .filter(|e| {
            let d = e.as_directed();
            let ends = [d.from().fix().index(), d.to().fix().index()];
            !is_rim(ends) && (in_band(d.face()) || in_band(d.rev().face()))
        })
        .map(|e| e.vertices().map(|v| local.global(v.fix().index())))
        .collect();
    Some(BlockTin { tris, constraints })
}

#[cfg(test)]
mod tests;
