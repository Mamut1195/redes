use serde_json::json;

use super::*;
use crate::sources::FuentesMemoria;

type Triangle = [[f64; 3]; 3];

const STEEL: &str = "acero_8_8_galvanizado";

/// One mesh node of a test `.glb`: its name, its `redes_parte` and its triangles (Z up).
pub(crate) struct TestObject {
    name: &'static str,
    part: Option<&'static str>,
    triangles: Vec<Triangle>,
}

pub(crate) fn object(
    name: &'static str,
    part: Option<&'static str>,
    triangles: Vec<Triangle>,
) -> TestObject {
    TestObject {
        name,
        part,
        triangles,
    }
}

pub(crate) fn cube(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let c = |i: usize| {
        [
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]
    };
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    quads
        .iter()
        .flat_map(|[a, b, c2, d]| [[c(*a), c(*b), c(*c2)], [c(*a), c(*c2), c(*d)]])
        .collect()
}

/// `n` small triangles side by side: a mesh as heavy as asked.
fn strip(n: usize) -> Vec<Triangle> {
    (0..n)
        .map(|i| {
            let x = i as f64 * 1e-6;
            [[x, 0.0, 0.0], [x + 1e-6, 0.0, 0.0], [x, 0.01, 0.0]]
        })
        .collect()
}

/// A `.glb` with one mesh node per object, in glTF's Y-up frame as Blender exports it.
pub(crate) fn glb(objects: &[TestObject]) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let (mut nodes, mut meshes, mut accessors, mut views) = (vec![], vec![], vec![], vec![]);
    for (i, o) in objects.iter().enumerate() {
        let offset = bin.len();
        for p in o.triangles.iter().flatten() {
            for v in [p[0], p[2], -p[1]] {
                bin.extend((v as f32).to_le_bytes());
            }
        }
        views.push(json!({"buffer": 0, "byteOffset": offset, "byteLength": bin.len() - offset}));
        accessors.push(json!({"bufferView": i, "componentType": 5126,
            "count": o.triangles.len() * 3, "type": "VEC3"}));
        meshes.push(json!({"primitives": [{"attributes": {"POSITION": i}}]}));
        let mut node = json!({"name": o.name, "mesh": i});
        if let Some(part) = o.part {
            node["extras"] = json!({"redes_parte": part, "redes_material": STEEL});
        }
        nodes.push(node);
    }
    let doc = json!({
        "asset": {"version": "2.0"}, "scene": 0,
        "scenes": [{"nodes": (0..objects.len()).collect::<Vec<_>>()}],
        "nodes": nodes, "meshes": meshes, "accessors": accessors, "bufferViews": views,
        "buffers": [{"byteLength": bin.len()}],
    });
    pack_glb(&doc, bin)
}

/// `doc` and `bin` as the chunks of a `.glb`, whatever they say.
fn pack_glb(doc: &Value, bin: Vec<u8>) -> Vec<u8> {
    let mut text = serde_json::to_vec(doc).unwrap();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::new();
    for word in [
        0x4654_6C67u32,
        2,
        total as u32,
        text.len() as u32,
        0x4E4F_534A,
    ] {
        out.extend(word.to_le_bytes());
    }
    out.extend(text);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(0x004E_4942u32.to_le_bytes());
    out.extend(bin);
    out
}

fn bolt_folder() -> PathBuf {
    Path::new("oficial")
        .join("pernos")
        .join("hexagonal-iso4017")
        .join("1.0")
}

pub(crate) fn bolt_mesh() -> Vec<TestObject> {
    vec![object(
        "perno",
        Some("perno"),
        cube([-0.01, -0.01, 0.0], [0.01, 0.01, 0.06]),
    )]
}

/// The bolt of docs/28 §5.5, with the 12 triangles of its test mesh.
pub(crate) fn bolt() -> Value {
    json!({
        "schema": "redes.biblioteca/1",
        "id": "pernos/hexagonal-iso4017",
        "version": "1.0",
        "nivel": 0,
        "nombre": "Perno hexagonal de rosca completa ISO 4017",
        "unidades": "m",
        "modelo": "modelo.glb",
        "origen": { "herramienta": "blender", "version": "5.1" },
        "licencia": "CC-BY-4.0",
        "autor": "Redes",
        "ficha": {
            "material": "acero_8_8_galvanizado", "unidad_conteo": "u", "se_cuenta": true,
            "fuente": { "tipo": "norma", "cita": "ISO 4017:2022, tabla 1" }
        },
        "parametros": {
            "rosca": { "unidad": "-", "valores": ["M12", "M16"] },
            "largo_mm": { "unidad": "mm", "rango": [30, 200, 5] }
        },
        "despiece": [
            { "componente": "perno", "descripcion": "perno hexagonal", "cantidad": 1,
              "unidad": "u", "material": "acero_8_8_galvanizado", "fuente": "ISO 4017:2022" }
        ],
        "triangulos": 12
    })
}

