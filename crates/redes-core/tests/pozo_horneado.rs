//! Contract of the pilot baked manholes (F17-03, F20-02), without Blender.
//!
//! `tools/blender/piloto/` versions two bakes of the manhole recipe: one whose design does not
//! declare its construction system (`piloto.json`) and a precast one (`piloto_prefabricado.json`),
//! each with the `.glb` named after the key the current recipe gives them. If the recipe or its
//! driver changes, the name no longer matches and this test asks for a rebake (docs/17 section
//! F17-03); the rest checks the structure the viewer relies on and the measures of the approved
//! ficha (docs/familias/fichas/saneamiento.pozo.inspeccion.md).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use redes_core::bake::{LoadedRecipe, ParamSet};
use redes_core::biblioteca::{self, ANCLA_SOLERA};
use redes_core::breakdown::{self, Component};

const UNDECLARED: &str = "piloto.json";
const PRECAST: &str = "piloto_prefabricado.json";
const WITH_SEAL: &str = "piloto_junta.json";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn recipe() -> LoadedRecipe {
    LoadedRecipe::load(&repo().join("tools/blender/build_manhole.receta.json"))
        .expect("the manhole recipe loads")
}

fn pilot(file: &str) -> (ParamSet, Vec<u8>) {
    let loaded = recipe();
    let dir = repo().join("tools/blender/piloto");
    let given: ParamSet =
        serde_json::from_str(&std::fs::read_to_string(dir.join(file)).unwrap()).unwrap();
    let set = loaded
        .recipe
        .params_from_given(&given)
        .expect("the pilot gives every datum");
    let key = loaded.key(&set);
    let glb = std::fs::read(dir.join(format!("{key}.glb"))).unwrap_or_else(|_| {
        panic!(
            "no tools/blender/piloto/{key}.glb: the recipe changed, rebake the pilot with\n\
             redes biblioteca hornear --receta tools/blender/build_manhole.receta.json \
             --parametros tools/blender/piloto/{file} --carpeta <tmp> --sin-blend\n\
             and copy <tmp>/biblioteca/horneado/{key}.glb and {key}.despiece.json there"
        )
    });
    (set, glb)
}

fn gltf_json(glb: &[u8]) -> serde_json::Value {
    let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&glb[20..20 + len]).unwrap()
}

fn parts_of(glb: &[u8]) -> BTreeSet<String> {
    gltf_json(glb)["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n.get("mesh").is_some())
        .map(|n| n["extras"]["redes_parte"].as_str().unwrap().to_string())
        .collect()
}

/// Bounds of one part's mesh in the piece frame (Z up), from its POSITION accessor. The glTF is
/// Y up, so its Y is the height; the part is turned only about the vertical axis.
fn part_bounds(glb: &[u8], object: &str) -> ([f64; 3], [f64; 3]) {
    let doc = gltf_json(glb);
    let node = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == format!("saneamiento_pozo__inspeccion__{object}"))
        .unwrap_or_else(|| panic!("no object {object}"));
    let mesh = &doc["meshes"][node["mesh"].as_u64().unwrap() as usize];
    let accessor = mesh["primitives"][0]["attributes"]["POSITION"]
        .as_u64()
        .unwrap() as usize;
    let read = |key: &str| {
        let v = &doc["accessors"][accessor][key];
        let f = |i: usize| v[i].as_f64().unwrap();
        // glTF (x, y, z) is the piece's (x, z, -y).
        [f(0), -f(2), f(1)]
    };
    let (a, b) = (read("min"), read("max"));
    ([a[0], a[1].min(b[1]), a[2]], [b[0], a[1].max(b[1]), b[2]])
}

fn breakdown_of(file: &str) -> Vec<Component> {
    let loaded = recipe();
    let (set, _) = pilot(file);
    let key = loaded.key(&set);
    let path = repo().join(format!("tools/blender/piloto/{key}.despiece.json"));
    let bytes =
        std::fs::read(&path).unwrap_or_else(|_| panic!("no {}: rebake the pilot", path.display()));
    breakdown::read_piece_breakdown(&bytes, &loaded.recipe.breakdown)
        .expect("the breakdown follows its contract")
}

fn row<'a>(rows: &'a [Component], name: &str) -> &'a Component {
    rows.iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no {name} in {rows:?}"))
}

