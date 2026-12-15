use serde_json::json;

use super::index::entry_folder;
use super::*;
use crate::error::ErrorCode;
use crate::library_element::MANIFEST_FILE;
use crate::library_element::tests::{bolt, bolt_mesh, glb};
use crate::storage::{MemoryStorage, Storage};

const VALVE: &str = "valvulas/compuerta-bridada";

fn roots() -> LibraryRoots {
    LibraryRoots {
        official: Some(PathBuf::from("oficial")),
        company: Some(PathBuf::from("empresa")),
        user: Some(PathBuf::from("usuario")),
    }
}

fn summary(level: u8) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "schema": "redes.biblioteca/1", "nivel": level,
        "familia_redes": "agua.valvula", "subtipo": "compuerta",
    }))
    .unwrap()
}

/// `storage` with an element `id@version` in the layer folder `root`.
fn with_element(storage: MemoryStorage, root: &str, id: &str, version: &str) -> MemoryStorage {
    let manifest = entry_folder(Path::new(root), id, version).join(MANIFEST_FILE);
    storage.with(manifest, summary(1))
}

fn resolve(storage: &MemoryStorage, roots: &LibraryRoots, reference: &str) -> Resolution {
    let library = Library::load(storage, roots).unwrap();
    library.resolve(storage, &ElementRef::parse(reference).unwrap())
}

fn codes(warnings: &[LayerWarning]) -> Vec<&'static str> {
    warnings.iter().map(|w| w.code).collect()
}

#[test]
fn versions_are_major_minor_compared_as_numbers() {
    let v = |t| Version::parse(t).unwrap();
    assert!(v("1.10") > v("1.9"));
    assert!(v("2.0") > v("1.10"));
    assert_eq!(v("0.3").to_string(), "0.3");
    for wrong in ["1", "1.", ".1", "1.0.0", "01.0", "1.01", "a.b", "-1.0", ""] {
        assert_eq!(Version::parse(wrong), None, "{wrong}");
    }
}

#[test]
fn a_reference_names_its_layer_its_identity_and_its_version() {
    let r = ElementRef::parse("empresa/valvulas/compuerta-bridada@2.1").unwrap();
    assert_eq!(r.layer, Some(Layer::Company));
    assert_eq!(r.id, VALVE);
    assert_eq!(
        r.version,
        VersionRequest::Exact(Version { major: 2, minor: 1 })
    );
    assert_eq!(r.to_string(), "empresa/valvulas/compuerta-bridada@2.1");
    let major = ElementRef::parse("valvulas/compuerta-bridada@1").unwrap();
    assert_eq!(major.layer, None);
    assert_eq!(major.version, VersionRequest::Major(1));
    assert_eq!(major.to_string(), "valvulas/compuerta-bridada@1");
    for wrong in [
        "valvulas/compuerta-bridada",
        "nube/valvulas/compuerta-bridada@1.0",
        "valvulas@1.0",
        "a/b/c/d@1.0",
        "Valvulas/compuerta@1.0",
        "valvulas/compuerta@1.x",
        "valvulas/compuerta@",
    ] {
        assert_eq!(ElementRef::parse(wrong), None, "{wrong}");
    }
}

#[test]
fn the_caller_gives_the_folders_of_the_layers() {
    let os = |t: &str| Some(std::ffi::OsString::from(t));
    assert_eq!(
        user_library_root(os("D:/mia"), os("C:/AppData")),
        Some(PathBuf::from("D:/mia"))
    );
    assert_eq!(
        user_library_root(os(""), os("C:/AppData")),
        Some(Path::new("C:/AppData").join("Redes").join("biblioteca"))
    );
    assert_eq!(user_library_root(None, None), None);
    assert_eq!(
        company_library_root(os("//servidor/redes")),
        Some(Path::new("//servidor/redes").join("elementos"))
    );
    assert_eq!(company_library_root(os("")), None);
    assert_eq!(
        official_library_root(None, Some(Path::new("C:/Redes"))),
        Some(Path::new("C:/Redes").join("biblioteca"))
    );
    assert_eq!(
        official_library_root(os("repo/biblioteca-oficial"), Some(Path::new("C:/Redes"))),
        Some(PathBuf::from("repo/biblioteca-oficial"))
    );
    assert_eq!(official_library_root(None, None), None);
    let enabled: Vec<Layer> = roots().enabled().into_iter().map(|(l, _)| l).collect();
    assert_eq!(enabled, Layer::BY_CLOSENESS);
}

