//! «Respaldo visual» (VR-04…VR-07): the fallback pieces of a network that arrives unbaked are
//! drawn better, and nothing a user reads as data moves.
//!
//! The chain is the one `redes proyecto cadena` writes, without baking: `api::demos::cadena()`.
//! The output fingerprints were seeded on `main` before any code of the change (ticket 01); a
//! ticket that must change one (the glTF in 03, 04 and 07; `validar` in 05) updates its line in
//! the snapshot and says so with its CA. The others never move (CA-05, CA-19).

use redes_core::api::cantidades::{ALL_QUANTITIES, a_csv, bill_csv, project_bill, quantity_rows};
use redes_core::api::exportar::{
    DxfExtras, ExportScope, GeojsonExport, OpcionesGltf, dxf_text, exportar_glb, geojson_text,
};
use redes_core::api::{
    Comando, FuentesMemoria, ImportedFile, Project, aplicar_con, demos, perfil, validar,
};
use redes_core::geom::P3;
use redes_core::mallas::CachePiezas;
use redes_core::parts::{Material, ball_joint, tuberia_de_material};

/// How much wider than its pipe a joint ring is (parts::JOINT_OVER_PIPE).
const JOINT_OVER_PIPE: f64 = redes_core::parts::JOINT_OVER_PIPE as f64;
use redes_core::pipe_layout::{ball_joint_vertices, drawn_axis_local};
use redes_core::scene_lod::Focus;
use redes_core::scene3d::{
    DrawPlan, GPU_BUDGET, LOD_BOX, LOD_FULL, LOD_SIMPLE, LitCorner, Lod, LodMemory,
    NEAR_BUILD_TRIANGLES_PER_PLAN, PlanOptions, Scene, SceneDetail, plan_with, px_per_metre,
};
use redes_core::view::{Camera, Layers};

/// The unbaked chain, as `redes proyecto cadena` builds it.
fn unbaked_chain() -> Project {
    demos::cadena().expect("the chain builds")
}

fn fingerprint(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// The profile of the run through `code`, as `redes perfil --colector` reads it (step 10 m).
fn profile_json(p: &Project, code: &str) -> String {
    let run = perfil::collector_through(p, code).expect("a run through the code");
    let profile = perfil::desde_tramos(p, &run, 10.0).expect("the profile");
    serde_json::to_string(&profile).expect("serialises")
}

/// What `redes proyecto info` reads from the project (without the file path).
fn info_text(p: &Project) -> String {
    let live_nodes = p.nodes.iter().filter(|n| !n.deleted).count();
    let live_links = p.links.iter().filter(|l| !l.deleted).count();
    format!(
        "{} {} {} {} {} {live_nodes} {live_links} {:?} {:?} {:?}",
        p.name,
        p.crs,
        p.estado.key(),
        p.revision,
        p.count(),
        p.revision_counts(),
        p.bbox().to_array(),
        p.z_range(),
    )
}

// ---------------------------------------------------------------------------------------------
// VR-04 · the fallback pipe close up on the GPU

const VALVE: &str = "VL-110";
const PIPES: [&str; 2] = ["TB-110", "TB-111"];
/// The cells looked at hold pipe triangles this far from the valve in plan (past its body).
const NEAR_M: (f64, f64) = (1.0, 7.5);
/// A distance at which the cell of VL-110 draws its six-sided pipes: the same rule as every cell
/// (F21-12) puts it there between about 25 and 70 m (the thickest pipe of the chain has an outer
/// radius of 0.195 m). The spec said 200 m, where the rule already draws it coarse.
const MIDDLE_M: f64 = 40.0;
/// The canvas of the app window at 1280 × 800.
const APP_VIEWPORT: [f32; 2] = [742.0, 714.0];

fn gpu_scene(p: &Project) -> Scene {
    let layers = Layers {
        terreno: false,
        ..Layers::default()
    };
    Scene::build(p, layers, &[], &mut CachePiezas::default(), GPU_BUDGET)
}

/// Where `--scene validar --objeto VL-110` looks: the valve on the axis of its pipes.
fn valve_on_axis(p: &Project) -> [f64; 3] {
    let valve = p.node_by_code(VALVE).expect("the valve");
    let at = [valve.pos.x - p.origin.x, valve.pos.y - p.origin.y];
    let pipe = p.link_by_code(PIPES[0]).expect("its pipe");
    let axis = drawn_axis_local(p, pipe, &Default::default());
    let z = axis
        .iter()
        .min_by(|a, b| plan_distance(**a, at).total_cmp(&plan_distance(**b, at)))
        .expect("an axis")[2];
    [at[0], at[1], z]
}

fn plan_distance(q: [f64; 3], at: [f64; 2]) -> f64 {
    (q[0] - at[0]).hypot(q[1] - at[1])
}

fn camera(target: [f64; 3], distance: f64) -> (Camera, [f32; 16]) {
    let cam = Camera {
        viewport: APP_VIEWPORT,
        target,
        distance,
        ..Default::default()
    };
    let vp = cam.matriz(APP_VIEWPORT[0] / APP_VIEWPORT[1], 1.0);
    (cam, vp)
}

fn plan_at(
    scene: &Scene,
    (cam, vp): &(Camera, [f32; 16]),
    detail: SceneDetail,
    focus: Option<[f64; 3]>,
    memory: &mut LodMemory,
) -> DrawPlan {
    let options = PlanOptions {
        detail,
        focus: focus.map(|point| Focus {
            point,
            eye_distance: cam.distance,
        }),
    };
    plan_with(scene, vp, px_per_metre(cam), &options, memory)
}

/// [`plan_at`] again until no cell waits for its near pipes: a plan builds a share of them and
/// draws the others six-sided meanwhile, as the window does frame after frame (and a capture
/// before its only frame).
fn settled_plan(
    scene: &Scene,
    shot: &(Camera, [f32; 16]),
    detail: SceneDetail,
    focus: Option<[f64; 3]>,
    memory: &mut LodMemory,
) -> DrawPlan {
    for _ in 0..=scene.batches.len() {
        let plan = plan_at(scene, shot, detail, focus, memory);
        if plan.near_pending == 0 {
            return plan;
        }
    }
    panic!("the near pipes never finish arriving");
}

/// The level a plan draws a cell at, if it draws it: by the mesh it draws.
fn level_of(scene: &Scene, plan: &DrawPlan, cell: usize) -> Option<Lod> {
    if plan.near_draws.iter().any(|d| d.cell == cell) {
        return Some(LOD_FULL);
    }
    let b = &scene.batches[cell];
    [(LOD_BOX, b.coarse), (LOD_SIMPLE, b.mesh)]
        .into_iter()
        .find(|(_, mesh)| plan.draws.iter().any(|d| d.mesh == *mesh))
        .map(|(level, _)| level)
}

type Key = [i64; 9];

fn key(t: &[[f32; 3]; 3]) -> Key {
    let mut k = [0; 9];
    for (i, v) in t.iter().flatten().enumerate() {
        k[i] = (f64::from(*v) * 1e4).round() as i64;
    }
    k
}

/// The triangles the painter gives the pipes of VL-110 at its full level (`view::dibujar_tramo`
/// with `lod` 2, without the vertical exaggeration), on the same drawn axis, with the ball joints
/// where they turn (VR-05).
fn painter_full_pipes(p: &Project) -> Vec<[[f32; 3]; 3]> {
    painter_full_pipes_of(p, PIPES.map(|code| p.link_by_code(code).expect("the pipe")))
}

fn painter_full_pipes_of<'a>(
    p: &Project,
    links: impl IntoIterator<Item = &'a redes_core::model::Link>,
) -> Vec<[[f32; 3]; 3]> {
    let mut out = Vec::new();
    for l in links {
        let material = l.get("material").and_then(|v| v.as_str()).unwrap_or("");
        let axis = drawn_axis_local(p, l, &Default::default());
        let points: Vec<P3> = axis.iter().map(|q| P3::new(q[0], q[1], q[2])).collect();
        let joints: Vec<usize> = ball_joint_vertices(&points).collect();
        for (i, w) in points.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let d = l.diametro_exterior_m() as f32;
            let grey = Material::new(0.5, 0.5, 0.5);
            let mut mesh = tuberia_de_material(a, b, d, 2, grey, material);
            if joints.contains(&(i + 1)) {
                mesh.extend(ball_joint(b, d, 2, grey));
            }
            out.extend(mesh.tris.iter().map(|t| t.p));
        }
    }
    out
}

/// The cells holding the triangles of the VL-110 pipes close to the valve.
fn valve_cells(p: &Project, scene: &Scene) -> Vec<usize> {
    let painted: std::collections::HashSet<Key> = painter_full_pipes(p).iter().map(key).collect();
    let target = valve_on_axis(p);
    (0..scene.batches.len())
        .filter(|cell| {
            scene.batch_triangles(*cell, LOD_FULL).iter().any(|t| {
                let centre =
                    [0, 1, 2].map(|k| t.iter().map(|v| f64::from(v[k])).sum::<f64>() / 3.0);
                let d = plan_distance(centre, [target[0], target[1]]);
                painted.contains(&key(t)) && (NEAR_M.0..=NEAR_M.1).contains(&d)
            })
        })
        .collect()
}

/// CA-01: at 2.5 m from VL-110 the cells of TB-110 and TB-111 draw their near level, whose pipes
/// are the painter's full ones (twelve sides and a joint at the spacing of their material) and
/// come in the plan; at [`MIDDLE_M`] the same cells draw the six-sided pipes, and in the iso view
/// the three-sided ones.
#[test]
fn ca01_the_cells_of_vl110_draw_the_painters_full_pipe_close_up() {
    let p = unbaked_chain();
    let scene = gpu_scene(&p);
    let cells = valve_cells(&p, &scene);
    assert!(!cells.is_empty(), "no cell holds the near pipes of {VALVE}");

    let painted = painter_full_pipes(&p);
    let near: std::collections::HashSet<Key> = (0..scene.batches.len())
        .flat_map(|cell| scene.batch_triangles(cell, LOD_FULL))
        .map(|t| key(&t))
        .collect();
    let missing = painted.iter().filter(|t| !near.contains(&key(t))).count();
    assert_eq!(
        missing,
        0,
        "{missing} of {} painter triangles",
        painted.len()
    );
    let six_sided: std::collections::HashSet<Key> = (0..scene.batches.len())
        .flat_map(|cell| scene.batch_triangles(cell, LOD_SIMPLE))
        .map(|t| key(&t))
        .collect();
    let joints_and_sides = painted
        .iter()
        .filter(|t| !six_sided.contains(&key(t)))
        .count();
    assert_eq!(
        joints_and_sides,
        painted.len(),
        "the near level is not the six-sided one"
    );

    let target = valve_on_axis(&p);
    let plan_of = |shot: &(Camera, [f32; 16])| {
        let mut memory = LodMemory::default();
        settled_plan(&scene, shot, SceneDetail::REFERENCE, None, &mut memory)
    };
    let levels_at = |shot: &(Camera, [f32; 16])| -> Vec<Option<Lod>> {
        let plan = plan_of(shot);
        cells.iter().map(|c| level_of(&scene, &plan, *c)).collect()
    };
    let all = |level| vec![Some(level); cells.len()];
    assert_eq!(levels_at(&camera(target, 2.5)), all(LOD_FULL), "at 2.5 m");
    let close_up: std::collections::HashSet<Key> = plan_of(&camera(target, 2.5))
        .near_draws
        .iter()
        .flat_map(|d| d.mesh.triangles())
        .map(|t| key(&t))
        .collect();
    let beside_the_valve = |t: &&[[f32; 3]; 3]| {
        let centre = [0, 1, 2].map(|k| t.iter().map(|v| f64::from(v[k])).sum::<f64>() / 3.0);
        (NEAR_M.0..=NEAR_M.1).contains(&plan_distance(centre, [target[0], target[1]]))
    };
    let not_in_the_plan = painted
        .iter()
        .filter(beside_the_valve)
        .filter(|t| !close_up.contains(&key(t)))
        .count();
    assert_eq!(
        not_in_the_plan, 0,
        "the plan at 2.5 m brings the painter's triangles beside the valve"
    );
    assert_eq!(
        levels_at(&camera(target, MIDDLE_M)),
        all(LOD_SIMPLE),
        "at {MIDDLE_M} m"
    );
    assert_eq!(levels_at(&iso_camera(&p)), all(LOD_BOX), "in the iso view");
}