fn f(set: &ParamSet, name: &str) -> f64 {
    set[name].as_f64().unwrap()
}

#[test]
fn the_pilot_is_one_closed_solid_per_part_with_its_own_material() {
    let (set, glb) = pilot(UNDECLARED);
    let expected: BTreeSet<String> = [
        "losa_fondo",
        "cuerpo",
        "cono",
        "losa_superior",
        "marco",
        "tapa",
        "escalones",
        "banqueta",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(parts_of(&glb), expected);

    let measured = biblioteca::cantidades_glb(&glb).unwrap();
    assert!(
        measured.cerrada(),
        "{} open edges",
        measured.aristas_abiertas
    );
    let materials: BTreeSet<&str> = measured.por_material.keys().map(String::as_str).collect();
    assert_eq!(
        materials,
        BTreeSet::from(["fundicion", "hormigon", "sin_dato"])
    );
    // Council of 30/11: the step material is a product fact (D22); without the design's it is
    // not the recipe's polypropylene but `—` in the breakdown.
    assert_eq!(set["step_material"], serde_json::Value::Null);
    assert_eq!(row(&breakdown_of(UNDECLARED), "escalones").material, None);
    for (material, volume) in &measured.por_material {
        assert!(*volume > 0.0, "{material}: {volume} m3, outward faces");
    }

    // Every part keeps its own extras: the cover no longer overwrites the body (docs/17 §11.6).
    let model = biblioteca::leer_glb(&glb).unwrap();
    let body = &model.extras["nodo.saneamiento_pozo__inspeccion__cuerpo.redes_material"];
    let cover = &model.extras["nodo.saneamiento_pozo__inspeccion__tapa.redes_material"];
    assert_eq!(body, set["body_material"].as_str().unwrap());
    assert_eq!(cover, set["cover_material"].as_str().unwrap());
}

/// F24-01: the barrel shades smooth around its axis with its rims sharp. On both walls every
/// corner's normal is radial, outwards on the outer face and inwards on the bore (a face normal
/// leans half a segment off it); on the top face it points up.
#[test]
fn the_barrel_is_smooth_around_its_axis_with_sharp_rims() {
    let (set, glb) = pilot(UNDECLARED);
    let ri = f(&set, "inner_diameter_m") / 2.0;
    let ro = ri + f(&set, "wall_thickness_m");
    let parts = biblioteca::triangles_by_part(&glb).unwrap();
    let barrel = &parts["cuerpo"];
    let top = barrel
        .iter()
        .flat_map(|t| t.pos)
        .fold(f64::NEG_INFINITY, |m, q| m.max(q[2]));
    let (mut walls, mut top_face) = (0, 0);
    for t in barrel {
        let normals = t.normals.expect("the recipe exports its normals");
        let at = |radius: f64| {
            t.pos
                .iter()
                .all(|q| (q[0].hypot(q[1]) - radius).abs() < 1e-4)
        };
        let side = if at(ro) {
            Some(1.0)
        } else if at(ri) {
            Some(-1.0)
        } else {
            None
        };
        let on_top = t.pos.iter().all(|q| (q[2] - top).abs() < 1e-6);
        for (q, n) in t.pos.iter().zip(normals) {
            let r = q[0].hypot(q[1]);
            if let Some(outwards) = side {
                let radial = outwards * (n[0] * q[0] + n[1] * q[1]) / r;
                assert!(
                    radial > 0.9999,
                    "wall corner {q:?}: normal {n:?} is not radial"
                );
            } else if on_top {
                assert!(
                    n[2] > 0.9999,
                    "top corner {q:?}: normal {n:?} leans off the vertical"
                );
            }
        }
        walls += usize::from(side.is_some());
        top_face += usize::from(on_top);
    }
    assert!(
        walls > 0 && top_face > 0,
        "{walls} wall and {top_face} top triangles"
    );
}

#[test]
fn the_pilot_sits_on_its_slab_and_reaches_the_rim() {
    for file in [UNDECLARED, PRECAST] {
        let (set, glb) = pilot(file);
        let model = biblioteca::leer_glb(&glb).unwrap();
        let slab = f(&set, "base_thickness_m");
        let depth = f(&set, "depth_m");
        assert!(model.bbox.min[2].abs() < 1e-5, "{file}: base at z = 0");
        assert!(
            (model.bbox.max[2] - (slab + depth)).abs() < 1e-4,
            "{file}: top {} = slab + depth",
            model.bbox.max[2]
        );
        let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
        let invert = anchors[ANCLA_SOLERA];
        assert!((invert[2] as f64 - slab).abs() < 1e-5, "{invert:?}");
    }
}

#[test]
fn the_pilot_has_one_anchor_per_pipe_at_its_invert() {
    let (set, glb) = pilot(UNDECLARED);
    let anchors = biblioteca::anclas_de_glb(&glb).unwrap();
    let slab = f(&set, "base_thickness_m");
    let outer = f(&set, "inner_diameter_m") / 2.0 + f(&set, "wall_thickness_m");
    let pipes = set["connections"].as_array().unwrap();
    assert!(pipes.len() >= 2);
    for c in pipes {
        let name = c["name"].as_str().unwrap();
        let a = anchors
            .get(name)
            .unwrap_or_else(|| panic!("no anchor {name}: {anchors:?}"));
        let azimuth = c["azimuth_deg"].as_f64().unwrap().to_radians();
        let rise = c["invert_rise_m"].as_f64().unwrap();
        let want = [outer * azimuth.cos(), outer * azimuth.sin(), slab + rise];
        for k in 0..3 {
            assert!(
                (a[k] as f64 - want[k]).abs() < 1e-4,
                "{name}: {a:?} vs {want:?}"
            );
        }
    }
    assert_eq!(anchors.len(), pipes.len() + 1, "pipes plus the invert");
}

/// Rungs from step_first_height_m over the bench top (3/4 of the outlet DN over its invert) every
/// step_spacing_m up to step_top_clearance_m under the cone top, which sits under the top slab
/// (and the adjusting ring if precast).
fn expected_rungs(set: &ParamSet, adjusting: f64) -> f64 {
    let outlet = set["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"].as_str().unwrap().starts_with("salida"))
        .unwrap();
    let bench = outlet["invert_rise_m"].as_f64().unwrap()
        + f(set, "channel_depth_ratio") * outlet["dn_mm"].as_f64().unwrap() / 1000.0;
    let first = bench + f(set, "step_first_height_m");
    let spacing = f(set, "step_spacing_m");
    let cone_top = f(set, "depth_m") - f(set, "top_slab_thickness_m") - adjusting;
    let top = cone_top - f(set, "step_top_clearance_m");
    ((top - first) / spacing + 1e-9).floor() + 1.0
}