#[test]
fn the_user_shadows_the_official_and_says_so() {
    let storage = with_element(MemoryStorage::new(), "oficial", VALVE, "1.0");
    let storage = with_element(storage, "usuario", VALVE, "1.0");
    let found = resolve(&storage, &roots(), "valvulas/compuerta-bridada@1.0");
    let resolved = found.found.unwrap();
    assert_eq!(resolved.layer, Layer::User);
    assert_eq!(resolved.shadows, [Layer::Official]);
    assert_eq!(
        resolved.folder,
        Path::new("usuario")
            .join("valvulas")
            .join("compuerta-bridada")
            .join("1.0")
    );
    assert_eq!(codes(&found.warnings), [SHADOWED_WARNING]);
    assert!(found.warnings[0].message.contains("usuario"));
    assert!(found.warnings[0].message.contains("oficial"));

    let library = Library::load(&storage, &roots()).unwrap();
    let v1 = Version { major: 1, minor: 0 };
    assert_eq!(
        library.shadowed_by(Layer::Official, VALVE, v1),
        Some(Layer::User)
    );
    assert_eq!(library.shadowed_by(Layer::User, VALVE, v1), None);

    let asked = resolve(&storage, &roots(), "oficial/valvulas/compuerta-bridada@1.0");
    assert_eq!(asked.found.unwrap().layer, Layer::Official);
    assert!(asked.warnings.is_empty(), "{:?}", asked.warnings);
}

#[test]
fn a_layer_turned_off_takes_no_part() {
    let storage = with_element(MemoryStorage::new(), "oficial", VALVE, "1.0");
    let storage = with_element(storage, "oficial", "pernos/hexagonal", "1.0");
    let storage = with_element(storage, "usuario", VALVE, "1.0");
    let off = roots().without_official();
    let found = resolve(&storage, &off, "valvulas/compuerta-bridada@1.0");
    assert_eq!(found.found.unwrap().layer, Layer::User);
    assert!(found.warnings.is_empty(), "{:?}", found.warnings);
    assert!(
        resolve(&storage, &off, "pernos/hexagonal@1.0")
            .found
            .is_none()
    );
    assert!(
        resolve(&storage, &off, "oficial/pernos/hexagonal@1.0")
            .found
            .is_none()
    );
    let library = Library::load(&storage, &off).unwrap();
    assert!(library.layers().iter().all(|l| l.layer != Layer::Official));
}

#[test]
fn an_exact_version_is_exact_and_a_major_takes_its_highest_minor() {
    let mut storage = MemoryStorage::new();
    for version in ["1.2", "1.9", "1.10", "2.0"] {
        storage = with_element(storage, "empresa", VALVE, version);
    }
    let version = |reference: &str| {
        resolve(&storage, &roots(), reference)
            .found
            .map(|r| r.entry.version)
    };
    assert_eq!(
        version("valvulas/compuerta-bridada@1.9").as_deref(),
        Some("1.9")
    );
    assert_eq!(
        version("valvulas/compuerta-bridada@1").as_deref(),
        Some("1.10")
    );
    assert_eq!(
        version("valvulas/compuerta-bridada@2").as_deref(),
        Some("2.0")
    );
    assert_eq!(version("valvulas/compuerta-bridada@1.3"), None);
    assert_eq!(version("valvulas/compuerta-bridada@3"), None);
}

