//! Contract of `redes biblioteca hornear` with the real binary (F17-02, D16).
//!
//! The Blender test runs only where Blender is installed and skips cleanly elsewhere (the CI has
//! no Blender); the rest run everywhere with a fake Blender path.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::bake::{self, LoadedRecipe};
use redes_core::gltf::Vertice;

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_BLENDER")
        // F20-13: a test never reads or fills the shared library of the user.
        .env("REDES_BIBLIOTECA", dir.join("compartida"))
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        v["ok"].as_bool() == Some(false),
        code != 0,
        "ok:false ⇔ exit ≠ 0: {v}"
    );
    (code, v)
}

fn recipe_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender/build_manhole.receta.json")
}

fn manhole(code: &str, e: f64, attrs: &str) -> String {
    format!(
        r#"{{ "tipo": "nodo", "codigo": "{code}", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
  "e": {e}, "n": 9797000.0, "cota": 2490.0, "cota_tapa": 2492.5, "cota_terreno": 2492.5,
  "diametro": 1.2, "attrs": {{ {attrs} }} }}"#
    )
}

/// Two complete manholes and one without wall thickness.
fn project_with_manholes(dir: &Path) -> PathBuf {
    let complete = r#""espesor_pared": 0.15, "material": "hormigon""#;
    let objects = [
        manhole("PZ-1", 758000.0, complete),
        manhole("PZ-2", 758030.0, complete),
        manhole("PZ-3", 758060.0, r#""material": "hormigon""#),
    ];
    let plan = format!(
        r#"{{ "schema": "redes.plan/1", "proyecto": {{ "nombre": "H", "crs": "EPSG:32717" }},
  "objetos": [{}] }}"#,
        objects.join(",")
    );
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    let project = dir.join("h.redes");
    let p = project.to_str().unwrap();
    assert_eq!(
        run(
            &[
                "proyecto",
                "nuevo",
                "--nombre",
                "H",
                "--crs",
                "EPSG:32717",
                "--salida",
                p
            ],
            dir
        )
        .0,
        0
    );
    let (code, v) = run(
        &["-p", p, "importar", "plan", "--archivo", "plan.json"],
        dir,
    );
    assert_eq!(code, 0, "{v}");
    project
}

fn cube_glb() -> Vec<u8> {
    let v = [
        [-1.0f32, 0.0, -1.0],
        [1.0, 0.0, -1.0],
        [1.0, 0.0, 1.0],
        [-1.0, 0.0, 1.0],
        [-1.0, 2.0, -1.0],
        [1.0, 2.0, -1.0],
        [1.0, 2.0, 1.0],
        [-1.0, 2.0, 1.0],
    ];
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 6, 5],
        [4, 7, 6],
        [0, 4, 5],
        [0, 5, 1],
        [1, 5, 6],
        [1, 6, 2],
        [2, 6, 7],
        [2, 7, 3],
        [3, 7, 4],
        [3, 4, 0],
    ];
    let verts = faces
        .iter()
        .flatten()
        .map(|i| Vertice {
            pos: v[*i],
            normal: [0.0, 0.0, 1.0],
            color: [0.6, 0.6, 0.6],
        })
        .collect();
    redes_core::gltf::glb_desde_vertices(&BTreeMap::from([("modelo".to_string(), verts)]))
        .expect("fits in a .glb")
}

/// Keys the project's complete manholes should bake to.
/// A breakdown that follows the manhole contract: what `build_manhole.py` writes (D24).
fn manhole_breakdown() -> String {
    let loaded = LoadedRecipe::load(&recipe_path()).unwrap();
    let rings_reason = loaded.recipe.breakdown["anillos"].reason.clone();
    let row = |name: &str, quantity: serde_json::Value, unit: &str| {
        serde_json::json!({
            "componente": name, "descripcion": name, "cantidad": quantity, "unidad": unit,
            "material": "hormigon", "dn_mm": null, "clase": null, "fuente": "receta",
            "motivo": if quantity.is_null() { serde_json::json!(rings_reason) } else { serde_json::Value::Null },
        })
    };
    serde_json::json!({
        "schema": "redes.despiece/1",
        "receta": "build_manhole",
        "componentes": [
            row("losa_fondo", serde_json::json!(0.45), "m3"),
            row("cuerpo", serde_json::json!(1.08), "m3"),
            row("losa_superior", serde_json::json!(0.28), "m3"),
            row("marco", serde_json::json!(1), "u"),
            row("tapa", serde_json::json!(1), "u"),
            row("anillos", serde_json::Value::Null, "u"),
        ],
    })
    .to_string()
}

