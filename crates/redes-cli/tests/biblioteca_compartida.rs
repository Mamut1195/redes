//! F20-13: the shared library of catalogue pieces, with the real binary.
//!
//! Two different projects with the same DN 110 PVC 90° elbow of the same catalogue draw it from
//! the same `.glb` without Blender: the versioned pilot of `tools/blender/piloto/compartida/`
//! stands in for the first bake, or Blender makes it where it is installed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::bake::{self, LoadedRecipe};
use redes_core::catalogue::{self, AssignedCatalogue, Assignment, Network};
use redes_core::families::Value;
use redes_core::geom::{P2, P3};
use redes_core::model::{ElementId, EstadoObjeto, Link, Node, Project};
use redes_core::shared_library::SHARED_LIBRARY_ENV;

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";
const PVC_CATALOGUE: &str = "pvc-plastigama-presion-ec.catalogo.json";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn elbow_recipe() -> PathBuf {
    repo().join("tools/blender/build_elbow.receta.json")
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-compartida-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn run(args: &[&str], dir: &Path, shared: &Path) -> (i32, serde_json::Value) {
    run_with(args, dir, |c| {
        c.env(SHARED_LIBRARY_ENV, shared);
    })
}

fn run_with(
    args: &[&str],
    dir: &Path,
    environment: impl FnOnce(&mut Command),
) -> (i32, serde_json::Value) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_redes"));
    command
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_BLENDER");
    environment(&mut command);
    let out = command.output().expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        v["ok"].as_bool() == Some(false),
        code != 0,
        "ok:false iff exit != 0: {v}"
    );
    (code, v)
}

fn pvc_catalogue() -> AssignedCatalogue {
    let path = repo().join("demo/catalogos").join(PVC_CATALOGUE);
    let text = std::fs::read_to_string(&path).unwrap();
    AssignedCatalogue {
        red: Network::Agua,
        asignacion: Assignment::Red,
        archivo: PVC_CATALOGUE.into(),
        catalogo: catalogue::parse_catalogue(&text).unwrap(),
    }
}

fn node(family: &str, ty: &str, code: &str, at: P2, invert: f64) -> Node {
    Node {
        id: ElementId::new(0, 0),
        family: family.into(),
        ty: ty.into(),
        code: code.into(),
        pos: at,
        z_terrain: invert + 1.5,
        z_rim: invert + 1.5,
        z_invert: invert,
        attrs: BTreeMap::new(),
        datos: BTreeMap::new(),
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        modelo: None,
        deleted: false,
        sin_dato: Vec::new(),
    }
}

/// One project with one PVC elbow: `pipes` are (code, flows towards the elbow, heading in
/// degrees from the elbow). Everything a project chooses differs between the two that use it:
/// place, elevation, codes, heading, which way it turns and which way the water runs.
fn project_with_elbow(
    dir: &Path,
    name: &str,
    centre: (f64, f64),
    invert: f64,
    material: &str,
    dn: Value,
    pipes: [(&str, bool, f64); 2],
) -> PathBuf {
    let mut p = Project::new(name, "EPSG:32717");
    p.catalogos.push(pvc_catalogue());
    let at = |dx: f64, dy: f64| P2::new(centre.0 + dx, centre.1 + dy);
    let mut elbow = node("comun.accesorio", "codo", "CD-1", at(0.0, 0.0), invert);
    elbow.attrs.insert("diametro_nominal".into(), dn);
    elbow
        .attrs
        .insert("material".into(), Value::Text(material.into()));
    let elbow_id = p.add_node(elbow).unwrap();
    for (i, (code, incoming, heading)) in pipes.iter().enumerate() {
        let (dx, dy) = (
            12.0 * heading.to_radians().cos(),
            12.0 * heading.to_radians().sin(),
        );
        let far = p
            .add_node(node(
                "agua.arqueta",
                "medidor",
                &format!("{name}-{i}"),
                at(dx, dy),
                invert,
            ))
            .unwrap();
        let p3 = |x: f64, y: f64| P3::new(centre.0 + x, centre.1 + y, invert);
        let (from, to, path) = if *incoming {
            (far, elbow_id, vec![p3(dx, dy), p3(0.0, 0.0)])
        } else {
            (elbow_id, far, vec![p3(0.0, 0.0), p3(dx, dy)])
        };
        let mut attrs = BTreeMap::new();
        attrs.insert("material".into(), Value::Text(material.into()));
        attrs.insert(
            "clase_tuberia".into(),
            Value::Text("S 16 (0,80 MPa)".into()),
        );
        p.add_link(Link {
            id: ElementId::new(0, 0),
            family: "agua.tuberia".into(),
            ty: "ramal".into(),
            code: code.to_string(),
            from,
            to,
            path,
            d_mm: 110,
            attrs,
            datos: BTreeMap::new(),
            estado: EstadoObjeto::Pendiente,
            observaciones: Vec::new(),
            cota_solera_inicio: None,
            cota_solera_fin: None,
            modelo: None,
            deleted: false,
            sin_dato: Vec::new(),
            height_reference: Some(redes_core::model::DeclaredHeightReference::new(
                redes_core::model::HeightReference::Solera,
                "prueba",
            )),
        })
        .unwrap();
    }
    // Each project in its own folder, with its own cache: only the shared library is common.
    let folder = dir.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{name}.redes"));
    redes_core::project_io::save(&p, &path).unwrap();
    path
}

