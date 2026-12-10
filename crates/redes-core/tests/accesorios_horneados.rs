//! Contract of the pilot baked fittings, valve and hydrant (F17-05), without Blender.
//!
//! `tools/blender/piloto/fittings/` versions one bake per recipe kind: its data parameters
//! (`<kind>.json`) and the `.glb` named after the key the current recipe gives them. If a recipe,
//! `redes_mallas.py` or the driver changes, the name no longer matches and the test asks for a
//! rebake (docs/familias/F17-05-accesorios.md); the rest checks what the viewer relies on.

use std::path::{Path, PathBuf};

use redes_core::bake::{self, LoadedRecipe, ParamSet};
use redes_core::biblioteca::{self, ANCLA_SOLERA};
use redes_core::model::Project;

/// Pilot parameter set, its recipe and the parts the piece must have.
const PILOTS: [(&str, &str, &[&str]); 6] = [
    ("codo", "build_elbow", &["cuerpo", "embocaduras"]),
    ("tee", "build_tee", &["cuerpo", "embocaduras"]),
    (
        "compuerta",
        "build_valve",
        &["cuerpo", "bridas", "accionamiento"],
    ),
    (
        "compuerta_caja",
        "build_valve",
        &[
            "cuerpo",
            "bridas",
            "accionamiento",
            "caja_valvula",
            "tubo_guia",
        ],
    ),
    (
        "retencion_caja",
        "build_valve",
        &["cuerpo", "bridas", "accionamiento"],
    ),
    (
        "hidrante",
        "build_hydrant",
        &["zapata_y_tubo", "columna", "tapas", "cuadradillo"],
    ),
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn recipe(name: &str) -> LoadedRecipe {
    LoadedRecipe::load(&repo().join(format!("tools/blender/{name}.receta.json")))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn pilot(kind: &str, recipe_name: &str) -> (LoadedRecipe, ParamSet, String, Vec<u8>) {
    let loaded = recipe(recipe_name);
    let dir = repo().join("tools/blender/piloto/fittings");
    let text = std::fs::read_to_string(dir.join(format!("{kind}.json"))).unwrap();
    let given: ParamSet = serde_json::from_str(&text).unwrap();
    let set = loaded
        .recipe
        .params_from_given(&given)
        .unwrap_or_else(|m| panic!("{kind}: the pilot lacks {m:?}"));
    let key = loaded.key(&set);
    let glb = std::fs::read(dir.join(format!("{key}.glb"))).unwrap_or_else(|_| {
        panic!(
            "no tools/blender/piloto/fittings/{key}.glb: the recipe changed, rebake the pilot with\n\
             redes biblioteca hornear --receta tools/blender/{recipe_name}.receta.json \
             --parametros tools/blender/piloto/fittings/{kind}.json --carpeta <tmp> --sin-blend\n\
             and copy <tmp>/biblioteca/horneado/{key}.glb there"
        )
    });
    (loaded, set, key, glb)
}

fn gltf_json(glb: &[u8]) -> serde_json::Value {
    let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&glb[20..20 + len]).unwrap()
}

#[test]
fn every_pilot_is_closed_solids_with_its_parts_and_materials() {
    for (kind, recipe_name, parts) in PILOTS {
        let (_, set, _, glb) = pilot(kind, recipe_name);
        let doc = gltf_json(&glb);
        let mut found: Vec<String> = doc["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n.get("mesh").is_some())
            .map(|n| n["extras"]["redes_parte"].as_str().unwrap().to_string())
            .collect();
        found.sort();
        let mut want: Vec<String> = parts.iter().map(|s| s.to_string()).collect();
        want.sort();
        assert_eq!(found, want, "{kind}");

        let measured = biblioteca::cantidades_glb(&glb).unwrap();
        assert!(
            measured.cerrada(),
            "{kind}: {} open edges",
            measured.aristas_abiertas
        );
        for (material, volume) in &measured.por_material {
            assert!(
                *volume > 0.0,
                "{kind} {material}: {volume} m3, outward faces"
            );
        }
        if let Some(material) = set.get("material").and_then(|m| m.as_str()) {
            assert!(
                measured.por_material.contains_key(material),
                "{kind}: the body is drawn in the datum material {material}"
            );
        }
    }
}

/// How far, in degrees, a corner normal leans off its triangle's face normal: 0 on a flat face,
/// half a segment on a smooth round one, and some 45° where a corner was smoothed over.
fn lean_deg(t: &biblioteca::TrianguloLeido, normal: [f64; 3]) -> f64 {
    let [a, b, c] = t.pos;
    let u = [0, 1, 2].map(|k| b[k] - a[k]);
    let v = [0, 1, 2].map(|k| c[k] - a[k]);
    let face = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = face.iter().map(|x| x * x).sum::<f64>().sqrt();
    let cos = (0..3).map(|k| face[k] * normal[k]).sum::<f64>() / length;
    cos.clamp(-1.0, 1.0).acos().to_degrees()
}

/// F24-01: every pilot shades its round parts smooth (corner normals that differ from the
/// face's, so a body is not banded) and keeps its flange faces, rims and caps sharp (no corner
/// normal leans as far as a smoothed-over edge).
#[test]
fn every_pilot_is_smooth_around_its_axes_with_sharp_edges() {
    for (kind, recipe_name, _) in PILOTS {
        let (_, _, _, glb) = pilot(kind, recipe_name);
        for (part, triangles) in biblioteca::triangles_by_part(&glb).unwrap() {
            let mut smooth = 0;
            for t in &triangles {
                let normals = t.normals.expect("the recipe exports its normals");
                let lean = normals.iter().map(|n| lean_deg(t, *n)).fold(0.0, f64::max);
                assert!(
                    lean < 30.0,
                    "{kind} {part}: a corner normal leans {lean:.1}°"
                );
                smooth += usize::from(lean > 1.0);
            }
            if part == "cuerpo" || part == "zapata_y_tubo" {
                assert!(smooth > 0, "{kind} {part}: every face shades flat");
            }
        }
    }
}

#[test]
fn every_port_has_its_anchor_on_its_axis_pointing_to_its_pipe() {
    for (kind, recipe_name, _) in PILOTS {
        let (_, set, _, glb) = pilot(kind, recipe_name);
        let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
        let invert = anchors[ANCLA_SOLERA];
        assert_eq!(
            invert,
            [0.0, 0.0, 0.0],
            "{kind}: the bore invert is the origin"
        );
        let axis_z = set["dn_mm"].as_f64().unwrap() / 2000.0;
        let ports = set["ports"].as_array().unwrap();
        for q in ports {
            let name = q["name"].as_str().unwrap();
            let a = anchors
                .get(name)
                .unwrap_or_else(|| panic!("{kind}: no anchor {name}: {anchors:?}"));
            let azimuth = (a[1] as f64).atan2(a[0] as f64).to_degrees();
            let want = q["azimuth_deg"].as_f64().unwrap();
            let off = (azimuth - want + 540.0).rem_euclid(360.0) - 180.0;
            assert!(
                off.abs() < 0.01,
                "{kind} {name}: at {azimuth}°, port {want}°"
            );
            assert!(
                (a[2] as f64 - axis_z).abs() < 1e-4,
                "{kind} {name}: z {}",
                a[2]
            );
        }
        assert_eq!(
            anchors.len(),
            ports.len() + 1,
            "{kind}: ports plus the invert"
        );
    }
}

#[test]
fn a_pilot_enters_the_manifest_placed_by_its_ports() {
    for (kind, recipe_name, _) in PILOTS {
        let (loaded, set, key, glb) = pilot(kind, recipe_name);
        let entry = bake::baked_entry(&loaded, &key, &set, &glb, &breakdown_of(&key)).unwrap();
        assert!(
            !entry.despiece.is_empty(),
            "{kind}: the breakdown reaches the manifest"
        );
        assert!(
            entry.extras[bake::PLACEMENT_EXTRA].starts_with("puertos"),
            "{kind}: {:?}",
            entry.extras
        );
        assert_eq!(
            entry.dn_mm,
            set["dn_mm"].as_f64().map(|d| d.round() as u32),
            "{kind}"
        );
        assert!(entry.subtipo.is_some(), "{kind}: one subtype per piece");
    }
    let (loaded, set, key, glb) = pilot("compuerta", "build_valve");
    let entry = bake::baked_entry(&loaded, &key, &set, &glb, &breakdown_of(&key)).unwrap();
    assert_eq!(entry.subtipo.as_deref(), Some("compuerta"));
    // The valve counts its two flanges and says why its bolts and gaskets have no number (D24).
    let row = |name: &str| entry.despiece.iter().find(|r| r.name == name).unwrap();
    assert_eq!(row("bridas").quantity, Some(2.0));
    assert_eq!(row("cuerpo").quantity, Some(1.0));
    assert_eq!(row("pernos").quantity, None);
    assert_eq!(
        row("pernos").dn_mm,
        set["dn_mm"].as_f64().map(|d| d.round() as u32)
    );
    assert!(
        row("empaques")
            .reason
            .as_deref()
            .unwrap()
            .contains("catálogo")
    );
    assert!(entry.id.starts_with("agua.valvula-"), "{}", entry.id);
}

/// Bounds of one part's mesh in the piece frame (Z up); the glTF is Y up.
fn part_bounds(glb: &[u8], object: &str) -> ([f64; 3], [f64; 3]) {
    let doc = gltf_json(glb);
    let node = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"].as_str().is_some_and(|s| s.ends_with(object)))
        .unwrap_or_else(|| panic!("no object {object}"));
    let mesh = &doc["meshes"][node["mesh"].as_u64().unwrap() as usize];
    let accessor = mesh["primitives"][0]["attributes"]["POSITION"]
        .as_u64()
        .unwrap() as usize;
    let read = |key: &str| {
        let v = &doc["accessors"][accessor][key];
        let f = |i: usize| v[i].as_f64().unwrap();
        [f(0), -f(2), f(1)]
    };
    let (a, b) = (read("min"), read("max"));
    ([a[0], a[1].min(b[1]), a[2]], [b[0], a[1].max(b[1]), b[2]])
}

/// F20-04: a gate valve whose design declares its box is worked from the ground: the box lid is
/// flush with the ground (rim minus invert) and the guide pipe runs from the bonnet up to the box;
/// the declared box material is the box's, and the breakdown counts the box and the pipe.
#[test]
fn a_declared_valve_box_reaches_the_ground_over_its_guide_pipe() {
    let (loaded, set, key, glb) = pilot("compuerta_caja", "build_valve");
    let ground = set["box_depth_m"].as_f64().unwrap();
    let (box_min, box_max) = part_bounds(&glb, "__caja_valvula");
    assert!((box_max[2] - ground).abs() < 1e-4, "box top {box_max:?}");
    assert!(
        (ground - box_min[2] - set["box_barrel_height_m"].as_f64().unwrap()).abs() < 1e-4,
        "the barrel stands its height under the ground: {box_min:?}"
    );
    let (pipe_min, pipe_max) = part_bounds(&glb, "__tubo_guia");
    assert!((pipe_max[2] - box_min[2]).abs() < 1e-4, "{pipe_max:?}");
    let (_, operator_max) = part_bounds(&glb, "__accionamiento");
    assert!(
        pipe_min[2] < operator_max[2] && operator_max[2] < ground,
        "the operating nut stands inside the guide pipe, under the ground"
    );
    let entry = bake::baked_entry(&loaded, &key, &set, &glb, &breakdown_of(&key)).unwrap();
    let row = |name: &str| entry.despiece.iter().find(|r| r.name == name).unwrap();
    assert_eq!(row("caja_valvula").quantity, Some(1.0));
    assert_eq!(
        row("caja_valvula").material.as_deref(),
        Some("hierro_fundido")
    );
    assert_eq!(row("tubo_guia").material.as_deref(), Some("pvc"));
    let (_, plain_set, plain_key, _) = pilot("compuerta", "build_valve");
    let plain = bake::baked_entry(
        &loaded,
        &plain_key,
        &plain_set,
        &pilot("compuerta", "build_valve").3,
        &breakdown_of(&plain_key),
    )
    .unwrap();
    assert!(
        plain.despiece.iter().all(|r| r.name != "caja_valvula"),
        "without the datum no box is counted"
    );
}

/// Council of 01/12 on F20-04 (Q3): a check valve goes in a chamber and draws no box even when its
/// design declares one, but the breakdown says so instead of keeping quiet.
#[test]
fn a_check_valve_with_a_declared_box_says_it_goes_in_a_chamber() {
    let (loaded, set, key, glb) = pilot("retencion_caja", "build_valve");
    assert_eq!(set["valve_box"], "hierro_fundido");
    let doc = gltf_json(&glb);
    let names: Vec<&str> = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["name"].as_str())
        .collect();
    assert!(
        names
            .iter()
            .all(|n| !n.ends_with("__caja_valvula") && !n.ends_with("__tubo_guia")),
        "{names:?}"
    );
    let entry = bake::baked_entry(&loaded, &key, &set, &glb, &breakdown_of(&key)).unwrap();
    let row = entry
        .despiece
        .iter()
        .find(|r| r.name == "caja_valvula")
        .expect("the declared box has a row");
    assert_eq!(row.quantity, None);
    assert_eq!(
        row.reason.as_deref(),
        Some("caja declarada; la retención va en cámara, no se dibuja")
    );
}

#[test]
fn the_hydrant_column_stands_its_height_over_the_ground() {
    let (_, set, _, glb) = pilot("hidrante", "build_hydrant");
    let model = biblioteca::leer_glb(&glb).unwrap();
    let ground = set["bury_depth_m"].as_f64().unwrap();
    let height = set["height_m"].as_f64().unwrap();
    // The operating nut stands on the cap: 5 cm over the column.
    assert!(
        (model.bbox.max[2] - (ground + height + 0.05)).abs() < 1e-3,
        "top {} vs ground {ground} + height {height}",
        model.bbox.max[2]
    );
}

/// Every fitting of the showcase (`vitrina.plan.json`) has the data its recipe needs: what the
/// screenshots for approval show is what the recipes bake.
#[test]
fn every_fitting_of_the_showcase_bakes() {
    let mut p = Project::new("vitrina", "EPSG:32717");
    redes_core::ingest::import_plan(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &repo().join("tools/blender/piloto/fittings/vitrina.plan.json"),
    )
    .unwrap();
    let recipes: Vec<LoadedRecipe> = [
        "build_elbow",
        "build_tee",
        "build_reducer",
        "build_valve",
        "build_air_valve",
        "build_hydrant",
    ]
    .iter()
    .map(|r| recipe(r))
    .collect();
    let mut baked = 0;
    for n in &p.nodes {
        let Some(r) = recipes.iter().find(|r| r.recipe.applies_to(n)) else {
            continue;
        };
        r.recipe
            .params_for_node(&p, n)
            .unwrap_or_else(|m| panic!("{}: missing {m:?}", n.code));
        baked += 1;
    }
    assert_eq!(baked, 9, "4 fittings, 4 valves and the hydrant");
}

/// The breakdown versioned next to a pilot `.glb` (D24).
fn breakdown_of(key: &str) -> Vec<u8> {
    let path = repo().join(format!("tools/blender/piloto/fittings/{key}.despiece.json"));
    std::fs::read(&path).unwrap_or_else(|_| panic!("no {}: rebake the pilot", path.display()))
}