fn expected_keys(project: &Path) -> Vec<String> {
    let loaded = LoadedRecipe::load(&recipe_path()).unwrap();
    let p = redes_core::project_io::load(project).unwrap();
    p.nodes
        .iter()
        .filter(|n| loaded.recipe.applies_to(n))
        .filter_map(|n| loaded.recipe.params_for_node(&p, n).ok())
        .map(|set| loaded.key(&set))
        .collect()
}

#[test]
fn without_blender_a_miss_fails_and_leaves_the_project_untouched() {
    let dir = scratch_dir("sin-blender");
    let project = project_with_manholes(&dir);
    let before = std::fs::read(&project).unwrap();
    let recipe = recipe_path();
    let (code, v) = run(
        &[
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
        ],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(v["error"]["code"], "E_BLENDER_NO_ENCONTRADO", "{v}");
    assert_eq!(std::fs::read(&project).unwrap(), before);
    assert!(!dir.join("biblioteca.json").exists());
}

#[test]
fn cached_pieces_need_no_blender_and_missing_data_keeps_the_fallback() {
    let dir = scratch_dir("cache");
    let project = project_with_manholes(&dir);
    let keys = expected_keys(&project);
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0], keys[1], "two equal manholes share one piece");
    let cached = bake::cached_glb(&dir, &keys[0]);
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::fs::write(&cached, cube_glb()).unwrap();
    std::fs::write(bake::cached_breakdown(&dir, &keys[0]), manhole_breakdown()).unwrap();

    let recipe = recipe_path();
    let (code, v) = run(
        &[
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
            "--sin-blend",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let d = &v["data"];
    assert_eq!(d["objetos"], 3);
    assert_eq!(d["con_pieza"], 2);
    assert_eq!(d["piezas_distintas"], 1);
    assert_eq!(d["horneado"]["de_cache"], 1);
    assert_eq!(d["horneado"]["horneadas"], 0);
    assert_eq!(d["sin_hornear"][0]["codigo"], "PZ-3");
    assert_eq!(d["sin_hornear"][0]["faltan"][0], "espesor_pared");
    assert_eq!(v["warnings"][0]["code"], "W_PARAMETRO_FALTANTE", "{v}");
    // Lone manholes bake without anchors, and the envelope says so (F17-03).
    assert_eq!(d["sin_ancla"].as_array().unwrap().len(), 2, "{v}");
    assert_eq!(d["sin_ancla"][0]["motivo"], "sin tramos conectados");
    assert_eq!(v["warnings"][1]["code"], "W_SIN_ANCLA", "{v}");

    let p = redes_core::project_io::load(&project).unwrap();
    let piece = format!("saneamiento.pozo.inspeccion-{}", &keys[0][..12]);
    assert_eq!(
        p.node_by_code("PZ-1").unwrap().modelo.as_deref(),
        Some(piece.as_str())
    );
    assert_eq!(
        p.node_by_code("PZ-3").unwrap().modelo,
        None,
        "no shape for missing data"
    );
    assert_eq!(p.biblioteca.as_deref(), Some("biblioteca.json"));

    let manifest =
        redes_core::biblioteca::Biblioteca::cargar(&dir.join("biblioteca.json")).unwrap();
    assert_eq!(manifest.piezas.len(), 1);
    let entry = &manifest.piezas[0];
    assert_eq!(entry.id, piece);
    assert_eq!(entry.extras["horneado.clave"], keys[0]);
    assert_eq!(entry.extras["horneado.wall_thickness_m"], "0.15");
    assert_eq!(entry.archivo, bake::cached_glb_relative(&keys[0]));
    assert_eq!(
        entry.despiece.len(),
        6,
        "the breakdown reaches the manifest (D24)"
    );
    // F20-02: the manhole's adaptable measures say they are the recipe's shape (D20).
    let origins = redes_core::bake::piece_origins(entry);
    assert!(
        origins.contains(&(
            "cone_type".to_string(),
            redes_core::bake::ORIGIN_RECIPE_UNSOURCED.to_string()
        )),
        "{origins:?}"
    );

    // The bill of materials adds up the two manholes and says why PZ-3 has none (F20-11).
    let csv = dir.join("materiales.csv");
    let (code, v) = run(
        &[
            "-p",
            project.to_str().unwrap(),
            "cantidades",
            "--grupo",
            "despiece",
            "--csv",
            csv.to_str().unwrap(),
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let lines = v["data"]["despiece"].as_array().unwrap();
    let line = |name: &str| lines.iter().find(|l| l["componente"] == name).unwrap();
    assert_eq!(line("losa_fondo")["cantidad"], 0.9, "{v}");
    assert_eq!(line("losa_fondo")["objetos"], 2);
    assert_eq!(line("tapa")["cantidad"], 2.0);
    assert!(line("anillos")["cantidad"].is_null());
    assert!(
        line("anillos")["motivos"][0]
            .as_str()
            .unwrap()
            .contains("sistema_constructivo"),
        "{v}"
    );
    assert_eq!(v["data"]["objetos"].as_array().unwrap().len(), 2);
    assert_eq!(v["data"]["sin_despiece"][0]["codigo"], "PZ-3", "{v}");
    // RD-M7 (D31, D40): a line names the reference the recipe cites for its measures and says
    // «fuente: receta» for those it fixes without one, in the bill, per object and in the CSV.
    let cover = line("tapa")["fuentes"][0].as_str().unwrap();
    assert!(cover.starts_with("receta según CONAGUA, MAPAS"), "{cover}");
    assert!(cover.ends_with(" + fuente: receta"), "{cover}");
    let object_cover = v["data"]["objetos"][0]["filas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["componente"] == "tapa")
        .unwrap()["fuente"]
        .clone();
    assert_eq!(object_cover.as_str(), Some(cover), "{v}");
    let text = std::fs::read_to_string(&csv).unwrap();
    assert!(text.starts_with('\u{feff}'));
    assert!(
        text.contains("losa_fondo;losa_fondo;hormigon;—;—;m3;0.900;2;receta según ESSMAR"),
        "{text}"
    );
    assert!(text.contains(" + fuente: receta;"), "{text}");
    // No price column (D3). A cited source may name one («CYPE, generador de precios»), so only
    // the header is checked.
    let header = text.lines().next().unwrap().to_lowercase();
    assert!(
        !header.contains("precio") && !header.contains("costo"),
        "{header}"
    );
}

/// Revision of SEG-02 (UX-11): `--carpeta` inside the project's folder written as an absolute path,
/// with `-p` relative, is recorded relative to the project, not refused as a path outside it.
#[test]
fn an_absolute_library_folder_inside_the_project_is_recorded_relative() {
    let dir = scratch_dir("carpeta-absoluta");
    project_with_manholes(&dir);
    let keys = expected_keys(&dir.join("h.redes"));
    let library = std::path::absolute(dir.join("piezas")).unwrap();
    let cached = bake::cached_glb(&library, &keys[0]);
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::fs::write(&cached, cube_glb()).unwrap();
    std::fs::write(
        bake::cached_breakdown(&library, &keys[0]),
        manhole_breakdown(),
    )
    .unwrap();

    let recipe = recipe_path();
    let (code, v) = run(
        &[
            "-p",
            "h.redes",
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--carpeta",
            library.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
            "--sin-blend",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let p = redes_core::project_io::load(&dir.join("h.redes")).unwrap();
    assert_eq!(p.biblioteca.as_deref(), Some("piezas/biblioteca.json"));
}

/// Revision of SEG-02 (UX-11), since F25-06 on `hornear` alone (`biblioteca aplicar` left): a
/// library outside the project's folder is refused with a hint that says where it must be.
#[test]
fn a_library_outside_the_project_says_it_must_be_inside() {
    let dir = scratch_dir("carpeta-fuera");
    project_with_manholes(&dir);
    let keys = expected_keys(&dir.join("h.redes"));
    let library = std::path::absolute(scratch_dir("carpeta-fuera-biblioteca")).unwrap();
    for key in &keys {
        let cached = bake::cached_glb(&library, key);
        std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
        std::fs::write(&cached, cube_glb()).unwrap();
        std::fs::write(bake::cached_breakdown(&library, key), manhole_breakdown()).unwrap();
    }
    let before = std::fs::read(dir.join("h.redes")).unwrap();
    let recipe = recipe_path();
    let (code, v) = run(
        &[
            "-p",
            "h.redes",
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--carpeta",
            library.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
            "--sin-blend",
        ],
        &dir,
    );
    assert_ne!(code, 0, "{v}");
    assert_eq!(v["error"]["code"], "E_PROJ_RUTA_FUERA", "{v}");
    let hint = v["error"]["hint"].as_str().unwrap_or_default();
    assert!(hint.contains("dentro de la carpeta del proyecto"), "{hint}");
    assert_eq!(std::fs::read(dir.join("h.redes")).unwrap(), before);
}

#[test]
fn a_breakdown_that_breaks_its_contract_is_refused() {
    let dir = scratch_dir("despiece");
    let project = project_with_manholes(&dir);
    let keys = expected_keys(&project);
    let cached = bake::cached_glb(&dir, &keys[0]);
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::fs::write(&cached, cube_glb()).unwrap();
    let wrong_unit = manhole_breakdown().replacen("\"m3\"", "\"u\"", 1);
    std::fs::write(bake::cached_breakdown(&dir, &keys[0]), wrong_unit).unwrap();
    let before = std::fs::read(&project).unwrap();
    let recipe = recipe_path();
    let (code, v) = run(
        &[
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
            "--sin-blend",
        ],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(v["error"]["code"], "E_DESPIECE_INVALIDO", "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("losa_fondo"),
        "{v}"
    );
    assert_eq!(std::fs::read(&project).unwrap(), before);
}

#[test]
fn given_sets_without_every_datum_are_refused() {
    let dir = scratch_dir("faltan");
    std::fs::write(dir.join("juegos.json"), r#"[{ "inner_diameter_m": 1.2 }]"#).unwrap();
    let recipe = recipe_path();
    let (code, v) = run(
        &[
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--parametros",
            "juegos.json",
            "--blender",
            NO_BLENDER,
        ],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(v["error"]["code"], "E_PARAMETRO_FALTANTE", "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(
        msg.contains("depth_m") && msg.contains("wall_thickness_m"),
        "{msg}"
    );
}

fn pipe_recipe_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender/build_pipe.receta.json")
}

fn chain_project(dir: &Path) -> PathBuf {
    let project = dir.join("cadena.redes");
    let (code, v) = run(
        &["proyecto", "cadena", "--salida", project.to_str().unwrap()],
        dir,
    );
    assert_eq!(code, 0, "{v}");
    project
}

/// One segment per DN, wall, material and system, not one per link (F17-04).
#[test]
fn the_pipe_recipe_bakes_one_segment_per_pipe_kind_not_per_link() {
    let dir = scratch_dir("tubos-dry");
    let project = chain_project(&dir);
    let recipe = pipe_recipe_path();
    let (code, v) = run(
        &[
            "--dry-run",
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let p = redes_core::project_io::load(&project).unwrap();
    let links = p.links.iter().filter(|l| !l.deleted).count();
    assert_eq!(v["data"]["objetos"], links, "{v}");
    assert_eq!(
        v["data"]["con_pieza"], links,
        "every demo pipe has its data"
    );
    // A kind is also its material: the trunk's DN 200 is concrete and the hamlets' is PVC (F20-13b).
    let kinds: std::collections::BTreeSet<(u32, String, String)> = p
        .links
        .iter()
        .map(|l| (l.d_mm, l.family.clone(), format!("{:?}", l.get("material"))))
        .collect();
    assert_eq!(v["data"]["piezas_distintas"], kinds.len(), "{v}");
    assert!(
        kinds.len() < links / 4,
        "{} kinds for {links} links",
        kinds.len()
    );
}

#[test]
fn a_pipe_without_wall_thickness_is_reported_and_keeps_the_fallback() {
    let dir = scratch_dir("tubos-sin-espesor");
    let project = chain_project(&dir);
    let mut p = redes_core::project_io::load(&project).unwrap();
    let link = p.links.iter_mut().find(|l| l.code == "CL-303").unwrap();
    link.attrs.remove("espesor_pared");
    redes_core::project_io::save(&p, &project).unwrap();
    let recipe = pipe_recipe_path();
    let (code, v) = run(
        &[
            "--dry-run",
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let missing = &v["data"]["sin_hornear"];
    assert_eq!(missing[0]["codigo"], "CL-303", "{v}");
    assert_eq!(missing[0]["faltan"][0], "espesor_pared");
    let warned = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "W_PARAMETRO_FALTANTE");
    assert!(warned, "{v}");
}

/// D22, F20-00c: the bake says which pipes take their measures from the catalogue the network
/// uses and which are drawn «sin especificación de fabricante», and why.
#[test]
fn the_bake_says_which_pipes_follow_the_catalogue_and_labels_the_rest() {
    let dir = scratch_dir("tubos-catalogo");
    let project = chain_project(&dir);
    let mut p = redes_core::project_io::load(&project).unwrap();
    let link = p.links.iter_mut().find(|l| l.code == "TB-003").unwrap();
    link.d_mm = 110;
    for (k, v) in [
        ("diametro_nominal", redes_core::families::Value::Num(110.0)),
        (
            "clase_tuberia",
            redes_core::families::Value::Text("S 16 (0,80 MPa)".into()),
        ),
    ] {
        link.attrs.insert(k.into(), v);
    }
    redes_core::project_io::save(&p, &project).unwrap();
    let catalogue = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/catalogos/pvc-plastigama-presion-ec.catalogo.json");
    let (code, v) = run(
        &[
            "-p",
            project.to_str().unwrap(),
            "importar",
            "catalogo",
            "--archivo",
            catalogue.to_str().unwrap(),
            "--red",
            "agua",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");

    let recipe = pipe_recipe_path();
    let (code, v) = run(
        &[
            "--dry-run",
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let spec = &v["data"]["especificacion"];
    // TB-003 and the five pipes of the demo's northern branch, whose class it declares (F20-13b).
    assert_eq!(
        spec["de_catalogo"], 6,
        "TB-003 and TB-201..205 have their row: {spec}"
    );
    let labelled = spec["sin_especificacion"].as_array().unwrap();
    assert_eq!(
        labelled.len() + 6,
        v["data"]["con_pieza"].as_u64().unwrap() as usize,
        "{spec}"
    );
    assert!(
        labelled
            .iter()
            .all(|o| o["rotulo"] == "sin especificación de fabricante")
    );
    let reason = |code: &str| {
        labelled
            .iter()
            .find(|o| o["codigo"] == code)
            .map(|o| o["motivo"].as_str().unwrap().to_string())
            .unwrap_or_else(|| panic!("{code} not labelled: {spec}"))
    };
    assert!(reason("CL-303").contains("no tiene catálogo de saneamiento"));
    assert!(reason("TB-004").contains("clase"), "{}", reason("TB-004"));
}

fn installed_blender() -> Option<PathBuf> {
    let candidates = std::env::var_os("REDES_BLENDER")
        .map(PathBuf::from)
        .into_iter()
        .chain(
            std::env::var_os("ProgramFiles")
                .map(|p| PathBuf::from(p).join("Blender Foundation/Blender 5.1/blender.exe")),
        );
    candidates.into_iter().find(|p| p.is_file())
}

#[test]
fn blender_bakes_a_batch_once_and_the_cache_serves_it_again() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = scratch_dir("blender");
    let sets = r#"[
      { "inner_diameter_m": 1.2, "depth_m": 2.5, "wall_thickness_m": 0.15, "body_material": "hormigon", "connections": [] },
      { "inner_diameter_m": 1.5, "depth_m": 4.0, "wall_thickness_m": 0.2, "body_material": "hormigon", "connections": [] }
    ]"#;
    std::fs::write(dir.join("juegos.json"), sets).unwrap();
    let recipe = recipe_path();
    let args = [
        "biblioteca",
        "hornear",
        "--receta",
        recipe.to_str().unwrap(),
        "--parametros",
        "juegos.json",
        "--blender",
        blender.to_str().unwrap(),
    ];
    let (code, first) = run(&args, &dir);
    assert_eq!(code, 0, "{first}");
    assert_eq!(first["data"]["horneado"]["horneadas"], 2);
    let paths: Vec<PathBuf> = first["data"]["juegos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|j| PathBuf::from(j["archivo"].as_str().unwrap()))
        .collect();
    let bytes: Vec<Vec<u8>> = paths.iter().map(|p| std::fs::read(p).unwrap()).collect();
    for j in first["data"]["juegos"].as_array().unwrap() {
        let blend = std::fs::read(j["blend"].as_str().unwrap()).expect("review .blend saved");
        assert!(blend.starts_with(b"BLENDER"), "an uncompressed .blend");
    }
    for b in &bytes {
        let m = redes_core::biblioteca::cantidades_glb(b).unwrap();
        assert!(m.cerrada(), "a baked manhole is a closed solid");
    }

    let (code, second) = run(&args, &dir);
    assert_eq!(code, 0, "{second}");
    assert_eq!(second["data"]["horneado"]["de_cache"], 2);
    assert_eq!(second["data"]["horneado"]["horneadas"], 0);
    assert!(
        second["data"]["horneado"]["blender"].is_null(),
        "no Blender on a hit"
    );

    // A fresh bake of the same sets gives the same bytes (D15 determinism, now in a batch).
    for p in &paths {
        std::fs::remove_file(p).unwrap();
    }
    assert_eq!(run(&args, &dir).0, 0);
    let again: Vec<Vec<u8>> = paths.iter().map(|p| std::fs::read(p).unwrap()).collect();
    assert_eq!(again, bytes);
}

#[test]
fn blender_rebakes_the_versioned_pilot_byte_for_byte() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = scratch_dir("piloto");
    let pilot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender/piloto");
    let recipe = recipe_path();
    let given = pilot.join("piloto.json");
    let (code, v) = run(
        &[
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--parametros",
            given.to_str().unwrap(),
            "--blender",
            blender.to_str().unwrap(),
            "--sin-blend",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let key = v["data"]["juegos"][0]["clave"].as_str().unwrap();
    let fresh = std::fs::read(bake::cached_glb(&dir, key)).unwrap();
    let versioned = std::fs::read(pilot.join(format!("{key}.glb")))
        .expect("the versioned pilot is named after the current key");
    assert!(fresh == versioned, "the pilot .glb must be today's bake");
}

#[test]
fn blender_rebakes_the_pipe_pilot_and_points_every_link_at_its_segment() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = scratch_dir("tubo-piloto");
    let pilot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender/piloto/pipe");
    let recipe = pipe_recipe_path();
    let given = pilot.join("piloto.json");
    let (code, v) = run(
        &[
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--parametros",
            given.to_str().unwrap(),
            "--blender",
            blender.to_str().unwrap(),
            "--sin-blend",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let key = v["data"]["juegos"][0]["clave"].as_str().unwrap();
    let fresh = std::fs::read(bake::cached_glb(&dir, key)).unwrap();
    let versioned = std::fs::read(pilot.join(format!("{key}.glb")))
        .expect("the versioned pipe pilot is named after the current key");
    assert!(
        fresh == versioned,
        "the pipe pilot .glb must be today's bake"
    );

    let project = chain_project(&dir);
    let (code, v) = run(
        &[
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            blender.to_str().unwrap(),
            "--sin-blend",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let p = redes_core::project_io::load(&project).unwrap();
    let manifest =
        redes_core::biblioteca::Biblioteca::cargar(&dir.join("biblioteca.json")).unwrap();
    for l in p.links.iter().filter(|l| !l.deleted) {
        let id = l
            .modelo
            .as_deref()
            .unwrap_or_else(|| panic!("{} has no piece", l.code));
        let piece = manifest.piezas.iter().find(|e| e.id == id).unwrap();
        assert_eq!(piece.dn_mm, Some(l.d_mm), "{}", l.code);
        let glb = std::fs::read(dir.join(&piece.archivo)).unwrap();
        redes_core::pipe_layout::PipeSegment::from_glb(&glb).expect("a segment the viewer lays");
    }
}