fn check_with(manifest: &Value, objects: &[TestObject]) -> ElementCheck {
    let folder = bolt_folder();
    let sources = FuentesMemoria::new()
        .con(
            folder.join(MANIFEST_FILE),
            serde_json::to_vec(manifest).unwrap(),
        )
        .con(folder.join("modelo.glb"), glb(objects));
    check_element(&sources, &folder)
}

fn check(manifest: &Value) -> ElementCheck {
    check_with(manifest, &bolt_mesh())
}

fn error_fields(c: &ElementCheck, code: ErrorCode) -> Vec<String> {
    c.errors
        .iter()
        .filter(|e| e.error.code() == code)
        .map(|e| e.field.clone())
        .collect()
}

fn warning_codes(c: &ElementCheck) -> Vec<&'static str> {
    c.warnings.iter().map(|w| w.code).collect()
}

#[test]
fn a_valid_base_piece_is_valid_and_measured() {
    let c = check(&bolt());
    assert!(c.errors.is_empty(), "{:?}", c.errors);
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    assert_eq!(c.state(), "valido");
    assert_eq!(c.breakdown_state(), "valido");
    assert_eq!(c.measured_triangles, Some(12));
}

#[test]
fn each_missing_required_field_is_named_with_its_file() {
    for field in REQUIRED_FIELDS.iter().filter(|f| **f != "schema") {
        let mut manifest = bolt();
        manifest.as_object_mut().unwrap().remove(*field);
        let c = check(&manifest);
        assert_eq!(
            error_fields(&c, ErrorCode::LibraryElementInvalid),
            [field.to_string()],
            "{field}"
        );
        let message = c.errors[0].error.message();
        assert!(message.contains(MANIFEST_FILE), "{message}");
        assert!(message.contains(&format!("«{field}»")), "{message}");
        assert_eq!(c.state(), "invalido");
    }
}

#[test]
fn a_foreign_field_and_another_schema_are_refused() {
    let mut manifest = bolt();
    manifest["color"] = json!("rojo");
    let c = check(&manifest);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryElementInvalid),
        ["color"]
    );
    manifest = bolt();
    manifest["schema"] = json!("redes.biblioteca.proyecto/1");
    let c = check(&manifest);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryElementInvalid),
        ["schema"]
    );
}

#[test]
fn the_identity_is_the_folder() {
    let mut manifest = bolt();
    manifest["id"] = json!("pernos/otro");
    manifest["version"] = json!("1.1");
    let c = check(&manifest);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryElementInvalid),
        ["id", "version"]
    );
    manifest = bolt();
    manifest["version"] = json!("1");
    let c = check(&manifest);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryElementInvalid),
        ["version", "version"]
    );
    assert!(is_identity_part("hexagonal-iso4017"));
    assert!(!is_identity_part("Hexagonal"));
    assert!(!is_identity_part(&"a".repeat(IDENTITY_PART_MAX_CHARS + 1)));
    assert!(is_identity_part(&"a".repeat(IDENTITY_PART_MAX_CHARS)));
    assert!(is_version("10.02") && !is_version("1.") && !is_version("1.0.0"));
}

#[test]
fn an_element_not_in_metres_is_refused() {
    let mut manifest = bolt();
    manifest["unidades"] = json!("mm");
    let c = check(&manifest);
    assert_eq!(error_fields(&c, ErrorCode::LibraryUnits), ["unidades"]);
}

fn valve(connections: Value) -> Value {
    let mut manifest = bolt();
    manifest["nivel"] = json!(1);
    manifest["familia_redes"] = json!(Family::Valve.key());
    manifest["subtipo"] = json!("compuerta");
    manifest["conexiones"] = connections;
    manifest
}

fn port(name: &str, x: f64) -> Value {
    json!({"nombre": name, "pos": [x, 0, 0.03], "eje": [x.signum(), 0, 0], "dn_mm": 150,
           "union": "brida", "taladrado": "EN 1092-1 PN 10"})
}