/// The camera of `--scene iso` (`redes-app` `camara_iso`): the network from the south-east, at
/// 1.25 times the plan diagonal of its nodes and link paths.
fn iso_camera(p: &Project) -> (Camera, [f32; 16]) {
    let points = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| [n.pos.x, n.pos.y, n.z_rim])
        .chain(
            p.links
                .iter()
                .filter(|l| !l.deleted)
                .flat_map(|l| l.path.iter().map(|q| [q.x, q.y, q.z])),
        );
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for q in points {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let target = [
        (lo[0] + hi[0]) * 0.5 - p.origin.x,
        (lo[1] + hi[1]) * 0.5 - p.origin.y,
        (lo[2] + hi[2]) * 0.5,
    ];
    let diagonal = (hi[0] - lo[0]).hypot(hi[1] - lo[1]).max(60.0);
    let cam = Camera {
        viewport: APP_VIEWPORT,
        target,
        distance: (diagonal * 1.25).max(120.0),
        azimuth: -55.0,
        elevation: 32.0,
        ..Default::default()
    };
    let vp = cam.matriz(APP_VIEWPORT[0] / APP_VIEWPORT[1], 1.0);
    (cam, vp)
}

/// CA-01: under a lowered triangle budget the near level gives way first far from the pivot. Seen
/// from straight above, with a detail fine enough that every cell in view wants its near level
/// and a budget with room for one near cell over the boxes, the cell at the pivot gets it and the
/// others wait at their box; moving the pivot moves it. The plan stays within the budget and no
/// cell disappears.
#[test]
fn ca01_under_a_lowered_budget_the_near_level_gives_way_far_from_the_pivot() {
    let p = unbaked_chain();
    let full = gpu_scene(&p);
    // Only the cells compete, as in the F21-12 test of models in a row.
    let scene = Scene {
        objects: Vec::new(),
        ..full
    };
    let target = valve_on_axis(&p);
    let cam = Camera {
        viewport: APP_VIEWPORT,
        target,
        distance: 400.0,
        elevation: 89.0,
        ..Default::default()
    };
    let shot = (
        cam.clone(),
        cam.matriz(APP_VIEWPORT[0] / APP_VIEWPORT[1], 1.0),
    );
    let fine = SceneDetail {
        triangle_budget: u64::MAX,
        threshold_scale: 0.01,
    };
    let free = settled_plan(&scene, &shot, fine, None, &mut LodMemory::default());
    let near_cells: Vec<usize> = (0..scene.batches.len())
        .filter(|c| level_of(&scene, &free, *c) == Some(LOD_FULL))
        .filter(|c| scene.batches[*c].near_triangles > scene.batches[*c].coarse.index_count / 3)
        .collect();
    assert!(near_cells.len() >= 2, "{} near cells", near_cells.len());
    let nothing = SceneDetail {
        triangle_budget: 0,
        ..fine
    };
    let boxes = plan_at(&scene, &shot, nothing, None, &mut LodMemory::default());
    let drawn = |plan: &DrawPlan| {
        (0..scene.batches.len())
            .filter(|c| level_of(&scene, plan, *c).is_some())
            .count()
    };
    assert_eq!(
        drawn(&boxes),
        drawn(&free),
        "with no budget every cell is still drawn"
    );
    let centre = |c: usize| {
        let b = scene.batches[c].bounds;
        [0, 1, 2].map(|k| f64::from(b.min[k] + b.max[k]) * 0.5)
    };
    for pivot in [near_cells[0], near_cells[near_cells.len() - 1]] {
        let b = &scene.batches[pivot];
        let budget = boxes.triangles + u64::from(b.near_triangles - b.coarse.index_count / 3);
        let tight = SceneDetail {
            triangle_budget: budget,
            ..fine
        };
        let limited = settled_plan(
            &scene,
            &shot,
            tight,
            Some(centre(pivot)),
            &mut LodMemory::default(),
        );
        assert!(
            limited.triangles <= budget,
            "{} > {budget}",
            limited.triangles
        );
        assert_eq!(drawn(&limited), drawn(&free), "no cell disappears");
        assert_eq!(limited.near_batches, 1, "pivot {pivot}");
        assert_eq!(
            level_of(&scene, &limited, pivot),
            Some(LOD_FULL),
            "the cell at the pivot keeps its near level"
        );
        assert!(limited.lowered_by_budget >= near_cells.len() - 1);
    }
}

/// CA-01: a camera that goes back and forth across the near threshold keeps the level of the
/// valve's cell (hysteresis); a fresh plan at each position would switch it.
#[test]
fn ca01_the_near_level_holds_across_its_threshold() {
    let p = unbaked_chain();
    let scene = gpu_scene(&p);
    let target = valve_on_axis(&p);
    let cell = valve_cells(&p, &scene)[0];
    let fresh = |distance: f64| {
        let plan = settled_plan(
            &scene,
            &camera(target, distance),
            SceneDetail::REFERENCE,
            None,
            &mut LodMemory::default(),
        );
        level_of(&scene, &plan, cell)
    };
    let switch = (20..4000)
        .map(|d| f64::from(d) * 0.5)
        .find(|d| fresh(*d) == Some(LOD_FULL) && fresh(d + 0.5) == Some(LOD_SIMPLE))
        .expect("a distance where the cell leaves its near level");
    let (near, far) = (switch * 0.95, switch * 1.05);
    assert_ne!(fresh(near), fresh(far), "the threshold is between them");
    let mut memory = LodMemory::default();
    let level = |d: f64, memory: &mut LodMemory| {
        let plan = settled_plan(
            &scene,
            &camera(target, d),
            SceneDetail::REFERENCE,
            None,
            memory,
        );
        level_of(&scene, &plan, cell)
    };
    let held = level(near, &mut memory);
    assert_eq!(held, Some(LOD_FULL));
    for _ in 0..10 {
        for d in [far, near] {
            assert_eq!(level(d, &mut memory), held, "at {d:.1} m");
        }
    }
}

/// CA-04: a scene just built holds no near pipes. Its GPU bytes are the piece prototypes, the three
/// meshes of each cell (what is not a pipe, the six-sided pipes and the three-sided ones) and the
/// instance buffer, and nothing else: the near pipes of a cell are built when a plan draws them.
#[test]
fn ca04_a_new_scene_holds_no_near_mesh() {
    let p = unbaked_chain();
    let scene = gpu_scene(&p);
    let bytes = |vertices: u32, indices: u32| u64::from(vertices) * 36 + u64::from(indices) * 4;
    let prototypes: u64 = scene
        .prototypes
        .iter()
        .map(|m| bytes(m.vertex_count, m.index_count))
        .sum();
    let cells: u64 = scene
        .batches
        .iter()
        .flat_map(|b| [b.rest, b.mesh, b.coarse])
        .map(|m| bytes(m.vertex_count, m.index_count))
        .sum();
    assert!(cells > 0, "the chain has static pipes");
    assert_eq!(
        scene.gpu_bytes(),
        prototypes + cells + scene.instance_buffer_bytes() as u64,
        "the scene holds more than its prototypes and three meshes per cell"
    );
}

/// CA-01: the near pipes a cell builds on demand are the ones the scene built for every cell at
/// load before: every triangle the painter gives every pipe at its full level, each once and in
/// one cell, inside the box the cell is culled by, and as many as the cell counted without
/// building them.
#[test]
fn ca01_the_near_pipes_built_on_demand_are_the_ones_built_at_load() {
    let p = unbaked_chain();
    let scene = gpu_scene(&p);
    let drawn = p.links.iter().filter(|l| !l.deleted && l.path.len() >= 2);
    let mut painted: Vec<Key> = painter_full_pipes_of(&p, drawn).iter().map(key).collect();
    assert!(painted.len() > 1000, "{} painter triangles", painted.len());
    let mut on_demand = Vec::new();
    for (cell, batch) in scene.batches.iter().enumerate() {
        let near = scene.near_mesh(cell).triangles();
        assert_eq!(
            near.len(),
            batch.near_triangles as usize,
            "cell {cell} counted other triangles than it builds"
        );
        for corner in near.iter().flatten() {
            let inside = (0..3).all(|k| {
                batch.bounds.min[k] - 1e-3 <= corner[k] && corner[k] <= batch.bounds.max[k] + 1e-3
            });
            assert!(inside, "cell {cell}: {corner:?} outside {:?}", batch.bounds);
        }
        on_demand.extend(near.iter().map(key));
    }
    painted.sort_unstable();
    on_demand.sort_unstable();
    assert_eq!(on_demand.len(), painted.len());
    assert!(on_demand == painted, "the cells build other triangles");
}

/// CA-04: the near pipes of a cell exist while a plan draws it near and no longer. In the iso
/// view no cell has any; close to VL-110 its cells build theirs; the same camera again draws the
/// same meshes without building them twice; back in the iso view they are let go.
#[test]
fn ca04_near_pipes_are_built_when_a_plan_draws_them_and_let_go_after() {
    let p = unbaked_chain();
    let scene = gpu_scene(&p);
    let target = valve_on_axis(&p);
    let mut memory = LodMemory::default();
    let reference = SceneDetail::REFERENCE;
    let iso = plan_at(&scene, &iso_camera(&p), reference, None, &mut memory);
    assert!(
        iso.near_draws.is_empty(),
        "{} near cells",
        iso.near_draws.len()
    );
    assert_eq!((iso.near_batches, iso.near_pending), (0, 0));
    assert_eq!(memory.near_cells(), 0, "nothing is built for the iso view");

    let close = settled_plan(&scene, &camera(target, 2.5), reference, None, &mut memory);
    assert!(!close.near_draws.is_empty());
    assert_eq!(close.near_batches, close.near_draws.len());
    assert_eq!(memory.near_cells(), close.near_draws.len());
    let near_triangles: u64 = close
        .near_draws
        .iter()
        .map(|d| u64::from(d.mesh.index_count() / 3))
        .sum();
    assert!(near_triangles > 0 && near_triangles < close.triangles);

    let again = plan_at(&scene, &camera(target, 2.5), reference, None, &mut memory);
    assert_eq!(again.near_draws.len(), close.near_draws.len());
    for (kept, first) in again.near_draws.iter().zip(&close.near_draws) {
        assert_eq!(kept.cell, first.cell);
        assert!(
            std::sync::Arc::ptr_eq(&kept.mesh, &first.mesh),
            "cell {} was built again",
            kept.cell
        );
    }

    let back = plan_at(&scene, &iso_camera(&p), reference, None, &mut memory);
    assert!(back.near_draws.is_empty());
    assert_eq!(memory.near_cells(), 0, "the near pipes are let go");
}

/// The comb network of the bench (`redes-app --banco-terreno`, rows of 200 manholes 30 m apart)
/// with `links` pipes, imported as the app imports a plan.
fn comb_network(links: usize) -> Project {
    let mut p = Project::new("Peine", demos::SITE_CRS);
    let sources = FuentesMemoria::new().con("peine.json", demos::bench_network_plan(links));
    let import = Comando::ImportarPlan {
        archivo: ImportedFile::at("peine.json"),
        crs: Default::default(),
        sin_terrazas: false,
    };
    aplicar_con(&mut p, import, &sources).expect("the comb network imports");
    p
}

