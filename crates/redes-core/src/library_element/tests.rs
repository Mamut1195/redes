use serde_json::json;

use super::*;
use crate::sources::FuentesMemoria;

type Triangle = [[f64; 3]; 3];

const STEEL: &str = "acero_8_8_galvanizado";

/// One mesh node of a test `.glb`: its name, its `redes_parte` and its triangles (Z up).
struct TestObject {
    name: &'static str,
    part: Option<&'static str>,
    triangles: Vec<Triangle>,
}

fn object(name: &'static str, part: Option<&'static str>, triangles: Vec<Triangle>) -> TestObject {
    TestObject {
        name,
        part,
        triangles,
    }
}

fn cube(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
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
fn glb(objects: &[TestObject]) -> Vec<u8> {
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
    let mut text = serde_json::to_vec(&doc).unwrap();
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

fn bolt_mesh() -> Vec<TestObject> {
    vec![object(
        "perno",
        Some("perno"),
        cube([-0.01, -0.01, 0.0], [0.01, 0.01, 0.06]),
    )]
}

/// The bolt of docs/28 §5.5, with the 12 triangles of its test mesh.
fn bolt() -> Value {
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