#[test]
fn a_connection_outside_the_box_of_the_model_means_another_unit() {
    let inside = check(&valve(json!([
        port("entrada", -0.019),
        port("salida", 0.019)
    ])));
    assert!(inside.errors.is_empty(), "{:?}", inside.errors);
    let c = check(&valve(json!([
        port("entrada", -0.021),
        port("salida", 21.0)
    ])));
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryUnits),
        ["conexiones", "conexiones"]
    );
}

#[test]
fn a_bad_connection_is_named() {
    let mut no_dn = port("b", 0.01);
    no_dn.as_object_mut().unwrap().remove("dn_mm");
    let mut slanted = port("c", 0.01);
    slanted["eje"] = json!([1, 1, 0]);
    let mut screwed = port("d", 0.01);
    screwed["union"] = json!("pegada");
    let c = check(&valve(json!([
        port("a", 0.01),
        port("a", -0.01),
        no_dn,
        slanted,
        screwed
    ])));
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryConnection),
        [
            "conexiones[1]",
            "conexiones[2]",
            "conexiones[3]",
            "conexiones[4]"
        ]
    );
}

#[test]
fn a_pipe_through_a_wall_is_a_joint_of_its_own() {
    let mut wall = port("entrada", -0.01);
    wall["union"] = json!("pasamuro");
    let c = check(&valve(json!([wall, port("salida", 0.01)])));
    assert!(c.errors.is_empty(), "{:?}", c.errors);
}

#[test]
fn the_triangles_declared_are_the_ones_measured() {
    let mut manifest = bolt();
    manifest["triangulos"] = json!(13);
    let c = check(&manifest);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryElementInvalid),
        ["triangulos"]
    );
}

#[test]
fn a_heavy_mesh_warns_by_its_level_and_is_still_valid() {
    let heavy = |level: u8, n: usize| {
        let mut manifest = bolt();
        manifest["nivel"] = json!(level);
        manifest["triangulos"] = json!(n);
        check_with(&manifest, &[object("perno", Some("perno"), strip(n))])
    };
    assert!(heavy(0, 20_000).warnings.is_empty());
    let over = heavy(0, 20_001);
    assert_eq!(warning_codes(&over), [TRIANGLES_WARNING]);
    assert!(over.errors.is_empty(), "{:?}", over.errors);
    assert_eq!(over.state(), "con_avisos");
    assert!(heavy(1, 20_001).warnings.is_empty());
    assert_eq!(triangle_cap(1), 60_000);
    assert_eq!(triangle_cap(2), 300_000);
    assert_eq!(triangle_cap(3), 300_000);
}

#[test]
fn every_drawn_object_is_declared_or_drawn_by_a_component() {
    let mut objects = bolt_mesh();
    objects.push(object(
        "tornillo",
        Some("pernos_bonete"),
        cube([0.0, 0.0, 0.0], [0.01, 0.01, 0.01]),
    ));
    let mut manifest = valve(json!([]));
    manifest["triangulos"] = json!(24);
    let c = check_with(&manifest, &objects);
    assert_eq!(warning_codes(&c), ["W_DESPIECE_NO_DECLARADO"]);
    assert_eq!(c.breakdown_state(), "invalido");
    manifest["componentes"] = json!([{ "parte": "pernos_bonete",
        "ref": "oficial/pernos/hexagonal-iso4017@1.0", "cantidad": 1 }]);
    let c = check_with(&manifest, &objects);
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    assert!(c.errors.is_empty(), "{:?}", c.errors);
}

#[test]
fn a_sheet_without_source_or_drawn_and_counted_is_not_counted() {
    let mut manifest = bolt();
    manifest["ficha"].as_object_mut().unwrap().remove("fuente");
    assert_eq!(warning_codes(&check(&manifest)), ["W_DESPIECE_INVALIDO"]);
    manifest = bolt();
    manifest["ficha"]["fuente"]["cita"] = json!(" ");
    assert_eq!(warning_codes(&check(&manifest)), ["W_DESPIECE_INVALIDO"]);
    manifest = bolt();
    manifest["ficha"]["fuente"]["tipo"] = json!("dibujo");
    let c = check(&manifest);
    assert_eq!(warning_codes(&c), ["W_DESPIECE_CANTIDAD"]);
    manifest["ficha"]["se_cuenta"] = json!(false);
    assert!(check(&manifest).warnings.is_empty());
    manifest["ficha"]["fuente"]["tipo"] = json!("internet");
    manifest["ficha"]["unidad_conteo"] = json!("pza");
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryElementInvalid),
        ["ficha.unidad_conteo", "ficha.fuente.tipo"]
    );
}

