//! Hostile inputs (REVIEW, probe «entradas hostiles»; audit SEG-03, SEG-05, SEG-06), through
//! `redes_core::api` only: a file from someone else gives a stable error, never a panic, and
//! nothing it names is read or written outside its folder.

use std::path::Path;

use redes_core::api::{Comando, FuentesMemoria, ImportedFile, MemoryStorage, Project, aplicar_con};

/// A LAS 1.4 header of point format 6 (30-byte records) with no records after it, announcing
/// `count` points.
fn las_14_header(count: u64) -> Vec<u8> {
    let mut h = vec![0u8; 375];
    h[0..4].copy_from_slice(b"LASF");
    h[24] = 1;
    h[25] = 4;
    h[94..96].copy_from_slice(&375u16.to_le_bytes());
    h[96..100].copy_from_slice(&375u32.to_le_bytes());
    h[104] = 6;
    h[105..107].copy_from_slice(&30u16.to_le_bytes());
    for k in 0..3 {
        h[131 + 8 * k..139 + 8 * k].copy_from_slice(&0.01f64.to_le_bytes());
    }
    h[247..255].copy_from_slice(&count.to_le_bytes());
    h
}

/// Audit SEG-03: a LAS 1.4 whose point count times its record length does not fit in 64 bits is
/// a cut file, `E_LAS_FORMATO`, not an overflow (a panic in debug, a wrong check in release).
#[test]
fn a_las_point_count_that_overflows_is_a_format_error() {
    for count in [1u64 << 63, u64::MAX] {
        let fuentes = FuentesMemoria::new().con("nube.las", las_14_header(count));
        let mut p = Project::new("nube", "EPSG:32717");
        let comando = Comando::ImportarTopografia {
            archivo: ImportedFile::at("nube.las"),
            superficie: None,
            agregar: false,
            sin_terrazas: false,
            crs: Default::default(),
            nube: Default::default(),
            calidad: Default::default(),
        };
        let Err(e) = aplicar_con(&mut p, comando, &fuentes) else {
            panic!("count {count}: the cloud imported");
        };
        assert_eq!(e.code().as_str(), "E_LAS_FORMATO", "count {count}: {e}");
        assert!(
            e.to_string().contains("está cortado"),
            "count {count}: says the file is cut: {e}"
        );
    }
}

/// The repository's air valve recipe with its `modulos` replaced by `modules`, in `storage` under
/// `receta/` with its script, the driver and every module it names (also those that climb out).
fn recipe_with_modules(storage: &MemoryStorage, modules: &[&str]) -> std::path::PathBuf {
    use redes_core::api::Storage;
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender");
    let text = std::fs::read_to_string(tools.join("build_air_valve.receta.json")).unwrap();
    let mut recipe: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
    recipe["modulos"] = serde_json::json!(modules);
    let folder = Path::new("receta");
    let contract = folder.join("build_air_valve.receta.json");
    storage
        .write(&contract, recipe.to_string().as_bytes())
        .unwrap();
    for file in ["build_air_valve.py", "redes_bake.py"]
        .iter()
        .chain(modules)
    {
        storage.write(&folder.join(file), b"# python").unwrap();
    }
    contract
}

/// Audit SEG-05: a recipe module is one Python file beside the recipe: one named to leave its
/// folder is neither read nor written into the bake folder.
#[test]
fn a_recipe_module_outside_its_folder_is_refused() {
    use redes_core::api::biblioteca::LoadedRecipe;
    let storage = MemoryStorage::new();
    let contract = recipe_with_modules(&storage, &["redes_mallas.py"]);
    LoadedRecipe::load_from(&storage, &contract).expect("a module beside the recipe loads");
    for module in [
        "../../fuera.py",
        "..\\fuera.py",
        "sub/modulo.py",
        "C:/fuera.py",
        "/fuera.py",
        "\\\\servidor\\recurso\\m.py",
        "modulo.bat",
    ] {
        let storage = MemoryStorage::new();
        let contract = recipe_with_modules(&storage, &[module]);
        let Err(e) = LoadedRecipe::load_from(&storage, &contract) else {
            panic!("module {module}: the recipe loaded");
        };
        assert_eq!(e.code().as_str(), "E_RECETA_INVALIDA", "{module}: {e}");
        assert!(e.to_string().contains(module), "{module}: names it: {e}");
    }
}

/// An index of sheets in `fichas/` whose family sheet and topic sheet are `sheet` and `topic`.
fn sheets_index(storage: &MemoryStorage, sheet: &str, topic: &str) {
    use redes_core::api::Storage;
    use redes_core::api::familias::INDEX_FILE;
    let index = serde_json::json!({
        "schema": "redes.fichas/1",
        "fichas": [{ "archivo": sheet, "familia": "saneamiento.pozo", "subtipos": ["*"] }],
        "temas": [{ "archivo": topic, "familias": ["saneamiento.pozo"], "componentes": ["junta"] }],
    });
    storage
        .write(
            &Path::new("fichas").join(INDEX_FILE),
            index.to_string().as_bytes(),
        )
        .unwrap();
}

/// Audit SEG-06: the inspector opens a sheet with the default program, so an index that names
/// anything but a `.md` inside its folder (a `.bat` up in Downloads) is refused when read.
#[test]
fn a_sheets_index_naming_a_file_that_is_not_a_markdown_inside_is_refused() {
    use redes_core::api::familias::SheetIndex;
    let storage = MemoryStorage::new();
    sheets_index(&storage, "saneamiento.pozo.md", "temas/tuberia.juntas.md");
    SheetIndex::load_from(&storage, Path::new("fichas")).expect("markdown sheets inside load");
    for bad in [
        "abrir.bat",
        "../../Descargas/abrir.md",
        "C:/Windows/notepad.exe",
        "\\\\servidor\\recurso\\ficha.md",
        "/etc/ficha.md",
        "ficha.md:flujo",
    ] {
        for (what, sheet, topic) in [
            ("ficha", bad, "tuberia.juntas.md"),
            ("tema", "saneamiento.pozo.md", bad),
        ] {
            sheets_index(&storage, sheet, topic);
            let Err(e) = SheetIndex::load_from(&storage, Path::new("fichas")) else {
                panic!("{what} {bad}: the index was read");
            };
            assert_eq!(e.code().as_str(), "E_FMT_CAMPO", "{what} {bad}: {e}");
            assert!(e.to_string().contains(bad), "{what} {bad}: names it: {e}");
        }
    }
}