#[test]
fn the_index_finds_by_identity_and_by_redes_family() {
    let storage = with_element(MemoryStorage::new(), "empresa", VALVE, "1.0").with(
        "empresa/pernos/m16/1.0/elemento.json",
        br#"{"nivel": 0}"#.to_vec(),
    );
    let layer = LayerIndex::load(&storage, Layer::Company, Path::new("empresa")).unwrap();
    assert!(!layer.from_index);
    let valves = layer.by_family("agua.valvula", Some("compuerta"));
    assert_eq!(valves.len(), 1);
    assert_eq!(valves[0].id, VALVE);
    assert_eq!(valves[0].level, 1);
    assert_eq!(valves[0].path, "valvulas/compuerta-bridada/1.0");
    assert!(layer.by_family("agua.valvula", None).is_empty());
    assert_eq!(layer.entries().count(), 2);
}

#[test]
fn a_layer_without_a_folder_yet_is_empty() {
    let layer = LayerIndex::load(&MemoryStorage::new(), Layer::User, Path::new("usuario")).unwrap();
    assert_eq!(layer.entries().count(), 0);
    assert!(layer.warnings.is_empty());
}

#[test]
fn a_matching_index_is_used_without_opening_a_manifest() {
    let storage = with_element(MemoryStorage::new(), "empresa", VALVE, "1.0");
    let root = Path::new("empresa");
    let walked = LayerIndex::load(&storage, Layer::Company, root).unwrap();
    write_index(&storage, root, walked.entries()).unwrap();
    // The manifest goes unreadable: a used index never opens it.
    storage
        .write(
            &root.join("valvulas/compuerta-bridada/1.0/elemento.json"),
            b"no es json",
        )
        .unwrap();
    let indexed = LayerIndex::load(&storage, Layer::Company, root).unwrap();
    assert!(indexed.from_index);
    assert!(indexed.warnings.is_empty(), "{:?}", indexed.warnings);
    assert_eq!(
        indexed.entries().collect::<Vec<_>>(),
        walked.entries().collect::<Vec<_>>()
    );
}

#[test]
fn a_stale_index_warns_and_gives_the_same_answer() {
    let root = Path::new("empresa");
    let storage = with_element(MemoryStorage::new(), "empresa", VALVE, "1.0");
    let first = LayerIndex::load(&storage, Layer::Company, root).unwrap();
    write_index(&storage, root, first.entries()).unwrap();
    let storage = with_element(storage, "empresa", VALVE, "1.1");
    let fresh = MemoryStorage::new();
    let fresh = with_element(
        with_element(fresh, "empresa", VALVE, "1.0"),
        "empresa",
        VALVE,
        "1.1",
    );

    let stale = resolve(&storage, &roots(), "valvulas/compuerta-bridada@1");
    let walked = resolve(&fresh, &roots(), "valvulas/compuerta-bridada@1");
    assert_eq!(stale.found, walked.found);
    assert_eq!(stale.found.unwrap().entry.version, "1.1");
    let library = Library::load(&storage, &roots()).unwrap();
    assert_eq!(codes(&library.warnings()), [STALE_INDEX_WARNING]);
    assert!(library.warnings()[0].message.contains("1.1"));
    assert!(walked.warnings.is_empty());

    // An index naming a folder that is gone.
    let gone = MemoryStorage::new().with(
        root.join(INDEX_FILE),
        storage.get(&root.join(INDEX_FILE)).unwrap(),
    );
    let library = Library::load(&gone, &roots()).unwrap();
    assert_eq!(codes(&library.warnings()), [STALE_INDEX_WARNING]);
    assert!(
        library
            .resolve(
                &gone,
                &ElementRef::parse("valvulas/compuerta-bridada@1.0").unwrap()
            )
            .found
            .is_none()
    );

    // An unreadable index.
    let broken = with_element(MemoryStorage::new(), "empresa", VALVE, "1.0")
        .with(root.join(INDEX_FILE), b"{".to_vec());
    let found = resolve(&broken, &roots(), "valvulas/compuerta-bridada@1.0");
    assert_eq!(found.found.unwrap().entry.version, "1.0");
    assert_eq!(
        codes(&Library::load(&broken, &roots()).unwrap().warnings()),
        [STALE_INDEX_WARNING]
    );
}

