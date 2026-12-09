//! Contract of the baked treatment units (F17-07), without Blender.
//!
//! `tools/blender/piloto/plant/` versions one bake per plant recipe: its data parameters
//! (`<recipe>.json`, the demo unit's) and the `.glb` named after the key the current recipe, its
//! modules and its driver give them. If any of them changes, the name no longer matches and the
//! test asks for a rebake (docs/familias/F17-07-planta.md); the rest checks what the viewer and
//! a reviewer rely on: closed solids per part with their own materials, the floor anchor, and one
//! anchor per pipe on the outer face at the pipe invert.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use redes_core::bake::{LoadedRecipe, ParamSet};
use redes_core::biblioteca::{self, ANCLA_SOLERA};
use serde_json::Value as Json;

/// Recipe, the parts it draws and whether its plan is round.
const RECIPES: &[(&str, &[&str], bool)] = &[
    (
        "build_plant_mixer",
        &["losa_fondo", "muros", "caida"],
        false,
    ),
    (
        "build_plant_flocculator",
        &["losa_fondo", "muros", "pantallas"],
        false,
    ),
    (
        "build_plant_sedimentator",
        &[
            "losa_fondo",
            "tolva",
            "muros",
            "pantalla_difusora",
            "canaletas",
            "purga",
        ],
        false,
    ),
    (
        "build_plant_filter",
        &[
            "losa_fondo",
            "muros",
            "falso_fondo",
            "grava",
            "lecho",
            "canaletas",
        ],
        false,
    ),
    (
        "build_plant_contact_tank",
        &["losa_fondo", "muros", "bafles"],
        false,
    ),
    (
        "build_plant_drying_bed",
        &["losa_fondo", "muros", "grava", "arena", "drenes"],
        false,
    ),
    (
        "build_plant_screen",
        &["losa_fondo", "muros", "barras", "rastrillo"],
        false,
    ),
    (
        "build_plant_grit_chamber",
        &[
            "losa_fondo",
            "muros",
            "vertederos",
            "banquetas",
            "compuertas",
            "purga",
        ],
        false,
    ),
    (
        "build_plant_uasb",
        &[
            "losa_fondo",
            "muros",
            "separadores",
            "canaletas",
            "entradas",
        ],
        false,
    ),
    (
        "build_plant_septic_tank",
        &[
            "losa_fondo",
            "muros",
            "tabique",
            "losa_cubierta",
            "tees",
            "registros",
        ],
        false,
    ),
    (
        "build_plant_septic_filter",
        &[
            "losa_fondo",
            "muros",
            "tabique",
            "muro_filtro",
            "losa_cubierta",
            "tees",
            "alimentacion_filtro",
            "medio_filtrante",
            "registros",
        ],
        false,
    ),
    (
        "build_plant_imhoff_tank",
        &["tolva", "muros", "sedimentador", "purga_lodos"],
        false,
    ),
    (
        "build_plant_clarifier",
        &[
            "losa_fondo",
            "muros",
            "columna",
            "canaleta",
            "campana",
            "puente",
            "purga",
        ],
        true,
    ),
    (
        "build_plant_trickling_filter",
        &[
            "losa_fondo",
            "muros",
            "falso_fondo",
            "medio_a_mano",
            "medio_filtrante",
            "distribuidor",
            "pozos_ventilacion",
        ],
        true,
    ),
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn recipe(name: &str) -> LoadedRecipe {
    LoadedRecipe::load(&repo().join(format!("tools/blender/{name}.receta.json")))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn pilot(name: &str) -> (ParamSet, Vec<u8>) {
    let loaded = recipe(name);
    let dir = repo().join("tools/blender/piloto/plant");
    let text = std::fs::read_to_string(dir.join(format!("{name}.json"))).unwrap();
    let given: ParamSet = serde_json::from_str(&text).unwrap();
    let set = loaded
        .recipe
        .params_from_given(&given)
        .unwrap_or_else(|m| panic!("{name}: the pilot lacks {m:?}"));
    let key = loaded.key(&set);
    let glb = std::fs::read(dir.join(format!("{key}.glb"))).unwrap_or_else(|_| {
        panic!(
            "no tools/blender/piloto/plant/{key}.glb: {name} or plant_units.py changed, rebake the \
             pilot with\nredes biblioteca hornear --receta tools/blender/{name}.receta.json \
             --parametros tools/blender/piloto/plant/{name}.json --carpeta <tmp> --sin-blend\n\
             and copy <tmp>/biblioteca/horneado/{key}.glb there"
        )
    });
    (set, glb)
}

fn gltf_json(glb: &[u8]) -> Json {
    let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&glb[20..20 + len]).unwrap()
}

fn num(set: &ParamSet, key: &str) -> f64 {
    set[key]
        .as_f64()
        .unwrap_or_else(|| panic!("{key}: {:?}", set[key]))
}

#[test]
fn every_pilot_is_one_closed_solid_per_part_with_its_materials() {
    for (name, parts, _) in RECIPES {
        let (set, glb) = pilot(name);
        let doc = gltf_json(&glb);
        let found: BTreeSet<&str> = doc["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n.get("mesh").is_some())
            .map(|n| n["extras"]["redes_parte"].as_str().unwrap())
            .collect();
        assert_eq!(found, parts.iter().copied().collect(), "{name}");

        let measured = biblioteca::cantidades_glb(&glb).unwrap();
        assert!(
            measured.cerrada(),
            "{name}: {} open edges",
            measured.aristas_abiertas
        );
        for (material, volume) in &measured.por_material {
            assert!(
                *volume > 0.0,
                "{name} {material}: {volume} m3, outward faces"
            );
        }
        let body = set
            .get("body_material")
            .or_else(|| set.get("channel_material"))
            .and_then(Json::as_str)
            // F20-07: the screen channel has no material a source gives; it is drawn `sin_dato`.
            .unwrap_or("sin_dato");
        assert!(
            measured.por_material.contains_key(body),
            "{name}: {:?}",
            measured.por_material.keys()
        );
    }
}

#[test]
fn the_filter_layers_stack_in_order_with_their_own_materials() {
    let (set, glb) = pilot("build_plant_filter");
    let measured = biblioteca::cantidades_glb(&glb).unwrap();
    for material in [
        set["bed_material"].as_str().unwrap(),
        set["gravel_material"].as_str().unwrap(),
    ] {
        assert!(measured.por_material.contains_key(material), "{material}");
    }
    // F20-06: no source gives the false floor or trough material; it stays `—`, never invented.
    assert!(set["false_floor_material"].is_null());
    assert!(set["trough_material"].is_null());
    assert!(
        !measured.por_material.contains_key("polietileno"),
        "{:?}",
        measured.por_material.keys()
    );
    let model = biblioteca::leer_glb(&glb).unwrap();
    let height = num(&set, "floor_thickness_m") + num(&set, "height_m");
    assert!(
        (model.bbox.max[2] as f64 - height).abs() < 1e-4,
        "walls end at the declared total height: {}",
        model.bbox.max[2]
    );
}

/// F20-07b step 4: the distributor turns inside the filter, so nothing of the piece rises over the
/// declared wall top nor, but for the ventilation wells, leaves the outer face of its wall.
#[test]
fn the_trickling_filter_keeps_its_arms_inside_its_wall() {
    let (set, glb) = pilot("build_plant_trickling_filter");
    let model = biblioteca::leer_glb(&glb).unwrap();
    let top = num(&set, "floor_thickness_m") + num(&set, "height_m");
    assert!(
        (model.bbox.max[2] as f64 - top).abs() < 1e-4,
        "the wall top is the highest point: {}",
        model.bbox.max[2]
    );
    let outer = num(&set, "inner_diameter_m") / 2.0 + num(&set, "wall_thickness_m");
    let mut reach: f64 = 0.0;
    for part in [
        "losa_fondo",
        "muros",
        "falso_fondo",
        "medio_filtrante",
        "distribuidor",
    ] {
        for [x, _, z] in part_vec3(&glb, part, "POSITION") {
            reach = reach.max(x.hypot(z));
        }
    }
    assert!((reach - outer).abs() < 1e-4, "{reach} vs {outer}");
}

/// F20-07d (D92): the design's two ventilation wells stand against the outer face of the
/// wall at the two ends of the central channel, along X (OS.090 5.5.4.10, p. 52).
#[test]
fn the_trickling_filter_vent_wells_stand_at_the_ends_of_its_central_channel() {
    let (set, glb) = pilot("build_plant_trickling_filter");
    assert_eq!(num(&set, "vent_well_count"), 2.0);
    let outer = num(&set, "inner_diameter_m") / 2.0 + num(&set, "wall_thickness_m");
    let (size, wall) = (num(&set, "vent_well_size_m"), num(&set, "vent_well_wall_m"));
    let points = part_vec3(&glb, "pozos_ventilacion", "POSITION");
    let xs = points.iter().map(|p| p[0]);
    let (min_x, max_x) = xs.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
    let far = outer + 2.0 * wall + size;
    assert!(
        (max_x - far).abs() < 1e-4 && (min_x + far).abs() < 1e-4,
        "{min_x} {max_x}"
    );
    for [x, _, z] in &points {
        // glTF is Y up: the plan is (x, -z).
        assert!(
            z.abs() <= size / 2.0 + wall + 1e-4,
            "off the channel axis: {z}"
        );
        assert!(x.abs() >= outer - 1e-4, "inside the wall: {x}");
    }
}

/// F20-07d: a round wall shades smooth around its axis, so it reads as one surface and not
/// as its segments, and keeps its rims sharp: every vertex normal of the wall is radial (on the
/// faces) or vertical (on the caps), never averaged across a rim.
#[test]
fn round_walls_shade_smooth_around_their_axis_and_sharp_at_their_rims() {
    for (name, _, round) in RECIPES {
        if !round {
            continue;
        }
        let (_, glb) = pilot(name);
        let positions = part_vec3(&glb, "muros", "POSITION");
        let normals = part_vec3(&glb, "muros", "NORMAL");
        assert_eq!(positions.len(), normals.len(), "{name}");
        for ([x, _, z], [nx, ny, nz]) in positions.iter().zip(&normals) {
            if ny.abs() > 1.0 - 1e-3 {
                continue;
            }
            assert!(
                ny.abs() < 1e-3,
                "{name}: a normal across a rim {nx} {ny} {nz}"
            );
            let off_radial = (x * nz - z * nx).abs() / x.hypot(*z);
            assert!(
                off_radial < 1e-3,
                "{name}: a faceted normal at ({x}, {z}): {off_radial}"
            );
        }
    }
}

/// The (x, y, z) of an attribute of the mesh of a part, as the `.glb` stores it (Y up).
fn part_vec3(glb: &[u8], part: &str, attribute: &str) -> Vec<[f64; 3]> {
    let doc = gltf_json(glb);
    let json_len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let bin = &glb[20 + json_len + 8..];
    let node = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n.get("mesh").is_some() && n["extras"]["redes_parte"] == part)
        .unwrap_or_else(|| panic!("no part {part}"));
    let mesh = &doc["meshes"][node["mesh"].as_u64().unwrap() as usize];
    let mut out = Vec::new();
    for primitive in mesh["primitives"].as_array().unwrap() {
        let accessor =
            &doc["accessors"][primitive["attributes"][attribute].as_u64().unwrap() as usize];
        let view = &doc["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
            + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        for k in 0..accessor["count"].as_u64().unwrap() as usize {
            let at = |i: usize| {
                let o = start + 12 * k + 4 * i;
                f32::from_le_bytes(bin[o..o + 4].try_into().unwrap()) as f64
            };
            out.push([at(0), at(1), at(2)]);
        }
    }
    out
}

#[test]
fn every_pilot_sits_its_floor_anchor_on_the_slab() {
    for (name, _, _) in RECIPES {
        let (set, glb) = pilot(name);
        let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
        let floor = anchors[ANCLA_SOLERA];
        let slab = num(&set, "floor_thickness_m");
        assert!((floor[2] as f64 - slab).abs() < 1e-5, "{name}: {floor:?}");
        assert!(floor[0].abs() < 1e-6 && floor[1].abs() < 1e-6, "{name}");
        let model = biblioteca::leer_glb(&glb).unwrap();
        assert!(
            model.bbox.min[2] <= 1e-5,
            "{name}: the slab underside is z = 0 or a hopper goes below it"
        );
    }
}

#[test]
fn every_pilot_has_one_anchor_per_pipe_on_its_outer_face() {
    for (name, _, round) in RECIPES {
        let (set, glb) = pilot(name);
        let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
        let pipes = set["connections"].as_array().unwrap();
        assert_eq!(
            anchors.len(),
            pipes.len() + 1,
            "{name}: pipes plus the floor"
        );
        let slab = num(&set, "floor_thickness_m");
        let t = num(&set, "wall_thickness_m");
        for c in pipes {
            let pipe = c["name"].as_str().unwrap();
            let a = anchors
                .get(pipe)
                .unwrap_or_else(|| panic!("{name}: no anchor {pipe}: {anchors:?}"));
            let rise = c["invert_rise_m"].as_f64().unwrap();
            assert!(
                (a[2] as f64 - (slab + rise)).abs() < 1e-4,
                "{name} {pipe}: {a:?}"
            );
            let (x, y) = (a[0] as f64, a[1] as f64);
            if *round {
                let r = num(&set, "inner_diameter_m") / 2.0 + t;
                assert!((x.hypot(y) - r).abs() < 1e-4, "{name} {pipe}: {a:?}");
            } else {
                let (hx, hy) = match set.get("channel_length_m") {
                    Some(l) => (l.as_f64().unwrap() / 2.0, num(&set, "width_m") / 2.0 + t),
                    None => (
                        num(&set, "length_m") / 2.0 + t,
                        num(&set, "width_m") / 2.0 + t,
                    ),
                };
                let on_face = (x.abs() - hx).abs() < 1e-4 || (y.abs() - hy).abs() < 1e-4;
                assert!(on_face, "{name} {pipe}: {a:?} not on {hx} x {hy}");
            }
        }
    }
}

#[test]
fn every_plant_recipe_agrees_with_the_registry() {
    for (name, _, _) in RECIPES {
        let r = recipe(name);
        assert_eq!(r.recipe.unit_mismatches(), Vec::<String>::new(), "{name}");
        assert_eq!(
            r.recipe.modules,
            vec!["plant_units.py".to_string()],
            "{name}"
        );
    }
}

#[test]
fn every_demo_treatment_unit_has_the_data_to_bake_on_its_floor() {
    let p = redes_core::demo_cadena::cadena().unwrap();
    // F20-13b: every plant recipe has a unit in the demo, the hamlets' septic, FAFA and Imhoff too,
    // and the trickling filter's hamlet since F20-07b step 4.
    for (name, _, _) in RECIPES {
        let r = recipe(name);
        let units: Vec<_> = p.nodes.iter().filter(|n| r.recipe.applies_to(n)).collect();
        assert!(!units.is_empty(), "{name}: a unit of the demo");
        for n in units {
            r.recipe
                .params_for_node(&p, n)
                .unwrap_or_else(|m| panic!("{}: missing {m:?}", n.code));
            assert!(n.num("espesor_pared").is_some(), "{}", n.code);
            assert!(n.datos.is_empty(), "{}: {:?}", n.code, n.datos.keys());
            let floor = n
                .num("cota_fondo")
                .or(n.num("cota_umbral"))
                .or(n.num("cota_piso"))
                .unwrap();
            assert_eq!(n.z_invert, floor, "{}: the piece sits on the floor", n.code);
        }
    }
}

#[test]
fn a_unit_without_a_datum_is_not_baked_and_says_what_it_lacks() {
    let mut p = redes_core::demo_cadena::cadena().unwrap();
    let r = recipe("build_plant_sedimentator");
    let n = p.node_by_code_mut("SD-001").unwrap();
    n.attrs.remove("espesor_pared");
    n.attrs.remove("tirante");
    let n = p.node_by_code("SD-001").unwrap();
    assert_eq!(
        r.recipe.params_for_node(&p, n).unwrap_err(),
        vec!["espesor_pared".to_string(), "tirante".to_string()]
    );
}