/// CA-04: a camera that comes close to many cells at once does not build all their near pipes in
/// one plan, which would freeze its frame. Over 2 000 pipes seen from above with a detail fine
/// enough that every cell wants its near pipes, each plan builds at most
/// [`NEAR_BUILD_TRIANGLES_PER_PLAN`]; the cells that wait are drawn six-sided, none disappears,
/// and the plans that follow bring them.
#[test]
fn ca04_a_plan_builds_a_bounded_share_of_the_near_pipes() {
    let p = comb_network(2_000);
    let scene = gpu_scene(&p);
    let centre = p.bbox().center();
    let cam = Camera {
        viewport: APP_VIEWPORT,
        target: [centre.x - p.origin.x, centre.y - p.origin.y, p.z_range().0],
        distance: 8_000.0,
        elevation: 89.0,
        ..Default::default()
    };
    let vp = cam.matriz(APP_VIEWPORT[0] / APP_VIEWPORT[1], 1.0);
    let shot = (cam, vp);
    let fine = SceneDetail {
        triangle_budget: u64::MAX,
        threshold_scale: 0.0001,
    };
    let near_triangles = |plan: &DrawPlan| -> u64 {
        let triangles = plan.near_draws.iter().map(|d| d.mesh.index_count() / 3);
        triangles.map(u64::from).sum()
    };
    let drawn = |plan: &DrawPlan| {
        (0..scene.batches.len())
            .filter(|c| level_of(&scene, plan, *c).is_some())
            .count()
    };
    let settled = settled_plan(&scene, &shot, fine, None, &mut LodMemory::default());
    let wanted = settled.near_draws.len();
    assert!(
        near_triangles(&settled) > 4 * NEAR_BUILD_TRIANGLES_PER_PLAN,
        "{} near triangles in {wanted} cells",
        near_triangles(&settled)
    );

    let mut memory = LodMemory::default();
    let (mut plans, mut built_before) = (0, 0);
    loop {
        let plan = plan_at(&scene, &shot, fine, None, &mut memory);
        plans += 1;
        let built = near_triangles(&plan) - built_before;
        assert!(
            built > 0 && built <= NEAR_BUILD_TRIANGLES_PER_PLAN,
            "plan {plans} built {built} near triangles"
        );
        assert_eq!(plan.near_draws.len() + plan.near_pending, wanted);
        assert_eq!(drawn(&plan), drawn(&settled), "a cell that waits is drawn");
        let six_sided = (0..scene.batches.len())
            .filter(|c| level_of(&scene, &plan, *c) == Some(LOD_SIMPLE))
            .count();
        assert_eq!(six_sided, plan.near_pending, "and drawn six-sided");
        built_before += built;
        if plan.near_pending == 0 {
            assert_eq!(plan.triangles, settled.triangles);
            break;
        }
        assert!(plans <= wanted, "the near pipes never finish arriving");
    }
    assert!(plans > 4, "{plans} plans");
    assert_eq!(memory.near_cells(), wanted);
}

// ---------------------------------------------------------------------------------------------
// VR-04 · CA-02: the near pipes and the round fallback pieces are lit smooth

/// How far a corner's normal may turn from the one CA-02 asks for.
const SMOOTH_TOLERANCE_DEG: f64 = 1.0;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let len = dot(a, a).sqrt().max(1e-12);
    a.map(|v| v / len)
}

fn wide(a: [f32; 3]) -> [f64; 3] {
    a.map(f64::from)
}

/// The angle between two lines, whatever their sense: an inner wall is lit towards its axis.
fn line_angle_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
    dot(unit(a), unit(b)).abs().min(1.0).acos().to_degrees()
}

fn face_normal(t: &[LitCorner; 3]) -> [f64; 3] {
    let [a, b, c] = t.map(|corner| wide(corner.pos));
    unit(cross(sub(b, a), sub(c, a)))
}

/// The largest angle between a corner's normal and its triangle's face.
fn off_face_deg(t: &[LitCorner; 3]) -> f64 {
    let face = face_normal(t);
    t.iter()
        .map(|c| line_angle_deg(wide(c.normal), face))
        .fold(0.0, f64::max)
}

/// The corners of a triangle whose normal looks to the other side of its face: an inner wall lit
/// from inside the solid would show dark from where it is seen.
fn corners_facing_away(t: &[LitCorner; 3]) -> usize {
    let face = face_normal(t);
    t.iter()
        .filter(|c| dot(wide(c.normal), face) <= 0.0)
        .count()
}

/// A line in the scene's frame.
#[derive(Clone, Copy, Debug)]
struct Axis {
    at: [f64; 3],
    dir: [f64; 3],
}

impl Axis {
    fn new(at: [f64; 3], towards: [f64; 3]) -> Axis {
        Axis {
            at,
            dir: unit(towards),
        }
    }

    fn along(&self, q: [f64; 3]) -> f64 {
        dot(sub(q, self.at), self.dir)
    }

    /// From the axis to `q`, square to it.
    fn radial(&self, q: [f64; 3]) -> [f64; 3] {
        let t = self.along(q);
        sub(q, [0, 1, 2].map(|k| self.at[k] + self.dir[k] * t))
    }

    fn radius(&self, q: [f64; 3]) -> f64 {
        dot(self.radial(q), self.radial(q)).sqrt()
    }

    /// The radius shared by the corners of a wall of a solid of revolution about the axis: a
    /// triangle whose face runs along the axis with its three corners as far from it.
    fn wall_radius(&self, t: &[LitCorner; 3]) -> Option<f64> {
        let radii = t.map(|c| self.radius(wide(c.pos)));
        let (lo, hi) = radii
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), r| (lo.min(*r), hi.max(*r)));
        let along_the_axis = dot(face_normal(t), self.dir).abs() < 1e-2;
        (along_the_axis && lo > 1e-3 && hi - lo < 1e-3).then_some(hi)
    }

    /// The worst angle between a corner's normal and the line from the axis to it.
    fn off_radial_deg(&self, t: &[LitCorner; 3]) -> f64 {
        t.iter()
            .map(|c| line_angle_deg(wide(c.normal), self.radial(wide(c.pos))))
            .fold(0.0, f64::max)
    }
}

/// How the walls and caps of the solids of revolution about one axis in a piece are lit.
#[derive(Debug, Default)]
struct RoundLight {
    /// Triangles of walls that go all around the axis, and the radii of those walls (mm).
    walls: usize,
    radii_mm: Vec<i64>,
    worst_wall_deg: f64,
    /// Corners of those walls that face the axis: the inside of a shaft or a hollow body.
    inner_wall_corners: usize,
    /// Triangles square to the axis between it and those walls: caps, discs, flange faces, slabs.
    caps: usize,
    worst_cap_deg: f64,
}

/// [`RoundLight`] of the triangles of a piece about `axis`. A wall counts if its triangles go all
/// around the axis (a bar of the ladder can have a face as far from the shaft's axis at its two
/// edges, but no ring of them).
fn round_light(tris: &[[LitCorner; 3]], axis: Axis) -> RoundLight {
    let across = unit(cross(
        axis.dir,
        if axis.dir[2].abs() < 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        },
    ));
    let other = cross(axis.dir, across);
    let octant = |q: [f64; 3]| {
        let r = axis.radial(q);
        let turn = dot(r, other).atan2(dot(r, across));
        ((turn + std::f64::consts::PI) / std::f64::consts::FRAC_PI_4).floor() as usize % 8
    };
    let mut rings: std::collections::BTreeMap<i64, (Vec<usize>, [bool; 8])> = Default::default();
    for (i, t) in tris.iter().enumerate() {
        if let Some(r) = axis.wall_radius(t) {
            let ring = rings.entry((r * 1000.0).round() as i64).or_default();
            ring.0.push(i);
            for c in t {
                ring.1[octant(wide(c.pos))] = true;
            }
        }
    }
    // A side of a ring is two triangles sharing the diagonal of its quad. A triangle alone at
    // that radius is not on the wall: the eccentric cone of a manhole touches its shaft's
    // cylinder along one line, so one of its triangles has its three corners on it.
    let corner_key = |q: [f32; 3]| q.map(|v| (f64::from(v) * 1e4).round() as i64);
    let slanted_edges = |t: &[LitCorner; 3]| {
        (0..3)
            .filter_map(|k| {
                let (a, b) = (t[k].pos, t[(k + 1) % 3].pos);
                let edge = sub(wide(b), wide(a));
                let square = dot(edge, axis.dir).abs() < 1e-2 * dot(edge, edge).sqrt().max(1e-9);
                (!square).then(|| {
                    let (a, b) = (corner_key(a), corner_key(b));
                    if a < b { (a, b) } else { (b, a) }
                })
            })
            .collect::<Vec<_>>()
    };
    let mut out = RoundLight::default();
    for (radius_mm, (all_members, octants)) in rings {
        if !octants.iter().all(|o| *o) {
            continue;
        }
        let mut edges: std::collections::HashMap<([i64; 3], [i64; 3]), usize> = Default::default();
        for i in &all_members {
            for e in slanted_edges(&tris[*i]) {
                *edges.entry(e).or_default() += 1;
            }
        }
        let members: Vec<usize> = all_members
            .into_iter()
            .filter(|i| slanted_edges(&tris[*i]).iter().any(|e| edges[e] >= 2))
            .collect();
        out.radii_mm.push(radius_mm);
        out.walls += members.len();
        for i in members {
            out.worst_wall_deg = out.worst_wall_deg.max(axis.off_radial_deg(&tris[i]));
            let face = face_normal(&tris[i]);
            out.inner_wall_corners += tris[i]
                .iter()
                .filter(|c| dot(face, axis.radial(wide(c.pos))) < 0.0)
                .count();
        }
    }
    let on_a_wall_or_the_axis = |q: [f64; 3]| {
        let r_mm = axis.radius(q) * 1000.0;
        r_mm < 1.0 || out.radii_mm.iter().any(|w| (*w as f64 - r_mm).abs() <= 1.0)
    };
    for t in tris {
        let square = dot(face_normal(t), axis.dir).abs() > 1.0 - 1e-4;
        if square && t.iter().all(|c| on_a_wall_or_the_axis(wide(c.pos))) {
            out.caps += 1;
            out.worst_cap_deg = out.worst_cap_deg.max(off_face_deg(t));
        }
    }
    out
}

/// The object of the scene drawn for the node `code`: the smallest whose box holds it in plan.
fn object_of(p: &Project, scene: &Scene, code: &str) -> usize {
    let n = p.node_by_code(code).expect("the node");
    let at = [(n.pos.x - p.origin.x) as f32, (n.pos.y - p.origin.y) as f32];
    let holds = |b: &redes_core::scene3d::Aabb| {
        (0..2).all(|k| b.min[k] - 1e-3 <= at[k] && at[k] <= b.max[k] + 1e-3)
    };
    let plan_area = |b: &redes_core::scene3d::Aabb| (b.max[0] - b.min[0]) * (b.max[1] - b.min[1]);
    (0..scene.objects.len())
        .filter(|o| holds(&scene.objects[*o].bounds))
        .min_by(|a, b| {
            plan_area(&scene.objects[*a].bounds).total_cmp(&plan_area(&scene.objects[*b].bounds))
        })
        .unwrap_or_else(|| panic!("no object holds {code}"))
}

/// The straight stretches of every drawn pipe, as the painter lays them, with their outer radius.
fn pipe_walls(p: &Project) -> Vec<(String, Axis, f64, f64)> {
    let mut out = Vec::new();
    for l in p.links.iter().filter(|l| !l.deleted && l.path.len() >= 2) {
        let axis = drawn_axis_local(p, l, &Default::default());
        for w in axis.windows(2) {
            let line = Axis::new(w[0], sub(w[1], w[0]));
            let length = line.along(w[1]);
            out.push((l.code.clone(), line, length, l.diametro_exterior_m() * 0.5));
        }
    }
    out
}

/// The ball joints of every drawn pipe (VR-05): the vertex each caps and its outer radius.
fn ball_joints(p: &Project) -> Vec<([f64; 3], f64)> {
    let mut out = Vec::new();
    for l in p.links.iter().filter(|l| !l.deleted && l.path.len() >= 2) {
        let axis = drawn_axis_local(p, l, &Default::default());
        let points: Vec<P3> = axis.iter().map(|q| P3::new(q[0], q[1], q[2])).collect();
        out.extend(ball_joint_vertices(&points).map(|i| (axis[i], l.diametro_exterior_m() * 0.5)));
    }
    out
}

