//! Topographic surface: points → constrained Delaunay TIN → height, slope and contour lines.
//!
//! - The surface is versioned (`Terrain::version`) and named (`name`).
//! - Height is interpolated only on the triangles. Beyond the boundary, inside a hole or past the
//!   convex hull `z_at` returns `None`: the engine never extrapolates.
//! - Breaklines and the boundary and hole edges are constraint edges of the triangulation, so no
//!   triangle crosses them (D18, F17-11).
//! - Points are projected (E, N) with height `z` in metres, in `vertical_datum`.

use std::collections::HashSet;

use crate::geom::{Bbox, P2};
use serde::{Deserialize, Serialize};
use spade::{ConstrainedDelaunayTriangulation, Triangulation};

pub(crate) mod citation;
pub mod lod;
pub mod shading;

pub use crate::tin_blocks::SurfacePoint;
pub use citation::TerrainDataRef;

/// Reference surface of the heights (F17-12): in `base`, since an import command carries it
/// (F15-14d).
pub use crate::base::VerticalDatum;

pub use crate::survey_points::{PointClass, SurveyPoint, SurveyPoints};

/// An ordered chain of survey points (indices into [`Survey::points`]): a breakline, or a closed
/// ring (boundary or hole), as the file listed it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurveyChain {
    pub description: String,
    pub points: Vec<u32>,
}

/// How much of an elevation grid entered the TIN.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridUse {
    #[serde(rename = "fuente")]
    pub source: String,
    #[serde(rename = "celda_m")]
    pub cell_m: f64,
    #[serde(rename = "filas")]
    pub rows: usize,
    #[serde(rename = "columnas")]
    pub cols: usize,
    #[serde(rename = "nodos_usados")]
    pub nodes_used: usize,
}

/// The survey behind a TIN, kept so the numbers, descriptions and classes are not lost. The
/// chains cite the points by index: no number is stored twice (F21-06c).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Survey {
    pub source: String,
    pub points: SurveyPoints,
    pub breaklines: Vec<SurveyChain>,
    /// The boundary ring as the file listed it; empty when there is none.
    pub boundary: Vec<u32>,
    pub holes: Vec<SurveyChain>,
    pub grid: Option<GridUse>,
}

/// A clipping ring of the TIN in plan. `on_tin`: every vertex is a TIN vertex and every edge a
/// constraint, so the clip is exact; otherwise triangles that overlap the ring are dropped too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipRing {
    pub vertices: Vec<P2>,
    pub on_tin: bool,
}

/// What to triangulate: vertices, constraint edges (indices into `points`) and clipping rings.
#[derive(Clone, Debug, Default)]
pub struct TinInput {
    pub points: Vec<SurfacePoint>,
    pub constraints: Vec<[u32; 2]>,
    pub boundary: Option<ClipRing>,
    pub holes: Vec<ClipRing>,
}

/// Constraint edges that cross another constraint, as indices into `TinInput::points`.
#[derive(Clone, Debug, PartialEq)]
pub struct ConstraintConflict {
    pub edges: Vec<[u32; 2]>,
}

/// Malla triangular irregular. `tris[i]` son índices a `points`.
///
/// In the `.redes` only the description travels (name, datum, bbox, clipping rings and `datos`,
/// the reference to the terrain file): the points, triangles, constraints and survey live in the
/// binary `redes.terreno/1` file next to it (`terrain_file`, F21-06).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Terrain {
    pub name: String,
    /// Sube con cada edición de la superficie; los resultados que dependen de ella lo citan.
    pub version: u32,
    #[serde(rename = "datum_vertical")]
    pub vertical_datum: VerticalDatum,
    #[serde(skip)]
    pub points: Vec<SurfacePoint>,
    #[serde(skip)]
    pub tris: Vec<[u32; 3]>,
    pub bbox: Bbox,
    /// Constraint edges between TIN vertices: kept so the display copies honour them.
    #[serde(skip)]
    pub constraints: Vec<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<ClipRing>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<ClipRing>,
    #[serde(skip)]
    pub survey: Option<Survey>,
    /// The terrain file it was read from. On save the `.redes` cites the file just written instead
    /// (`citation::citing`), so the JSON never names a file that is not there.
    #[serde(
        rename = "datos",
        default,
        serialize_with = "citation::serialize_citation"
    )]
    pub stored: Option<TerrainDataRef>,
    #[serde(skip)]
    index: IndexSlot,
    #[serde(skip)]
    lod: LodSlot,
    #[serde(skip)]
    shading: ShadingSlot,
}

/// The index `z_at` searches, shared by clones like the pyramid. A terrain read from disk builds it
/// on its first query, or ahead of it with [`Terrain::prepare_height_index`] (F21-11: the app
/// builds it on a thread while the window opens; 1.5 s at 5 M points).
#[derive(Clone, Debug, Default)]
struct IndexSlot(std::sync::Arc<std::sync::OnceLock<TriGrid>>);

impl IndexSlot {
    fn built(grid: TriGrid) -> IndexSlot {
        let slot = IndexSlot::default();
        let _ = slot.0.set(grid);
        slot
    }
}

/// The shading normals of the GPU tiles (`shading::TerrainShading`), built once and shared
/// by clones: derived from points and triangles a clone does not change.
#[derive(Clone, Debug, Default)]
struct ShadingSlot(std::sync::Arc<std::sync::OnceLock<shading::TerrainShading>>);

/// The level-of-detail pyramid of a terrain, filled once (in the background in the app). Clones
/// of a terrain share it: it is derived from points and triangles that a clone does not change.
#[derive(Clone, Debug, Default)]
struct LodSlot(std::sync::Arc<std::sync::OnceLock<lod::TerrainPyramid>>);

/// Average triangles per cell of [`TriGrid`]: the grid grows with the TIN so `z_at` tests about
/// the same few triangles at 1 M points as at 20 M (F21-06; the fixed 48 × 48 grid was linear).
const TRIANGLES_PER_CELL: f64 = 2.0;
/// Cells along the longer side at most: a long thin strip of a survey must not make a huge grid.
const GRID_SIDE_MAX: f64 = 16_384.0;

/// Triangles by grid cell, in compressed rows: cell `c` holds `tris[starts[c]..starts[c + 1]]`,
/// in ascending triangle order, every triangle whose bounding box touches the cell.
#[derive(Clone, Debug, Default)]
struct TriGrid {
    origin: P2,
    cell: f64,
    nx: usize,
    ny: usize,
    starts: Vec<u32>,
    tris: Vec<u32>,
}

