//! The footprints of the works the terrain's window opens over (F21-09): what is drawn for each
//! structure and the trench of each pipe, from the project and the painter's layers. The window
//! itself, which only needs these rectangles, is [`crate::works_window`] (F15-15b).

use std::collections::HashMap;

use crate::model::{ElementId, Link, Node, Project};
use crate::view::Layers;
use crate::works_window::{DEFAULT_MARGIN_M, Footprint, MAX_MARGIN_M, PieceExtent, WorksVisible};

/// The footprints of the works `scope` leaves visible, each grown by `margin_m`. `extents` gives
/// the baked pieces; a node without one takes its parametric piece.
pub fn footprints(
    p: &Project,
    layers: Layers,
    scope: WorksVisible,
    selected: Option<&str>,
    margin_m: f64,
    extents: &HashMap<ElementId, PieceExtent>,
) -> Vec<Footprint> {
    let margin = if margin_m.is_finite() {
        margin_m.clamp(0.0, MAX_MARGIN_M)
    } else {
        DEFAULT_MARGIN_M
    };
    let (nodes, links) = works_in_scope(p, layers, scope, selected);
    let mut out: Vec<Footprint> = nodes
        .into_iter()
        .filter_map(|n| node_footprint(p, n, extents.get(&n.id), margin))
        .collect();
    for l in links {
        out.extend(trench(p, l, margin));
    }
    out
}

fn works_in_scope<'a>(
    p: &'a Project,
    layers: Layers,
    scope: WorksVisible,
    selected: Option<&str>,
) -> (Vec<&'a Node>, Vec<&'a Link>) {
    let node_shown = |n: &Node| {
        !n.deleted
            && layers.nodos
            && crate::scene3d::family_visible(&n.family, layers)
            && layers.filter.admits_node(n)
    };
    let link_shown =
        |l: &Link| !l.deleted && link_layer_on(l, layers) && layers.filter.admits_link(l);
    match scope {
        WorksVisible::None => (Vec::new(), Vec::new()),
        WorksVisible::All => (
            p.nodes.iter().filter(|n| node_shown(n)).collect(),
            p.links.iter().filter(|l| link_shown(l)).collect(),
        ),
        WorksVisible::AroundSelection => {
            let Some(code) = selected else {
                return (Vec::new(), Vec::new());
            };
            if let Some(n) = p.node_by_code(code) {
                let links = p
                    .links
                    .iter()
                    .filter(|l| link_shown(l) && (l.from == n.id || l.to == n.id))
                    .collect();
                let nodes = node_shown(n).then_some(n).into_iter().collect();
                (nodes, links)
            } else if let Some(l) = p.link_by_code(code) {
                let ends = p
                    .nodes
                    .iter()
                    .filter(|n| node_shown(n) && (n.id == l.from || n.id == l.to))
                    .collect();
                (ends, link_shown(l).then_some(l).into_iter().collect())
            } else {
                (Vec::new(), Vec::new())
            }
        }
    }
}

/// The painter's layer rule for pipes: water under «agua», the rest under «alcantarillado».
fn link_layer_on(l: &Link, layers: Layers) -> bool {
    if l.family.starts_with("agua") {
        layers.agua
    } else {
        layers.alcantarillado
    }
}

fn node_footprint(
    p: &Project,
    n: &Node,
    baked: Option<&PieceExtent>,
    margin: f64,
) -> Option<Footprint> {
    let extent = baked.copied().or_else(|| parametric_extent(p, n))?;
    let mid = [
        (extent.lo[0] + extent.hi[0]) * 0.5,
        (extent.lo[1] + extent.hi[1]) * 0.5,
    ];
    let (sin, cos) = extent.rotation_deg.to_radians().sin_cos();
    Some(Footprint {
        centre: [
            n.pos.x - p.origin.x + mid[0] * cos - mid[1] * sin,
            n.pos.y - p.origin.y + mid[0] * sin + mid[1] * cos,
        ],
        axis: [cos, sin],
        half_length: (extent.hi[0] - extent.lo[0]) * 0.5 + margin,
        half_width: (extent.hi[1] - extent.lo[1]) * 0.5 + margin,
    })
}

pub(crate) fn parametric_extent(p: &Project, n: &Node) -> Option<PieceExtent> {
    let (lo, hi) = crate::view::pieza_con_detalle(p, n, 1).bbox();
    (lo[0] <= hi[0] && lo[1] <= hi[1]).then(|| PieceExtent {
        lo: [f64::from(lo[0]), f64::from(lo[1])],
        hi: [f64::from(hi[0]), f64::from(hi[1])],
        rotation_deg: 0.0,
    })
}

/// The trench of a pipe: one rectangle per segment of its path, as wide as the pipe's outside
/// diameter (none when the source did not give the DN) plus the margin on each side.
fn trench(p: &Project, l: &Link, margin: f64) -> Vec<Footprint> {
    let half_pipe = if l.drawn_as_line() {
        0.0
    } else {
        l.diametro_exterior_m() * 0.5
    };
    let half_width = half_pipe + margin;
    l.path
        .windows(2)
        .filter_map(|w| {
            let a = [w[0].x - p.origin.x, w[0].y - p.origin.y];
            let b = [w[1].x - p.origin.x, w[1].y - p.origin.y];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy);
            (length > 1e-9).then(|| Footprint {
                centre: [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
                axis: [dx / length, dy / length],
                half_length: length * 0.5 + margin,
                half_width,
            })
        })
        .collect()
}