/// CA-02: close up, every corner of the wall of a fallback pipe is lit with the normal radial to
/// its axis (± 1°), TB-110 and TB-111 beside VL-110 among them; the faces of its joints keep the
/// normal of their faces (a sharp edge). The ball joints where a pipe turns (CA-07) are lit with
/// the normal from their centre (± 1°): smooth. CA-22 (VR-05): each joint is a ring coaxial with
/// its pipe, its wall at `JOINT_OVER_PIPE` of the pipe's outer radius lit radially (± 1°) and its
/// faces square to the pipe's axis (± 1°), in pipes level, sloped or steep. CA-23: the joints as
/// rings that the capture `--objeto VL-110 --distancia 12` shows (`evidencia/09-despues.md`).
#[test]
fn ca02_the_near_pipe_wall_is_lit_radially_and_its_joints_flat() {
    let p = unbaked_chain();
    let scene = gpu_scene(&p);
    let walls = pipe_walls(&p);
    let balls = ball_joints(&p);
    let ball_of = |t: &[LitCorner; 3]| {
        balls.iter().find(|(centre, radius)| {
            t.iter().all(|c| {
                let r = sub(wide(c.pos), *centre);
                (dot(r, r).sqrt() - radius).abs() < 1e-3
            })
        })
    };
    let (mut ball, mut worst_ball): (usize, f64) = (0, 0.0);
    let wall_of = |t: &[LitCorner; 3]| {
        walls.iter().find(|(_, axis, length, radius)| {
            axis.wall_radius(t)
                .is_some_and(|r| (r - radius).abs() < 2e-3)
                && t.iter().all(|c| {
                    let s = axis.along(wide(c.pos));
                    (-1e-3..=length + 1e-3).contains(&s)
                })
        })
    };
    let ring_of = |t: &[LitCorner; 3]| {
        walls.iter().find(|(_, axis, length, radius)| {
            axis.wall_radius(t)
                .is_some_and(|r| (r - radius * JOINT_OVER_PIPE).abs() < 2e-3)
                && t.iter()
                    .all(|c| (0.0..=*length).contains(&axis.along(wide(c.pos))))
        })
    };
    // A face of a joint: square to the axis of the stretch it sits on, within its ring.
    let joint_face_of = |t: &[LitCorner; 3]| {
        walls.iter().find(|(_, axis, length, radius)| {
            line_angle_deg(face_normal(t), axis.dir) <= SMOOTH_TOLERANCE_DEG
                && t.iter().all(|c| {
                    let q = wide(c.pos);
                    (0.0..=*length).contains(&axis.along(q))
                        && axis.radius(q) <= radius * JOINT_OVER_PIPE + 2e-3
                })
        })
    };
    let (mut wall, mut beside_the_valve, mut flat) = (0usize, 0usize, 0usize);
    let (mut worst_wall, mut worst_flat): (f64, f64) = (0.0, 0.0);
    let (mut ring, mut worst_ring, mut off_axis) = (0usize, 0.0f64, 0usize);
    let mut facing_away = 0usize;
    for cell in 0..scene.batches.len() {
        for t in scene.near_mesh(cell).lit_triangles() {
            facing_away += corners_facing_away(&t);
            match wall_of(&t) {
                Some((code, axis, _, _)) => {
                    wall += 1;
                    beside_the_valve += usize::from(PIPES.contains(&code.as_str()));
                    worst_wall = worst_wall.max(axis.off_radial_deg(&t));
                }
                None => match ball_of(&t) {
                    Some((centre, _)) => {
                        ball += 1;
                        for c in &t {
                            let off = line_angle_deg(wide(c.normal), sub(wide(c.pos), *centre));
                            worst_ball = worst_ball.max(off);
                        }
                    }
                    None => match ring_of(&t) {
                        Some((_, axis, _, _)) => {
                            ring += 1;
                            worst_ring = worst_ring.max(axis.off_radial_deg(&t));
                        }
                        None => {
                            flat += 1;
                            worst_flat = worst_flat.max(off_face_deg(&t));
                            off_axis += usize::from(joint_face_of(&t).is_none());
                        }
                    },
                },
            }
        }
    }
    assert!(
        wall > 1000 && beside_the_valve > 0 && flat > 0,
        "{wall} wall triangles ({beside_the_valve} of {PIPES:?}), {flat} of joints"
    );
    assert!(
        worst_wall <= SMOOTH_TOLERANCE_DEG,
        "a pipe wall corner is lit {worst_wall:.2}° off its radius"
    );
    assert!(
        worst_flat <= SMOOTH_TOLERANCE_DEG,
        "a joint corner is lit {worst_flat:.2}° off its face"
    );
    assert!(ring > 0, "no joint ring close up");
    assert!(
        worst_ring <= SMOOTH_TOLERANCE_DEG,
        "a joint ring corner is lit {worst_ring:.2}° off its radius"
    );
    assert_eq!(
        off_axis, 0,
        "flat triangles close up that are no face of a ring square to its pipe"
    );
    assert!(ball > 0, "no ball joint close up");
    assert!(
        worst_ball <= SMOOTH_TOLERANCE_DEG,
        "a ball joint corner is lit {worst_ball:.2}° off its centre"
    );
    assert_eq!(
        facing_away, 0,
        "corners of the near pipes lit from the other side of their face"
    );
}

/// CA-02: the walls of the round fallback pieces in the scene (the round tank TQ-002, the body
/// and flanges of VL-110 and the shaft of the manhole PZ-301) are lit with the normal radial to
/// their axis (± 1°) at every corner; their caps, flange faces and slabs keep the normal of their
/// face. TQ-001, the contact tank the spec names, is a rectangular chamber in the unbaked chain
/// (its declared plan, `closed_chamber`): it has no round wall, and every corner of it keeps the
/// normal of its face.
#[test]
fn ca02_the_round_fallback_pieces_are_lit_radially_and_their_caps_flat() {
    let p = unbaked_chain();
    let scene = gpu_scene(&p);
    let vertical_at = |code: &str| {
        let n = p.node_by_code(code).expect("the node");
        Axis::new(
            [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_invert],
            [0.0, 0.0, 1.0],
        )
    };
    // The valve body lies level along its pipe (`parts::valvula`, turned about Z only).
    let valve_body = {
        let at = valve_on_axis(&p);
        let pipe = p.link_by_code(PIPES[0]).expect("its pipe");
        let path = drawn_axis_local(&p, pipe, &Default::default());
        let w = path
            .windows(2)
            .min_by(|a, b| {
                let d = |w: &[[f64; 3]]| {
                    plan_distance(w[0], [at[0], at[1]]).min(plan_distance(w[1], [at[0], at[1]]))
                };
                d(a).total_cmp(&d(b))
            })
            .expect("a stretch");
        Axis::new(at, [w[1][0] - w[0][0], w[1][1] - w[0][1], 0.0])
    };
    for (code, axis) in [
        ("TQ-002", vertical_at("TQ-002")),
        (VALVE, valve_body),
        ("PZ-301", vertical_at("PZ-301")),
    ] {
        let object = object_of(&p, &scene, code);
        let tris = scene.object_lit_triangles(object, LOD_FULL);
        let light = round_light(&tris, axis);
        assert!(
            light.walls > 0 && light.caps > 0,
            "{code}: {light:?} of {} triangles",
            tris.len()
        );
        assert!(
            light.worst_wall_deg <= SMOOTH_TOLERANCE_DEG,
            "{code}: a wall corner is lit {:.2}° off its radius ({light:?})",
            light.worst_wall_deg
        );
        assert!(
            light.worst_cap_deg <= SMOOTH_TOLERANCE_DEG,
            "{code}: a cap corner is lit {:.2}° off its face ({light:?})",
            light.worst_cap_deg
        );
        let facing_away: usize = tris.iter().map(corners_facing_away).sum();
        assert_eq!(
            facing_away, 0,
            "{code}: corners lit from the other side of their face ({light:?})"
        );
        if code == "PZ-301" {
            assert!(
                light.inner_wall_corners > 0,
                "PZ-301: its shaft has no inner wall to light ({light:?})"
            );
        }
    }
    let contact = scene.object_lit_triangles(object_of(&p, &scene, "TQ-001"), LOD_FULL);
    let worst = contact.iter().map(off_face_deg).fold(0.0, f64::max);
    let facing_away: usize = contact.iter().map(corners_facing_away).sum();
    assert!(
        !contact.is_empty() && worst <= SMOOTH_TOLERANCE_DEG && facing_away == 0,
        "TQ-001: a corner of its walls is lit {worst:.2}° off its face, {facing_away} from behind"
    );
}

// ---------------------------------------------------------------------------------------------
// VR-05 · the fallback fitting with a mouth per leg

/// The tee and the 90° bend of the northern branch, drawn from their fallback pieces.
const FITTINGS: [&str; 2] = ["AX-002", "AX-001"];
/// How far CA-06 lets a pipe end and a leg's mouth part (1 mm).
const MOUTH_TOLERANCE_M: f64 = 1e-3;
/// Sides of a leg of the fallback fitting close up (`parts::accesorio` at level 2).
const NEAR_FITTING_SIDES: f64 = 12.0;

/// One leg of a fallback fitting as its piece draws it, toward the pipe that reaches it there.
#[derive(Debug)]
struct DrawnLeg {
    pipe: String,
    /// From the centre of the piece, level, along the pipe in plan.
    axis: Axis,
    /// Where its mouth is, along `axis`, and the radius of the body there.
    length_m: f64,
    radius_m: f64,
    /// Plan direction of the centre of its mouth from the node (radians).
    heading_rad: f64,
    pipe_radius_m: f64,
    /// The pipe's drawn axis where it ends at the node, in the piece's frame.
    pipe_end: [f64; 3],
    /// Its slope where it ends (rise over plan run).
    pipe_grade: f64,
}

/// The legs of the fallback piece of `code` toward its pipes, measured on the mesh the scene and
/// the painter draw (`view::pieza_con_detalle` at level 2), in the piece's frame: its node in plan
/// and its stored invert.
fn drawn_legs(p: &Project, code: &str) -> Vec<DrawnLeg> {
    let n = p.node_by_code(code).expect("the fitting");
    let body: Vec<[f64; 3]> = redes_core::view::pieza_con_detalle(p, n, 2)
        .tris
        .iter()
        .flat_map(|t| t.p)
        .map(wide)
        .collect();
    let height_centre = {
        let (lo, hi) = body.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| {
            (lo.min(v[2]), hi.max(v[2]))
        });
        (lo + hi) * 0.5
    };
    let at = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_invert];
    p.tramos_de(n.id)
        .map(|l| {
            let axis_points = drawn_axis_local(p, l, &Default::default());
            let (end, next) = if l.from == n.id {
                (axis_points[0], axis_points[1])
            } else {
                let last = axis_points.len() - 1;
                (axis_points[last], axis_points[last - 1])
            };
            let pipe_end = sub(end, at);
            let towards = sub(next, end);
            let run = towards[0].hypot(towards[1]);
            let pipe_radius_m = l.diametro_exterior_m() * 0.5;
            let axis = Axis::new([0.0, 0.0, height_centre], [towards[0], towards[1], 0.0]);
            let length_m = body
                .iter()
                .filter(|v| axis.radius(**v) < 3.0 * pipe_radius_m)
                .map(|v| axis.along(*v))
                .fold(f64::MIN, f64::max);
            let mouth: Vec<[f64; 3]> = body
                .iter()
                .filter(|v| {
                    axis.radius(**v) < 3.0 * pipe_radius_m
                        && (axis.along(**v) - length_m).abs() < 1e-4
                })
                .copied()
                .collect();
            let centre =
                [0, 1].map(|k| mouth.iter().map(|v| v[k]).sum::<f64>() / mouth.len() as f64);
            DrawnLeg {
                pipe: l.code.clone(),
                axis,
                length_m,
                radius_m: mouth.iter().map(|v| axis.radius(*v)).fold(0.0, f64::max),
                heading_rad: centre[1].atan2(centre[0]),
                pipe_radius_m,
                pipe_end,
                pipe_grade: towards[2] / run.max(1e-9),
            }
        })
        .collect()
}

fn plan_heading_deg(axis: &Axis) -> f64 {
    axis.dir[1].atan2(axis.dir[0]).to_degrees()
}

