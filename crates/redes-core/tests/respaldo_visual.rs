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
use redes_core::api::{Project, demos, perfil, validar};
use redes_core::geom::P3;
use redes_core::mallas::CachePiezas;
use redes_core::parts::{Material, tuberia_de_material};
use redes_core::pipe_layout::drawn_axis_local;
use redes_core::scene_lod::Focus;
use redes_core::scene3d::{
    DrawPlan, GPU_BUDGET, LOD_BOX, LOD_FULL, LOD_SIMPLE, Lod, LodMemory, PlanOptions, Scene,
    SceneDetail, plan_with, px_per_metre,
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

/// The level a plan draws a cell at, if it draws it: by the mesh it draws.
fn level_of(scene: &Scene, plan: &DrawPlan, cell: usize) -> Option<Lod> {
    let b = &scene.batches[cell];
    [
        (LOD_BOX, b.coarse),
        (LOD_SIMPLE, b.mesh),
        (LOD_FULL, b.near),
    ]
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
/// with `lod` 2, without the vertical exaggeration), on the same drawn axis.
fn painter_full_pipes(p: &Project) -> Vec<[[f32; 3]; 3]> {
    let mut out = Vec::new();
    for code in PIPES {
        let l = p.link_by_code(code).expect("the pipe");
        let material = l.get("material").and_then(|v| v.as_str()).unwrap_or("");
        let axis = drawn_axis_local(p, l, &Default::default());
        for w in axis.windows(2) {
            let [a, b] = [w[0], w[1]].map(|q| P3::new(q[0], q[1], q[2]));
            let mesh = tuberia_de_material(
                a,
                b,
                l.diametro_exterior_m() as f32,
                2,
                Material::new(0.5, 0.5, 0.5),
                material,
            );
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
/// are the painter's full ones (twelve sides and a joint at the spacing of their material); at
/// [`MIDDLE_M`] the same cells draw the six-sided pipes, and in the iso view the three-sided ones.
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
    let levels_at = |shot: &(Camera, [f32; 16])| -> Vec<Option<Lod>> {
        let plan = plan_at(
            &scene,
            shot,
            SceneDetail::REFERENCE,
            None,
            &mut LodMemory::default(),
        );
        cells.iter().map(|c| level_of(&scene, &plan, *c)).collect()
    };
    let all = |level| vec![Some(level); cells.len()];
    assert_eq!(levels_at(&camera(target, 2.5)), all(LOD_FULL), "at 2.5 m");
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
    let free = plan_at(&scene, &shot, fine, None, &mut LodMemory::default());
    let near_cells: Vec<usize> = (0..scene.batches.len())
        .filter(|c| level_of(&scene, &free, *c) == Some(LOD_FULL))
        .filter(|c| scene.batches[*c].near.index_count > scene.batches[*c].coarse.index_count)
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
        let budget = boxes.triangles + u64::from((b.near.index_count - b.coarse.index_count) / 3);
        let tight = SceneDetail {
            triangle_budget: budget,
            ..fine
        };
        let limited = plan_at(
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
        let plan = plan_at(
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
        let plan = plan_at(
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

/// The `.glb` of the unbaked chain, seeded on `main` in each profile: its `f32` pipe meshes come
/// out a few ulps apart between a debug and a release build (the same in every run of each), so
/// it has one fingerprint per profile instead of a line in the snapshot.
const GLB_DEBUG: &str = "0e24e4950584f9d968fc9660072b4fae958e53297fd8afc5eb167af8c03df19d";
const GLB_RELEASE: &str = "47ba725a0f2650bdee0833d1015ce42f2dab8ef4fbc07c6158053c7df991b42d";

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