/// Project A comes from the west and turns left to the north; project B, far away and 2 400 m
/// higher, comes from the east and turns right to the north, with other codes, the pipes in the
/// other order and the material and DN written otherwise.
fn two_projects(dir: &Path) -> [PathBuf; 2] {
    [
        project_with_elbow(
            dir,
            "a",
            (500_000.0, 9_800_000.0),
            100.0,
            "PVC",
            Value::Num(110.0),
            [("TB-1", true, 180.0), ("TB-2", false, 90.0)],
        ),
        project_with_elbow(
            dir,
            "b",
            (761_250.0, 9_784_120.0),
            2_500.0,
            "pvc",
            Value::Int(110),
            [("CL-9", false, 90.0), ("CL-3", true, 0.0)],
        ),
    ]
}

fn elbow_key(project: &Path) -> String {
    let loaded = LoadedRecipe::load(&elbow_recipe()).unwrap();
    let p = redes_core::project_io::load(project).unwrap();
    let n = p.node_by_code("CD-1").unwrap();
    loaded.key(&loaded.recipe.params_for_node(&p, n).unwrap())
}

fn hornear(project: &Path, blender: &str, dir: &Path, shared: &Path) -> serde_json::Value {
    let recipe = elbow_recipe();
    let (code, v) = run(
        &[
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            blender,
            "--sin-blend",
        ],
        dir,
        shared,
    );
    assert_eq!(code, 0, "{v}");
    v
}

fn project_glb(project: &Path, key: &str) -> Vec<u8> {
    std::fs::read(bake::cached_glb(project.parent().unwrap(), key)).unwrap()
}

/// The acceptance of F20-13: with the elbow in the shared library (the versioned pilot stands in
/// for the first bake), two different projects draw it from the same `.glb` and no Blender runs.
#[test]
fn two_projects_draw_the_same_shared_elbow_without_blender() {
    let dir = tempdir("dos-proyectos");
    let shared = dir.join("compartida");
    let [a, b] = two_projects(&dir);
    let key = elbow_key(&a);
    assert_eq!(elbow_key(&b), key, "nothing of the site is in the key");

    let pilot = repo().join(format!("tools/blender/piloto/compartida/{key}.glb"));
    let pilot_bytes = std::fs::read(&pilot).unwrap_or_else(|_| {
        panic!(
            "no versioned shared pilot {key}: rebake it with\nredes biblioteca hornear --catalogo \
             demo/catalogos/{PVC_CATALOGUE} --receta tools/blender/build_elbow.receta.json \
             --compartida <tmp> --sin-blend\nand copy <tmp>/biblioteca/horneado/{key}.glb and \
             {key}.despiece.json to tools/blender/piloto/compartida/"
        )
    });
    let shared_glb = bake::cached_glb(&shared, &key);
    std::fs::create_dir_all(shared_glb.parent().unwrap()).unwrap();
    std::fs::write(&shared_glb, &pilot_bytes).unwrap();
    std::fs::copy(
        pilot.with_extension("despiece.json"),
        bake::cached_breakdown(&shared, &key),
    )
    .unwrap();

    for project in [&a, &b] {
        let v = hornear(project, NO_BLENDER, &dir, &shared);
        let report = &v["data"]["horneado"];
        assert_eq!(report["horneadas"], 0, "{v}");
        assert_eq!(report["de_compartida"], 1, "{v}");
        assert_eq!(project_glb(project, &key), pilot_bytes);
        let p = redes_core::project_io::load(project).unwrap();
        let modelo = p.node_by_code("CD-1").unwrap().modelo.clone().unwrap();
        assert!(modelo.ends_with(&key[..12]), "{modelo}");
        let manifest = redes_core::biblioteca::Biblioteca::cargar(
            &project.parent().unwrap().join("biblioteca.json"),
        )
        .unwrap();
        let entry = manifest.piezas.iter().find(|e| e.id == modelo).unwrap();
        assert_eq!(
            entry.extras.get(bake::SHARED_EXTRA).map(String::as_str),
            Some(bake::SHARED_VALUE),
            "the inspector can say where the piece comes from"
        );
        assert!(
            !entry.despiece.is_empty(),
            "the breakdown travels with the piece"
        );
    }
}

