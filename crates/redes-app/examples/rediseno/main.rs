//! Design spike: the main screen of Redes redrawn with rune-kit, rune-light and Rune's own
//! effects (backdrop blur, gradients, shadows), over the real chain demo
//! (`redes_core::demo_cadena`). It does not replace the app's screen and changes nothing in it.
//!
//! ```sh
//! cargo run -p redes-app --release --example rediseno -- --snap out/rediseno/principal.png --size 1280x800 --scale 2
//! cargo run -p redes-app --release --example rediseno -- --snap out/rediseno/hallazgo.png --size 1280x800 --scale 2 --scene hallazgo
//! cargo run -p redes-app --release --example rediseno -- --snap out/rediseno/claro.png --size 1280x800 --scale 2 --theme light
//! ```
//!
//! Every number on screen comes from the project: the painter scene of `redes_core::view`, the
//! profile of `redes_core::perfil`, the findings of `redes_core::validar`. Nothing is computed
//! here; a missing value is shown as `—`.

mod lighting;
mod look;
mod panels;
mod profile;

use std::collections::HashMap;

use redes_core::api::escena::{Camera, Layers, Opciones, Scene};
use redes_core::api::familias::{Category, family};
use redes_core::api::perfil::Perfil;
use redes_core::api::terreno::Terrain;
use redes_core::api::validar::{Hallazgo, Severidad};
use redes_core::api::{self, EstadoObjeto, Project};
use rune::{AppSpec, Tx};
use rune_kit::TreeModel;

/// The object the screen opens on: a sewer inspection manhole of the chain demo.
const START_OBJECT: &str = "PZ-302";

/// Fixed layout, in points, so the painter can project before the first layout pass.
pub const SIDEBAR_W: f32 = 296.0;
pub const FRAME_INSET: f32 = 8.0;
pub const PANEL_HEADER_H: f32 = 52.0;
pub const PROFILE_H: f32 = 214.0;
pub const WINDOW: (f32, f32) = (1280.0, 800.0);

/// Which networks the registry puts a family in (its category), as the tree and the layers group
/// them. `comun.*` families serve both networks, so they keep their own group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Network {
    Sewer,
    Water,
    Shared,
}

impl Network {
    fn of(family_key: &str) -> Network {
        match family(family_key).map(|f| f.category) {
            Some(Category::Agua) => Network::Water,
            Some(Category::Saneamiento) => Network::Sewer,
            _ => Network::Shared,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Network::Sewer => "Alcantarillado",
            Network::Water => "Agua potable",
            Network::Shared => "Estructuras comunes",
        }
    }
}