#[test]
fn the_pilot_breakdown_lists_slab_barrel_cone_top_slab_rungs_frame_and_cover() {
    let rows = breakdown_of(UNDECLARED);
    for concrete in ["losa_fondo", "cuerpo", "cono", "losa_superior", "banqueta"] {
        let row = row(&rows, concrete);
        assert_eq!(row.unit, "m3");
        assert!(row.quantity.unwrap() > 0.0, "{row:?}");
        assert_eq!(row.material.as_deref(), Some("hormigon"));
    }
    let (set, glb) = pilot(UNDECLARED);
    assert_eq!(
        row(&rows, "escalones").quantity,
        Some(expected_rungs(&set, 0.0))
    );
    assert_eq!(row(&rows, "escalones").unit, "u");
    assert_eq!(row(&rows, "marco").quantity, Some(1.0));
    assert_eq!(row(&rows, "tapa").quantity, Some(1.0));
    assert_eq!(
        row(&rows, "tapa").class,
        None,
        "no cover class: nothing invented"
    );
    // The design does not declare the system: one body, and the rings `—` with why.
    let rings = row(&rows, "anillos");
    assert_eq!(rings.quantity, None);
    assert!(
        rings
            .reason
            .as_deref()
            .unwrap()
            .contains("sistema_constructivo")
    );
    for precast in ["base_prefabricada", "cono_prefabricado", "ajuste"] {
        assert!(rows.iter().all(|r| r.name != precast), "{precast}");
    }

    // The concrete of the breakdown is the concrete the .glb measures, part by part.
    let concrete: f64 = rows
        .iter()
        .filter(|r| r.material.as_deref() == Some("hormigon"))
        .filter_map(|r| r.quantity)
        .sum();
    let measured = biblioteca::cantidades_glb(&glb).unwrap().por_material["hormigon"];
    assert!(
        (concrete - measured).abs() < 1e-3,
        "breakdown {concrete} m3 vs .glb {measured} m3"
    );
}