impl TriGrid {
    fn build(points: &[SurfacePoint], tris: &[[u32; 3]], bbox: Bbox) -> TriGrid {
        if tris.is_empty() || bbox.is_empty() {
            return TriGrid::default();
        }
        let (w, h) = (bbox.width(), bbox.height());
        let cells_wanted = (tris.len() as f64 / TRIANGLES_PER_CELL).max(1.0);
        let mut cell = ((w * h) / cells_wanted)
            .sqrt()
            .max(w.max(h) / GRID_SIDE_MAX);
        if !(cell.is_finite() && cell > 0.0) {
            cell = 1.0;
        }
        let mut grid = TriGrid {
            origin: P2::new(bbox.xmin, bbox.ymin),
            cell,
            nx: ((w / cell).floor() as usize + 1).min(GRID_SIDE_MAX as usize + 1),
            ny: ((h / cell).floor() as usize + 1).min(GRID_SIDE_MAX as usize + 1),
            ..TriGrid::default()
        };
        let mut starts = vec![0u32; grid.nx * grid.ny + 1];
        for tri in tris {
            grid.cells_of(points, tri).for_each(|c| starts[c] += 1);
        }
        let mut total = 0u32;
        for c in starts.iter_mut() {
            let n = *c;
            *c = total;
            total += n;
        }
        let mut next = starts.clone();
        let mut by_cell = vec![0u32; total as usize];
        for (t, tri) in tris.iter().enumerate() {
            grid.cells_of(points, tri).for_each(|c| {
                by_cell[next[c] as usize] = t as u32;
                next[c] += 1;
            });
        }
        grid.starts = starts;
        grid.tris = by_cell;
        grid
    }

    fn column(&self, x: f64) -> usize {
        (((x - self.origin.x) / self.cell).floor().max(0.0) as usize).min(self.nx - 1)
    }

    fn row(&self, y: f64) -> usize {
        (((y - self.origin.y) / self.cell).floor().max(0.0) as usize).min(self.ny - 1)
    }

    fn cells_of(&self, points: &[SurfacePoint], tri: &[u32; 3]) -> impl Iterator<Item = usize> {
        let mut bb = Bbox::default();
        for &i in tri {
            bb.add(points[i as usize].p2());
        }
        let (x0, x1) = (self.column(bb.xmin), self.column(bb.xmax));
        let (y0, y1) = (self.row(bb.ymin), self.row(bb.ymax));
        let nx = self.nx;
        (y0..=y1).flat_map(move |cy| (x0..=x1).map(move |cx| cy * nx + cx))
    }

    fn candidates(&self, p: P2) -> &[u32] {
        if self.nx == 0 {
            return &[];
        }
        let c = self.row(p.y) * self.nx + self.column(p.x);
        &self.tris[self.starts[c] as usize..self.starts[c + 1] as usize]
    }