#[test]
fn a_breakdown_row_without_source_is_not_counted() {
    let mut manifest = bolt();
    manifest["despiece"][0]
        .as_object_mut()
        .unwrap()
        .remove("fuente");
    let c = check(&manifest);
    assert_eq!(warning_codes(&c), ["W_DESPIECE_INVALIDO"]);
    assert!(c.errors.is_empty());
}

#[test]
fn the_level_family_and_components_hold() {
    let mut manifest = bolt();
    manifest["nivel"] = json!(4);
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryElementInvalid),
        ["nivel"]
    );
    manifest = bolt();
    manifest["componentes"] = json!([{ "parte": "tuerca",
        "ref": "oficial/tuercas/hexagonal@1", "cantidad": 1 }]);
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryElementInvalid),
        ["componentes"]
    );
    manifest = bolt();
    manifest["familia_redes"] = json!("agua.cohete");
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryElementInvalid),
        ["familia_redes"]
    );
    manifest = bolt();
    manifest["subtipo"] = json!("compuerta");
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryElementInvalid),
        ["subtipo"]
    );
    manifest = bolt();
    manifest["origen"]["herramienta"] = json!("freecad");
    manifest["licencia"] = json!("");
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryElementInvalid),
        ["licencia", "origen.herramienta"]
    );
}

#[test]
fn components_and_joins_are_checked_as_far_as_the_manifest_tells() {
    let mut manifest = valve(json!([]));
    let at = |pos: Value, giro: Value| json!({ "pos": pos, "giro": giro });
    manifest["componentes"] = json!([
        { "parte": "pernos", "ref": "oficial/pernos/hexagonal-iso4017", "cantidad": 2,
          "instancias": [at(json!([0, 0, 0]), json!([0, 0, 0, 1])),
                         at(json!([0, 0, 0.1]), json!([0, 0, 0, 2]))] },
        { "parte": "tuercas", "ref": "tuercas/hexagonal@1", "cantidad": 0 },
        { "parte": "arandelas", "ref": "arandelas/plana@1.0", "cantidad": 3,
          "instancias": [at(json!([0, 0, 0]), json!([0, 0, 0, 1]))] },
        { "parte": "arandelas", "ref": "arandelas/plana@1.0", "cantidad": 1 }
    ]);
    manifest["uniones"] = json!([
        { "a": "pernos.entrada", "b": "bridas.salida" },
        { "a": "arandelas.entrada", "b": "tuercas" }
    ]);
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryReference),
        [
            "componentes[0].ref",
            "componentes[0].instancias[1]",
            "componentes[1].cantidad",
            "componentes[2].instancias",
            "uniones[0].b",
            "uniones[1].a",
            "uniones[1].b",
        ]
    );
    manifest["componentes"] = json!([
        { "parte": "pernos", "ref": "oficial/pernos/hexagonal-iso4017@1", "cantidad": 1,
          "instancias": [at(json!([0, 0, 0]), json!([0, 0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2]))] },
        { "parte": "bridas", "ref": "bridas/pn10@1.0", "cantidad": 2 }
    ]);
    manifest["uniones"] = json!([{ "a": "pernos.entrada", "b": "bridas.salida" }]);
    assert!(
        error_fields(&check(&manifest), ErrorCode::LibraryReference).is_empty(),
        "{:?}",
        check(&manifest).errors
    );
}

#[test]
fn a_parameter_has_values_or_a_sound_range() {
    let mut manifest = bolt();
    manifest["parametros"]["largo_mm"]["rango"] = json!([200, 30, 5]);
    manifest["parametros"]["rosca"]["rango"] = json!([1, 2, 1]);
    manifest["parametros"]["paso"] = json!({"unidad": "mm", "rango": [1, 2, 0]});
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryElementInvalid),
        ["parametros.largo_mm", "parametros.paso", "parametros.rosca"]
    );
}

#[test]
fn an_assembly_without_its_own_mesh_needs_no_model() {
    let mut manifest = bolt();
    manifest["nivel"] = json!(2);
    manifest["triangulos"] = json!(0);
    let object = manifest.as_object_mut().unwrap();
    object.remove("modelo");
    object.remove("despiece");
    let c = check(&manifest);
    assert!(c.errors.is_empty(), "{:?}", c.errors);
    assert_eq!(c.measured_triangles, Some(0));
    assert_eq!(c.breakdown_state(), "ausente");
    manifest["nivel"] = json!(1);
    assert_eq!(
        error_fields(&check(&manifest), ErrorCode::LibraryElementInvalid),
        ["modelo"]
    );
}