/// P9 of the ficha: the bottom slab is the inner diameter plus 0.60 m (ESSMAR table 2).
#[test]
fn the_bottom_slab_is_the_inner_diameter_plus_its_projection() {
    let (set, glb) = pilot(UNDECLARED);
    let (min, max) = part_bounds(&glb, "losa_fondo");
    let width = f(&set, "inner_diameter_m") + 2.0 * f(&set, "base_projection_m");
    assert!((width - 1.8).abs() < 1e-9, "the pilot is the ESSMAR case");
    for k in 0..2 {
        assert!((max[k] - min[k] - width).abs() < 1e-3, "{min:?} {max:?}");
    }
}

/// Council of 30/11: over a cone the top slab is never narrower than the body; it overhangs its
/// outer face by the recipe's unsourced projection, centred on the barrel.
#[test]
fn the_top_slab_over_a_cone_overhangs_the_body() {
    for file in [UNDECLARED, PRECAST] {
        let (set, glb) = pilot(file);
        let (min, max) = part_bounds(&glb, "losa_superior");
        let width = f(&set, "inner_diameter_m")
            + 2.0 * (f(&set, "wall_thickness_m") + f(&set, "top_slab_projection_m"));
        // The slab is a 48-sided polygon turned towards the outlet: its bounds fall up to
        // 1 - cos(180°/48) short of the circle.
        for k in 0..2 {
            assert!(
                (max[k] - min[k] - width).abs() < 0.01,
                "{file}: {min:?} {max:?}"
            );
            assert!(
                (max[k] + min[k]).abs() < 1e-3,
                "{file}: centred {min:?} {max:?}"
            );
        }
    }
}

/// P5: the bench stands 3/4 of the outlet DN over its invert, sloping up from the channels, and
/// the outlet channel reaches down to the invert.
#[test]
fn the_bench_stands_three_quarters_of_the_outlet_and_its_channel_reaches_the_invert() {
    let (set, glb) = pilot(UNDECLARED);
    let invert = f(&set, "base_thickness_m");
    let outlet = set["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"].as_str().unwrap().starts_with("salida"))
        .unwrap();
    let dn = outlet["dn_mm"].as_f64().unwrap() / 1000.0;
    let bench = invert + f(&set, "channel_depth_ratio") * dn;
    let rise = f(&set, "bench_slope") * f(&set, "inner_diameter_m") / 2.0;
    let (min, max) = part_bounds(&glb, "banqueta");
    assert!((min[2] - invert).abs() < 1e-4, "bottom {}", min[2]);
    assert!(
        max[2] > bench + 1e-3 && max[2] <= bench + rise + 1e-4,
        "top {} vs bench {bench} + slope up to {rise}",
        max[2]
    );
}

#[test]
fn a_precast_pilot_is_a_base_rings_cone_and_adjusting_ring() {
    let (set, glb) = pilot(PRECAST);
    assert_eq!(set["construction_system"], "prefabricado");
    let parts = parts_of(&glb);
    for part in [
        "losa_fondo",
        "base_prefabricada",
        "anillos",
        "cono_prefabricado",
        "ajuste",
        "losa_superior",
        "banqueta",
        "escalones",
        "marco",
        "tapa",
    ] {
        assert!(parts.contains(part), "{part} in {parts:?}");
    }
    assert!(
        !parts.contains("cuerpo") && !parts.contains("cono"),
        "{parts:?}"
    );

    let rows = breakdown_of(PRECAST);
    let invert = f(&set, "base_thickness_m");
    let ring = f(&set, "precast_ring_height_m");
    let barrel = f(&set, "depth_m")
        - f(&set, "top_slab_thickness_m")
        - f(&set, "adjusting_ring_height_m")
        - f(&set, "precast_cone_height_m");
    let rings = (barrel / ring + 1e-9).floor() - 1.0;
    assert_eq!(row(&rows, "anillos").quantity, Some(rings));
    assert!(rings >= 2.0, "the pilot shows more than one ring");
    for one in ["base_prefabricada", "cono_prefabricado", "ajuste"] {
        assert_eq!(row(&rows, one).quantity, Some(1.0), "{one}");
        assert_eq!(row(&rows, one).unit, "u");
    }
    // The base takes what whole rings leave: between one and two ring heights.
    let (min, max) = part_bounds(&glb, "base_prefabricada");
    let base = max[2] - min[2];
    assert!((min[2] - invert).abs() < 1e-4);
    assert!((ring - 1e-6..2.0 * ring).contains(&base), "base {base}");
    assert!((base + rings * ring - barrel).abs() < 1e-4);
    assert_eq!(
        row(&rows, "escalones").quantity,
        Some(expected_rungs(&set, f(&set, "adjusting_ring_height_m")))
    );
    // The cover class the design gives reaches the breakdown.
    assert_eq!(
        row(&rows, "tapa").class.as_deref(),
        Some("vehicular_pesada")
    );
    assert_eq!(
        row(&rows, "marco").class.as_deref(),
        Some("vehicular_pesada")
    );
    assert!(biblioteca::cantidades_glb(&glb).unwrap().cerrada());
}