#[test]
fn a_manifest_edited_under_its_index_is_caught_when_used() {
    let root = Path::new("empresa");
    let storage = with_element(MemoryStorage::new(), "empresa", VALVE, "1.0");
    let first = LayerIndex::load(&storage, Layer::Company, root).unwrap();
    write_index(&storage, root, first.entries()).unwrap();
    let manifest = root.join("valvulas/compuerta-bridada/1.0/elemento.json");
    storage.write(&manifest, &summary(2)).unwrap();

    let found = resolve(&storage, &roots(), "valvulas/compuerta-bridada@1.0");
    assert_eq!(codes(&found.warnings), [STALE_INDEX_WARNING]);
    let entry = found.found.unwrap().entry;
    assert_eq!(
        entry.fingerprint,
        crate::base::Fingerprint::of(&summary(2)).blake3
    );
    assert_ne!(
        entry.fingerprint,
        first.entries().next().unwrap().fingerprint
    );
}

#[test]
fn an_index_that_names_a_folder_out_of_its_place_is_not_trusted() {
    let root = Path::new("empresa");
    let storage = with_element(MemoryStorage::new(), "empresa", VALVE, "1.0");
    let first = LayerIndex::load(&storage, Layer::Company, root).unwrap();
    let mut entry = first.entries().next().unwrap().clone();
    entry.path = "../../fuera".into();
    write_index(&storage, root, [&entry]).unwrap();
    let layer = LayerIndex::load(&storage, Layer::Company, root).unwrap();
    assert!(!layer.from_index);
    assert_eq!(codes(&layer.warnings), [STALE_INDEX_WARNING]);
    assert_eq!(
        layer.folder_of(layer.entries().next().unwrap()),
        entry_folder(root, VALVE, "1.0")
    );
}