#[test]
fn a_named_file_must_be_in_the_folder() {
    let mut manifest = bolt();
    manifest["modelo"] = json!("otro.glb");
    manifest["modelo_simple"] = json!("simple.glb");
    manifest["origen"]["fuente"] = json!("fuente/build_bolt.receta.json");
    let c = check(&manifest);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryElementInvalid),
        ["modelo_simple", "origen.fuente", "modelo"]
    );
    assert_eq!(c.measured_triangles, None);
}

#[test]
fn a_folder_without_manifest_or_with_broken_json_is_invalid() {
    let folder = bolt_folder();
    let c = check_element(&FuentesMemoria::new(), &folder);
    assert_eq!(error_fields(&c, ErrorCode::LibraryElementInvalid), [""]);
    let broken = FuentesMemoria::new().con(folder.join(MANIFEST_FILE), b"{\"schema\":".to_vec());
    let c = check_element(&broken, &folder);
    assert_eq!(error_fields(&c, ErrorCode::LibraryElementInvalid), [""]);
    assert!(c.manifest.is_none());
}

// F25-02: a hostile element only brings data, stays in its folder and is read within its caps.

fn bolt_sources(manifest: &[u8]) -> FuentesMemoria {
    let folder = bolt_folder();
    FuentesMemoria::new()
        .con(folder.join(MANIFEST_FILE), manifest.to_vec())
        .con(folder.join("modelo.glb"), glb(&bolt_mesh()))
}

fn bolt_bytes() -> Vec<u8> {
    serde_json::to_vec(&bolt()).unwrap()
}

fn codes_of(c: &ElementCheck) -> Vec<&'static str> {
    c.errors.iter().map(|e| e.error.code().as_str()).collect()
}

/// The bolt with `field` (`a` or `a.b`) set to `value`.
fn bolt_naming(field: &str, value: &str) -> Value {
    let mut manifest = bolt();
    let mut slot = &mut manifest;
    for key in field.split('.') {
        slot = &mut slot[key];
    }
    *slot = json!(value);
    manifest
}

#[test]
fn a_named_path_that_leaves_the_folder_is_refused_and_not_read() {
    for (field, name, why) in [
        ("modelo", "../../otro/x.glb", "«..»"),
        ("modelo", "..\\..\\otro\\x.glb", "«..»"),
        ("modelo", "sub/../../x.glb", "«..»"),
        ("modelo", "/otro/x.glb", "absoluta"),
        ("modelo", "\\otro\\x.glb", "absoluta"),
        ("modelo", "C:\\otro\\x.glb", "unidad"),
        ("modelo", "C:x.glb", "unidad"),
        ("modelo", "\\\\servidor\\recurso\\x.glb", "UNC"),
        ("modelo", "//servidor/recurso/x.glb", "UNC"),
        ("modelo", "modelo.glb:flujo", "flujo"),
        ("modelo", " ", "vacía"),
        ("modelo_simple", "../simple.glb", "«..»"),
        ("origen.fuente", "../../../receta.py", "«..»"),
    ] {
        let manifest = serde_json::to_vec(&bolt_naming(field, name)).unwrap();
        let c = check_element(&bolt_sources(&manifest), &bolt_folder());
        assert_eq!(
            error_fields(&c, ErrorCode::LibraryPathOutside),
            [field],
            "{name}: {:?}",
            c.errors
        );
        assert_eq!(codes_of(&c), ["E_BIB_RUTA_FUERA"], "{name}: {:?}", c.errors);
        let message = c.errors[0].error.message();
        assert!(message.contains(why), "{name}: {message}");
        if field == "modelo" {
            assert_eq!(c.measured_triangles, None, "{name} was read");
        }
    }
}

#[test]
fn a_path_down_the_folder_is_inside() {
    let folder = bolt_folder();
    let manifest = serde_json::to_vec(&bolt_naming("modelo", "mallas/./perno.glb")).unwrap();
    let sources = FuentesMemoria::new()
        .con(folder.join(MANIFEST_FILE), manifest)
        .con(folder.join("mallas/./perno.glb"), glb(&bolt_mesh()));
    let c = check_element(&sources, &folder);
    assert!(c.errors.is_empty(), "{:?}", c.errors);
    assert_eq!(c.measured_triangles, Some(12));
}

