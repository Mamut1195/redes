//! The last nine objects of the chain demo with their own recipe (F20-08b), without Blender.
//!
//! `tools/blender/piloto/chain/` versions one bake per new recipe: its data parameters (the demo
//! object's) and the `.glb` and `.despiece.json` named after the key. If a recipe, its module or
//! the driver changes, the name no longer matches and the test asks for a rebake. The rest checks
//! what the viewer and a reviewer rely on, and that no size is ever filled in: a design without
//! one keeps the fallback piece and says which datum it lacks.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use redes_core::bake::{LoadedRecipe, ParamSet};
use redes_core::biblioteca::{self, ANCLA_SOLERA};
use redes_core::breakdown::{self, Component, Measure, SourceKind, SourceTerm};
use redes_core::demo_cadena::cadena;
use redes_core::recipe_params::{ORIGIN_RECIPE_CITED, ParamSource};
use serde_json::Value as Json;

/// Pilot parameter file, its recipe, the parts the piece draws and the demo objects it bakes.
const PILOTS: &[(&str, &str, &[&str], &[&str])] = &[
    (
        "build_plant_screen_manual",
        "build_plant_screen",
        &["losa_fondo", "muros", "barras", "plataforma"],
        &["RJ-001"],
    ),
    (
        "build_purge_valve",
        "build_purge_valve",
        &["te", "cuerpo", "accionamiento"],
        &["VL-002"],
    ),
    (
        "build_parshall_flume",
        "build_parshall_flume",
        &["losa_fondo", "muros"],
        &["AF-001"],
    ),
    (
        "build_disinfection",
        "build_disinfection",
        &["losa", "tanque", "bombas"],
        &["DI-001"],
    ),
    (
        "build_shed",
        "build_shed",
        &["muros", "cubierta"],
        &["CS-001", "CS-002"],
    ),
    (
        "build_tank",
        "build_tank",
        &["losa_fondo", "muro", "cubierta"],
        &["TQ-002"],
    ),
    (
        "build_tank_accesorios",
        "build_tank",
        &[
            "losa_fondo",
            "muro",
            "cubierta",
            "escalera",
            "brocal",
            "tapa_acceso",
            "ventilacion",
            "rebose",
            "desague",
        ],
        &[],
    ),
    ("build_pond", "build_pond", &["bordos", "agua"], &["LG-001"]),
    (
        "build_outfall",
        "build_outfall",
        &["cabezal", "zampeado"],
        &["DS-001"],
    ),
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn recipe(name: &str) -> LoadedRecipe {
    LoadedRecipe::load(&repo().join(format!("tools/blender/{name}.receta.json")))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn all_recipes() -> Vec<LoadedRecipe> {
    let dir = repo().join("tools/blender");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".receta.json"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| LoadedRecipe::load(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())))
        .collect()
}

struct Pilot {
    set: ParamSet,
    glb: Vec<u8>,
    rows: Vec<Component>,
}

fn pilot(file: &str, recipe_name: &str) -> Pilot {
    let loaded = recipe(recipe_name);
    let dir = repo().join("tools/blender/piloto/chain");
    let text = std::fs::read_to_string(dir.join(format!("{file}.json"))).unwrap();
    let given: ParamSet = serde_json::from_str(&text).unwrap();
    let set = loaded
        .recipe
        .params_from_given(&given)
        .unwrap_or_else(|m| panic!("{file}: the pilot lacks {m:?}"));
    let key = loaded.key(&set);
    let read = |ext: &str| {
        std::fs::read(dir.join(format!("{key}.{ext}"))).unwrap_or_else(|_| {
            panic!(
                "no tools/blender/piloto/chain/{key}.{ext}: {recipe_name} or its module changed, \
                 rebake the pilot with\nredes biblioteca hornear --receta \
                 tools/blender/{recipe_name}.receta.json --parametros \
                 tools/blender/piloto/chain/{file}.json --carpeta <tmp> --sin-blend\n\
                 and copy <tmp>/biblioteca/horneado/{key}.glb and {key}.despiece.json there"
            )
        })
    };
    let glb = read("glb");
    let rows = breakdown::read_piece_breakdown(&read("despiece.json"), &loaded.recipe.breakdown)
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    Pilot { set, glb, rows }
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

fn row<'a>(rows: &'a [Component], name: &str) -> &'a Component {
    rows.iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no {name} in {rows:?}"))
}