fn turn_deg(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// CA-06: the drawn axis of every pipe reaching AX-002 and AX-001 ends at the mouth of its leg,
/// as far from the node in plan as the leg is long (± 1 mm) and at the height of the leg's axis;
/// each leg is thicker than its pipe even across its flats, and points where it pointed before
/// (along its pipe), so the bend still draws its declared 90° (D45).
#[test]
fn ca06_pipes_end_at_the_mouth_of_their_leg_of_the_tee_and_the_bend() {
    let p = unbaked_chain();
    for code in FITTINGS {
        let legs = drawn_legs(&p, code);
        assert!(legs.len() >= 2, "{code}: {legs:?}");
        for leg in &legs {
            let reach = leg.pipe_end[0].hypot(leg.pipe_end[1]);
            assert!(
                (reach - leg.length_m).abs() <= MOUTH_TOLERANCE_M,
                "{code}: {} ends {reach:.4} m from the node, its leg is {:.4} m long",
                leg.pipe,
                leg.length_m
            );
            let height = leg.pipe_end[2] - leg.axis.at[2];
            assert!(
                height.abs() <= MOUTH_TOLERANCE_M + leg.pipe_grade.abs() * leg.length_m,
                "{code}: {} ends {height:.4} m off the axis of its leg",
                leg.pipe
            );
            let across_flats = leg.radius_m * (std::f64::consts::PI / NEAR_FITTING_SIDES).cos();
            assert!(
                across_flats > leg.pipe_radius_m,
                "{code}: the leg toward {} is {across_flats:.4} m across its flats, its pipe {:.4} m",
                leg.pipe,
                leg.pipe_radius_m
            );
            assert!(
                turn_deg(leg.heading_rad.to_degrees(), plan_heading_deg(&leg.axis)) < 0.5,
                "{code}: the leg toward {} points elsewhere",
                leg.pipe
            );
        }
    }
    let bend = drawn_legs(&p, "AX-001");
    let between = turn_deg(
        bend[0].heading_rad.to_degrees(),
        bend[1].heading_rad.to_degrees(),
    );
    assert!(
        (between - 90.0).abs() < 0.5,
        "AX-001 declares a 90° bend: its legs meet at {between:.2}°"
    );
}

/// CA-06: no vertex of the mesh of a pipe reaching AX-002 or AX-001 lies inside the body of the
/// fitting: the pipe stops at the mouth instead of crossing the piece.
#[test]
fn ca06_no_pipe_vertex_lies_inside_the_body_of_the_tee_or_the_bend() {
    let p = unbaked_chain();
    for code in FITTINGS {
        let n = p.node_by_code(code).expect("the fitting");
        let at = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_invert];
        let legs = drawn_legs(&p, code);
        let pipes = painter_full_pipes_of(&p, p.tramos_de(n.id));
        let near: Vec<[f64; 3]> = pipes
            .iter()
            .flatten()
            .map(|v| sub(wide(*v), at))
            .filter(|v| v[0].hypot(v[1]) < 1.0)
            .collect();
        assert!(!near.is_empty(), "{code}: no pipe near the fitting");
        let inside = near
            .iter()
            .filter(|v| {
                legs.iter().any(|leg| {
                    let s = leg.axis.along(**v);
                    s > MOUTH_TOLERANCE_M
                        && s < leg.length_m - MOUTH_TOLERANCE_M
                        && leg.axis.radius(**v) < leg.radius_m - MOUTH_TOLERANCE_M
                })
            })
            .count();
        assert_eq!(inside, 0, "{code}: {inside} pipe vertices inside the body");
    }
}

/// CA-21: the bend AX-001 of the unbaked chain is a sector of a torus of its declared 90° (D45)
/// round the arc of its declared `radio_curvatura` (0.16 m) tangent to both legs: its wall lit
/// radially from the arc (± 1°), each mouth at the tangent plus the socket from the corner, where
/// the shared function puts it (`parts::fitting_leg_m`, the one the trim reads); no vertex of
/// TB-201 or TB-202 lies inside the curved body. CA-23: the curved bend with its pipes at its
/// mouths that the capture `--objeto AX-001 --distancia 3` shows (`evidencia/09-despues.md`).
#[test]
fn ca21_the_bend_ax001_is_a_torus_sector_of_its_bend_radius() {
    let p = unbaked_chain();
    let n = p.node_by_code("AX-001").expect("the bend");
    let radius = n
        .num("radio_curvatura")
        .expect("AX-001 declares its bend radius");
    assert!((radius - 0.16).abs() < 1e-9, "{radius}");
    let legs = drawn_legs(&p, "AX-001");
    assert_eq!(legs.len(), 2, "{legs:?}");
    let (u1, u2) = (legs[0].axis.dir, legs[1].axis.dir);
    let deflection = 180.0 - line_angle_deg(u1, u2);
    assert!(
        (deflection - 90.0).abs() < 0.5,
        "AX-001 turns {deflection:.2}°"
    );
    let half = (deflection / 2.0).to_radians();
    let height = legs[0].axis.at[2];
    let bisector = unit([u1[0] + u2[0], u1[1] + u2[1], 0.0]);
    let centre = [
        bisector[0] * radius / half.cos(),
        bisector[1] * radius / half.cos(),
        height,
    ];
    let tangent = radius * half.tan();
    let e = |q: [f64; 3]| unit([q[0] - centre[0], q[1] - centre[1], 0.0]);
    let (e1, e2) = (e(u1.map(|v| v * tangent)), e(u2.map(|v| v * tangent)));
    let angle =
        |a: [f64; 3], b: [f64; 3]| dot(unit(a), unit(b)).clamp(-1.0, 1.0).acos().to_degrees();
    let within = |q: [f64; 3]| angle(e(q), e1) + angle(e(q), e2) <= deflection + 0.05;
    // From the arc's circle to `q`.
    let off_the_arc = |q: [f64; 3]| {
        let w = sub(q, centre);
        let plan = w[0].hypot(w[1]);
        [
            w[0] - w[0] / plan * radius,
            w[1] - w[1] / plan * radius,
            w[2],
        ]
    };
    let rho = legs[0].radius_m;
    let body = redes_core::view::pieza_con_detalle(&p, n, 2);
    let (mut on_torus, mut worst, mut sweep) = (0usize, 0.0f64, (f64::MAX, f64::MIN));
    for t in &body.tris {
        let corners = t.p.map(wide);
        let on = corners.iter().all(|q| {
            let r = off_the_arc(*q);
            (dot(r, r).sqrt() - rho).abs() < 1e-3 && within(*q)
        });
        if !on {
            continue;
        }
        on_torus += 1;
        for (k, q) in corners.iter().enumerate() {
            let off = t.round.map_or(90.0, |round| {
                line_angle_deg(wide(round.normals[k]), off_the_arc(*q))
            });
            worst = worst.max(off);
            let at = angle(e(*q), e1);
            sweep = (sweep.0.min(at), sweep.1.max(at));
        }
    }
    assert!(
        on_torus >= 144,
        "{on_torus} triangles of AX-001 on its torus"
    );
    assert!(
        worst <= SMOOTH_TOLERANCE_DEG,
        "a corner of the bend's wall is lit {worst:.2}° off its radius"
    );
    assert!(
        (sweep.1 - sweep.0 - deflection).abs() < 0.5,
        "the arc sweeps {:.2}°",
        sweep.1 - sweep.0
    );
    let mouth = f64::from(
        redes_core::parts::fitting_leg_m(
            "codo",
            160,
            (180.0 - deflection) as f32,
            Some(radius),
            redes_core::piece_inputs::connected_pipes(&p, n).widest_drawn_pipe_m(),
        )
        .expect("a bend has mouths"),
    );
    assert!(
        (mouth - (tangent + 0.6 * 0.16)).abs() < 1e-4,
        "the mouth is {mouth:.4} m from the corner"
    );
    for leg in &legs {
        assert!(
            (leg.length_m - mouth).abs() <= MOUTH_TOLERANCE_M,
            "the leg toward {} ends {:.4} m from the corner, its mouth is at {mouth:.4} m",
            leg.pipe,
            leg.length_m
        );
    }
    let at = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_invert];
    let pipes = painter_full_pipes_of(&p, p.tramos_de(n.id));
    let inside_vertices: Vec<[f64; 3]> = pipes
        .iter()
        .flatten()
        .map(|v| sub(wide(*v), at))
        .filter(|q| {
            let r = off_the_arc(*q);
            within(*q) && dot(r, r).sqrt() < rho - MOUTH_TOLERANCE_M
        })
        .collect();
    let inside = inside_vertices.len();
    assert_eq!(
        inside, 0,
        "{inside} vertices of TB-201 or TB-202 inside the bend"
    );
}

/// CA-09: a pipe reaching a fallback valve, cock or hydrant of the chain ends at its centre, as
/// today (RD-M10b); one reaching a fitting with a baked piece ends at the anchor of its port.
#[test]
fn ca09_valves_cocks_and_hydrants_keep_the_pipe_at_their_centre_and_baked_fittings_their_anchor() {
    use redes_core::family_key::Family;
    use redes_core::pipe_layout::{NodeAnchors, wall_offset};
    let p = unbaked_chain();
    let mut seen = std::collections::BTreeSet::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let Some(family) = Family::of(&n.family) else {
            continue;
        };
        if !matches!(family, Family::Valve | Family::Cock | Family::Hydrant) {
            continue;
        }
        for l in p.tramos_de(n.id) {
            seen.insert(format!("{family:?}"));
            assert_eq!(
                wall_offset(&p, l, n.id, &NodeAnchors::new()),
                0.0,
                "{}: {} stops short of its centre",
                n.code,
                l.code
            );
        }
    }
    assert!(seen.contains("Valve"), "{seen:?}");

    let tee = p.node_by_code("AX-002").expect("the tee");
    let frame = redes_core::port_frame::node_port_frame(&p, tee).expect("its ports");
    let mouths = [0.21f32, 0.27, 0.33];
    let anchors = NodeAnchors::from([(
        tee.id,
        frame
            .ports
            .iter()
            .zip(mouths)
            .map(|(port, x)| (port.name.clone(), [x, 0.0, 0.08]))
            .collect(),
    )]);
    for (port, mouth) in frame.ports.iter().zip(mouths) {
        let l = p.link_by_code(&port.link).expect("its pipe");
        let offset = wall_offset(&p, l, tee.id, &anchors);
        assert!(
            (offset - f64::from(mouth)).abs() < 1e-6,
            "{}: {offset}",
            port.link
        );
    }
}

// ---------------------------------------------------------------------------------------------
// VR-05 · the ball joint where a fallback pipe turns

/// The water main of the chain whose drawn axis bends with the ground (CA-07, CA-08).
const BENT: &str = "TB-003";

/// The drawn axis of `code` in local coordinates, as the scene draws it.
fn local_axis(p: &Project, code: &str) -> Vec<P3> {
    let link = p.link_by_code(code).expect("the pipe");
    drawn_axis_local(p, link, &Default::default())
        .into_iter()
        .map(|q| P3::new(q[0], q[1], q[2]))
        .collect()
}

/// How many of `tris` lie on the sphere of `radius` around `centre` (to 1 mm): every corner of a
/// joint does, and no triangle of a pipe, whose corners reach its far end.
fn on_sphere(tris: &[[[f32; 3]; 3]], centre: P3, radius: f64) -> usize {
    tris.iter()
        .filter(|t| {
            t.iter().all(|v| {
                let d = [
                    f64::from(v[0]) - centre.x,
                    f64::from(v[1]) - centre.y,
                    f64::from(v[2]) - centre.z,
                ];
                ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() - radius).abs() < 1e-3
            })
        })
        .count()
}

fn cells_at(scene: &Scene, level: Lod) -> Vec<[[f32; 3]; 3]> {
    (0..scene.batches.len())
        .flat_map(|cell| scene.batch_triangles(cell, level))
        .collect()
}