#[test]
fn a_link_that_leads_out_of_the_folder_is_refused_and_not_read() {
    let folder = bolt_folder();
    let foreign = Path::new("ajeno").join("modelo.glb");
    let sources = FuentesMemoria::new()
        .con(folder.join(MANIFEST_FILE), bolt_bytes())
        .con(&foreign, glb(&bolt_mesh()))
        .with_link(folder.join("modelo.glb"), &foreign);
    let c = check_element(&sources, &folder);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryPathOutside),
        ["", "modelo"]
    );
    assert_eq!(codes_of(&c), ["E_BIB_RUTA_FUERA", "E_BIB_RUTA_FUERA"]);
    assert_eq!(c.measured_triangles, None);

    let through_a_folder = FuentesMemoria::new()
        .con(
            folder.join(MANIFEST_FILE),
            serde_json::to_vec(&bolt_naming("modelo", "mallas/modelo.glb")).unwrap(),
        )
        .con(&foreign, glb(&bolt_mesh()))
        .with_link(folder.join("mallas"), "ajeno");
    let c = check_element(&through_a_folder, &folder);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryPathOutside),
        ["", "modelo"]
    );
    assert_eq!(c.measured_triangles, None);

    let manifest_out = FuentesMemoria::new()
        .con(&foreign, bolt_bytes())
        .with_link(folder.join(MANIFEST_FILE), &foreign);
    let c = check_element(&manifest_out, &folder);
    assert_eq!(error_fields(&c, ErrorCode::LibraryPathOutside), ["", ""]);
    assert!(c.manifest.is_none());
}

#[test]
fn a_link_that_stays_in_the_folder_is_only_a_file() {
    let folder = bolt_folder();
    let inside = folder.join("mallas").join("perno.glb");
    let sources = FuentesMemoria::new()
        .con(folder.join(MANIFEST_FILE), bolt_bytes())
        .con(&inside, glb(&bolt_mesh()))
        .with_link(folder.join("modelo.glb"), &inside);
    let c = check_element(&sources, &folder);
    assert!(c.errors.is_empty(), "{:?}", c.errors);
    assert_eq!(c.measured_triangles, Some(12));
}

#[test]
fn only_data_files_are_admitted_and_sources_only_in_their_folder() {
    let folder = bolt_folder();
    let with = |extra: &[&str]| {
        let sources = extra.iter().fold(bolt_sources(&bolt_bytes()), |s, name| {
            s.con(folder.join(name), b"x".to_vec())
        });
        check_element(&sources, &folder)
    };
    let admitted = with(&[
        "LEEME.md",
        "notas.TXT",
        "otros/datos.json",
        "fuente/receta.py",
        "fuente/build/pieza.py",
        "fuente/modelo.blend",
        "fuente/valvula.sc",
        "fuente/parametros.json",
    ]);
    assert!(admitted.errors.is_empty(), "{:?}", admitted.errors);
    for refused in [
        "instalar.exe",
        "instalar.bat",
        "INSTALAR.CMD",
        "receta.py",
        "otros/fuente/receta.py",
        "fuente/instalar.ps1",
        "fuente/lib.dll",
        "sin_extension",
        "texturas/acero.png",
    ] {
        let c = with(&[refused]);
        assert_eq!(
            codes_of(&c),
            ["E_BIB_ARCHIVO_NO_ADMITIDO"],
            "{refused}: {:?}",
            c.errors
        );
        let message = c.errors[0].error.message();
        assert!(message.contains(refused), "{message}");
    }
}

#[test]
fn validating_never_runs_what_an_element_brings() {
    for (file, code) in [
        ("library_element.rs", include_str!("../library_element.rs")),
        ("folder.rs", include_str!("folder.rs")),
    ] {
        for runs in ["std::process", "process::Command", "Command::new", "spawn("] {
            assert!(!code.contains(runs), "{file} names {runs}");
        }
    }
}

#[test]
fn the_manifest_is_not_read_past_its_cap() {
    let folder = bolt_folder();
    let padded = |len: u64| {
        let mut bytes = bolt_bytes();
        bytes.resize(len as usize, b' ');
        check_element(&bolt_sources(&bytes), &folder)
    };
    let at_cap = padded(MAX_MANIFEST_BYTES);
    assert!(at_cap.errors.is_empty(), "{:?}", at_cap.errors);
    let over = padded(MAX_MANIFEST_BYTES + 1);
    assert_eq!(error_fields(&over, ErrorCode::LibraryElementTooLarge), [""]);
    assert_eq!(codes_of(&over), ["E_BIB_ELEMENTO_GRANDE"]);
    assert!(over.manifest.is_none());
}