/// The acceptance of F20-08b: every object of the chain (90 of 90) has a recipe that draws it
/// and the data it asks for, so nothing is left with the fallback piece.
#[test]
fn every_object_of_the_chain_demo_has_a_recipe_with_its_data() {
    let p = cadena().unwrap();
    let recipes = all_recipes();
    let mut drawn = 0;
    let mut left_out = Vec::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let applying: Vec<_> = recipes.iter().filter(|r| r.recipe.applies_to(n)).collect();
        match applying.as_slice() {
            [] => left_out.push(format!("{}: no recipe", n.code)),
            [r] => match r.recipe.params_for_node(&p, n) {
                Ok(_) => drawn += 1,
                Err(m) => left_out.push(format!("{}: {} lacks {m:?}", n.code, r.name)),
            },
            many => left_out.push(format!("{}: {} recipes", n.code, many.len())),
        }
    }
    for l in p.links.iter().filter(|l| !l.deleted) {
        match recipes.iter().find(|r| r.recipe.applies_to_link(l)) {
            Some(r) => match r.recipe.params_for_link(&p, l) {
                Ok(_) => drawn += 1,
                Err(m) => left_out.push(format!("{}: {} lacks {m:?}", l.code, r.name)),
            },
            None => left_out.push(format!("{}: no recipe", l.code)),
        }
    }
    assert!(left_out.is_empty(), "{left_out:?}");
    // 90 objects up to F20-08b; F20-13b adds the northern branch (10) and the hamlets (15), and
    // F20-07b step 4 the trickling filter's hamlet (5).
    assert_eq!(drawn, 120);
}