/// CA-07: on the GPU, every vertex of TB-003 where the pipe turns more than 0.5° carries a ball
/// joint of the drawn outer diameter centred on it, in the near level of its cell; the simple and
/// the far level carry none (ADV-04-01: a mitre of millimetres does not show from there, and a
/// joint per turn would not fit the GPU), nor does a vertex that turns 0.5° or less.
#[test]
fn ca07_a_ball_joint_of_the_outer_diameter_caps_each_turn_of_tb003_on_the_gpu() {
    let p = unbaked_chain();
    let axis = local_axis(&p, BENT);
    let joints: Vec<usize> = ball_joint_vertices(&axis).collect();
    assert!(!joints.is_empty(), "{BENT} turns nowhere");
    let straight: Vec<usize> = (1..axis.len() - 1)
        .filter(|i| !joints.contains(i))
        .collect();
    let radius = p
        .link_by_code(BENT)
        .expect("the pipe")
        .diametro_exterior_m()
        / 2.0;
    let scene = gpu_scene(&p);
    let (coarse, simple, near) = (
        cells_at(&scene, LOD_BOX),
        cells_at(&scene, LOD_SIMPLE),
        cells_at(&scene, LOD_FULL),
    );
    for &i in &joints {
        assert_eq!(on_sphere(&simple, axis[i], radius), 0, "vertex {i}, simple");
        assert!(on_sphere(&near, axis[i], radius) >= 100, "vertex {i}, near");
        assert_eq!(on_sphere(&coarse, axis[i], radius), 0, "vertex {i}, far");
    }
    for &i in &straight {
        assert_eq!(on_sphere(&near, axis[i], radius), 0, "straight vertex {i}");
        assert_eq!(
            on_sphere(&simple, axis[i], radius),
            0,
            "straight vertex {i}"
        );
    }
    // The near triangles each cell counts at load (a joint whole in one cell without drawing it)
    // are the ones it builds, and its box holds them.
    for (cell, batch) in scene.batches.iter().enumerate() {
        let built = scene.near_mesh(cell).triangles();
        assert_eq!(batch.near_triangles as usize, built.len(), "cell {cell}");
        for corner in built.iter().flatten() {
            assert!(
                (0..3).all(|k| batch.bounds.min[k] - 1e-3 <= corner[k]
                    && corner[k] <= batch.bounds.max[k] + 1e-3),
                "cell {cell}: {corner:?} outside its box"
            );
        }
    }
    // CA-08: from 3 m, as the capture of the turn looks at it, the cells there are drawn near and
    // carry the joint.
    let at = axis[joints[0]];
    let mut memory = LodMemory::default();
    let shot = camera([at.x, at.y, at.z], 3.0);
    let close = settled_plan(&scene, &shot, SceneDetail::REFERENCE, None, &mut memory);
    let drawn_near: Vec<[[f32; 3]; 3]> = close
        .near_draws
        .iter()
        .flat_map(|d| scene.batch_triangles(d.cell, LOD_FULL))
        .collect();
    assert!(
        on_sphere(&drawn_near, at, radius) >= 100,
        "at 3 m the turn is not drawn near"
    );
    eprintln!(
        "{BENT}: {} inner vertices, joints at {joints:?}",
        axis.len() - 2
    );
}

/// CA-07: TB-003 laid with a baked segment draws no ball joint: its pieces draw the bend.
#[test]
fn ca07_a_pipe_laid_with_a_baked_segment_has_no_ball_joint() {
    use redes_core::gltf::Vertice;
    use redes_core::pipe_layout::{PipePieces, PipeSegment};
    use std::sync::Arc;
    let p = unbaked_chain();
    let link = p.link_by_code(BENT).expect("the pipe");
    let vertex = |pos: [f32; 3]| Vertice {
        pos,
        normal: [0.0, 0.0, 1.0],
        color: [0.5, 0.5, 0.5],
    };
    let tri = |x: f32| {
        vec![
            vertex([0.0, 0.0, 0.1]),
            vertex([x, 0.0, 0.1]),
            vertex([x, 0.1, 0.0]),
        ]
    };
    let seg = Arc::new(PipeSegment {
        full: Arc::new(tri(6.0)),
        barrel: Arc::new(tri(5.8)),
        laying_length_m: 6.0,
        barrel_end_m: 5.8,
        radius_m: 0.13,
        span_m: (0.0, 6.1),
    });
    let pipes = PipePieces {
        by_link: [(link.id, seg)].into(),
        node_anchors: Default::default(),
        along_path: Default::default(),
    };
    let layers = Layers {
        terreno: false,
        ..Layers::default()
    };
    let scene = Scene::build_with_pipes(
        &p,
        layers,
        &[],
        &pipes,
        &mut CachePiezas::default(),
        GPU_BUDGET,
    );
    let axis = local_axis(&p, BENT);
    let radius = link.diametro_exterior_m() / 2.0;
    let joints: Vec<usize> = ball_joint_vertices(&axis).collect();
    assert!(!joints.is_empty());
    let drawn: Vec<[[f32; 3]; 3]> = [LOD_BOX, LOD_SIMPLE, LOD_FULL]
        .into_iter()
        .flat_map(|level| cells_at(&scene, level))
        .chain(scene.world_triangles(LOD_FULL))
        .collect();
    for i in joints {
        assert_eq!(on_sphere(&drawn, axis[i], radius), 0, "vertex {i}");
    }
}

/// The `.glb` of the unbaked chain, seeded on `main` in each profile: its `f32` pipe meshes come
/// out a few ulps apart between a debug and a release build (the same in every run of each), so
/// it has one fingerprint per profile instead of a line in the snapshot. Re-seeded in VR-05
/// (ticket 03, CA-06): the pipes reaching the fallback fittings stop at their mouths and the legs
/// of those fittings cover their pipes; no other line moved. Ticket 04 (CA-07) does not move it:
/// the export draws the six-sided level, and the ball joints live only in the near one (ADV-04-01).
/// Re-seeded in ticket 09 (CA-21): the bends AX-001 and AX-003 are curved, and their pipes stop at
/// their nearer mouths. The joint rings of CA-22 do not move it: that level has no joints.
/// Ticket 07 (CA-15, CA-16) moves it: RJ-002 is drawn in its channel, turned along CL-308, and
/// CL-307 and CL-308 stop at the channel's outer faces; re-seeded by the integrator of batch 1
/// (`evidencia/tanda-1.md`). Ticket 06 does not move it: the export carries no amber marks.
/// Measured against `main` in r1 (`evidencia/revisar-r1-dat-ren.md`, B4): AX-001 to AX-003, RJ-001
/// and RJ-002 (the channel of CA-15) and, in `Redes`, TB-201 to TB-205, CL-307 and CL-308 change;
/// no ball joint or joint ring is in it.
const GLB_DEBUG: &str = "43aa7c41b6b70418a413fe30d629abe13e03a5a3bb96d03709402e4b5300cbc9";
const GLB_RELEASE: &str = "212355a60deaa12c6cfa49f6657ddbff71f9ba4e27e8d1c5884e080d841e15a4";

/// The scene `redes exportar blender` writes for the unbaked chain (and the IFC builds on). Unlike
/// the `.glb`, its vertices are rounded to 0.1 mm, so debug and release give the same text: one
/// fingerprint, checked in both profiles when it was seeded. Seeded
/// in the second pass of ticket 09 (ADV-09-03, CA-19): against the scene before ticket 09
/// (`5ac599f2`) only the bends AX-001 and AX-003 (the curved bends of CA-21: 96 triangles each
/// before, 216 and 144 now) and the trim of their pipes TB-201, TB-202, TB-204 and TB-205 (their
/// mesh, the `ubicacion` of the two that start at a bend and their review axes) moved
/// (`evidencia/09-despues.md`). Ticket 07 moves it too, by RJ-002, CL-307 and CL-308 (plan, «Dudas» 2)
/// and by RJ-001 and the cameras «obra · RJ-001/002» (ADV-T1-01); re-seeded by the integrator of batch 1 (`evidencia/tanda-1.md`).
/// Measured against `main` in r1 (`evidencia/revisar-r1-dat-ren.md`, B4): of its objects only
/// AX-001, AX-002 and AX-003 (the curved bends AX-001 and AX-003 of CA-21; the mouths of CA-06, AX-002 and TB-203
/// accepted by Jonnathan on 19/12), RJ-001 and RJ-002 (the channel of CA-15), TB-201 to TB-205,
/// CL-307 and CL-308 (their trims) change; in `revision.ejes`, the review axes of those pipes; in
/// `camaras`, «obra · RJ-001» and «obra · RJ-002» (ADV-T1-01). Nothing else.
const BLENDER_SCENE: &str = "3865c2ab9d6f472ef27cb31158969dc9ec3eb2118e9de5868316b076f55ee269";

/// CA-19, CA-21 (ADV-09-03): the Blender scene of the unbaked chain draws the same curved bend as
/// the view; a fingerprint watches it.
#[test]
fn ca19_the_blender_scene_of_the_unbaked_chain_keeps_its_fingerprint() {
    use redes_core::api::MemoryStorage;
    use redes_core::api::escena_blender::{BlenderSceneRequest, blender_scene};
    let p = unbaked_chain();
    let scene = blender_scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new())
        .expect("the scene");
    assert_eq!(
        fingerprint(scene.text.as_bytes()),
        BLENDER_SCENE,
        "the Blender scene"
    );
}

/// CA-05, CA-19: the fingerprint of every output of the unbaked chain. The level of detail of
/// the 3D view is presentation (D21): drawing the pipes nearer never moves one of these.
#[test]
fn ca05_output_fingerprints_of_the_unbaked_chain() {
    let p = unbaked_chain();
    let reglas = p.reglas_validacion.clone().unwrap_or_default();
    let glb = exportar_glb(&p, OpcionesGltf { con_terreno: true }).expect("the glb fits");
    let lines = [
        (
            "cantidades",
            fingerprint(a_csv(&quantity_rows(&p, ALL_QUANTITIES)).as_bytes()),
        ),
        (
            "despiece",
            fingerprint(bill_csv(&project_bill(&p, None)).as_bytes()),
        ),
        (
            "dxf",
            fingerprint(
                dxf_text(&p, &ExportScope::default(), &DxfExtras::default())
                    .0
                    .as_bytes(),
            ),
        ),
        (
            "geojson",
            fingerprint(geojson_text(&p, &GeojsonExport::default()).0.as_bytes()),
        ),
        (
            "perfil CL-303",
            fingerprint(profile_json(&p, "CL-303").as_bytes()),
        ),
        (
            "perfil TB-110",
            fingerprint(profile_json(&p, "TB-110").as_bytes()),
        ),
        (
            "validar",
            fingerprint(
                serde_json::to_string(&validar::validar(&p, &reglas, None))
                    .expect("serialises")
                    .as_bytes(),
            ),
        ),
        ("proyecto info", fingerprint(info_text(&p).as_bytes())),
        (
            "journal",
            fingerprint(
                serde_json::to_string(&p.journal)
                    .expect("serialises")
                    .as_bytes(),
            ),
        ),
    ];
    let (profile, glb_seeded) = if cfg!(debug_assertions) {
        ("depuración", GLB_DEBUG)
    } else {
        ("release", GLB_RELEASE)
    };
    assert_eq!(fingerprint(&glb), glb_seeded, "the .glb ({profile})");
    let again = unbaked_chain();
    assert_eq!(
        info_text(&again),
        info_text(&p),
        "the chain is built the same every time"
    );
    let text: String = lines
        .iter()
        .map(|(output, hash)| format!("{output}: {hash}\n"))
        .collect();
    insta::assert_snapshot!("huellas_salidas", text);
}

// ---------------------------------------------------------------------------------------------
// VR-06 · a valve at a turn without an elbow (D150, D-1 (a))

use redes_core::routing::{StraightPieceKink, straight_piece_kinks};

/// The two valves of the chain where the main turns 90° without an elbow.
const KINKED_VALVES: [&str; 2] = ["VL-108", "VL-109"];

fn kink_at<'k, 'p>(kinks: &'k [StraightPieceKink<'p>], code: &str) -> &'k StraightPieceKink<'p> {
    kinks
        .iter()
        .find(|k| k.valve.code == code)
        .unwrap_or_else(|| panic!("a kink at {code}"))
}

/// Where the body of a valve's fallback piece runs in plan: its own Y axis (`parts::valvula`),
/// turned counter-clockwise by the heading the view gives it toward its pipes.
fn valve_body_axis(p: &Project, code: &str) -> [f64; 2] {
    let n = p.node_by_code(code).expect("the valve");
    let turn = redes_core::piece_inputs::connected_pipes(p, n)
        .turn
        .expect("turned along its pipes");
    let (s, c) = turn.heading_rad().sin_cos();
    [-s, c]
}