#[test]
fn a_deeply_nested_manifest_is_an_error_not_a_stack_overflow() {
    let depth = 200_000;
    let mut text = "[".repeat(depth);
    text.push_str(&"]".repeat(depth));
    let c = check_element(&bolt_sources(text.as_bytes()), &bolt_folder());
    assert_eq!(error_fields(&c, ErrorCode::LibraryElementInvalid), [""]);
}

#[test]
fn the_model_is_not_read_past_its_cap() {
    let folder = bolt_folder();
    let padded = |len: u64| {
        let mut model = glb(&bolt_mesh());
        model.resize(len as usize, 0);
        let sources = FuentesMemoria::new()
            .con(folder.join(MANIFEST_FILE), bolt_bytes())
            .con(folder.join("modelo.glb"), model);
        check_element(&sources, &folder)
    };
    let at_cap = padded(MAX_MODEL_BYTES);
    assert!(at_cap.errors.is_empty(), "{:?}", at_cap.errors);
    let over = padded(MAX_MODEL_BYTES + 1);
    assert_eq!(
        error_fields(&over, ErrorCode::LibraryElementTooLarge),
        ["modelo"]
    );
    assert_eq!(over.measured_triangles, None);
}

/// Other sources whose listing says the folder weighs `extra` bytes more.
struct Heavier {
    inner: FuentesMemoria,
    extra: u64,
}

impl Fuentes for Heavier {
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn crate::sources::Lectura + '_>, RedesError> {
        self.inner.abrir(ruta)
    }

    fn existe(&self, ruta: &Path) -> bool {
        self.inner.existe(ruta)
    }

    fn list_files(&self, folder: &Path) -> Result<Vec<crate::sources::ListedFile>, RedesError> {
        let mut files = self.inner.list_files(folder)?;
        files[0].bytes += self.extra;
        Ok(files)
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, RedesError> {
        self.inner.canonical(path)
    }
}

#[test]
fn the_folder_is_not_taken_past_its_cap() {
    let folder = bolt_folder();
    let inner = bolt_sources(&bolt_bytes());
    let own: u64 = inner
        .list_files(&folder)
        .unwrap()
        .iter()
        .map(|f| f.bytes)
        .sum();
    let weighing = |total: u64| {
        let sources = Heavier {
            inner: inner.clone(),
            extra: total - own,
        };
        check_element(&sources, &folder)
    };
    let at_cap = weighing(MAX_FOLDER_BYTES);
    assert!(at_cap.errors.is_empty(), "{:?}", at_cap.errors);
    let over = weighing(MAX_FOLDER_BYTES + 1);
    assert_eq!(error_fields(&over, ErrorCode::LibraryElementTooLarge), [""]);
}

/// A `.glb` of one mesh with the `n` triangles of [`strip`], drawn by `nodes` nodes and repeated in
/// `primitives` primitives.
fn repeated_mesh_glb(n: usize, nodes: usize, primitives: usize) -> Vec<u8> {
    let bin: Vec<u8> = strip(n)
        .iter()
        .flatten()
        .flat_map(|p| [p[0], p[2], -p[1]].map(|v| (v as f32).to_le_bytes()))
        .flatten()
        .collect();
    let doc = json!({
        "asset": {"version": "2.0"}, "scenes": [{"nodes": (0..nodes).collect::<Vec<_>>()}],
        "nodes": vec![json!({"name": "perno", "mesh": 0}); nodes],
        "meshes": [{"primitives": vec![json!({"attributes": {"POSITION": 0}}); primitives]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": n * 3, "type": "VEC3"}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": bin.len()}],
        "buffers": [{"byteLength": bin.len()}],
    });
    pack_glb(&doc, bin)
}

#[test]
fn a_glb_that_repeats_a_mesh_stops_at_its_read_limits() {
    let limits = crate::biblioteca::MeshReadLimits {
        accessor_bytes: u64::MAX,
        triangles: 1_000,
    };
    let by_nodes = mesh_objects_within(&repeated_mesh_glb(100, 10_000, 1), limits).unwrap_err();
    assert_eq!(by_nodes.code(), ErrorCode::LibraryElementTooLarge);
    assert!(by_nodes.message().contains("1000 triángulos"), "{by_nodes}");
    let by_primitives = mesh_objects_within(&repeated_mesh_glb(100, 1, 10_000), limits);
    assert_eq!(
        by_primitives.unwrap_err().code(),
        ErrorCode::LibraryElementTooLarge
    );
    let at_limit = mesh_objects_within(&repeated_mesh_glb(100, 5, 2), limits).unwrap();
    assert_eq!(at_limit.iter().map(|o| o.triangles).sum::<usize>(), 1_000);
    assert_eq!(MESH_READ_LIMITS.triangles, 2_000_000);
    assert_eq!(MESH_READ_LIMITS.accessor_bytes, 2 * MAX_MODEL_BYTES);
}

