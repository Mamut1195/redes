//! Vista de cerca (VR-03, D151): the versioned chain demo opens with its baked pieces and the GPU
//! scene lays the pipes of VL-110 with their baked segment (F17-04), not with the static
//! fallback tube. Without Blender: it reads the `.glb` versioned beside the chain.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use redes_core::biblioteca::Biblioteca;
use redes_core::model::Project;
use redes_core::pipe_layout::{PipePieces, PipeSegment, drawn_axis_local};
use redes_core::scene3d::{LOD_FULL, Scene};
use redes_core::view::Layers;

const VALVE: &str = "VL-110";
const PIPES: [&str; 2] = ["TB-110", "TB-111"];
/// How far from the valve the pipes are looked at: past its body, up to the first joint of
/// TB-111 (a segment of 6 m laid from the valve's mouth).
const NEAR_M: (f64, f64) = (1.0, 7.5);
/// A vertex this close to the pipe axis belongs to the pipe (DN 150: outside radius ≈ 0.08 m).
const ON_PIPE_M: f64 = 0.1;

fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo")
}

/// The pipes and node anchors as the app reads them (`redes-app` `modelos::tuberias`): the
/// segment of every link with a baked piece and the anchors of every node with one.
fn baked_pipes(p: &Project, library: &Biblioteca, folder: &Path) -> PipePieces {
    let entry = |id: &String| library.piezas.iter().find(|e| &e.id == id);
    let mut pipes = PipePieces::default();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if let Some(e) = n.modelo.as_ref().and_then(entry)
            && !e.anclas.is_empty()
        {
            pipes
                .node_anchors
                .insert(n.id, redes_core::bake::piece_anchors(p, n, e));
        }
    }
    for l in p.links.iter().filter(|l| !l.deleted) {
        if let Some(e) = l.modelo.as_ref().and_then(entry) {
            let glb = std::fs::read(folder.join(&e.archivo)).unwrap();
            let segment = PipeSegment::from_glb(&glb).unwrap();
            pipes.insert(p, l, Arc::new(segment));
        }
    }
    pipes
}

fn distance_to_axis(q: [f64; 3], axis: &[[f64; 3]]) -> f64 {
    axis.windows(2)
        .map(|w| {
            let d: Vec<f64> = (0..3).map(|k| w[1][k] - w[0][k]).collect();
            let len2: f64 = d.iter().map(|v| v * v).sum();
            let t = if len2 > 0.0 {
                ((0..3).map(|k| (q[k] - w[0][k]) * d[k]).sum::<f64>() / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (0..3)
                .map(|k| (q[k] - (w[0][k] + t * d[k])).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}

type Key = [i64; 9];

fn key(t: &[[f32; 3]; 3]) -> Key {
    let mut k = [0; 9];
    for (i, v) in t.iter().flatten().enumerate() {
        k[i] = (*v as f64 * 1e4).round() as i64;
    }
    k
}

/// The triangles of the VL-110 pipes near the valve, at full detail, each with how far its
/// farthest corner is from the pipe axis.
fn pipe_triangles_near_the_valve(
    p: &Project,
    scene: &Scene,
    pipes: &PipePieces,
) -> Vec<(Key, f64)> {
    let valve = p.nodes.iter().find(|n| n.code == VALVE).unwrap();
    let at = [valve.pos.x - p.origin.x, valve.pos.y - p.origin.y];
    let axes: Vec<Vec<[f64; 3]>> = PIPES
        .iter()
        .map(|code| {
            let l = p.links.iter().find(|l| l.code == *code).unwrap();
            drawn_axis_local(p, l, &pipes.node_anchors)
        })
        .collect();
    scene
        .world_triangles(LOD_FULL)
        .iter()
        .filter_map(|t| {
            let corners = t.map(|v| v.map(f64::from));
            let centre = [0, 1].map(|k| corners.iter().map(|c| c[k]).sum::<f64>() / 3.0);
            let plan = (centre[0] - at[0]).hypot(centre[1] - at[1]);
            if !(NEAR_M.0..=NEAR_M.1).contains(&plan) {
                return None;
            }
            axes.iter()
                .map(|axis| {
                    corners
                        .iter()
                        .map(|c| distance_to_axis(*c, axis))
                        .fold(0.0, f64::max)
                })
                .find(|r| *r < ON_PIPE_M)
                .map(|r| (key(t), r))
        })
        .collect()
}

fn scene(p: &Project, pipes: &PipePieces) -> Scene {
    let layers = Layers {
        terreno: false,
        ..Layers::default()
    };
    Scene::build_with_pipes(
        p,
        layers,
        &[],
        pipes,
        &mut Default::default(),
        redes_core::scene3d::GPU_BUDGET,
    )
}

/// CA-16: the pipes of VL-110 in the versioned chain are drawn with their baked segment: near
/// the valve the scene draws the bell, which stands out of the barrel, and none of the triangles
/// of the static fallback tube the same pipes draw without their pieces.
#[test]
fn ca16_the_pipes_of_vl110_draw_their_baked_segment_not_the_fallback_tube() {
    let folder = demo();
    let p = redes_core::project_io::load(&folder.join("cadena-completa.redes")).unwrap();
    let library = Biblioteca::cargar(&folder.join("biblioteca.json")).unwrap();
    let pipes = baked_pipes(&p, &library, &folder);
    let segments: Vec<&Arc<PipeSegment>> = PIPES
        .iter()
        .filter_map(|code| {
            let l = p.links.iter().find(|l| l.code == *code)?;
            pipes.by_link.get(&l.id)
        })
        .collect();
    assert_eq!(
        segments.len(),
        PIPES.len(),
        "{PIPES:?} have a baked piece beside the chain (scripts/hornear-cadena.ps1)"
    );

    let baked = pipe_triangles_near_the_valve(&p, &scene(&p, &pipes), &pipes);
    let bell_m = segments
        .iter()
        .map(|s| s.radius_m)
        .fold(f64::INFINITY, f64::min);
    let widest = baked.iter().map(|(_, r)| *r).fold(0.0, f64::max);
    assert!(
        widest > bell_m - 1e-4,
        "near {VALVE} the pipes draw their bell ({bell_m:.4} m from the axis): the widest is {widest:.4} m"
    );

    let fallback_only = PipePieces {
        node_anchors: pipes.node_anchors.clone(),
        ..PipePieces::default()
    };
    let fallback = pipe_triangles_near_the_valve(&p, &scene(&p, &fallback_only), &fallback_only);
    assert!(
        !fallback.is_empty(),
        "without pieces the static tube is drawn there"
    );
    let drawn: HashSet<Key> = baked.iter().map(|(k, _)| *k).collect();
    let fallback_drawn = fallback.iter().filter(|(k, _)| drawn.contains(k)).count();
    assert_eq!(
        fallback_drawn, 0,
        "{fallback_drawn} triangles of the fallback tube are still drawn next to the baked segments"
    );
}