/// A valid bolt at `<base>/pernos/hexagonal-iso4017/<version>` among `storage`'s files.
fn bolt_at(storage: MemoryStorage, base: &str, version: &str) -> (MemoryStorage, PathBuf) {
    let folder = entry_folder(Path::new(base), "pernos/hexagonal-iso4017", version);
    let mut manifest = bolt();
    manifest["version"] = json!(version);
    let storage = storage
        .with(
            folder.join(MANIFEST_FILE),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .with(folder.join("modelo.glb"), glb(&bolt_mesh()));
    (storage, folder)
}

#[test]
fn importing_copies_a_valid_element_and_indexes_it() {
    let (storage, folder) = bolt_at(MemoryStorage::new(), "entrega", "1.0");
    let layer = Path::new("usuario");
    let imported = import_element(&storage, &storage, &folder, layer).unwrap();
    assert!(
        imported.check.errors.is_empty(),
        "{:?}",
        imported.check.errors
    );
    let destination = entry_folder(layer, "pernos/hexagonal-iso4017", "1.0");
    assert_eq!(imported.destination.as_deref(), Some(destination.as_path()));
    assert_eq!(
        imported.copied,
        [PathBuf::from("modelo.glb"), PathBuf::from(MANIFEST_FILE)]
    );
    assert_eq!(
        storage.get(&destination.join("modelo.glb")),
        storage.get(&folder.join("modelo.glb"))
    );
    let index = LayerIndex::load(&storage, Layer::User, layer).unwrap();
    assert!(index.from_index, "{:?}", index.warnings);
    assert_eq!(index.entries().count(), 1);
}

#[test]
fn two_imports_keep_both() {
    let (storage, first) = bolt_at(MemoryStorage::new(), "entrega", "1.0");
    let (storage, second) = bolt_at(storage, "entrega", "1.1");
    let layer = Path::new("empresa");
    import_element(&storage, &storage, &first, layer).unwrap();
    import_element(&storage, &storage, &second, layer).unwrap();
    let index = LayerIndex::load(&storage, Layer::Company, layer).unwrap();
    assert!(index.from_index, "{:?}", index.warnings);
    let versions: Vec<&str> = index.entries().map(|e| e.version.as_str()).collect();
    assert_eq!(versions, ["1.0", "1.1"]);
}

#[test]
fn a_refused_element_leaves_the_layer_as_it_was() {
    let (storage, folder) = bolt_at(MemoryStorage::new(), "entrega", "1.0");
    let mut manifest = bolt();
    manifest["unidades"] = json!("mm");
    storage
        .write(
            &folder.join(MANIFEST_FILE),
            &serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
    let before = storage.paths();
    let imported = import_element(&storage, &storage, &folder, Path::new("usuario")).unwrap();
    assert_eq!(imported.destination, None);
    assert!(imported.copied.is_empty());
    assert_eq!(
        imported.check.errors[0].error.code(),
        ErrorCode::LibraryUnits
    );
    assert_eq!(storage.paths(), before);
}

#[test]
fn a_published_version_is_never_touched() {
    let (storage, folder) = bolt_at(MemoryStorage::new(), "entrega", "1.0");
    let layer = Path::new("usuario");
    import_element(&storage, &storage, &folder, layer).unwrap();
    let again = import_element(&storage, &storage, &folder, layer).unwrap();
    assert!(again.already_there);
    assert!(again.copied.is_empty());

    let mut manifest = bolt();
    manifest["autor"] = json!("otro");
    storage
        .write(
            &folder.join(MANIFEST_FILE),
            &serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
    let published = entry_folder(layer, "pernos/hexagonal-iso4017", "1.0").join(MANIFEST_FILE);
    let before = storage.get(&published);
    let refused = import_element(&storage, &storage, &folder, layer).unwrap_err();
    assert_eq!(refused.code(), ErrorCode::LibraryVersionPublished);
    assert!(refused.message().contains(MANIFEST_FILE), "{refused}");
    assert_eq!(storage.get(&published), before);
}

#[test]
fn checking_a_layer_validates_each_element_and_compares_its_index() {
    let (storage, _) = bolt_at(MemoryStorage::new(), "capa", "1.0");
    let storage = storage.with("capa/pernos/suelto/elemento.json", summary(0));
    let root = Path::new("capa");
    let check = check_layer(&storage, root).unwrap();
    assert_eq!(check.elements.len(), 1);
    assert!(check.elements[0].1.errors.is_empty());
    assert_eq!(
        check.elements[0].0,
        Path::new("pernos").join("hexagonal-iso4017").join("1.0")
    );
    assert_eq!(check.misplaced, [Path::new("pernos/suelto/elemento.json")]);
    assert!(check.has_errors());
    assert_eq!(check.index, IndexState::Missing);

    storage
        .remove(Path::new("capa/pernos/suelto/elemento.json"))
        .unwrap();
    let check = check_layer(&storage, root).unwrap();
    assert!(!check.has_errors());
    write_index(&storage, root, &check.entries).unwrap();
    assert_eq!(
        check_layer(&storage, root).unwrap().index,
        IndexState::Current
    );

    let manifest = entry_folder(root, "pernos/hexagonal-iso4017", "1.0").join(MANIFEST_FILE);
    let mut edited = storage.get(&manifest).unwrap();
    edited.push(b'\n');
    storage.write(&manifest, &edited).unwrap();
    assert_eq!(
        check_layer(&storage, root).unwrap().index,
        IndexState::Stale
    );
}

#[test]
fn the_index_is_written_in_order_and_says_its_schema() {
    let storage = with_element(MemoryStorage::new(), "capa", VALVE, "1.10");
    let storage = with_element(storage, "capa", VALVE, "1.9");
    let root = Path::new("capa");
    let layer = LayerIndex::load(&storage, Layer::Company, root).unwrap();
    let mut reversed: Vec<&IndexEntry> = layer.entries().collect();
    reversed.reverse();
    let path = write_index(&storage, root, reversed).unwrap();
    let written: serde_json::Value = serde_json::from_slice(&storage.get(&path).unwrap()).unwrap();
    assert_eq!(written["schema"], INDEX_SCHEMA);
    assert_eq!(written["elementos"][0]["version"], "1.9");
    assert_eq!(written["elementos"][1]["version"], "1.10");
    assert_eq!(
        written["elementos"][0]["ruta"],
        "valvulas/compuerta-bridada/1.9"
    );
    assert_eq!(written["elementos"][0]["familia_redes"], "agua.valvula");
}

/// `storage` with an official element `id@version` whose source is `source`.
fn with_source(storage: MemoryStorage, id: &str, version: &str, source: &str) -> MemoryStorage {
    let manifest = entry_folder(Path::new("oficial"), id, version).join(MANIFEST_FILE);
    let text = json!({
        "schema": "redes.biblioteca/1", "nivel": 0,
        "origen": { "herramienta": "blender", "version": "5.1", "fuente": source },
    });
    storage.with(manifest, serde_json::to_vec(&text).unwrap())
}

#[test]
fn a_layer_publishes_the_recipe_of_each_elements_highest_version() {
    let storage = with_source(
        MemoryStorage::new(),
        "accesorios/codo",
        "1.9",
        "fuente/build_elbow_old.receta.json",
    );
    let storage = with_source(
        storage,
        "accesorios/codo",
        "1.10",
        "fuente/build_elbow.receta.json",
    );
    let storage = with_source(
        storage,
        "accesorios/tee",
        "1.0",
        "fuente/build_tee.receta.json",
    );
    let layer = LayerIndex::load(&storage, Layer::Official, Path::new("oficial")).unwrap();
    let recipes = layer_recipes(&storage, &layer);
    let names: Vec<&str> = recipes.keys().map(String::as_str).collect();
    assert_eq!(names, ["build_elbow", "build_tee"]);
    assert_eq!(
        recipes["build_elbow"],
        entry_folder(Path::new("oficial"), "accesorios/codo", "1.10")
            .join("fuente/build_elbow.receta.json")
    );
}

#[test]
fn only_a_contract_right_in_the_source_folder_is_a_recipe() {
    let sources = [
        "fuente/build_x.receta.json",
        "build_x.receta.json",
        "fuente/sub/build_x.receta.json",
        "fuente/../../build_x.receta.json",
        "/fuente/build_x.receta.json",
        "fuente/build_x.json",
        "fuente/.receta.json",
        "otra/build_x.receta.json",
    ];
    let mut storage = MemoryStorage::new();
    for (i, source) in sources.iter().enumerate() {
        storage = with_source(storage, &format!("f/e{i}"), "1.0", source);
    }
    let layer = LayerIndex::load(&storage, Layer::Official, Path::new("oficial")).unwrap();
    let recipes = layer_recipes(&storage, &layer);
    assert_eq!(recipes.len(), 1, "{recipes:?}");
    assert!(recipes["build_x"].ends_with("f/e0/1.0/fuente/build_x.receta.json"));
}

/// The environment as the CLI and the app read it: every layer named, the program in `bin/`.
fn named_environment(without_official: bool) -> RootsFromEnvironment {
    RootsFromEnvironment {
        user: Some("perfil/usuario".into()),
        appdata: Some("appdata".into()),
        shared: Some("compartida".into()),
        official: None,
        program_dir: Some(PathBuf::from("bin")),
        without_official,
    }
}

/// F25-06: the CLI and the app build the layers from the environment they read with one function
/// of the core, so both see the same layers; `--sin-oficial` turns the official one off.
#[test]
fn the_roots_come_from_the_environment_read_and_without_official_leaves_it_out() {
    let roots = library_roots(named_environment(false));
    assert_eq!(
        roots,
        LibraryRoots {
            official: Some(PathBuf::from("bin").join(OFFICIAL_PACKAGE_DIR)),
            company: Some(PathBuf::from("compartida").join(COMPANY_ELEMENTS_DIR)),
            user: Some(PathBuf::from("perfil/usuario")),
        }
    );
    let off = library_roots(named_environment(true));
    assert_eq!(off, roots.clone().without_official());
    let bare = library_roots(RootsFromEnvironment {
        appdata: Some("appdata".into()),
        ..RootsFromEnvironment::default()
    });
    assert_eq!(
        bare,
        LibraryRoots {
            official: None,
            company: None,
            user: Some(PathBuf::from("appdata").join("Redes").join("biblioteca")),
        }
    );
}