#[test]
fn every_pilot_draws_its_parts_as_closed_solids_with_their_breakdown() {
    for (file, recipe_name, parts, _) in PILOTS {
        let Pilot { glb, rows, .. } = pilot(file, recipe_name);
        let doc = gltf_json(&glb);
        let found: BTreeSet<&str> = doc["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n.get("mesh").is_some())
            .map(|n| n["extras"]["redes_parte"].as_str().unwrap())
            .collect();
        assert_eq!(found, parts.iter().copied().collect(), "{file}");
        let measured = biblioteca::cantidades_glb(&glb).unwrap();
        assert!(
            measured.cerrada(),
            "{file}: {} open edges",
            measured.aristas_abiertas
        );
        for (material, volume) in &measured.por_material {
            assert!(*volume > 0.0, "{file} {material}: {volume} m3");
        }
        for r in &rows {
            match r.quantity {
                Some(q) => assert!(q > 0.0, "{file}: {r:?}"),
                None => assert!(r.reason.is_some(), "{file}: a `—` says why: {r:?}"),
            }
        }
        // The breakdown measures the drawn concrete: same volume as the .glb.
        let concrete: f64 = rows
            .iter()
            .filter(|r| r.unit == "m3" && r.material.as_deref() == Some("hormigon"))
            .filter_map(|r| r.quantity)
            .sum();
        if let Some(drawn) = measured.por_material.get("hormigon") {
            assert!(
                (concrete - drawn).abs() < 1e-3,
                "{file}: breakdown {concrete} m3 vs .glb {drawn} m3"
            );
        }
    }
}

#[test]
fn every_pilot_has_its_floor_anchor_and_one_anchor_per_pipe() {
    for (file, recipe_name, _, _) in PILOTS {
        let Pilot { set, glb, .. } = pilot(file, recipe_name);
        let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
        assert!(anchors.contains_key(ANCLA_SOLERA), "{file}: {anchors:?}");
        let pipes = set
            .get("connections")
            .or_else(|| set.get("ports"))
            .and_then(Json::as_array)
            .cloned()
            .unwrap_or_default();
        assert_eq!(anchors.len(), pipes.len() + 1, "{file}: {anchors:?}");
        for c in &pipes {
            let name = c["name"].as_str().unwrap();
            assert!(anchors.contains_key(name), "{file}: no anchor {name}");
        }
    }
}

/// RD-M7c (D31): every recipe that lists where its shapes come from names, on each component it
/// measures, the shapes behind that measure; a component whose measure is all design data no
/// longer cites the recipe.
#[test]
fn every_measured_recipe_component_names_its_shapes() {
    let mut named = 0;
    for loaded in all_recipes() {
        let r = &loaded.recipe;
        if !r.params.values().any(|s| matches!(s, ParamSource::Origins)) {
            continue;
        }
        for (name, item) in &r.breakdown {
            let measured = matches!(item.measure, Measure::Volume | Measure::Pieces);
            if measured
                && item
                    .sources
                    .contains(&SourceTerm::Named(SourceKind::Recipe))
            {
                assert!(!item.shape_params.is_empty(), "{}: {name}", r.family);
                named += 1;
            }
        }
    }
    assert!(named >= 62, "{named} components name their shapes");
}

/// RD-M7c: a pilot's row cites the documents of its recipe's shapes instead of «fuente: receta»
/// when one of them has a source.
#[test]
fn a_pilot_row_cites_the_documents_behind_its_shapes() {
    let mut cited = 0;
    for (file, recipe_name, _, _) in PILOTS {
        let loaded = recipe(recipe_name);
        let Pilot { set, mut rows, .. } = pilot(file, recipe_name);
        let origins = set.get("origins").and_then(Json::as_object);
        breakdown::cite_recipe_shapes(&mut rows, &loaded.recipe.breakdown, origins);
        for r in &rows {
            let (Some(item), Some(source)) =
                (loaded.recipe.breakdown.get(&r.name), r.source.as_deref())
            else {
                continue;
            };
            let has_cited_shape = item.shape_params.iter().any(|s| {
                origins
                    .and_then(|o| o.get(s))
                    .and_then(Json::as_str)
                    .is_some_and(|o| o.starts_with(ORIGIN_RECIPE_CITED))
            });
            if has_cited_shape {
                assert!(
                    source.contains(breakdown::RECIPE_CITED_LABEL),
                    "{file} {}: {source}",
                    r.name
                );
                cited += 1;
            }
        }
    }
    assert!(cited > 0, "some pilot row cites a document");
}

/// RD-M7e: the floor slab of a unit is a box `floor_thickness_m` thick, a shape of its recipe
/// (`plant_units.box(…, 0, ft)` in every builder); its row names that shape and cites the recipe
/// instead of saying the design gave it. The settler's slab is also cut around its hopper.
#[test]
fn a_slab_whose_thickness_is_a_recipe_shape_names_it() {
    let mut slabs = 0;
    for loaded in all_recipes() {
        let r = &loaded.recipe;
        let thickness_is_shape = matches!(
            r.params.get("floor_thickness_m"),
            Some(ParamSource::Shape { .. })
        );
        let Some(slab) = r.breakdown.get("losa_fondo") else {
            continue;
        };
        if !thickness_is_shape {
            continue;
        }
        assert!(
            slab.sources
                .contains(&SourceTerm::Named(SourceKind::Recipe)),
            "{}: losa_fondo cites only the design",
            r.family
        );
        assert!(
            slab.shape_params.iter().any(|s| s == "floor_thickness_m"),
            "{}: losa_fondo does not name floor_thickness_m",
            r.family
        );
        slabs += 1;
    }
    assert!(slabs >= 12, "{slabs} slabs read floor_thickness_m");
}

/// RD-M7e: the other plant components whose volume or count a recipe shape fixes, read in their
/// builders: the settler's slab is cut around its hopper and the hopper is all shapes; the
/// settler's launders, the UASB's separators and the filter's troughs are as many as a shape
/// says; the false floor, the weirs and the drop ramp are as thick or as long as one.
#[test]
fn a_plant_component_whose_measure_a_recipe_shape_fixes_names_it() {
    let expected: [(&str, &str, &[&str]); 8] = [
        (
            "build_plant_sedimentator",
            "losa_fondo",
            &["floor_thickness_m", "hopper_length_m"],
        ),
        (
            "build_plant_sedimentator",
            "tolva",
            &[
                "floor_thickness_m",
                "hopper_length_m",
                "hopper_depth_m",
                "hopper_bottom_m",
            ],
        ),
        ("build_plant_sedimentator", "canaletas", &["launder_count"]),
        ("build_plant_uasb", "separadores", &["hoods_per_chamber"]),
        (
            "build_plant_filter",
            "falso_fondo",
            &["false_floor_thickness_m"],
        ),
        ("build_plant_filter", "canaletas", &["troughs_per_cell"]),
        (
            "build_plant_grit_chamber",
            "vertederos",
            &["weir_thickness_m"],
        ),
        ("build_plant_mixer", "caida", &["drop_run_m"]),
    ];
    for (name, component, shapes) in expected {
        let loaded = recipe(name);
        let item = &loaded.recipe.breakdown[component];
        assert_eq!(item.shape_params, shapes, "{name} {component}");
        assert!(
            item.sources
                .contains(&SourceTerm::Named(SourceKind::Recipe)),
            "{name} {component}: cites only the design"
        );
    }
}

#[test]
fn every_new_recipe_agrees_with_the_registry() {
    let names: BTreeSet<&str> = PILOTS.iter().map(|(_, r, _, _)| *r).collect();
    for name in names {
        assert_eq!(
            recipe(name).recipe.unit_mismatches(),
            Vec::<String>::new(),
            "{name}"
        );
    }
}

#[test]
fn every_demo_object_of_a_new_recipe_has_its_data_as_attributes() {
    let p = cadena().unwrap();
    for (file, recipe_name, _, codes) in PILOTS {
        let r = recipe(recipe_name);
        for code in *codes {
            let n = p.node_by_code(code).unwrap();
            assert!(r.recipe.applies_to(n), "{file}: {code}");
            r.recipe
                .params_for_node(&p, n)
                .unwrap_or_else(|m| panic!("{code}: missing {m:?}"));
            assert!(n.datos.is_empty(), "{code}: {:?}", n.datos.keys());
        }
    }
}

#[test]
fn the_parshall_takes_its_table_row_as_declared_and_never_works_it_out() {
    let mut p = cadena().unwrap();
    let r = recipe("build_parshall_flume");
    let flume = p.node_by_code("AF-001").unwrap();
    assert_eq!(flume.num("longitud_convergente"), Some(1.343));
    assert_eq!(flume.num("cota_umbral"), Some(flume.z_invert));
    p.node_by_code_mut("AF-001")
        .unwrap()
        .attrs
        .remove("desnivel_salida");
    let flume = p.node_by_code("AF-001").unwrap();
    assert_eq!(
        r.recipe.params_for_node(&p, flume).unwrap_err(),
        vec!["desnivel_salida".to_string()]
    );

    let Pilot { set, glb, .. } = pilot("build_parshall_flume", "build_parshall_flume");
    let model = biblioteca::leer_glb(&glb).unwrap();
    let crest = num(&set, "floor_thickness_m");
    let walls = crest + num(&set, "wall_height_m");
    assert!(
        (model.bbox.max[2] as f64 - walls).abs() < 1e-4,
        "{:?} {:?}",
        model.bbox.min,
        model.bbox.max
    );
    // The slab under the throat dips the table's N below the crest.
    let dip = -num(&set, "throat_drop_m");
    assert!(
        (model.bbox.min[2] as f64 - dip).abs() < 1e-4,
        "{:?} {:?}",
        model.bbox.min,
        model.bbox.max
    );
    let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
    assert!((anchors[ANCLA_SOLERA][2] as f64 - crest).abs() < 1e-5);
}

#[test]
fn the_disinfection_unit_is_never_sized_from_its_capacity() {
    let mut p = cadena().unwrap();
    let r = recipe("build_disinfection");
    let n = p.node_by_code_mut("DI-001").unwrap();
    n.attrs.remove("diametro_tanque");
    n.attrs.remove("altura_tanque");
    assert!(n.num("capacidad_tanque").is_some(), "the capacity stays");
    let n = p.node_by_code("DI-001").unwrap();
    assert_eq!(
        r.recipe.params_for_node(&p, n).unwrap_err(),
        vec!["altura_tanque".to_string(), "diametro_tanque".to_string()]
    );

    let Pilot { set, rows, .. } = pilot("build_disinfection", "build_disinfection");
    let pumps = row(&rows, "bombas");
    assert_eq!(pumps.quantity, Some(num(&set, "pump_count")));
    assert!(pumps.description.contains("sin ficha del fabricante"));
    assert_eq!(row(&rows, "tanque").quantity, Some(1.0));
    assert_eq!(row(&rows, "linea_dosificacion").quantity, None);
}

#[test]
fn the_buildings_tank_pond_and_outfall_stand_to_their_declared_heights() {
    let Pilot { set, glb, rows } = pilot("build_shed", "build_shed");
    let model = biblioteca::leer_glb(&glb).unwrap();
    assert!((model.bbox.max[2] as f64 - num(&set, "height_m")).abs() < 1e-4);
    assert!(
        model.bbox.min[2].abs() < 1e-5,
        "the walls stand on the floor"
    );
    assert_eq!(row(&rows, "vanos").quantity, None);
    assert_eq!(row(&rows, "contrapiso").quantity, None);

    let Pilot { set, glb, .. } = pilot("build_tank", "build_tank");
    let model = biblioteca::leer_glb(&glb).unwrap();
    let top = num(&set, "floor_thickness_m") + num(&set, "height_m");
    assert!((model.bbox.max[2] as f64 - top).abs() < 1e-4);
    let outer = num(&set, "inner_diameter_m") / 2.0 + num(&set, "wall_thickness_m");
    assert!(
        (model.bbox.max[0] as f64 - outer).abs() < 1e-3,
        "{:?} {:?}",
        model.bbox.min,
        model.bbox.max
    );

    let Pilot { set, glb, rows } = pilot("build_pond", "build_pond");
    let model = biblioteca::leer_glb(&glb).unwrap();
    let crest = num(&set, "bed_thickness_m") + num(&set, "depth_m");
    assert!((model.bbox.max[2] as f64 - crest).abs() < 1e-4);
    let half = num(&set, "length_m") / 2.0 + num(&set, "crest_width_m");
    assert!(
        (model.bbox.max[0] as f64 - half).abs() < 1e-4,
        "{:?} {:?}",
        model.bbox.min,
        model.bbox.max
    );
    assert!(
        rows.iter().all(|r| r.quantity.is_none()),
        "the embankment is earthwork (D4) and the lining is not declared: {rows:?}"
    );

    let Pilot { set, glb, .. } = pilot("build_outfall", "build_outfall");
    let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
    let pipe = &set["connections"][0];
    let a = anchors[pipe["name"].as_str().unwrap()];
    let back = num(&set, "headwall_thickness_m");
    assert!(
        ((a[0] as f64).hypot(a[1] as f64) - back).abs() < 1e-4,
        "{a:?}"
    );
    let toward = pipe["azimuth_deg"].as_f64().unwrap().to_radians();
    assert!(
        (a[0] as f64 * toward.cos() + a[1] as f64 * toward.sin()) > 0.0,
        "the wall faces the pipe: {a:?}"
    );
}

#[test]
fn the_purge_valve_sits_on_its_main_with_its_own_dn() {
    let Pilot { set, glb, rows } = pilot("build_purge_valve", "build_purge_valve");
    let main = set["ports"][0]["dn_mm"].as_f64().unwrap();
    let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
    for port in set["ports"].as_array().unwrap() {
        let a = anchors[port["name"].as_str().unwrap()];
        assert!((a[2] as f64 - main / 2000.0).abs() < 1e-5, "{a:?}");
    }
    assert_eq!(row(&rows, "cuerpo").dn_mm, Some(num(&set, "dn_mm") as u32));
    assert_eq!(row(&rows, "tuberia_desague").quantity, None);
    let p = cadena().unwrap();
    let valve = p.node_by_code("VL-002").unwrap();
    assert!(redes_core::pieces::sits_on_a_main(valve));
}

/// Council of 01/12 on F20-08 (Q2): the tank bakes only with the overflow level the registry
/// requires; without it the object keeps its fallback piece and the bake names `cota_rebose`.
#[test]
fn a_tank_without_its_overflow_level_is_not_baked_and_names_the_key() {
    let mut p = cadena().unwrap();
    let r = recipe("build_tank");
    let n = p.node_by_code_mut("TQ-002").unwrap();
    n.attrs.remove("cota_rebose");
    let n = p.node_by_code("TQ-002").unwrap();
    assert_eq!(
        r.recipe.params_for_node(&p, n).unwrap_err(),
        vec!["cota_rebose".to_string()]
    );

    let dir = repo().join("tools/blender/piloto/chain");
    let mut given: ParamSet =
        serde_json::from_str(&std::fs::read_to_string(dir.join("build_tank.json")).unwrap())
            .unwrap();
    given.remove("overflow_rise_m");
    assert_eq!(
        r.recipe.params_from_given(&given).unwrap_err(),
        vec!["overflow_rise_m".to_string()]
    );
}

/// Council of 01/12 on F20-08: where the accessories go around the tank is a drawing placement,
/// not a measure of the work, so it is never listed as an amber shape.
#[test]
fn the_tank_accessories_placement_is_a_drawing_choice_not_an_amber_shape() {
    let Pilot { set, .. } = pilot("build_tank_accesorios", "build_tank");
    let origins = set["origins"].as_object().unwrap();
    for placement in ["accessory_azimuth_deg", "drain_offset_deg"] {
        assert!(!origins.contains_key(placement), "{placement}: {origins:?}");
    }
    assert!(origins.contains_key("ladder_width_m"), "{origins:?}");
}

/// F20-08: a tank draws and counts its ladder, hatch, vent, overflow and drain, and counts its
/// level indicator, only when the design declares them; otherwise each is `—` naming the datum.
#[test]
fn tank_accessories_appear_only_when_the_design_declares_them() {
    const ACCESSORIES: [(&str, &str); 7] = [
        ("escalera", "material_escalera"),
        ("brocal", "lado_tapa_acceso"),
        ("tapa_acceso", "lado_tapa_acceso"),
        ("ventilacion", "dn_ventilacion"),
        ("rebose", "dn_rebose"),
        ("desague", "dn_desague"),
        ("indicador_nivel", "indicador_nivel"),
    ];
    let Pilot { rows, .. } = pilot("build_tank", "build_tank");
    for (name, key) in ACCESSORIES {
        let r = row(&rows, name);
        assert_eq!(r.quantity, None, "{name}");
        assert!(
            r.reason.as_deref().is_some_and(|m| m.contains(key)),
            "{name}: {r:?}"
        );
    }

    let Pilot { set, rows, .. } = pilot("build_tank_accesorios", "build_tank");
    for (name, _) in ACCESSORIES {
        let r = row(&rows, name);
        assert!(r.quantity.is_some_and(|q| q > 0.0), "{name}: {r:?}");
        assert_eq!(r.reason, None, "{name}");
    }
    assert_eq!(row(&rows, "indicador_nivel").quantity, Some(1.0));
    assert_eq!(
        row(&rows, "ventilacion").dn_mm,
        Some(num(&set, "vent_dn_mm") as u32)
    );
    assert_eq!(
        row(&rows, "escalera").material.as_deref(),
        set["ladder_material"].as_str()
    );
    for unsourced in ["tapa_acceso", "ventilacion", "rebose", "desague"] {
        assert_eq!(row(&rows, unsourced).material, None, "{unsourced}");
    }
}

/// F20-13b: the chain demo turns its northern branch with elbows and a tee of the manufacturer's
/// catalogue, so each one bakes from a published row (the angle of the elbow included) and its
/// pipes from the row of their class; the rest of the water network keeps its own DN, with none.
#[test]
fn the_northern_branch_turns_with_fittings_of_its_catalogue() {
    let p = cadena().unwrap();
    let elbow = recipe("build_elbow");
    let tee = recipe("build_tee");
    for (code, r, angle) in [
        ("AX-001", &elbow, Some(90.0)),
        ("AX-002", &tee, None),
        ("AX-003", &elbow, Some(45.0)),
    ] {
        let n = p.node_by_code(code).unwrap();
        assert!(r.recipe.applies_to(n), "{code}");
        let line = r.recipe.catalogue_source_for_node(&p, n).unwrap();
        assert!(
            line.as_ref().is_ok_and(|l| l.contains("Plastigama")),
            "{code}: {line:?}"
        );
        let set = r.recipe.params_for_node(&p, n).unwrap();
        if let Some(angle) = angle {
            assert_eq!(set["angle_deg"], Json::from(angle), "{code}");
        }
    }
    let pipe = recipe("build_pipe");
    for code in ["TB-201", "TB-202", "TB-203", "TB-204", "TB-205"] {
        let l = p.link_by_code(code).unwrap();
        let line = pipe.recipe.catalogue_source_for_link(&p, l).unwrap();
        assert!(line.is_ok(), "{code}: {line:?}");
        let set = pipe.recipe.params_for_link(&p, l).unwrap();
        assert_eq!(set["wall_thickness_m"], Json::from(0.0062), "{code}");
    }
    let main = p.link_by_code("TB-101").unwrap();
    assert!(
        pipe.recipe
            .catalogue_source_for_link(&p, main)
            .unwrap()
            .is_err()
    );
}