/// `--catalogo` resolves the whole set of a catalogue without a project; dry, it bakes nothing
/// and says which rows no recipe draws. `lista --compartida` lists what the shared library has.
#[test]
fn a_catalogue_lists_its_set_and_the_shared_library_lists_its_pieces() {
    let dir = tempdir("catalogo");
    let shared = dir.join("compartida");
    let catalogue = repo().join("demo/catalogos").join(PVC_CATALOGUE);
    let (code, v) = run(
        &[
            "--dry-run",
            "biblioteca",
            "hornear",
            "--catalogo",
            catalogue.to_str().unwrap(),
            "--recetas",
            repo().join("tools/blender").to_str().unwrap(),
            "--blender",
            NO_BLENDER,
        ],
        &dir,
        &shared,
    );
    assert_eq!(code, 0, "{v}");
    let recipes = v["data"]["recetas"].as_array().unwrap();
    let of = |name: &str| {
        recipes
            .iter()
            .find(|r| r["receta"] == name)
            .unwrap_or_else(|| panic!("{name}: {v}"))
    };
    assert_eq!(of("build_elbow")["piezas"], 8, "two angles of four DN: {v}");
    assert_eq!(of("build_tee")["piezas"], 4, "{v}");
    assert_eq!(of("build_elbow")["horneado"]["por_hornear"], 8, "{v}");
    assert!(
        v["data"]["sin_receta"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["tipo"] == "union"),
        "a union has no recipe and is said so: {v}"
    );
    assert!(
        !shared.join("biblioteca.json").exists(),
        "dry: nothing written"
    );

    let (code, v) = run(&["biblioteca", "lista", "--compartida"], &dir, &shared);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["piezas"].as_array().unwrap().len(), 0, "{v}");
    assert_eq!(
        v["data"]["carpeta"].as_str(),
        Some(shared.to_str().unwrap()),
        "{v}"
    );
}

/// Leaves the versioned shared pilot of `key` in the cache of a library folder.
fn pilot_into(folder: &Path, key: &str) {
    let pilot = repo().join(format!("tools/blender/piloto/compartida/{key}.glb"));
    let glb = bake::cached_glb(folder, key);
    std::fs::create_dir_all(glb.parent().unwrap()).unwrap();
    std::fs::copy(&pilot, &glb).unwrap();
    std::fs::copy(
        pilot.with_extension("despiece.json"),
        bake::cached_breakdown(folder, key),
    )
    .unwrap();
}

/// Consejo de F20-13 (B3): a truncated shared manifest gives a warning and is left aside; the
/// project bakes with its own library and the damaged file is not overwritten.
#[test]
fn a_truncated_shared_manifest_warns_and_does_not_break_the_bake() {
    let dir = tempdir("manifiesto-truncado");
    let shared = dir.join("compartida");
    let [a, _] = two_projects(&dir);
    let key = elbow_key(&a);
    pilot_into(a.parent().unwrap(), &key);
    pilot_into(&shared, &key);
    let truncated = "{\n  \"schema\": \"redes.biblioteca/1\",\n  \"piezas\": [\n    {\"id\": \"cod";
    std::fs::write(shared.join("biblioteca.json"), truncated).unwrap();

    let v = hornear(&a, NO_BLENDER, &dir, &shared);
    assert!(
        v["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_BIBLIOTECA_COMPARTIDA"),
        "{v}"
    );
    assert_eq!(v["data"]["compartida"], serde_json::Value::Null, "{v}");
    assert_eq!(v["data"]["horneado"]["de_compartida"], 0, "{v}");
    assert_eq!(
        std::fs::read_to_string(shared.join("biblioteca.json")).unwrap(),
        truncated,
        "a manifest that cannot be read is not overwritten"
    );
    let p = redes_core::project_io::load(&a).unwrap();
    assert!(p.node_by_code("CD-1").unwrap().modelo.is_some());
}