/// One row of the network tree: a group (network or family) or an object with its review state.
#[derive(Clone, Debug)]
pub struct TreeEntry {
    pub label: String,
    pub object: Option<ObjectRow>,
    /// Objects under a group.
    pub count: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct ObjectRow {
    pub state: EstadoObjeto,
    pub network: Network,
    pub is_link: bool,
    /// A validation finding names this object (finding scene).
    pub flagged: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewKey {
    Plan,
    Iso,
    Profile,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InspectMode {
    Focus,
    Cut,
    XRay,
    Explode,
}

pub struct Screen {
    pub project: Project,
    display_terrain: Option<Terrain>,
    pub camera: Camera,
    pub scene: Scene,
    pub selected: String,
    pub view_key: ViewKey,
    pub mode: Option<InspectMode>,
    pub network: TreeModel<TreeEntry>,
    pub counts: HashMap<Network, usize>,
    pub profile: Option<Perfil>,
    /// The finding the finding scene puts on screen, as `redes_core::validar` reported it.
    pub finding: Option<Hallazgo>,
    pub finding_totals: (usize, usize),
    pub canvas: [f32; 2],
    revealed: bool,
}

fn label_of(e: &TreeEntry) -> &str {
    &e.label
}

impl Screen {
    fn new() -> Screen {
        let project = redes_core::api::demos::cadena().unwrap();
        let display_terrain = project.terrain.as_ref().map(|t| {
            let diag = (t.bbox.width().powi(2) + t.bbox.height().powi(2)).sqrt();
            t.thinned((diag / 46.0).max(2.0))
        });
        let counts = network_counts(&project);
        let canvas = [
            WINDOW.0 - SIDEBAR_W - FRAME_INSET,
            WINDOW.1 - 2.0 * FRAME_INSET - PANEL_HEADER_H - PROFILE_H,
        ];
        let mut s = Screen {
            network: TreeModel::new(),
            counts,
            profile: None,
            finding: None,
            finding_totals: (0, 0),
            project,
            display_terrain,
            camera: Camera::default(),
            scene: Scene::default(),
            selected: START_OBJECT.into(),
            view_key: ViewKey::Iso,
            mode: None,
            canvas,
            revealed: false,
        };
        s.profile = profile_through(&s.project, START_OBJECT);
        s.network = network_tree(&s.project, None);
        s.select(START_OBJECT);
        s
    }

    fn select(&mut self, code: &str) {
        self.selected = code.into();
        let id = tree_id(&self.project, code);
        if let Some(id) = id {
            self.network.expand_to(&id);
            self.network.select(&id);
        }
        self.frame_selection();
    }

    /// The camera the app's «Isométrica» key sets, framed on the selection and shifted left so
    /// the floating inspector does not cover it.
    fn frame_selection(&mut self) {
        let Some(at) = self.selection_point() else {
            return;
        };
        let cam = &mut self.camera;
        cam.viewport = self.canvas;
        cam.z_scale = 2.0;
        cam.target = at;
        cam.distance = 72.0;
        cam.azimuth = -58.0;
        cam.elevation = 32.0;
        cam.pan(-150.0, -10.0);
        self.rebuild();
    }

    /// The selection in local coordinates (origin subtracted): a node's rim, a link's midpoint.
    pub fn selection_point(&self) -> Option<[f64; 3]> {
        let p = &self.project;
        let o = p.origin;
        if let Some(n) = p.node_by_code(&self.selected) {
            return Some([n.pos.x - o.x, n.pos.y - o.y, n.z_rim]);
        }
        let l = p.link_by_code(&self.selected)?;
        let mid = l.path.get(l.path.len() / 2)?;
        let prev = l.path.get(l.path.len().saturating_sub(1) / 2)?;
        Some([
            (mid.x + prev.x) * 0.5 - o.x,
            (mid.y + prev.y) * 0.5 - o.y,
            (mid.z + prev.z) * 0.5,
        ])
    }

    /// Where the selection lands on the canvas, with the painter's vertical exaggeration.
    pub fn selection_on_canvas(&self) -> Option<[f32; 2]> {
        let [x, y, z] = self.selection_point()?;
        let zr = self.camera.target[2];
        let z = (z - zr) * self.camera.z_scale + zr;
        self.camera.project([x, y, z])
    }

    fn rebuild(&mut self) {
        self.camera.viewport = self.canvas;
        self.scene = api::escena::build_opts(
            &self.project,
            self.project
                .terrain
                .as_ref()
                .or(self.display_terrain.as_ref()),
            &self.camera,
            Layers::default(),
            Some(&self.selected),
            &Opciones::default(),
        );
    }

    pub fn set_canvas(&mut self, size: [f32; 2]) {
        let changed =
            (self.canvas[0] - size[0]).abs() > 0.5 || (self.canvas[1] - size[1]).abs() > 0.5;
        if changed && size[0] > 20.0 && size[1] > 20.0 {
            self.canvas = size;
            self.frame_selection();
        }
    }
}

/// The finding scene: validation run with the reference thresholds, and the first finding on
/// the collector through the start manhole put on screen.
fn finding_scene(s: &mut Screen) {
    let rules = s.project.reglas_validacion.clone().unwrap_or_default();
    let report = api::validar::validar(&s.project, &rules, None);
    s.finding_totals = (report.incumplen(), report.no_evaluables());
    let collector: Vec<String> = s
        .profile
        .as_ref()
        .map(|pf| pf.tramos.iter().map(|t| t.codigo.clone()).collect())
        .unwrap_or_default();
    let on_collector = |h: &&Hallazgo| {
        h.severidad != Severidad::NoEvaluable && h.objetos.iter().any(|o| collector.contains(o))
    };
    let finding = report
        .hallazgos
        .iter()
        .find(on_collector)
        .or_else(|| {
            report
                .hallazgos
                .iter()
                .find(|h| h.severidad != Severidad::NoEvaluable)
        })
        .cloned();
    let Some(finding) = finding else {
        return;
    };
    let flagged: Vec<String> = report
        .hallazgos
        .iter()
        .filter(|h| h.severidad != Severidad::NoEvaluable)
        .flat_map(|h| h.objetos.iter().cloned())
        .collect();
    s.network = network_tree(&s.project, Some(&flagged));
    if let Some(code) = finding.objetos.first().cloned() {
        s.finding = Some(finding);
        s.select(&code);
    }
    s.revealed = false;
}

/// Scrolls the tree to the selected row once, after the first layout.
fn poll(s: &mut Screen, _t: f64, tx: &mut Tx) -> bool {
    if s.revealed {
        return false;
    }
    s.revealed = true;
    if let Some(id) = tree_id(&s.project, &s.selected) {
        s.network.reveal(&id, tx);
    }
    true
}

fn network_counts(p: &Project) -> HashMap<Network, usize> {
    let mut counts = HashMap::new();
    let families = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.family.as_str())
        .chain(
            p.links
                .iter()
                .filter(|l| !l.deleted)
                .map(|l| l.family.as_str()),
        );
    for f in families {
        *counts.entry(Network::of(f)).or_insert(0) += 1;
    }
    counts
}

fn family_label(key: &str) -> &'static str {
    family(key).map(|f| f.label).unwrap_or("Otro")
}

pub fn tree_id(p: &Project, code: &str) -> Option<String> {
    let fam = p
        .node_by_code(code)
        .map(|n| n.family.clone())
        .or_else(|| p.link_by_code(code).map(|l| l.family.clone()))?;
    let net = Network::of(&fam);
    Some(format!("{}/{}/{}", net.label(), family_label(&fam), code))
}

/// The network as a tree: network › family › object, sewer first because the review starts there.
fn network_tree(p: &Project, flagged: Option<&[String]>) -> TreeModel<TreeEntry> {
    let mut objects: Vec<(Network, &'static str, String, ObjectRow)> = Vec::new();
    let is_flagged = |code: &str| flagged.is_some_and(|f| f.iter().any(|c| c == code));
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let network = Network::of(&n.family);
        objects.push((
            network,
            family_label(&n.family),
            n.code.clone(),
            ObjectRow {
                state: n.estado,
                network,
                is_link: false,
                flagged: is_flagged(&n.code),
            },
        ));
    }
    for l in p.links.iter().filter(|l| !l.deleted) {
        let network = Network::of(&l.family);
        objects.push((
            network,
            family_label(&l.family),
            l.code.clone(),
            ObjectRow {
                state: l.estado,
                network,
                is_link: true,
                flagged: is_flagged(&l.code),
            },
        ));
    }
    let order = |n: Network| match n {
        Network::Sewer => 0,
        Network::Water => 1,
        Network::Shared => 2,
    };
    objects.sort_by(|a, b| {
        order(a.0)
            .cmp(&order(b.0))
            .then(a.1.cmp(b.1))
            .then(rune_kit::natural_cmp(&a.2, &b.2))
    });
    let mut m = TreeModel::new();
    for (network, fam, code, row) in &objects {
        let net_id = network.label().to_string();
        if !m.contains(&net_id) {
            let count = objects.iter().filter(|o| o.0 == *network).count();
            m.insert(None, net_id.clone(), group(network.label(), count));
        }
        let fam_id = format!("{net_id}/{fam}");
        if !m.contains(&fam_id) {
            let count = objects
                .iter()
                .filter(|o| o.0 == *network && o.1 == *fam)
                .count();
            m.insert(Some(&net_id), fam_id.clone(), group(fam, count));
        }
        m.insert(
            Some(&fam_id),
            format!("{fam_id}/{code}"),
            TreeEntry {
                label: code.clone(),
                object: Some(*row),
                count: 0,
            },
        );
    }
    m.collapse_all();
    m
}

fn group(label: &str, count: usize) -> TreeEntry {
    TreeEntry {
        label: label.to_string(),
        object: None,
        count,
    }
}

/// The longitudinal profile of the collector through `code` (a manhole or one of its links),
/// as `redes perfil` draws it.
fn profile_through(p: &Project, code: &str) -> Option<Perfil> {
    let link = match p.node_by_code(code) {
        Some(n) => p
            .links
            .iter()
            .find(|l| !l.deleted && (l.from == n.id || l.to == n.id))?
            .code
            .clone(),
        None => code.to_string(),
    };
    let tramos = api::perfil::colector_de(p, &link).ok()?;
    api::perfil::desde_tramos(p, &tramos, 10.0).ok()
}

const INTER_REGULAR: &[u8] =
    include_bytes!("../../../../vendor/rune/crates/rune/assets/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] =
    include_bytes!("../../../../vendor/rune/crates/rune/assets/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] =
    include_bytes!("../../../../vendor/rune/crates/rune/assets/Inter-SemiBold.ttf");
const PLEX_MONO: &[u8] =
    include_bytes!("../../../../vendor/rune/crates/rune/assets/IBMPlexMono-Regular.ttf");

fn main() {
    let spec = AppSpec {
        scenes: &[
            ("principal", |_s: &mut Screen| {}),
            ("hallazgo", finding_scene),
        ],
        fonts: &[INTER_REGULAR, INTER_MEDIUM, INTER_SEMIBOLD, PLEX_MONO],
        families: ("Inter", "IBM Plex Mono"),
        poll: Some(poll),
        ..AppSpec::new("Redes — rediseño", WINDOW, Screen::new, panels::view)
    };
    rune::App::new(spec)
        .srgb_blend(false)
        .compositor(lighting::Lighting::default())
        .run();
}