#[test]
fn a_glb_that_rereads_an_accessor_without_triangles_stops_at_its_bytes() {
    let n = 30_000;
    let mut model = repeated_mesh_glb(n, 1, 200);
    // The last vertex is not a number: every primitive reads the whole accessor and measures none.
    let last = model.len() - 4;
    model[last..].copy_from_slice(&f32::NAN.to_le_bytes());
    let err = mesh_objects_within(&model, MESH_READ_LIMITS).unwrap_err();
    assert_eq!(err.code(), ErrorCode::LibraryElementTooLarge);
    assert!(err.message().contains("128 MB de accesores"), "{err}");
    assert!(mesh_objects_within(&repeated_mesh_glb(n, 1, 2), MESH_READ_LIMITS).is_ok());

    let folder = bolt_folder();
    let sources = FuentesMemoria::new()
        .con(folder.join(MANIFEST_FILE), bolt_bytes())
        .con(folder.join("modelo.glb"), model);
    let c = check_element(&sources, &folder);
    assert_eq!(
        error_fields(&c, ErrorCode::LibraryElementTooLarge),
        ["modelo"]
    );
}

#[test]
fn a_node_that_lists_itself_a_million_times_is_walked_in_bounded_memory() {
    let doc = json!({
        "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "eco", "children": vec![0; 1_000_000]}],
    });
    let objects = crate::biblioteca::mesh_objects(&pack_glb(&doc, Vec::new())).unwrap();
    assert!(objects.is_empty());
}

#[test]
fn vertices_a_huge_matrix_throws_to_infinity_are_not_measured() {
    let doc = json!({
        "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "perno", "mesh": 0, "scale": [1e308, 1e308, 1e308]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36}],
    });
    let bin: Vec<u8> = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let objects = crate::biblioteca::mesh_objects(&pack_glb(&doc, bin)).unwrap();
    assert_eq!(objects[0].triangles, 0);
    assert_eq!(objects[0].bounds, None);
}

#[test]
fn a_malformed_glb_is_an_error_never_a_panic() {
    let good = glb(&bolt_mesh());
    for len in 0..good.len() {
        let _ = mesh_objects_within(&good[..len], MESH_READ_LIMITS);
    }
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..3_000 {
        let mut bytes = good.clone();
        for _ in 0..4 {
            let at = next() as usize % bytes.len();
            bytes[at] = next() as u8;
        }
        let _ = mesh_objects_within(&bytes, MESH_READ_LIMITS);
    }
    let accessor = |accessor: Value| {
        json!({
            "asset": {"version": "2.0"}, "scenes": [{"nodes": [0, 7, 4_294_967_295u64]}],
            "nodes": [{"mesh": 0, "children": [99, -1, "x"], "matrix": [1, 2]}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "accessors": [accessor.clone(), accessor],
            "bufferViews": [{"buffer": 0, "byteOffset": u64::MAX, "byteLength": u64::MAX}],
        })
    };
    for hostile in [
        accessor(
            json!({"bufferView": 0, "componentType": 5126, "count": u32::MAX, "type": "VEC3"}),
        ),
        accessor(
            json!({"bufferView": 9, "componentType": 5125, "count": u64::MAX, "type": "SCALAR"}),
        ),
        accessor(
            json!({"bufferView": 0, "byteOffset": u64::MAX, "componentType": 5121, "count": 3}),
        ),
        json!({"nodes": "x", "meshes": 3, "accessors": null}),
        json!([]),
    ] {
        let bytes = pack_glb(&hostile, vec![0; 64]);
        let _ = mesh_objects_within(&bytes, MESH_READ_LIMITS);
        let sources = FuentesMemoria::new()
            .con(bolt_folder().join(MANIFEST_FILE), bolt_bytes())
            .con(bolt_folder().join("modelo.glb"), bytes);
        let c = check_element(&sources, &bolt_folder());
        assert_eq!(c.state(), "invalido", "{hostile}");
    }
}

#[test]
fn vertices_far_beyond_any_site_do_not_overflow_the_welder() {
    let far = 1e30;
    let objects = crate::biblioteca::mesh_objects(&glb(&[object(
        "perno",
        Some("perno"),
        cube([far, far, far], [2.0 * far, 2.0 * far, 2.0 * far]),
    )]))
    .unwrap();
    assert_eq!(objects[0].triangles, 12);
}