/// The angle in plan between a pipe's direction and an axis, either way along it (degrees).
fn off_axis_deg(axis: [f64; 2], d: [f64; 2]) -> f64 {
    (axis[0] * d[0] + axis[1] * d[1])
        .abs()
        .min(1.0)
        .acos()
        .to_degrees()
}

/// CA-10 (the core function under `validar` and the view): the chain turns its main 90° at
/// VL-108 and VL-109, two straight valves whose turn the catalogue cannot judge; the pipe that
/// arrives goes first, and the pipe from the side is the one not along the drawn body of the valve.
#[test]
fn ca10_the_chain_kinks_at_vl108_and_vl109_with_one_pipe_from_the_side() {
    let p = unbaked_chain();
    let kinks = straight_piece_kinks(&p);
    for code in KINKED_VALVES {
        let kink = kink_at(&kinks, code);
        let angle = kink.turn.angle_deg;
        assert!((angle - 90.0).abs() <= 0.1, "{code}: {angle}°");
        assert!(
            !kink.missing.trim().is_empty(),
            "{code}: says what the catalogue lacked"
        );
        let [arrives, leaves] = kink.links;
        assert_eq!(
            arrives.to, kink.valve.id,
            "{code}: the pipe that arrives first"
        );
        assert_eq!(
            leaves.from, kink.valve.id,
            "{code}: then the one that leaves"
        );
        assert_eq!(
            kink.side_links.len(),
            1,
            "{code}: one pipe comes in from the side: {}",
            kink.side_text()
        );
        let axis = valve_body_axis(&p, code);
        for l in kink.links {
            let d = redes_core::piece_inputs::pipe_direction_at(l, kink.valve.id)
                .expect("a direction in plan");
            let off = off_axis_deg(axis, d);
            if kink.side_links.iter().any(|s| s.id == l.id) {
                assert!(off > 89.0, "{code}: {} from the side, {off}° off", l.code);
            } else {
                assert!(off < 0.5, "{code}: {} along the valve, {off}° off", l.code);
            }
        }
    }
    for kink in &kinks {
        let n = kink.valve;
        assert!(
            redes_core::family_key::Family::Valve.is(&n.family),
            "only valves: {}",
            n.code
        );
    }
}

/// CA-10 in memory: `validar` no longer says «no evaluable» at VL-108 and VL-109 but gives a
/// notice on the valve and its two pipes, with the turn in degrees, «runs straight on» (0.5°) and
/// its own source, and a message that the valve is straight, the design has no elbow, nothing is
/// corrected and what the catalogue lacked. The summary counts them as failures, the rule's
/// description says so, and a rules file (`--reglas`) does not change the source.
#[test]
fn ca10_validar_gives_a_notice_on_vl108_and_vl109_not_an_unevaluable_turn() {
    let p = unbaked_chain();
    let kinks = straight_piece_kinks(&p);
    let rules = p.reglas_validacion.clone().unwrap_or_default();
    let only = ["cambio_direccion"];
    let report = validar::validar(&p, &rules, Some(&only));
    for code in KINKED_VALVES {
        let found: Vec<&validar::Hallazgo> = report
            .hallazgos
            .iter()
            .filter(|h| h.objetos.first().is_some_and(|o| o == code))
            .collect();
        assert_eq!(found.len(), 1, "{code}: {found:?}");
        let h = found[0];
        let kink = kink_at(&kinks, code);
        assert_eq!(h.regla, "cambio_direccion");
        assert_eq!(h.severidad, validar::Severidad::Aviso, "{h:?}");
        assert_eq!(
            h.objetos,
            [
                code,
                kink.links[0].code.as_str(),
                kink.links[1].code.as_str()
            ],
            "[valve, pipe that arrives, pipe that leaves]"
        );
        let measured = h.medido.expect("the turn measured");
        assert!((measured - 90.0).abs() <= 0.1, "{h:?}");
        assert_eq!(h.umbral, Some(0.5), "«runs straight on» (F20-00c)");
        assert_eq!(h.unidad, "°");
        assert_eq!(h.threshold_source, redes_core::validar::STRAIGHT_PIECE_TURN);
        for words in [
            "pieza recta",
            "no trae codo",
            "no se corrige",
            "falta",
            kink.side_links[0].code.as_str(),
        ] {
            assert!(h.mensaje.contains(words), "«{words}» in {}", h.mensaje);
        }
        assert!(h.mensaje.contains(&kink.missing), "{}", h.mensaje);
    }
    for h in report
        .hallazgos
        .iter()
        .filter(|h| h.severidad == validar::Severidad::NoEvaluable)
    {
        let first = h.objetos.first().and_then(|c| p.node_by_code(c));
        assert!(
            !first.is_some_and(|n| redes_core::family_key::Family::Valve.is(&n.family)),
            "no unevaluable turn at a valve: {h:?}"
        );
    }
    let summary = report
        .resumen
        .iter()
        .find(|r| r.regla == "cambio_direccion")
        .expect("the rule's summary");
    assert!(
        summary.incumplen >= KINKED_VALVES.len(),
        "the notices are failures: {summary:?}"
    );
    assert!(summary.descripcion.contains("D150"), "{summary:?}");

    let whole = validar::validar(&p, &rules, None);
    let of_rule = |r: &validar::Informe| -> Vec<validar::Hallazgo> {
        r.hallazgos
            .iter()
            .filter(|h| h.regla == "cambio_direccion")
            .cloned()
            .collect()
    };
    assert_eq!(of_rule(&whole), of_rule(&report), "`--solo` gives the same");

    let mut from_file = rules.clone();
    from_file.sources.insert(
        "salto_max_sin_caida_m".to_string(),
        validar::rules_file_label("reglas.json"),
    );
    let with_file = validar::validar(&p, &from_file, Some(&only));
    assert_eq!(
        of_rule(&with_file),
        of_rule(&report),
        "`--reglas` changes nothing here"
    );
}

/// CA-13 (the note): the drawing notes of VL-108 and VL-109, which the inspector and `objeto ver`
/// show, name the pipe from the side and say the valve is straight and the design has no elbow; a
/// valve on a straight run says nothing of it.
#[test]
fn ca13_the_drawing_notes_of_vl108_name_the_pipe_from_the_side() {
    let p = unbaked_chain();
    let rules = p.reglas_validacion.clone().unwrap_or_default();
    let kinks = straight_piece_kinks(&p);
    for code in KINKED_VALVES {
        let side = &kink_at(&kinks, code).side_links[0].code;
        let n = p.node_by_code(code).expect("the valve");
        let notes = redes_core::api::escena::drawing_notes(&p, n, &rules);
        let expected = format!(
            "el tramo {side} entra de costado: la válvula es recta y el diseño no trae codo (D150)"
        );
        assert!(notes.contains(&expected), "{code}: {notes:?}");
    }
    let straight = p.node_by_code(VALVE).expect("VL-110");
    let notes = redes_core::api::escena::drawing_notes(&p, straight, &rules);
    assert!(!notes.iter().any(|n| n.contains("de costado")), "{notes:?}");
}

// ---------------------------------------------------------------------------------------------
// VR-06 · the amber mark of the pipe from the side (D150, D154)

use redes_core::routing::{SIDE_PIPE_AMBER, SidePipeEnd, SidePipeMarks};
use redes_core::view::Prim;

/// The marks the notices name: of each straight-piece kink, each pipe from the side with the end
/// at its valve.
fn notice_marks(p: &Project) -> Vec<SidePipeEnd> {
    let mut ends: Vec<SidePipeEnd> = straight_piece_kinks(p)
        .iter()
        .flat_map(|k| {
            k.side_links.iter().map(|l| SidePipeEnd {
                link: l.id,
                at_its_end: l.to == k.valve.id,
            })
        })
        .collect();
    ends.sort_by_key(|e| (e.link, e.at_its_end));
    ends
}

fn sorted_ends(marks: &SidePipeMarks) -> Vec<SidePipeEnd> {
    let mut ends = marks.ends().to_vec();
    ends.sort_by_key(|e| (e.link, e.at_its_end));
    ends
}

/// The straight stretches of the drawn axes (local, no baked anchors) the marks name, as segments.
fn marked_stretches(p: &Project, marks: &SidePipeMarks) -> Vec<([f64; 3], [f64; 3])> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for end in marks.ends() {
        if seen.contains(&end.link) {
            continue;
        }
        seen.push(end.link);
        let l = p.links.iter().find(|l| l.id == end.link).expect("its pipe");
        let axis = drawn_axis_local(p, l, &Default::default());
        let points: Vec<P3> = axis.iter().map(|q| P3::new(q[0], q[1], q[2])).collect();
        let marked = marks.stretches_of(l.id).on_axis(&points);
        for (i, w) in axis.windows(2).enumerate() {
            if marked.marks(i) {
                out.push((w[0], w[1]));
            }
        }
    }
    out
}

/// Distance in plan from `q` to the segment `a`–`b`.
fn plan_distance_to_segment(q: [f64; 3], (a, b): ([f64; 3], [f64; 3])) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (q[0] - a[0] - t * dx).hypot(q[1] - a[1] - t * dy)
}

fn centroid(t: &[[f32; 3]; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| t.iter().map(|v| f64::from(v[k])).sum::<f64>() / 3.0)
}

/// The side pipe of a kinked valve and the other one.
fn side_and_other<'p>(
    p: &'p Project,
    code: &str,
) -> (&'p redes_core::model::Link, &'p redes_core::model::Link) {
    let kinks = straight_piece_kinks(p);
    let kink = kink_at(&kinks, code);
    let side = kink.side_links[0];
    let other = kink
        .links
        .into_iter()
        .find(|l| l.id != side.id)
        .expect("the other pipe");
    (side, other)
}

/// CA-12 on the GPU: the scene marks exactly the pipes of the notices of CA-10, once when it is
/// built; the last straight stretch of the side pipe at VL-108 and VL-109 is amber at the three
/// levels (near stretches, six-sided and coarse cells) and the other pipe is not; nothing else
/// changes colour.
#[test]
fn ca12_the_gpu_scene_tints_the_side_pipe_amber_and_only_it() {
    let p = unbaked_chain();
    let scene = gpu_scene(&p);
    let marks = &scene.side_pipe_marks;
    assert_eq!(
        sorted_ends(marks),
        notice_marks(&p),
        "the pipes of the notices"
    );
    // TB-109 runs from VL-108 to VL-109: it enters VL-108 from the side and runs along VL-109, so
    // each valve is judged by the stretch of its pipes that touches it, not by the whole pipe.
    let kinks = straight_piece_kinks(&p);
    let marked_at_valve = |l: &redes_core::model::Link, code: &str| {
        let valve = kink_at(&kinks, code).valve.id;
        let stretches = marks.stretches_of(l.id);
        if l.to == valve {
            stretches.last
        } else {
            stretches.first
        }
    };
    for code in KINKED_VALVES {
        let (side, other) = side_and_other(&p, code);
        assert!(marked_at_valve(side, code), "{code}: its side pipe");
        assert!(!marked_at_valve(other, code), "{code}: the other pipe");
    }
    let stretches = marked_stretches(&p, marks);
    // Near level: the stretches the cells build close up.
    let amber: Vec<_> = scene
        .near_runs
        .iter()
        .filter(|r| r.colour.color == SIDE_PIPE_AMBER)
        .collect();
    assert_eq!(amber.len(), stretches.len(), "one amber stretch per mark");
    for run in amber {
        let ends = [run.from, run.to].map(|q| [q.x, q.y, q.z]);
        assert!(
            stretches.iter().any(|s| {
                plan_distance_to_segment(ends[0], *s) < 1e-3
                    && plan_distance_to_segment(ends[1], *s) < 1e-3
            }),
            "an amber stretch off the marks: {run:?}"
        );
    }
    // Six-sided and coarse levels: the same triangles as without marks, amber only on the marks.
    let none = SidePipeMarks::default();
    let (left_out, anchors) = (Default::default(), Default::default());
    for (level, with, without) in [
        (
            "six-sided",
            redes_core::gltf::static_triangles_around(&p, false, &left_out, &anchors, marks),
            redes_core::gltf::static_triangles_around(&p, false, &left_out, &anchors, &none),
        ),
        (
            "coarse",
            redes_core::gltf::coarse_static_pipes(&p, &left_out, &anchors, marks),
            redes_core::gltf::coarse_static_pipes(&p, &left_out, &anchors, &none),
        ),
    ] {
        assert_eq!(with.tris.len(), without.tris.len(), "{level}");
        let changed: Vec<_> = with
            .tris
            .iter()
            .zip(&without.tris)
            .filter(|(a, b)| a.color != b.color)
            .map(|(a, b)| {
                assert_eq!(a.pos, b.pos, "{level}: the same triangle");
                a
            })
            .collect();
        assert!(!changed.is_empty(), "{level}: the marks show");
        for t in changed {
            let at = centroid(&t.pos);
            assert!(
                stretches
                    .iter()
                    .any(|s| plan_distance_to_segment(at, *s) <= 0.5),
                "{level}: a tinted triangle off the marked stretches at {at:?}"
            );
            assert!(
                t.color[0] > t.color[2],
                "{level}: amber, not the water's blue"
            );
        }
    }
}