    /// Every triangle filed in a cell the box `lo`..`hi` overlaps, once each, in ascending order.
    fn candidates_in(&self, lo: P2, hi: P2) -> Vec<u32> {
        if self.nx == 0 {
            return Vec::new();
        }
        let mut found = Vec::new();
        for cy in self.row(lo.y)..=self.row(hi.y) {
            for cx in self.column(lo.x)..=self.column(hi.x) {
                let c = cy * self.nx + cx;
                found.extend_from_slice(
                    &self.tris[self.starts[c] as usize..self.starts[c + 1] as usize],
                );
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Every triangle filed in a cell the run from `a` to `b` passes through, once each. A
    /// triangle the run crosses is filed in the cell of the crossing point, so none is missed.
    fn candidates_along(&self, a: P2, b: P2) -> Vec<u32> {
        if self.nx == 0 {
            return Vec::new();
        }
        let (x_lo, x_hi) = (a.x.min(b.x), a.x.max(b.x));
        let y_at = |x: f64| a.y + (x - a.x) * (b.y - a.y) / (b.x - a.x);
        let (c0, c1) = (self.column(x_lo), self.column(x_hi));
        let mut found = Vec::new();
        for cx in c0..=c1 {
            let left = if cx == c0 {
                x_lo
            } else {
                self.origin.x + cx as f64 * self.cell
            };
            let right = if cx == c1 {
                x_hi
            } else {
                self.origin.x + (cx + 1) as f64 * self.cell
            };
            let (y0, y1) = if b.x == a.x {
                (a.y.min(b.y), a.y.max(b.y))
            } else {
                let (ya, yb) = (y_at(left), y_at(right));
                (ya.min(yb), ya.max(yb))
            };
            for cy in self.row(y0)..=self.row(y1) {
                let c = cy * self.nx + cx;
                found.extend_from_slice(
                    &self.tris[self.starts[c] as usize..self.starts[c + 1] as usize],
                );
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// Where the run from `a` to `b` meets the edge from `p` to `q`, in plan: the parameter along
/// the run and along the edge. `None` when they are parallel or do not meet.
fn run_meets_edge(a: P2, b: P2, p: P2, q: P2) -> Option<(f64, f64)> {
    let (rx, ry) = (b.x - a.x, b.y - a.y);
    let (sx, sy) = (q.x - p.x, q.y - p.y);
    let denom = rx * sy - ry * sx;
    if denom.abs() <= 1e-12 * rx.hypot(ry) * sx.hypot(sy) {
        return None;
    }
    let (wx, wy) = (p.x - a.x, p.y - a.y);
    let t = (wx * sy - wy * sx) / denom;
    let u = (wx * ry - wy * rx) / denom;
    const EDGE_END: f64 = 1e-12;
    ((0.0..=1.0).contains(&t) && (-EDGE_END..=1.0 + EDGE_END).contains(&u))
        .then_some((t, u.clamp(0.0, 1.0)))
}

impl Terrain {
    /// Unconstrained Delaunay TIN over the plan of the points, clipped to their convex hull.
    pub fn build(name: &str, points: Vec<SurfacePoint>) -> Terrain {
        let input = TinInput {
            points,
            ..Default::default()
        };
        // Without constraints there is nothing to conflict: the empty fallback is never taken.
        Terrain::triangulate(name, VerticalDatum::Undeclared, input).unwrap_or_else(|_| {
            Terrain::from_triangles(name, VerticalDatum::Undeclared, Vec::new(), Vec::new())
        })
    }

    /// Constrained Delaunay TIN: no triangle crosses a constraint edge, and the triangles outside
    /// the boundary or inside a hole are removed.
    pub fn triangulate(
        name: &str,
        vertical_datum: VerticalDatum,
        input: TinInput,
    ) -> Result<Terrain, ConstraintConflict> {
        let Triangulated {
            points,
            tris,
            constraints,
        } = constrained_delaunay(input.points, input.constraints)?;
        let tris = clip_triangles(&points, tris, input.boundary.as_ref(), &input.holes);
        let mut bbox = Bbox::default();
        for p in &points {
            bbox.add(p.p2());
        }
        let index = IndexSlot::built(TriGrid::build(&points, &tris, bbox));
        Ok(Terrain {
            name: name.to_string(),
            version: 1,
            vertical_datum,
            points,
            tris,
            bbox,
            constraints,
            boundary: input.boundary,
            holes: input.holes,
            survey: None,
            stored: None,
            index,
            lod: LodSlot::default(),
            shading: ShadingSlot::default(),
        })
    }

    /// A terrain over triangles that need no Delaunay (an elevation grid, F21-06d).
    pub(crate) fn from_triangles(
        name: &str,
        vertical_datum: VerticalDatum,
        points: Vec<SurfacePoint>,
        tris: Vec<[u32; 3]>,
    ) -> Terrain {
        let mut bbox = Bbox::default();
        for p in &points {
            bbox.add(p.p2());
        }
        let index = IndexSlot::built(TriGrid::build(&points, &tris, bbox));
        Terrain {
            name: name.to_string(),
            version: 1,
            vertical_datum,
            points,
            tris,
            bbox,
            constraints: Vec::new(),
            boundary: None,
            holes: Vec::new(),
            survey: None,
            stored: None,
            index,
            lod: LodSlot::default(),
            shading: ShadingSlot::default(),
        }
    }

    /// A terrain over a ready mesh (a display copy cut from the pyramid): no triangulation.
    pub(crate) fn from_mesh(
        like: &Terrain,
        points: Vec<SurfacePoint>,
        tris: Vec<[u32; 3]>,
    ) -> Terrain {
        let mut bbox = Bbox::default();
        for p in &points {
            bbox.add(p.p2());
        }
        let index = IndexSlot::built(TriGrid::build(&points, &tris, bbox));
        Terrain {
            name: like.name.clone(),
            version: like.version,
            vertical_datum: like.vertical_datum,
            points,
            tris,
            bbox,
            constraints: Vec::new(),
            boundary: like.boundary.clone(),
            holes: like.holes.clone(),
            survey: None,
            stored: None,
            index,
            lod: LodSlot::default(),
            shading: ShadingSlot::default(),
        }
    }

    /// The level-of-detail pyramid, if it is built or was read from its cache. Never blocks.
    pub fn pyramid(&self) -> Option<&lod::TerrainPyramid> {
        self.lod.0.get()
    }

    /// The pyramid, built now if it is not there yet. Slow for a large survey: the app calls it
    /// off the UI thread; a second caller waits for the first instead of building it twice.
    pub fn ensure_pyramid(&self) -> &lod::TerrainPyramid {
        self.lod.0.get_or_init(|| lod::TerrainPyramid::build(self))
    }

    /// Attaches a pyramid read from its cache. `false` if one is already there or it was built
    /// for another surface (different vertex or triangle count).
    pub fn attach_pyramid(&self, pyramid: lod::TerrainPyramid) -> bool {
        pyramid.fits(self) && self.lod.0.set(pyramid).is_ok()
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// Rebuilds the bounding box from the points and the spatial index (neither is stored): a
    /// terrain read from disk has its TIN, but without this `z_at` answers `None` everywhere.
    pub fn reindexar(&mut self) {
        let mut bbox = Bbox::default();
        for p in &self.points {
            bbox.add(p.p2());
        }
        self.bbox = bbox;
        self.index = IndexSlot::default();
        self.shading = ShadingSlot::default();
    }

    fn height_index(&self) -> &TriGrid {
        self.index
            .0
            .get_or_init(|| TriGrid::build(&self.points, &self.tris, self.bbox))
    }

    /// The TIN triangles whose bounding box may meet the box `lo`..`hi` (plan, project CRS), from
    /// the `z_at` index: a few around a spot, never the whole surface.
    pub(crate) fn triangles_near(&self, lo: P2, hi: P2) -> Vec<u32> {
        self.height_index().candidates_in(lo, hi)
    }

    /// Builds the `z_at` index now (off the UI thread in the app), so no query waits for it.
    pub fn prepare_height_index(&self) {
        self.height_index();
    }

    /// The shading normals of the GPU tiles, built now if they are not there yet; a second caller
    /// waits for the first.
    pub fn shading(&self) -> &shading::TerrainShading {
        self.shading
            .0
            .get_or_init(|| shading::TerrainShading::build(self))
    }

    /// Height in plan, interpolated on the full TIN (never on a level of detail, D21). `None`
    /// outside the TIN. Where triangles touch, the one that holds `p` deepest wins; on a tie the
    /// lower triangle index.
    pub fn z_at(&self, p: P2) -> Option<f64> {
        if !self.bbox.contains(p) {
            return None;
        }
        let mut best: Option<(f64, f64)> = None;
        for &t in self.height_index().candidates(p) {
            let tri = self.tris[t as usize];
            let (a, b, c) = (
                self.points[tri[0] as usize],
                self.points[tri[1] as usize],
                self.points[tri[2] as usize],
            );
            if let Some((w0, w1, w2)) = barycentric(p, a.p2(), b.p2(), c.p2())
                && w0 >= -1e-9
                && w1 >= -1e-9
                && w2 >= -1e-9
            {
                let z = w0 * a.z + w1 * b.z + w2 * c.z;
                let depth = w0.min(w1).min(w2);
                if best.is_none_or(|(bd, _)| depth > bd) {
                    best = Some((depth, z));
                }
            }
        }
        best.map(|(_, z)| z)
    }

    /// Where the run from `a` to `b` in plan crosses or touches an edge of the TIN, in run order:
    /// the parameter along the run (0 at `a`, 1 at `b`) and the height of the edge there. Inside a
    /// triangle the surface is a plane, so between two of these the height along the run is
    /// linear: its extremes are at them or at the ends (RD-I4b). One crossing per place, even
    /// where several edges meet.
    pub fn edge_crossings(&self, a: P2, b: P2) -> Vec<(f64, f64)> {
        let mut crossings: Vec<(f64, f64)> = Vec::new();
        for t in self.height_index().candidates_along(a, b) {
            let tri = self.tris[t as usize];
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                let (p, q) = (self.points[tri[i] as usize], self.points[tri[j] as usize]);
                if let Some((along, on_edge)) = run_meets_edge(a, b, p.p2(), q.p2()) {
                    crossings.push((along, p.z + (q.z - p.z) * on_edge));
                }
            }
        }
        crossings.sort_by(|x, y| x.0.total_cmp(&y.0));
        let same_place = 1e-9 / a.dist(b).max(1e-9);
        crossings.dedup_by(|later, kept| later.0 - kept.0 <= same_place);
        crossings
    }

    /// Pendiente en tanto por uno (`dz/ds`, positiva cuesta arriba) y su dirección en radianes.
    pub fn slope_at(&self, p: P2, step: f64) -> Option<(f64, f64)> {
        let h = step.max(0.5);
        let zx =
            (self.z_at(P2::new(p.x + h, p.y))? - self.z_at(P2::new(p.x - h, p.y))?) / (2.0 * h);
        let zy =
            (self.z_at(P2::new(p.x, p.y + h))? - self.z_at(P2::new(p.x, p.y - h))?) / (2.0 * h);
        Some(((zx * zx + zy * zy).sqrt(), zy.atan2(zx)))
    }

    /// Rango de cotas de la superficie.
    pub fn z_range(&self) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for p in &self.points {
            lo = lo.min(p.z);
            hi = hi.max(p.z);
        }
        if lo > hi { (0.0, 0.0) } else { (lo, hi) }
    }

    /// Curvas de nivel por *marching squares* sobre una rejilla muestreada del TIN.
    /// Devuelve segmentos agrupados por cota, listos para dibujar.
    pub fn contours(&self, interval: f64, cells: usize) -> Vec<Contour> {
        let (zmin, zmax) = self.z_range();
        // `is_nan` explícito: `!(a > b)` y `a <= b` no son equivalentes con NaN.
        if interval.is_nan() || interval <= 0.0 || self.is_empty() {
            return Vec::new();
        }
        let nx = cells.clamp(8, 400);
        let ny = nx;
        let (x0, y0, x1, y1) = (
            self.bbox.xmin,
            self.bbox.ymin,
            self.bbox.xmax,
            self.bbox.ymax,
        );
        let dx = (x1 - x0) / nx as f64;
        let dy = (y1 - y0) / ny as f64;
        let mut grid = vec![f64::NAN; (nx + 1) * (ny + 1)];
        for j in 0..=ny {
            for i in 0..=nx {
                let p = P2::new(x0 + i as f64 * dx, y0 + j as f64 * dy);
                if let Some(z) = self.z_at(p) {
                    grid[j * (nx + 1) + i] = z;
                }
            }
        }
        let first = (zmin / interval).ceil() * interval;
        let mut out = Vec::new();
        let mut level = first;
        while level < zmax {
            let mut segments = Vec::new();
            for j in 0..ny {
                for i in 0..nx {
                    let za = grid[j * (nx + 1) + i];
                    let zb = grid[j * (nx + 1) + i + 1];
                    let zc = grid[(j + 1) * (nx + 1) + i + 1];
                    let zd = grid[(j + 1) * (nx + 1) + i];
                    if za.is_nan() || zb.is_nan() || zc.is_nan() || zd.is_nan() {
                        continue;
                    }
                    let pa = P2::new(x0 + i as f64 * dx, y0 + j as f64 * dy);
                    let pb = P2::new(pa.x + dx, pa.y);
                    let pc = P2::new(pa.x + dx, pa.y + dy);
                    let pd = P2::new(pa.x, pa.y + dy);
                    let mut pts: Vec<P2> = Vec::with_capacity(4);
                    for (p, q, zp, zq) in [
                        (pa, pb, za, zb),
                        (pb, pc, zb, zc),
                        (pc, pd, zc, zd),
                        (pd, pa, zd, za),
                    ] {
                        // `!=` en vez de un producto: un vértice exactamente en la cota también
                        // cuenta como cruce (si no, un plano alineado con la rejilla no genera
                        // ninguna curva).
                        if (zp < level) != (zq < level) {
                            let t = (level - zp) / (zq - zp);
                            pts.push(p.lerp(q, t));
                        }
                    }
                    match pts.len() {
                        2 => segments.push([pts[0], pts[1]]),
                        4 => {
                            // Caso ambiguo: se decide por el promedio del centro.
                            let center = (za + zb + zc + zd) * 0.25;
                            if center > level {
                                segments.push([pts[0], pts[3]]);
                                segments.push([pts[1], pts[2]]);
                            } else {
                                segments.push([pts[0], pts[1]]);
                                segments.push([pts[2], pts[3]]);
                            }
                        }
                        _ => {}
                    }
                }
            }
            if !segments.is_empty() {
                out.push(Contour { z: level, segments });
            }
            level += interval;
        }
        out
    }

    /// Display copy: the highest and the lowest point of every `cell` metres plus every
    /// constraint vertex, re-triangulated with the same constraints and clipping. Thinning
    /// without the constraints would bridge the ravine and fill the boundary concavities again;
    /// keeping the first point of each cell lost summits and sinks (F21-04). The painter draws it
    /// only while a large terrain's pyramid is being built.
    pub fn thinned(&self, cell: f64) -> Terrain {
        let cell = cell.max(0.5);
        let mut kept: HashSet<u32> = self.constraints.iter().flatten().copied().collect();
        let mut extremes: std::collections::HashMap<(i64, i64), (u32, u32)> = Default::default();
        for (i, p) in self.points.iter().enumerate() {
            let key = ((p.e / cell).floor() as i64, (p.n / cell).floor() as i64);
            let i = i as u32;
            let (low, high) = extremes.entry(key).or_insert((i, i));
            if p.z < self.points[*low as usize].z {
                *low = i;
            }
            if p.z > self.points[*high as usize].z {
                *high = i;
            }
        }
        kept.extend(extremes.values().flat_map(|&(low, high)| [low, high]));
        let mut remap: Vec<Option<u32>> = vec![None; self.points.len()];
        let mut pts = Vec::new();
        for (i, p) in self.points.iter().enumerate() {
            if kept.contains(&(i as u32)) {
                remap[i] = Some(pts.len() as u32);
                pts.push(*p);
            }
        }
        if pts.len() < 3 {
            return self.clone();
        }
        let constraints = self
            .constraints
            .iter()
            .filter_map(|[a, b]| Some([remap[*a as usize]?, remap[*b as usize]?]))
            .collect();
        let input = TinInput {
            points: pts,
            constraints,
            boundary: self.boundary.clone(),
            holes: self.holes.clone(),
        };
        Terrain::triangulate(&self.name, self.vertical_datum, input)
            .unwrap_or_else(|_| self.clone())
    }
}

pub(crate) struct Triangulated {
    pub(crate) points: Vec<SurfacePoint>,
    pub(crate) tris: Vec<[u32; 3]>,
    pub(crate) constraints: Vec<[u32; 2]>,
}

/// Past this many vertices the TIN is triangulated by blocks (`tin_blocks`, F21-06c): one spade
/// CDT of the whole survey peaks at ~250 bytes a point. Up to here the TIN is the one it always
/// was, triangle for triangle.
pub(crate) const BLOCKS_FROM_POINTS: usize = 8_000_000;

/// Triangulates with spade's CDT. Returns the vertices actually used (non-finite points and
/// exact duplicates dropped), the non-degenerate triangles and the constraint edges, all with
/// indices into the returned vertices.
fn constrained_delaunay(
    points: Vec<SurfacePoint>,
    constraints: Vec<[u32; 2]>,
) -> Result<Triangulated, ConstraintConflict> {
    constrained_delaunay_with(
        points,
        constraints,
        BLOCKS_FROM_POINTS,
        crate::tin_blocks::BLOCK_POINTS,
    )
}

pub(crate) fn constrained_delaunay_with(
    mut points: Vec<SurfacePoint>,
    constraints: Vec<[u32; 2]>,
    blocks_from: usize,
    block_points: usize,
) -> Result<Triangulated, ConstraintConflict> {
    let mut edges = keep_finite(&mut points, &constraints);
    drop(constraints);
    if points.len() < 3 {
        return Ok(Triangulated {
            points,
            tris: Vec::new(),
            constraints: Vec::new(),
        });
    }
    if points.len() > blocks_from {
        drop_exact_duplicates(&mut points, &mut edges);
        match crate::tin_blocks::triangulate(&points, &edges, block_points) {
            crate::tin_blocks::Blocked::Done(tin) => {
                let mut tris = tin.tris;
                tris.retain(|tri| tri_area(&points, *tri) > 1e-9);
                return Ok(Triangulated {
                    points,
                    tris,
                    constraints: tin.constraints,
                });
            }
            crate::tin_blocks::Blocked::Conflicts(edges) => {
                return Err(ConstraintConflict { edges });
            }
            crate::tin_blocks::Blocked::Unsupported => {}
        }
    }
    whole_constrained_delaunay(points, edges)
}

/// The finite points, in place (a NaN aborted the old triangulator and spade refuses it: a hostile
/// file must not reach it), and the constraint edges between two different ones.
fn keep_finite(points: &mut Vec<SurfacePoint>, constraints: &[[u32; 2]]) -> Vec<[usize; 2]> {
    let edge = |[a, b]: [u32; 2]| [a as usize, b as usize];
    if points.iter().all(SurfacePoint::is_finite) {
        return constraints
            .iter()
            .map(|&e| edge(e))
            .filter(|[a, b]| a != b)
            .collect();
    }
    let mut kept_index = vec![u32::MAX; points.len()];
    let mut kept = 0;
    for i in 0..points.len() {
        if points[i].is_finite() {
            kept_index[i] = kept as u32;
            points[kept] = points[i];
            kept += 1;
        }
    }
    points.truncate(kept);
    constraints
        .iter()
        .map(|&[a, b]| [kept_index[a as usize], kept_index[b as usize]])
        .filter(|&[a, b]| a != u32::MAX && b != u32::MAX && a != b)
        .map(edge)
        .collect()
}

/// Spade's bulk load keeps the first of the points at the same place and moves the edges to it;
/// the blocks need that done before they split the plan.
fn drop_exact_duplicates(points: &mut Vec<SurfacePoint>, edges: &mut Vec<[usize; 2]>) {
    let place = |p: &SurfacePoint| [(p.e + 0.0).to_bits(), (p.n + 0.0).to_bits()];
    let hash = |p: &SurfacePoint| {
        let [e, n] = place(p);
        crate::survey_points::mix(e ^ crate::survey_points::mix(n))
    };
    let mut table = crate::survey_points::IndexTable::with_capacity(points.len());
    let mut first_of: Vec<u32> = Vec::new();
    let mut kept = 0usize;
    for i in 0..points.len() {
        let p = points[i];
        let same = |j: u32| place(&points[j as usize]) == place(&p);
        match table.insert_or_get(hash(&p), kept as u32, same) {
            None => {
                points[kept] = p;
                if !first_of.is_empty() {
                    first_of.push(kept as u32);
                }
                kept += 1;
            }
            Some(first) => {
                if first_of.is_empty() {
                    first_of = (0..i as u32).collect();
                }
                first_of.push(first);
            }
        }
    }
    if first_of.is_empty() {
        return;
    }
    points.truncate(kept);
    for e in edges.iter_mut() {
        *e = e.map(|v| first_of[v] as usize);
    }
    edges.retain(|[a, b]| a != b);
}

fn whole_constrained_delaunay(
    finite: Vec<SurfacePoint>,
    edges: Vec<[usize; 2]>,
) -> Result<Triangulated, ConstraintConflict> {
    let mut conflicts = Vec::new();
    let cdt =
        ConstrainedDelaunayTriangulation::<SurfacePoint>::try_bulk_load_cdt(finite, edges, |e| {
            conflicts.push([e[0] as u32, e[1] as u32])
        })
        .map_err(|_| ConstraintConflict { edges: Vec::new() })?;
    if !conflicts.is_empty() {
        return Err(ConstraintConflict { edges: conflicts });
    }
    let points: Vec<SurfacePoint> = cdt.vertices().map(|v| *v.data()).collect();
    let tris: Vec<[u32; 3]> = cdt
        .inner_faces()
        .map(|f| f.vertices().map(|v| v.fix().index() as u32))
        .filter(|tri| tri_area(&points, *tri) > 1e-9)
        .collect();
    let constraints = cdt
        .undirected_edges()
        .filter(|e| e.is_constraint_edge())
        .map(|e| e.vertices().map(|v| v.fix().index() as u32))
        .collect();
    Ok(Triangulated {
        points,
        tris,
        constraints,
    })
}

/// Drops the triangles outside the boundary and inside the holes.
fn clip_triangles(
    points: &[SurfacePoint],
    mut tris: Vec<[u32; 3]>,
    boundary: Option<&ClipRing>,
    holes: &[ClipRing],
) -> Vec<[u32; 3]> {
    if boundary.is_none() && holes.is_empty() {
        return tris;
    }
    let boundary = boundary.map(RingTest::new);
    let holes: Vec<RingTest> = holes.iter().map(RingTest::new).collect();
    tris.retain(|tri| {
        let corners = tri.map(|i| points[i as usize].p2());
        let centroid = P2::new(
            (corners[0].x + corners[1].x + corners[2].x) / 3.0,
            (corners[0].y + corners[1].y + corners[2].y) / 3.0,
        );
        let outside = boundary
            .as_ref()
            .is_some_and(|b| !b.contains(centroid) || b.straddles(corners));
        let in_hole = holes
            .iter()
            .any(|h| h.contains(centroid) || h.straddles(corners));
        !outside && !in_hole
    });
    tris
}

/// Point-in-ring and overlap tests for one ring, with the edges bucketed in horizontal bands so
/// a 100k-point survey with a long boundary does not test every edge for every triangle.
pub(crate) struct RingTest<'a> {
    ring: &'a ClipRing,
    bbox: Bbox,
    band_h: f64,
    bands: Vec<Vec<u32>>,
}

impl<'a> RingTest<'a> {
    pub(crate) fn new(ring: &'a ClipRing) -> RingTest<'a> {
        let mut bbox = Bbox::default();
        for p in &ring.vertices {
            bbox.add(*p);
        }
        let n_edges = ring.vertices.len();
        let n_bands = (n_edges / 4).clamp(1, 1024);
        let band_h = (bbox.height() / n_bands as f64).max(1e-9);
        let mut bands = vec![Vec::new(); n_bands];
        for i in 0..n_edges {
            let (a, b) = ring.edge(i);
            let lo = ((a.y.min(b.y) - bbox.ymin) / band_h).floor().max(0.0) as usize;
            let hi = ((a.y.max(b.y) - bbox.ymin) / band_h).floor().max(0.0) as usize;
            for band in bands.iter_mut().take(hi.min(n_bands - 1) + 1).skip(lo) {
                band.push(i as u32);
            }
        }
        RingTest {
            ring,
            bbox,
            band_h,
            bands,
        }
    }

    /// Even-odd rule.
    pub(crate) fn contains(&self, p: P2) -> bool {
        if !self.bbox.contains(p) {
            return false;
        }
        let band =
            (((p.y - self.bbox.ymin) / self.band_h).floor() as usize).min(self.bands.len() - 1);
        let mut inside = false;
        for &i in &self.bands[band] {
            let (a, b) = self.ring.edge(i as usize);
            if (a.y > p.y) != (b.y > p.y) {
                let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
                if p.x < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// Does the triangle reach across the ring? Only possible when the ring is not made of
    /// constraint edges (some vertex is not a TIN vertex).
    fn straddles(&self, tri: [P2; 3]) -> bool {
        if self.ring.on_tin {
            return false;
        }
        let mut tb = Bbox::default();
        for p in tri {
            tb.add(p);
        }
        if tb.xmax < self.bbox.xmin
            || tb.xmin > self.bbox.xmax
            || tb.ymax < self.bbox.ymin
            || tb.ymin > self.bbox.ymax
        {
            return false;
        }
        let vertex_inside = self
            .ring
            .vertices
            .iter()
            .any(|&q| strictly_inside_triangle(q, tri));
        vertex_inside
            || (0..self.ring.vertices.len()).any(|i| {
                let (a, b) = self.ring.edge(i);
                (0..3).any(|k| segments_cross(a, b, tri[k], tri[(k + 1) % 3]))
            })
    }
}

impl ClipRing {
    fn edge(&self, i: usize) -> (P2, P2) {
        let n = self.vertices.len();
        (self.vertices[i], self.vertices[(i + 1) % n])
    }
}

fn orient(a: P2, b: P2, c: P2) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Proper crossing: the segments cut each other at a point interior to both.
pub(crate) fn segments_cross(a: P2, b: P2, c: P2, d: P2) -> bool {
    let d1 = orient(c, d, a);
    let d2 = orient(c, d, b);
    let d3 = orient(a, b, c);
    let d4 = orient(a, b, d);
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

fn strictly_inside_triangle(p: P2, t: [P2; 3]) -> bool {
    let s = [
        orient(t[0], t[1], p),
        orient(t[1], t[2], p),
        orient(t[2], t[0], p),
    ];
    s.iter().all(|v| *v > 0.0) || s.iter().all(|v| *v < 0.0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contour {
    pub z: f64,
    pub segments: Vec<[P2; 2]>,
}

pub(crate) fn tri_area(points: &[SurfacePoint], tri: [u32; 3]) -> f64 {
    let a = points[tri[0] as usize];
    let b = points[tri[1] as usize];
    let c = points[tri[2] as usize];
    ((b.e - a.e) * (c.n - a.n) - (c.e - a.e) * (b.n - a.n)).abs() * 0.5
}

pub(crate) fn barycentric(p: P2, a: P2, b: P2, c: P2) -> Option<(f64, f64, f64)> {
    let den = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
    if den.abs() < 1e-12 {
        return None;
    }
    let w0 = ((b.y - c.y) * (p.x - c.x) + (c.x - b.x) * (p.y - c.y)) / den;
    let w1 = ((c.y - a.y) * (p.x - c.x) + (a.x - c.x) * (p.y - c.y)) / den;
    let w2 = 1.0 - w0 - w1;
    Some((w0, w1, w2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane() -> Terrain {
        // Plano inclinado z = 100 + x/10 en una rejilla 3×3.
        let mut pts = Vec::new();
        for j in 0..3 {
            for i in 0..3 {
                let x = i as f64 * 10.0;
                let y = j as f64 * 10.0;
                pts.push(SurfacePoint::new(x, y, 100.0 + x / 10.0));
            }
        }
        Terrain::build("plano", pts)
    }

    #[test]
    fn interpola_un_plano_exacto() {
        let t = plane();
        let z = t.z_at(P2::new(5.0, 4.0)).unwrap();
        assert!((z - 100.5).abs() < 1e-9, "z = {z}");
    }

    #[test]
    fn fuera_del_tin_devuelve_none() {
        let t = plane();
        assert!(t.z_at(P2::new(-5.0, 5.0)).is_none());
        assert!(t.z_at(P2::new(500.0, 5.0)).is_none());
    }

    #[test]
    fn pendiente_de_un_plano() {
        let t = plane();
        let (s, _) = t.slope_at(P2::new(5.0, 5.0), 1.0).unwrap();
        assert!((s - 0.1).abs() < 1e-6, "s = {s}");
    }

    #[test]
    fn genera_curvas() {
        let t = plane();
        let c = t.contours(1.0, 40);
        assert!(!c.is_empty());
        assert!(c.iter().all(|l| !l.segments.is_empty()));
    }

    /// A ravine: banks every 12 m at ±6 m, thalweg 3 m deeper but only every 24 m. Without the
    /// thalweg as a constraint, Delaunay joins bank to bank over it and fills the ravine.
    fn ravine() -> (TinInput, Vec<(P2, P2)>) {
        let mut points = Vec::new();
        for k in 0..=4 {
            let n = k as f64 * 24.0;
            points.push(SurfacePoint::new(50.0, n, 97.0));
        }
        for k in 0..=8 {
            let n = k as f64 * 12.0;
            points.push(SurfacePoint::new(44.0, n, 100.0));
            points.push(SurfacePoint::new(56.0, n, 100.0));
        }
        for n in [0.0, 48.0, 96.0] {
            points.push(SurfacePoint::new(20.0, n, 101.0));
            points.push(SurfacePoint::new(80.0, n, 101.0));
        }
        let constraints: Vec<[u32; 2]> = (0..4).map(|k| [k, k + 1]).collect();
        let thalweg = constraints
            .iter()
            .map(|[a, b]| (points[*a as usize].p2(), points[*b as usize].p2()))
            .collect();
        let input = TinInput {
            points,
            constraints,
            ..Default::default()
        };
        (input, thalweg)
    }

    fn crossings(t: &Terrain, lines: &[(P2, P2)]) -> usize {
        t.tris
            .iter()
            .flat_map(|tri| (0..3).map(move |k| (tri[k], tri[(k + 1) % 3])))
            .filter(|(a, b)| {
                let (pa, pb) = (t.points[*a as usize].p2(), t.points[*b as usize].p2());
                lines.iter().any(|(c, d)| segments_cross(pa, pb, *c, *d))
            })
            .count()
    }

    #[test]
    fn no_triangle_crosses_the_ravine_breakline() {
        let (input, thalweg) = ravine();
        let unconstrained = Terrain::build("sin", input.points.clone());
        assert!(
            crossings(&unconstrained, &thalweg) > 0,
            "the fixture must be one that plain Delaunay gets wrong"
        );
        let t = Terrain::triangulate("quebrada", VerticalDatum::Egm2008, input).unwrap();
        assert_eq!(crossings(&t, &thalweg), 0);
        // Midway between two thalweg shots the height is the thalweg's, not the banks'.
        let z = t.z_at(P2::new(50.0, 12.0)).unwrap();
        assert!((z - 97.0).abs() < 1e-9, "z = {z}");
    }

    #[test]
    fn the_display_copy_keeps_the_ravine() {
        let (input, thalweg) = ravine();
        let t = Terrain::triangulate("quebrada", VerticalDatum::Egm2008, input).unwrap();
        let thin = t.thinned(30.0);
        assert!(thin.points.len() < t.points.len(), "it does thin");
        assert_eq!(crossings(&thin, &thalweg), 0);
    }

    /// F21-04: the display copy keeps the summit and the sink, not the first point of each cell.
    #[test]
    fn the_display_copy_never_loses_the_summit_or_the_sink() {
        let mut pts = Vec::new();
        for j in 0..=60 {
            for i in 0..=60 {
                let (x, y) = (f64::from(i), f64::from(j));
                let z = match (i, j) {
                    (17, 17) => 140.0,
                    (44, 41) => 60.0,
                    _ => 100.0 + 0.01 * x,
                };
                pts.push(SurfacePoint::new(x, y, z));
            }
        }
        let t = Terrain::build("cima", pts);
        let thin = t.thinned(30.0);
        assert!(thin.points.len() * 20 < t.points.len(), "it does thin");
        assert_eq!(thin.z_range(), (60.0, 140.0));
        assert!(thin.points.contains(&SurfacePoint::new(17.0, 17.0, 140.0)));
    }

    #[test]
    fn crossing_constraints_are_reported_not_triangulated() {
        let points = vec![
            SurfacePoint::new(0.0, 0.0, 1.0),
            SurfacePoint::new(10.0, 10.0, 1.0),
            SurfacePoint::new(0.0, 10.0, 1.0),
            SurfacePoint::new(10.0, 0.0, 1.0),
        ];
        let input = TinInput {
            points,
            constraints: vec![[0, 1], [2, 3]],
            ..Default::default()
        };
        let err = Terrain::triangulate("x", VerticalDatum::Undeclared, input).unwrap_err();
        assert_eq!(err.edges.len(), 1);
    }

    /// An L-shaped boundary over a full square of points: the missing quadrant has no triangle.
    fn square_grid() -> Vec<SurfacePoint> {
        let mut pts = Vec::new();
        for j in 0..=10 {
            for i in 0..=10 {
                let (x, y) = (i as f64 * 10.0, j as f64 * 10.0);
                pts.push(SurfacePoint::new(x, y, 100.0 + x / 10.0));
            }
        }
        pts
    }

    fn grid_index(i: u32, j: u32) -> u32 {
        j * 11 + i
    }

    #[test]
    fn boundary_concavities_get_no_triangles() {
        let points = square_grid();
        let ring_idx = [
            grid_index(0, 0),
            grid_index(10, 0),
            grid_index(10, 5),
            grid_index(5, 5),
            grid_index(5, 10),
            grid_index(0, 10),
        ];
        let corners: Vec<u32> = ring_idx.to_vec();
        // Every grid point along the ring is a vertex on it: the constraint edges pass through them.
        let constraints = (0..corners.len())
            .map(|k| [corners[k], corners[(k + 1) % corners.len()]])
            .collect();
        let boundary = ClipRing {
            vertices: corners.iter().map(|&i| points[i as usize].p2()).collect(),
            on_tin: true,
        };
        let notch = P2::new(80.0, 80.0);
        let hull = Terrain::build("casco", points.clone());
        assert!(hull.z_at(notch).is_some(), "the hull covers the notch");
        let input = TinInput {
            points,
            constraints,
            boundary: Some(boundary),
            holes: Vec::new(),
        };
        let t = Terrain::triangulate("ele", VerticalDatum::Undeclared, input).unwrap();
        assert!(t.z_at(notch).is_none());
        assert!(t.z_at(P2::new(52.0, 80.0)).is_none());
        assert!((t.z_at(P2::new(25.0, 80.0)).unwrap() - 102.5).abs() < 1e-9);
        let in_notch = t.tris.iter().any(|tri| {
            let c = tri
                .iter()
                .map(|&i| t.points[i as usize].p2())
                .fold(P2::new(0.0, 0.0), |s, p| {
                    P2::new(s.x + p.x / 3.0, s.y + p.y / 3.0)
                });
            c.x > 50.0 && c.y > 50.0
        });
        assert!(!in_notch);
        // Three quarters of the 200 grid triangles stay.
        assert_eq!(t.tris.len(), 150);
    }

    #[test]
    fn a_hole_whose_corners_are_not_tin_vertices_still_has_no_height_inside() {
        let hole = ClipRing {
            vertices: vec![
                P2::new(32.0, 32.0),
                P2::new(58.0, 32.0),
                P2::new(58.0, 58.0),
                P2::new(32.0, 58.0),
            ],
            on_tin: false,
        };
        let input = TinInput {
            points: square_grid(),
            holes: vec![hole],
            ..Default::default()
        };
        let t = Terrain::triangulate("hueco", VerticalDatum::Undeclared, input).unwrap();
        for p in [
            P2::new(33.0, 33.0),
            P2::new(45.0, 45.0),
            P2::new(57.5, 40.0),
        ] {
            assert!(t.z_at(p).is_none(), "{p:?} is inside the hole");
        }
        assert!(t.z_at(P2::new(15.0, 15.0)).is_some());
    }

    #[test]
    fn vertical_datum_keys_round_trip() {
        for d in [
            VerticalDatum::Egm2008,
            VerticalDatum::Egm96,
            VerticalDatum::Ellipsoidal,
            VerticalDatum::Undeclared,
        ] {
            let json = serde_json::to_string(&d).unwrap();
            assert_eq!(json, format!("\"{}\"", d.key()));
            assert_eq!(serde_json::from_str::<VerticalDatum>(&json).unwrap(), d);
        }
    }

    /// The index `z_at` used up to F21-00: a fixed 48 × 48 grid of cells keyed by absolute
    /// coordinates, every triangle in each cell its bounding box touches, in ascending order.
    struct LegacyIndex {
        cell: f64,
        cells: std::collections::HashMap<(i32, i32), Vec<u32>>,
    }

    impl LegacyIndex {
        fn build(t: &Terrain) -> LegacyIndex {
            let cell = ((t.bbox.width().max(t.bbox.height())) / 48.0).max(1.0);
            let mut cells: std::collections::HashMap<(i32, i32), Vec<u32>> = Default::default();
            for (k, tri) in t.tris.iter().enumerate() {
                let mut bb = Bbox::default();
                for &i in tri {
                    bb.add(t.points[i as usize].p2());
                }
                for cx in (bb.xmin / cell).floor() as i32..=(bb.xmax / cell).floor() as i32 {
                    for cy in (bb.ymin / cell).floor() as i32..=(bb.ymax / cell).floor() as i32 {
                        cells.entry((cx, cy)).or_default().push(k as u32);
                    }
                }
            }
            LegacyIndex { cell, cells }
        }

        fn z_at(&self, t: &Terrain, p: P2) -> Option<f64> {
            if !t.bbox.contains(p) {
                return None;
            }
            let key = (
                (p.x / self.cell).floor() as i32,
                (p.y / self.cell).floor() as i32,
            );
            let mut best: Option<(f64, f64)> = None;
            for &k in self.cells.get(&key).map_or(&[][..], |v| v.as_slice()) {
                let [a, b, c] = t.tris[k as usize].map(|i| t.points[i as usize]);
                if let Some((w0, w1, w2)) = barycentric(p, a.p2(), b.p2(), c.p2())
                    && w0 >= -1e-9
                    && w1 >= -1e-9
                    && w2 >= -1e-9
                {
                    let depth = w0.min(w1).min(w2);
                    if best.is_none_or(|(bd, _)| depth > bd) {
                        best = Some((depth, w0 * a.z + w1 * b.z + w2 * c.z));
                    }
                }
            }
            best.map(|(_, z)| z)
        }
    }

    fn bench_terrain(points: usize) -> Terrain {
        let input =
            crate::demo_terrain::bench_survey(points, crate::demo_terrain::BENCH_SEED).tin_input();
        Terrain::triangulate("banco", VerticalDatum::Egm2008, input).unwrap()
    }

    /// Deterministic plan positions over `bbox` and a margin around it.
    fn random_points(bbox: Bbox, count: usize, seed: u64) -> Vec<P2> {
        let mut state = seed;
        let mut unit = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let (mx, my) = (bbox.width() * 0.05 + 1.0, bbox.height() * 0.05 + 1.0);
        (0..count)
            .map(|_| {
                P2::new(
                    bbox.xmin - mx + unit() * (bbox.width() + 2.0 * mx),
                    bbox.ymin - my + unit() * (bbox.height() + 2.0 * my),
                )
            })
            .collect()
    }

    /// Random points, every vertex and every edge midpoint (where triangles tie).
    fn probes(t: &Terrain, seed: u64) -> Vec<P2> {
        let mut out = random_points(t.bbox, 20_000, seed);
        out.extend(t.points.iter().map(|q| q.p2()));
        out.extend(t.tris.iter().flat_map(|tri| {
            (0..3).map(move |k| {
                let (a, b) = (
                    t.points[tri[k] as usize],
                    t.points[tri[(k + 1) % 3] as usize],
                );
                P2::new((a.e + b.e) / 2.0, (a.n + b.n) / 2.0)
            })
        }));
        out
    }

    /// F21-06: the adaptive grid gives exactly the heights the fixed grid gave, bit for bit,
    /// including on vertices and shared edges where the tie-break decides.
    #[test]
    fn z_at_answers_exactly_what_the_fixed_grid_answered() {
        let (ravine, _) = ravine();
        let fixtures = [
            plane(),
            Terrain::triangulate("quebrada", VerticalDatum::Egm2008, ravine).unwrap(),
            Terrain::build("rejilla", square_grid()),
            bench_terrain(30_000),
        ];
        for (seed, t) in fixtures.iter().enumerate() {
            let legacy = LegacyIndex::build(t);
            for p in probes(t, seed as u64 + 7) {
                assert_eq!(
                    t.z_at(p).map(f64::to_bits),
                    legacy.z_at(t, p).map(f64::to_bits),
                    "{} at {p:?}",
                    t.name
                );
            }
        }
    }

    /// The grid grows with the TIN: a query tests a handful of triangles at any size (the 48 × 48
    /// grid tested ~870 at 1 M points and ~17 000 at 20 M).
    #[test]
    fn a_height_query_tests_a_handful_of_triangles_whatever_the_size() {
        for points in [60_000, 240_000] {
            let t = bench_terrain(points);
            let queries = random_points(t.bbox, 5_000, 3);
            let tested: usize = queries
                .iter()
                .map(|p| t.height_index().candidates(*p).len())
                .sum();
            let mean = tested as f64 / queries.len() as f64;
            assert!(
                mean < 12.0,
                "{points} points: {mean:.1} triangles per query"
            );
        }
    }

    /// A strip a few centimetres wide does not make a grid of millions of cells.
    #[test]
    fn a_thin_strip_keeps_a_small_grid() {
        let pts = (0..200)
            .flat_map(|i| {
                let x = i as f64 * 500.0;
                [
                    SurfacePoint::new(x, 0.0, 1.0),
                    SurfacePoint::new(x + 250.0, 0.05, 1.0),
                ]
            })
            .collect();
        let t = Terrain::build("tira", pts);
        let grid = t.height_index();
        assert!(grid.nx * grid.ny <= GRID_SIDE_MAX as usize + 1);
        assert!(t.z_at(P2::new(1000.0, 0.01)).is_some());
    }

    /// F21-11: a terrain read from disk builds its `z_at` index on the first query or ahead of it
    /// (the app, on a thread), with the same heights bit for bit; clones share it and the shading.
    #[test]
    fn the_height_index_is_built_once_and_shared_by_clones() {
        let mut t = bench_terrain(20_000);
        let probes = random_points(t.bbox, 500, 7);
        let heights = |t: &Terrain| -> Vec<Option<u64>> {
            probes
                .iter()
                .map(|p| t.z_at(*p).map(f64::to_bits))
                .collect()
        };
        let before = heights(&t);
        t.reindexar();
        assert!(t.index.0.get().is_none(), "not built while opening");
        let copy = t.clone();
        copy.prepare_height_index();
        assert!(t.index.0.get().is_some(), "the clone built it for both");
        assert_eq!(heights(&t), before);
        assert!(std::ptr::eq(copy.shading(), t.shading()));
    }
}