/// Consejo de F20-13 (Q1): without `$REDES_BIBLIOTECA` or `--compartida` no shared library is
/// used, and nothing is written in the user's local data folder.
#[test]
fn without_a_named_shared_library_none_is_used() {
    let dir = tempdir("sin-compartida");
    let local_data = dir.join("datos-locales");
    let [a, _] = two_projects(&dir);
    let key = elbow_key(&a);
    pilot_into(a.parent().unwrap(), &key);
    let recipe = elbow_recipe();
    let (code, v) = run_with(
        &[
            "-p",
            a.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
            "--sin-blend",
        ],
        &dir,
        |c| {
            c.env_remove(SHARED_LIBRARY_ENV)
                .env("LOCALAPPDATA", &local_data)
                .env("XDG_DATA_HOME", &local_data);
        },
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["compartida"], serde_json::Value::Null, "{v}");
    assert!(!local_data.exists(), "no default shared library");

    let (code, v) = run_with(&["biblioteca", "lista", "--compartida"], &dir, |c| {
        c.env_remove(SHARED_LIBRARY_ENV)
            .env("LOCALAPPDATA", &local_data);
    });
    assert_ne!(code, 0, "{v}");
    assert_eq!(v["error"]["code"], "E_IO_NOT_FOUND", "{v}");

    let catalogue = repo().join("demo/catalogos").join(PVC_CATALOGUE);
    let (code, v) = run_with(
        &[
            "--dry-run",
            "biblioteca",
            "hornear",
            "--catalogo",
            catalogue.to_str().unwrap(),
        ],
        &dir,
        |c| {
            c.env_remove(SHARED_LIBRARY_ENV)
                .env("LOCALAPPDATA", &local_data);
        },
    );
    assert_ne!(code, 0, "{v}");
    assert_eq!(v["error"]["code"], "E_BIBLIOTECA_COMPARTIDA", "{v}");
}

/// Consejo de F20-13 (Q3): `--red` is `agua` unless given, and a catalogue that declares another
/// network is refused rather than baked for the wrong one.
#[test]
fn a_catalogue_declaring_another_network_is_refused() {
    let dir = tempdir("red-del-catalogo");
    let shared = dir.join("compartida");
    let text = std::fs::read_to_string(repo().join("demo/catalogos").join(PVC_CATALOGUE)).unwrap();
    let mut raw: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
    raw["red"] = "saneamiento".into();
    let sewer = dir.join("saneamiento.catalogo.json");
    std::fs::write(&sewer, raw.to_string()).unwrap();
    let recipes = repo().join("tools/blender");
    let bake = |extra: &[&str]| {
        let mut args = vec![
            "--dry-run",
            "biblioteca",
            "hornear",
            "--catalogo",
            sewer.to_str().unwrap(),
            "--recetas",
            recipes.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
        ];
        args.extend_from_slice(extra);
        run(&args, &dir, &shared)
    };
    let (code, v) = bake(&[]);
    assert_ne!(code, 0, "{v}");
    assert_eq!(v["error"]["code"], "E_CATALOGO_RED", "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("saneamiento"),
        "{v}"
    );
    let (code, v) = bake(&["--red", "saneamiento"]);
    assert_eq!(code, 0, "{v}");
}

fn installed_blender() -> Option<PathBuf> {
    std::env::var_os("REDES_BLENDER")
        .map(PathBuf::from)
        .into_iter()
        .chain(
            std::env::var_os("ProgramFiles")
                .map(|p| PathBuf::from(p).join("Blender Foundation/Blender 5.1/blender.exe")),
        )
        .find(|p| p.is_file())
}

/// The same acceptance after a real first bake: project A bakes the elbow with Blender and leaves
/// it in the shared library; project B gets the same bytes with no Blender.
#[test]
fn blender_bakes_once_and_the_second_project_needs_no_blender() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = tempdir("primer-horneado");
    let shared = dir.join("compartida");
    let [a, b] = two_projects(&dir);
    let key = elbow_key(&a);
    let first = hornear(&a, blender.to_str().unwrap(), &dir, &shared);
    assert_eq!(first["data"]["horneado"]["horneadas"], 1, "{first}");
    assert!(bake::cached_glb(&shared, &key).is_file(), "published");
    let second = hornear(&b, NO_BLENDER, &dir, &shared);
    assert_eq!(second["data"]["horneado"]["de_compartida"], 1, "{second}");
    assert_eq!(project_glb(&a, &key), project_glb(&b, &key));
    let pilot = repo().join(format!("tools/blender/piloto/compartida/{key}.glb"));
    assert!(
        std::fs::read(pilot).is_ok_and(|bytes| bytes == project_glb(&a, &key)),
        "the versioned pilot is today's bake"
    );
}