/// A camera over the whole chain, from high above: every pipe is a line of the painter, whose
/// colour is the pipe's own (only the alpha takes the fog).
fn whole_chain_from_above(p: &Project) -> Camera {
    let b = p.bbox();
    let size = (b.xmax - b.xmin).max(b.ymax - b.ymin);
    let (z_min, z_max) = p.z_range();
    Camera {
        viewport: APP_VIEWPORT,
        target: [
            (b.xmin + b.xmax) * 0.5 - p.origin.x,
            (b.ymin + b.ymax) * 0.5 - p.origin.y,
            (z_min + z_max) * 0.5,
        ],
        distance: 3.0 * size + 300.0,
        elevation: 88.0,
        ..Default::default()
    }
}

fn amber_lines(scene: &redes_core::view::Scene) -> usize {
    scene
        .prims
        .iter()
        .filter(|pr| matches!(pr, Prim::Line { color, .. } if [color[0], color[1], color[2]] == SIDE_PIPE_AMBER))
        .count()
}

fn green_lines(scene: &redes_core::view::Scene) -> usize {
    scene
        .prims
        .iter()
        .filter(|pr| matches!(pr, Prim::Line { color, .. } if color[0] < 0.5 && color[1] > 0.9))
        .count()
}

/// CA-12 in the painter: the same stretches are amber lines from afar; with the side pipe of
/// VL-108 selected it takes the selection's colour (plan, Dudas 1); with the water layer off there
/// is no mark.
#[test]
fn ca12_the_painter_tints_the_side_pipe_the_selection_wins_and_a_layer_off_has_no_mark() {
    let p = unbaked_chain();
    let layers = Layers {
        terreno: false,
        ..Layers::default()
    };
    let cam = whole_chain_from_above(&p);
    let marks = redes_core::view::side_pipe_marks(&p, layers, &Default::default());
    let stretches = marked_stretches(&p, &marks).len();
    assert!(stretches >= KINKED_VALVES.len());
    let plain = redes_core::view::build(&p, &cam, layers, None);
    assert_eq!(
        amber_lines(&plain),
        stretches,
        "one amber line per marked stretch"
    );

    let (side, _) = side_and_other(&p, "VL-108");
    let of_side = marked_stretches(&p, &SidePipeMarks::of(&p, |l| l.id == side.id)).len();
    let selected = redes_core::view::build(&p, &cam, layers, Some(side.code.as_str()));
    assert_eq!(
        amber_lines(&selected),
        stretches - of_side,
        "the selected side pipe is not amber"
    );
    assert!(
        green_lines(&selected) > 0,
        "it takes the selection's colour"
    );

    let water_off = Layers {
        agua: false,
        ..layers
    };
    assert!(
        redes_core::view::side_pipe_marks(&p, water_off, &Default::default()).is_empty(),
        "no marks with the layer off"
    );
    let filtered = redes_core::view::build(&p, &cam, water_off, None);
    assert_eq!(amber_lines(&filtered), 0, "nor amber lines");
    let scene = redes_core::scene3d::Scene::build(
        &p,
        water_off,
        &[],
        &mut CachePiezas::default(),
        GPU_BUDGET,
    );
    assert!(scene.side_pipe_marks.is_empty(), "nor on the GPU");
}

/// CA-12 and the 06's decision (Dudas): a side pipe laid with a baked segment carries no amber, in
/// the painter and on the GPU; the other side pipes keep theirs (ADV-T1-07).
#[test]
fn ca12_a_side_pipe_laid_with_a_baked_segment_carries_no_amber() {
    use redes_core::gltf::Vertice;
    use redes_core::pipe_layout::{PipePieces, PipeSegment};
    use std::sync::Arc;
    let p = unbaked_chain();
    let (side, _) = side_and_other(&p, "VL-108");
    let vertex = |pos: [f32; 3]| Vertice {
        pos,
        normal: [0.0, 0.0, 1.0],
        color: [0.5, 0.5, 0.5],
    };
    let tri = Arc::new(vec![
        vertex([0.0, 0.0, 0.1]),
        vertex([6.0, 0.0, 0.1]),
        vertex([6.0, 0.1, 0.0]),
    ]);
    let pipes = PipePieces {
        by_link: [(
            side.id,
            Arc::new(PipeSegment {
                full: Arc::clone(&tri),
                barrel: tri,
                laying_length_m: 6.0,
                barrel_end_m: 5.8,
                radius_m: 0.13,
                span_m: (0.0, 6.1),
            }),
        )]
        .into(),
        node_anchors: Default::default(),
        along_path: Default::default(),
    };
    let layers = Layers {
        terreno: false,
        ..Layers::default()
    };
    let expected: Vec<SidePipeEnd> = notice_marks(&p)
        .into_iter()
        .filter(|e| e.link != side.id)
        .collect();
    let painter = redes_core::view::side_pipe_marks(&p, layers, &pipes);
    assert_eq!(sorted_ends(&painter), expected, "the painter's marks");
    let scene = Scene::build_with_pipes(
        &p,
        layers,
        &[],
        &pipes,
        &mut CachePiezas::default(),
        GPU_BUDGET,
    );
    assert_eq!(
        sorted_ends(&scene.side_pipe_marks),
        expected,
        "the GPU's marks"
    );
}

/// CA-12 and the 06's decision (Dudas): the amber of a side pipe wins over the grey of a pipe
/// without heights in the painter, as on the GPU, which has no grey (ADV-T1-07).
#[test]
fn ca12_the_amber_wins_over_the_grey_of_a_side_pipe_without_heights() {
    let mut p = unbaked_chain();
    let side = side_and_other(&p, "VL-108").0.id;
    p.links
        .iter_mut()
        .find(|l| l.id == side)
        .expect("the side pipe")
        .sin_dato
        .push(redes_core::model::COTA_SOLERA.to_string());
    let layers = Layers {
        terreno: false,
        ..Layers::default()
    };
    let marks = redes_core::view::side_pipe_marks(&p, layers, &Default::default());
    assert!(
        marks.ends().iter().any(|e| e.link == side),
        "still a side pipe without heights"
    );
    let drawing = redes_core::view::build(&p, &whole_chain_from_above(&p), layers, None);
    assert_eq!(
        amber_lines(&drawing),
        marked_stretches(&p, &marks).len(),
        "one amber line per marked stretch, the pipe without heights too"
    );
}

// ---------------------------------------------------------------------------------------------
// VR-05 · CA-20: the baked chain draws as before

/// The versioned baked chain and the pipes the app lays on it (`redes-app` `modelos::tuberias`):
/// the baked segment of every link with a piece and the anchors of every node with one.
fn baked_chain() -> (Project, redes_core::pipe_layout::PipePieces) {
    use redes_core::pipe_layout::{PipePieces, PipeSegment};
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let p = redes_core::project_io::load(&folder.join("cadena-completa.redes")).expect("the chain");
    let library = redes_core::biblioteca::Biblioteca::cargar(&folder.join("biblioteca.json"))
        .expect("its library");
    let entry = |id: &String| library.piezas.iter().find(|e| &e.id == id);
    let mut pipes = PipePieces::default();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if let Some(e) = n.modelo.as_ref().and_then(entry)
            && !e.anclas.is_empty()
        {
            let anchors = redes_core::bake::piece_anchors(&p, n, e);
            pipes.node_anchors.insert(n.id, anchors);
        }
    }
    for l in p.links.iter().filter(|l| !l.deleted) {
        if let Some(e) = l.modelo.as_ref().and_then(entry) {
            let glb = std::fs::read(folder.join(&e.archivo)).expect("its baked segment");
            let segment = PipeSegment::from_glb(&glb).expect("a segment");
            pipes.insert(&p, l, std::sync::Arc::new(segment));
        }
    }
    (p, pipes)
}

/// CA-20: in the versioned baked chain, close up to VL-110 (`--distancia 2.5`), TB-110 and TB-111
/// are drawn by their baked segment alone: no cell of static geometry, at its near level (the
/// painter's twelve-sided pipe with its rings) or its six-sided one, adds a fallback tube, a
/// ring or a ball joint of this change on them. The baked meshes themselves are VR-03's
/// (`vista_de_cerca.rs`); no recipe changes, so the guard without Blender stays green.
#[test]
fn ca20_the_baked_pipes_of_vl110_draw_no_fallback_piece_of_this_change() {
    let (p, pipes) = baked_chain();
    for code in PIPES {
        let l = p.link_by_code(code).expect("the pipe");
        assert!(
            pipes.by_link.contains_key(&l.id),
            "{code} has a baked segment"
        );
    }
    let layers = Layers {
        terreno: false,
        ..Layers::default()
    };
    let scene = Scene::build_with_pipes(
        &p,
        layers,
        &[],
        &pipes,
        &mut CachePiezas::default(),
        GPU_BUDGET,
    );
    let target = valve_on_axis(&p);
    let axes: Vec<Vec<[f64; 3]>> = PIPES
        .map(|code| drawn_axis_local(&p, p.link_by_code(code).unwrap(), &pipes.node_anchors))
        .to_vec();
    // DN 150: outer radius ≈ 0.08 m, its rings at `JOINT_OVER_PIPE` of it, all within 0.1 m.
    let on_the_pipes = |t: &[[f32; 3]; 3]| {
        let corners = t.map(wide);
        let centre = [0, 1].map(|k| corners.iter().map(|c| c[k]).sum::<f64>() / 3.0);
        (NEAR_M.0..=NEAR_M.1).contains(&plan_distance(
            [centre[0], centre[1], 0.0],
            [target[0], target[1]],
        )) && axes.iter().any(|axis| {
            corners.iter().all(|c| {
                axis.windows(2).any(|w| {
                    let d = sub(w[1], w[0]);
                    let s = (dot(sub(*c, w[0]), d) / dot(d, d)).clamp(0.0, 1.0);
                    let foot = [0, 1, 2].map(|k| w[0][k] + s * d[k]);
                    let r = dot(sub(*c, foot), sub(*c, foot)).sqrt();
                    r < 0.1
                })
            })
        })
    };

    let shot = camera(target, 2.5);
    let mut memory = LodMemory::default();
    let plan = settled_plan(&scene, &shot, SceneDetail::REFERENCE, None, &mut memory);
    for near in &plan.near_draws {
        let on = near
            .mesh
            .triangles()
            .iter()
            .filter(|t| on_the_pipes(t))
            .count();
        assert_eq!(
            on, 0,
            "cell {} draws {on} fallback triangles on {PIPES:?}",
            near.cell
        );
    }
    for cell in 0..scene.batches.len() {
        for level in [LOD_SIMPLE, LOD_FULL] {
            let on = scene
                .batch_triangles(cell, level)
                .iter()
                .filter(|t| on_the_pipes(t))
                .count();
            assert_eq!(
                on, 0,
                "cell {cell} at level {level:?} draws {on} triangles on {PIPES:?}"
            );
        }
    }
    let baked = scene
        .world_triangles(LOD_FULL)
        .iter()
        .filter(|t| on_the_pipes(t))
        .count();
    assert!(baked > 0, "the baked segments are drawn beside VL-110");
}