/// Council of 30/11 on F20-03: the pipe-to-manhole joint is counted only when the design declares
/// it, one per pipe with the declared joint as its material, and never drawn: no source gives
/// its shape.
#[test]
fn a_declared_pipe_to_manhole_joint_is_counted_once_per_pipe_and_not_drawn() {
    assert!(
        breakdown_of(UNDECLARED)
            .iter()
            .all(|r| r.name != "junta_conexion"),
        "without the datum the joint is not counted"
    );
    let (_, glb) = pilot(WITH_SEAL);
    assert!(!parts_of(&glb).contains("junta_conexion"));
    assert!(biblioteca::cantidades_glb(&glb).unwrap().cerrada());
    let seal = row(&breakdown_of(WITH_SEAL), "junta_conexion").clone();
    assert_eq!(seal.quantity, Some(3.0));
    assert_eq!(seal.unit, "u");
    assert_eq!(seal.material.as_deref(), Some("anillo_epdm"));
}

/// Council of 01/12 on F20-09 (Q4): the MAPAS table 2.32 row for the 600 mm opening is the one of
/// a tangential manhole, so the recipe and the ficha say it is applied by analogy.
#[test]
fn the_cover_opening_source_says_it_is_the_tangential_row_applied_by_analogy() {
    const ANALOGY: &str = "fila de pozo tangencial, aplicada por analogía";
    let contract: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo().join("tools/blender/build_manhole.receta.json")).unwrap(),
    )
    .unwrap();
    let source = contract["parametros"]["cover_diameter_mm"]["si_falta"]["fuente"]
        .as_str()
        .expect("the 600 mm opening is cited");
    assert!(
        source.contains("tabla 2.32") && source.contains(ANALOGY),
        "{source}"
    );
    let ficha =
        std::fs::read_to_string(repo().join("docs/familias/fichas/saneamiento.pozo.inspeccion.md"))
            .unwrap();
    for line in ficha
        .lines()
        .filter(|l| l.contains("tabla 2.32]") || l.contains("tabla 2.32:"))
    {
        assert!(line.contains(ANALOGY), "{line}");
    }
    assert!(ficha.contains(ANALOGY));
}

/// RD-M7 (D31, D40): the manifest's breakdown of the pilot names the reference the recipe cites
/// for each row's measures and says «fuente: receta» where a measure of the recipe has none.
#[test]
fn the_pilot_bill_names_the_recipes_references_and_says_fuente_receta_for_the_rest() {
    let loaded = recipe();
    let (set, glb) = pilot(UNDECLARED);
    let key = loaded.key(&set);
    let file = repo().join(format!("tools/blender/piloto/{key}.despiece.json"));
    let entry =
        redes_core::bake::baked_entry(&loaded, &key, &set, &glb, &std::fs::read(file).unwrap())
            .unwrap();
    let source = |name: &str| row(&entry.despiece, name).source.clone().unwrap();
    let cover = source("tapa");
    assert!(
        cover.starts_with("diseño + receta según CONAGUA, MAPAS Alcantarillado sanitario"),
        "{cover}"
    );
    assert!(
        cover.ends_with(" + fuente: receta"),
        "the cover thickness has no source: {cover}"
    );
    let slab = source("losa_fondo");
    assert!(slab.starts_with("diseño + receta según ESSMAR"), "{slab}");
    assert!(!slab.contains("fuente: receta"), "{slab}");
    assert!(!slab.contains("base de 0,20 m"), "documents only: {slab}");
    assert_eq!(source("banqueta"), "diseño + fuente: receta");
}
