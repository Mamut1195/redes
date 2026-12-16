//! `redes biblioteca hornear`: bakes a Blender family recipe for the objects of a project, or for
//! parameter sets given by hand, into the `.glb` cache (D16, docs/17 section F17-02).
//!
//! Every parameter set is looked up in the cache first; only the missing ones go to Blender,
//! all of them in one process. Without Blender the cache still serves what it has, and the
//! viewer keeps drawing the fallback piece of `parts.rs` for the rest.
//!
//! A piece on a line that reads nothing of its site is also looked up in, and left in, the
//! shared library of the user (F20-13): two projects with the same catalogue elbow bake it once.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use redes_core::api::biblioteca::{
    CatalogueSet, Layer, LayerIndex, LoadedRecipe, ParamSet, Placement, SHARED_LIBRARY_ENV,
    layer_recipes,
};
use redes_core::api::catalogo::{AssignedCatalogue, Assignment, NO_MANUFACTURER_SPEC, Network};
use redes_core::api::{
    self, Diagnostic, Envelope, ErrorCode, FuentesDisco, Project, RedesError, Severity, redes_err,
};
use serde_json::json;

pub const CMD: &str = "biblioteca.hornear";

pub const WARNING_CODES: &[(&str, &str, i32)] = &[
    (
        "W_BIBLIOTECA_COMPARTIDA",
        "la biblioteca compartida no se pudo leer o actualizar (manifiesto dañado o bloqueado): se dejó de lado y el proyecto se horneó con su propia biblioteca",
        0,
    ),
    (
        "W_PARAMETRO_FALTANTE",
        "biblioteca hornear: al objeto le falta un dato que la receta exige (nombrado en el aviso y en sin_hornear); no se hornea y se dibuja la pieza de respaldo",
        0,
    ),
    (
        "W_SIN_ANCLA",
        "biblioteca hornear: la pieza no lleva ancla para un tramo (sin tramos conectados, sin cota de solera…; el motivo va en sin_ancla); se hornea igual",
        0,
    ),
];

#[derive(clap::Args)]
pub struct HornearArgs {
    /// Contrato de la receta (`tools/blender/X.receta.json`, junto a su guion `X.py`), o solo su
    /// nombre (`build_manhole`). Si la ruta no existe, se busca por nombre en `--recetas`, en la
    /// capa oficial de la biblioteca (F25-12) y en `tools/blender/` junto al ejecutable (paquete
    /// portable, D23). Con `--catalogo` es opcional: sin ella se hornean todas las recetas de piezas
    /// en línea.
    #[arg(long, required_unless_present = "catalogo")]
    pub receta: Option<PathBuf>,
    /// Catálogo del fabricante (`redes.catalogo/1`): hornea sin proyecto, en la biblioteca
    /// compartida, cada codo, tee y reducción del catálogo que tiene receta (F20-13).
    #[arg(long, conflicts_with = "parametros")]
    pub catalogo: Option<PathBuf>,
    /// Red de los tubos de prueba de `--catalogo` (`agua` o `saneamiento`); por defecto, `agua`.
    /// La pieza no cambia. Si el catálogo declara su `red` y no es esta, sale `E_CATALOGO_RED`.
    #[arg(long, default_value = "agua", requires = "catalogo")]
    pub red: String,
    /// Material de las válvulas de compuerta, mariposa y retención que `--catalogo` hornea en cada
    /// DN de sus tubos: el catálogo de tubos no dice de qué son las válvulas. Sin él, no hay válvulas.
    #[arg(long, requires = "catalogo")]
    pub material_valvulas: Option<String>,
    /// Biblioteca compartida entre proyectos (F20-13): solo se usa si se indica aquí o con
    /// `$REDES_BIBLIOTECA`; no hay carpeta por defecto. Las piezas en línea que no dependen del
    /// sitio se buscan ahí antes de llamar a Blender y se dejan ahí al hornearlas; el proyecto
    /// guarda su copia igual.
    #[arg(long, env = SHARED_LIBRARY_ENV)]
    pub compartida: Option<PathBuf>,
    /// No usar la biblioteca compartida aunque `$REDES_BIBLIOTECA` la indique: solo la caché del
    /// proyecto.
    #[arg(long)]
    pub sin_compartida: bool,
    /// Carpeta con las recetas, sus guiones y los módulos compartidos (por defecto, la del
    /// paquete: `tools/blender/` junto a `redes.exe`).
    #[arg(long, env = "REDES_RECETAS")]
    pub recetas: Option<PathBuf>,
    /// Juegos de parámetros de dato a mano (JSON: un objeto o una lista). Sin él se hornean los
    /// objetos del proyecto de la familia de la receta.
    #[arg(long)]
    pub parametros: Option<PathBuf>,
    /// Carpeta de la biblioteca (donde vive `biblioteca.json`); por defecto, la del proyecto o
    /// el directorio actual.
    #[arg(long)]
    pub carpeta: Option<PathBuf>,
    /// Ejecutable de Blender 5.1; por defecto, la instalación estándar o el PATH.
    #[arg(long, env = "REDES_BLENDER")]
    pub blender: Option<PathBuf>,
    /// No guardar el `.blend` de revisión junto a cada `.glb` (por defecto se guarda, para
    /// abrir la pieza en Blender y ver cómo se construyó).
    #[arg(long)]
    pub sin_blend: bool,
}

fn fail(code: &str, msg: impl Into<String>, hint: &str) -> Envelope {
    Envelope::fail(
        CMD,
        vec![Diagnostic::new(code, Severity::Error, msg).hint(hint)],
    )
}

fn from_core_error(e: &RedesError) -> Envelope {
    let hint = match e.code() {
        api::ErrorCode::ProjectPathOutside => LIBRARY_OUTSIDE_HINT,
        _ => {
            "La receta es `X.receta.json` con su guion `X.py` y `redes_bake.py` al lado: dé su ruta, su nombre con `--recetas <carpeta>` o use las de `tools/blender/` junto a `redes.exe`."
        }
    };
    Envelope::from_error(CMD, e, hint)
}

/// What to do when the library would sit outside the project's folder (audit SEG-02).
const LIBRARY_OUTSIDE_HINT: &str = "--carpeta debe quedar dentro de la carpeta del proyecto (el .redes solo cita rutas relativas a ella): copie allí la biblioteca u omita --carpeta para usar la del proyecto.";

/// A folder as an absolute path, so the manifest can be put relative to the project's; the
/// empty folder of a bare `-p p.redes` is the current one.
fn absolute_folder(dir: &Path) -> PathBuf {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// The manifest relative to the project's folder, with `/`, as the project records its library.
/// One outside that folder is given as it is, for the channel to refuse it (`E_PROJ_RUTA_FUERA`).
fn as_the_project_records_it(manifest: &Path, project_dir: &Path) -> String {
    manifest
        .strip_prefix(project_dir)
        .unwrap_or(manifest)
        .to_string_lossy()
        .replace('\\', "/")
}

const RECIPE_SUFFIX: &str = ".receta.json";
/// Extension of the breakdown next to `<key>.glb` (`<key>.despiece.json`, D24).
const BREAKDOWN_EXT: &str = "despiece.json";
/// Where the portable package keeps the recipes, next to `redes.exe` (D23).
const PACKAGED_RECIPES: &str = "tools/blender";
/// Where the package keeps the baked demo library (the chain demo's cache, F17-10).
const PACKAGED_CACHE: &str = "demo/biblioteca/horneado";

/// The recipe contract to load: the given path if it exists, else the recipe of that name in
/// `--recetas`, in the official layer (F25-12) or in the package next to the executable. Without
/// the repo, an agent following a skill still writes `tools/blender/X.receta.json` or just `X`
/// (F17-10).
fn recipe_contract(args: &HornearArgs) -> PathBuf {
    let given = args.receta.as_deref().unwrap_or(Path::new(""));
    find_recipe(
        given,
        args.recetas.as_deref(),
        &official_recipes(),
        packaged_recipes().as_deref(),
    )
}

/// The recipes the official layer publishes, by name (F25-12, D128): only the official layer's
/// are baked without asking (D138). None with the layer missing or unreadable.
fn official_recipes() -> BTreeMap<String, PathBuf> {
    let Some(root) = crate::layers::roots(false).official else {
        return BTreeMap::new();
    };
    LayerIndex::load(&FuentesDisco, Layer::Official, &root)
        .map(|index| layer_recipes(&FuentesDisco, &index))
        .unwrap_or_default()
}

fn packaged_recipes() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(PACKAGED_RECIPES))
}

/// The shared library this bake uses (F20-13): only the one given by `--compartida` or
/// `$REDES_BIBLIOTECA` (consejo, Q1); none with `--sin-compartida`.
fn shared_root(args: &HornearArgs) -> Option<PathBuf> {
    if args.sin_compartida {
        return None;
    }
    args.compartida
        .clone()
        .filter(|d| !d.as_os_str().is_empty())
}

/// The shared library a project's bake uses, left aside with a warning when its manifest cannot
/// be read: a damaged shared library never breaks a project (consejo de F20-13, B3).
fn readable_shared_root(args: &HornearArgs, warnings: &mut Vec<Diagnostic>) -> Option<PathBuf> {
    let root = shared_root(args)?;
    match api::biblioteca::unreadable_manifest(&root) {
        None => Some(root),
        Some(why) => {
            warnings.push(shared_library_warning(&root, &why.to_string()));
            None
        }
    }
}

fn shared_library_warning(root: &Path, why: &str) -> Diagnostic {
    Diagnostic::new(
        "W_BIBLIOTECA_COMPARTIDA",
        Severity::Warning,
        format!(
            "biblioteca compartida {}: {why}; se deja de lado en este horneado y el proyecto usa su propia biblioteca",
            root.display()
        ),
    )
    .hint("Revise o borre su biblioteca.json; las piezas del proyecto no dependen de ella.")
}

/// Where a bake of a project finds and leaves its shared pieces.
struct SharedUse<'a> {
    root: Option<&'a Path>,
    keys: BTreeSet<String>,
}

impl SharedUse<'_> {
    fn none() -> SharedUse<'static> {
        SharedUse {
            root: None,
            keys: BTreeSet::new(),
        }
    }

    /// Whether the shared library has this piece with its breakdown.
    fn has(&self, key: &str) -> bool {
        self.root.is_some_and(|root| {
            self.keys.contains(key)
                && api::biblioteca::cached_glb(root, key).is_file()
                && api::biblioteca::cached_breakdown(root, key).is_file()
        })
    }
}

fn find_recipe(
    given: &Path,
    recipes: Option<&Path>,
    official: &BTreeMap<String, PathBuf>,
    packaged: Option<&Path>,
) -> PathBuf {
    if given.is_file() {
        return given.to_path_buf();
    }
    let Some(name) = given.file_name().and_then(|n| n.to_str()) else {
        return given.to_path_buf();
    };
    let name = name.strip_suffix(RECIPE_SUFFIX).unwrap_or(name);
    let file = format!("{name}{RECIPE_SUFFIX}");
    let in_dir = |dir: Option<&Path>| {
        dir.map(|d| d.join(&file))
            .filter(|candidate| candidate.is_file())
    };
    in_dir(recipes)
        .or_else(|| official.get(name).filter(|c| c.is_file()).cloned())
        .or_else(|| in_dir(packaged))
        .unwrap_or_else(|| given.to_path_buf())
}

/// Bakes hand-given parameter sets; does not need a project.
pub fn from_given_params(args: &HornearArgs, path: &Path, dry: bool) -> Envelope {
    let contract = recipe_contract(args);
    let loaded = match LoadedRecipe::load(&contract) {
        Ok(l) => l,
        Err(e) => return from_core_error(&e),
    };
    let sets = match read_given_sets(path) {
        Ok(s) => s,
        Err(e) => {
            return fail(
                "E_FMT_PARSE",
                e,
                "Una lista JSON de objetos con los parámetros de dato de la receta.",
            );
        }
    };
    let mut keyed = Vec::with_capacity(sets.len());
    for (i, given) in sets.iter().enumerate() {
        match loaded.recipe.params_from_given(given) {
            Ok(set) => keyed.push((loaded.key(&set), set)),
            Err(problems) => {
                return fail(
                    "E_PARAMETRO_FALTANTE",
                    format!("juego {i}: {}", problems.join(", ")),
                    "Cada juego trae todos los parámetros de dato de la receta; los de forma los pone la receta.",
                );
            }
        }
    }
    let library = args.carpeta.clone().unwrap_or_else(|| PathBuf::from("."));
    let distinct: BTreeMap<String, ParamSet> = keyed.iter().cloned().collect();
    let report = match bake_missing(&loaded, &library, &distinct, args, dry, &SharedUse::none()) {
        Ok(r) => r,
        Err(env) => return *env,
    };
    Envelope::ok(CMD).with_data(json!({
        "receta": loaded.name,
        "contrato": absolute(&contract).display().to_string(),
        "carpeta": library.display().to_string(),
        "juegos": keyed.iter().map(|(key, set)| json!({
            "clave": key,
            "fuente": loaded.recipe.source_line(set),
            "archivo": absolute(&api::biblioteca::cached_glb(&library, key)).display().to_string(),
            "blend": (!args.sin_blend)
                .then(|| absolute(&api::biblioteca::cached_blend(&library, key)).display().to_string()),
        })).collect::<Vec<_>>(),
        "horneado": report.to_json(dry),
    }))
}

/// Bakes the project objects the recipe draws, records the pieces in the manifest and points
/// each object at its piece. Objects with missing data keep the fallback piece. The recipe's old
/// pieces are pruned by `run` after the save ([`prune`]), never before (D147).
pub fn from_project(
    p: &mut Project,
    project_path: &Path,
    args: &HornearArgs,
    dry: bool,
) -> crate::Answer {
    let mut recorded = None;
    let env = bake_project(p, project_path, args, dry, &mut recorded);
    match recorded {
        Some(prune) if env.ok => crate::Answer::ReportThenPrune(env, Box::new(prune)),
        _ => crate::Answer::Report(env),
    }
}

/// The recipe's pieces in a project's library, to prune once the `.redes` is saved.
pub struct Prune {
    library: PathBuf,
    recipe: LoadedRecipe,
}

/// Removes from the manifest, under its lock, the recipe's pieces `saved` (the project as it is now
/// on disk) does not draw. A failure leaves the `.redes` as saved and says so.
pub fn prune(prune: &Prune, saved: &Project, command: &str) -> Option<Envelope> {
    let storage = api::DiskStorage;
    api::biblioteca::prune_stale_pieces(&storage, &prune.library, &prune.recipe, saved)
        .err()
        .map(|e| {
            Envelope::from_error(
                command,
                &e,
                "El .redes sí se guardó; solo quedaron en el manifiesto piezas viejas de la receta, que se podan en el siguiente `biblioteca hornear`.",
            )
        })
}

fn bake_project(
    p: &mut Project,
    project_path: &Path,
    args: &HornearArgs,
    dry: bool,
    recorded: &mut Option<Prune>,
) -> Envelope {
    let loaded = match LoadedRecipe::load(&recipe_contract(args)) {
        Ok(l) => l,
        Err(e) => return from_core_error(&e),
    };
    let project_dir = api::folder_of(project_path).to_path_buf();
    let library = args.carpeta.clone().unwrap_or_else(|| project_dir.clone());

    let mut objects: Vec<Baked> = Vec::new();
    let mut distinct: BTreeMap<String, ParamSet> = BTreeMap::new();
    let mut unanchored: Vec<(String, api::biblioteca::Unanchored)> = Vec::new();
    let mut keyed = |set: ParamSet| {
        let key = loaded.key(&set);
        distinct.insert(key.clone(), set);
        key
    };
    for n in p.nodes.iter().filter(|n| loaded.recipe.applies_to(n)) {
        let outcome = loaded.recipe.params_for_node(p, n).map(&mut keyed);
        if outcome.is_ok() && loaded.recipe.uses_connections() {
            for u in api::biblioteca::node_connections(p, n).unanchored {
                unanchored.push((n.code.clone(), u));
            }
        }
        objects.push(Baked {
            code: n.code.clone(),
            outcome,
            source: loaded.recipe.catalogue_source_for_node(p, n),
        });
    }
    // A pipe recipe bakes one segment per DN, wall and material, not one per link (F17-04).
    for l in p.links.iter().filter(|l| loaded.recipe.applies_to_link(l)) {
        objects.push(Baked {
            code: l.code.clone(),
            outcome: loaded.recipe.params_for_link(p, l).map(&mut keyed),
            source: loaded.recipe.catalogue_source_for_link(p, l),
        });
    }

    let mut shared_warnings = Vec::new();
    let shared_root = readable_shared_root(args, &mut shared_warnings);
    let shared = SharedUse {
        root: shared_root.as_deref(),
        keys: distinct
            .iter()
            .filter(|(_, set)| loaded.recipe.is_shared(set))
            .map(|(key, _)| key.clone())
            .collect(),
    };
    let report = match bake_missing(&loaded, &library, &distinct, args, dry, &shared) {
        Ok(r) => r,
        Err(env) => return *env,
    };
    let lacking: Vec<_> = objects
        .iter()
        .filter_map(|b| {
            b.outcome
                .as_ref()
                .err()
                .map(|m| (b.code.clone(), m.clone()))
        })
        .collect();

    if !dry
        && let Err(env) = record_pieces(
            p,
            project_path,
            &library,
            &recipe_contract(args),
            &loaded,
            &distinct,
        )
    {
        return *env;
    }
    if !dry {
        *recorded = Some(Prune {
            library: library.clone(),
            recipe: loaded.clone(),
        });
    }
    if !dry
        && let Some(root) = shared.root
        && let Err(why) = publish_shared(root, &library, &loaded, &distinct, &shared.keys)
    {
        shared_warnings.push(shared_library_warning(root, &why.to_string()));
    }

    let mut warnings: Vec<Diagnostic> = lacking
        .iter()
        .map(|(code, missing)| {
            Diagnostic::new(
                "W_PARAMETRO_FALTANTE",
                Severity::Warning,
                format!(
                    "{code}: sin {}; se dibuja la pieza de respaldo",
                    missing.join(", ")
                ),
            )
        })
        .collect();
    warnings.extend(unanchored.iter().map(|(code, u)| {
        let link = u
            .link
            .as_deref()
            .map(|l| format!(" {l}"))
            .unwrap_or_default();
        Diagnostic::new(
            "W_SIN_ANCLA",
            Severity::Warning,
            format!("{code}{link}: {}; la pieza no lleva ancla ahí", u.reason),
        )
    }));
    warnings.extend(shared_warnings);
    Envelope::ok(CMD)
        .with_data(json!({
            "receta": loaded.name,
            "carpeta": library.display().to_string(),
            "compartida": shared.root.map(|r| r.display().to_string()),
            "piezas_compartidas": shared.keys.len(),
            "objetos": objects.len(),
            "con_pieza": objects.len() - lacking.len(),
            "piezas_distintas": distinct.len(),
            "sin_hornear": lacking.iter().map(|(code, missing)| json!({
                "codigo": code,
                "faltan": missing,
            })).collect::<Vec<_>>(),
            "sin_ancla": unanchored.iter().map(|(code, u)| json!({
                "codigo": code,
                "tramo": u.link,
                "motivo": u.reason,
            })).collect::<Vec<_>>(),
            "especificacion": specification_report(&objects),
            "horneado": report.to_json(dry),
            "guardado": !dry,
        }))
        .with_diagnostics(warnings)
}

/// One object the recipe draws: the key of its piece, or the data it lacks.
struct Baked {
    code: String,
    outcome: Result<String, Vec<String>>,
    /// The catalogue row it is drawn with, or why it has none (D22); `None` if the recipe reads
    /// no catalogue.
    source: Option<Result<String, String>>,
}

/// How many pieces take their measures from the catalogue, and which are drawn «sin
/// especificación de fabricante» and why, said in the output of every bake (D22).
fn specification_report(objects: &[Baked]) -> serde_json::Value {
    let with_source: Vec<(&Baked, &Result<String, String>)> = objects
        .iter()
        .filter(|b| b.outcome.is_ok())
        .filter_map(|b| b.source.as_ref().map(|s| (b, s)))
        .collect();
    if with_source.is_empty() {
        return serde_json::Value::Null;
    }
    json!({
        "de_catalogo": with_source.iter().filter(|(_, s)| s.is_ok()).count(),
        "sin_especificacion": with_source
            .iter()
            .filter_map(|(b, s)| s.as_ref().err().map(|why| json!({
                "codigo": b.code,
                "rotulo": NO_MANUFACTURER_SPEC,
                "motivo": why,
            })))
            .collect::<Vec<_>>(),
    })
}

/// Records the baked pieces in the manifest, under its lock, and points each object at its piece
/// through the change channel (`asignar_piezas_horneadas`, F15-14e): the core reads the recipe
/// again and gives every object the piece its parameters bake to. Nothing is pruned here: the
/// `.redes` on disk still cites the old pieces until `run` saves (D147).
fn record_pieces(
    p: &mut Project,
    project_path: &Path,
    library: &Path,
    contract: &Path,
    loaded: &LoadedRecipe,
    distinct: &BTreeMap<String, ParamSet>,
) -> Result<(), Box<Envelope>> {
    let io = |e: RedesError| Box::new(from_core_error(&e));
    api::biblioteca::record_baked_pieces(&api::DiskStorage, library, loaded, distinct)
        .map_err(io)?;
    let manifest_path = library.join(api::biblioteca::MANIFEST);
    // Both absolute, so a `--carpeta` inside the project written either way is recorded relative.
    let biblioteca = as_the_project_records_it(
        &absolute_folder(&manifest_path),
        &absolute_folder(api::folder_of(project_path)),
    );
    // The commit is the change; `run` saves it, the only place the CLI writes (F15-14b).
    api::aplicar_con(
        p,
        api::Comando::AsignarPiezasHorneadas {
            receta: contract.to_string_lossy().into_owned(),
            biblioteca,
        },
        &api::FuentesDisco,
    )
    .map_err(io)?;
    Ok(())
}

fn read_given_sets(path: &Path) -> Result<Vec<ParamSet>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let list = match value {
        serde_json::Value::Array(items) => items,
        one => vec![one],
    };
    list.into_iter()
        .map(|v| serde_json::from_value(v).map_err(|e| e.to_string()))
        .collect()
}

struct BakeReport {
    from_cache: usize,
    /// Of those, the pieces the project took from the shared library (F20-13).
    from_shared: usize,
    baked: usize,
    blender: Option<PathBuf>,
    blender_seconds: f64,
}

impl BakeReport {
    fn to_json(&self, dry: bool) -> serde_json::Value {
        let baked_label = if dry { "por_hornear" } else { "horneadas" };
        let mut out = json!({
            "de_cache": self.from_cache,
            "de_compartida": self.from_shared,
            "blender": self.blender.as_ref().map(|b| b.display().to_string()),
            "segundos_blender": (self.blender_seconds * 1000.0).round() / 1000.0,
        });
        out[baked_label] = json!(self.baked);
        out
    }
}

/// Bakes, in one Blender process, the sets whose `.glb` is not cached yet. A piece the shared
/// library has is copied into the project's cache instead, with or without its `.blend`.
fn bake_missing(
    loaded: &LoadedRecipe,
    library: &Path,
    sets: &BTreeMap<String, ParamSet>,
    args: &HornearArgs,
    dry: bool,
    shared: &SharedUse,
) -> Result<BakeReport, Box<Envelope>> {
    // The `.glb` is what the viewer draws, the breakdown is what `cantidades` sums (D24), and the
    // `.blend` is the same bake opened for review. The breakdown has no job key: the recipe
    // writes it next to the `.glb`.
    let mut outputs = vec![("glb", Some("output")), (BREAKDOWN_EXT, None)];
    if !args.sin_blend {
        outputs.push(("blend", Some("blend")));
    }
    let cached = |key: &str, ext: &str| {
        library
            .join(api::biblioteca::CACHE_DIR)
            .join(format!("{key}.{ext}"))
    };
    if !dry {
        copy_packaged_pieces(sets.keys(), &library.join(api::biblioteca::CACHE_DIR))
            .map_err(permission_failure)?;
    }
    let packaged = packaged_cache();
    let available = |key: &str, ext: &str| {
        cached(key, ext).is_file()
            || (ext != "blend"
                && packaged
                    .as_ref()
                    .is_some_and(|dir| dir.join(format!("{key}.{ext}")).is_file()))
    };
    let in_project = |key: &str| outputs.iter().all(|(ext, _)| available(key, ext));
    let from_shared: Vec<&String> = sets
        .keys()
        .filter(|k| !in_project(k) && shared.has(k))
        .collect();
    if !dry && let Some(root) = shared.root {
        let cache = library.join(api::biblioteca::CACHE_DIR);
        for key in &from_shared {
            copy_piece(&root.join(api::biblioteca::CACHE_DIR), &cache, key)
                .map_err(permission_failure)?;
        }
    }
    let missing: Vec<&String> = sets
        .keys()
        .filter(|k| !in_project(k) && !from_shared.contains(k))
        .collect();
    let mut report = BakeReport {
        from_cache: sets.len() - missing.len(),
        from_shared: from_shared.len(),
        baked: missing.len(),
        blender: None,
        blender_seconds: 0.0,
    };
    if missing.is_empty() || dry {
        return Ok(report);
    }
    let Some(exe) = find_blender(args.blender.as_deref()) else {
        return Err(Box::new(fail(
            "E_BLENDER_NO_ENCONTRADO",
            format!(
                "{} piezas sin hornear y no se encontró Blender",
                missing.len()
            ),
            "Instale Blender 5.1 o indíquelo con --blender / $REDES_BLENDER. El visor sigue abriendo y dibuja la pieza de respaldo.",
        )));
    };
    let cache = library.join(api::biblioteca::CACHE_DIR);
    std::fs::create_dir_all(&cache).map_err(permission_failure)?;

    let staged = |key: &str, ext: &str| staged_path(&cache, key, ext);
    let jobs: Vec<serde_json::Value> = missing
        .iter()
        .map(|key| {
            let mut job = serde_json::Value::Object(sets[*key].clone().into_iter().collect());
            for (ext, job_key) in &outputs {
                if let Some(job_key) = job_key {
                    job[*job_key] = json!(absolute(&staged(key, ext)).display().to_string());
                }
            }
            job
        })
        .collect();
    let jobs_file = api::biblioteca::bake_jobs_file(&cache, std::process::id());
    std::fs::write(&jobs_file, json!({ "jobs": jobs }).to_string()).map_err(permission_failure)?;
    let recipe_dir = api::biblioteca::bake_recipe_dir(&cache, std::process::id());
    let script = stage_recipe(loaded, &recipe_dir).map_err(permission_failure)?;

    let t0 = Instant::now();
    let run = Command::new(&exe)
        .args([
            "-b",
            "--factory-startup",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(&script)
        .arg("--")
        .arg(&jobs_file)
        .output();
    report.blender_seconds = t0.elapsed().as_secs_f64();
    report.blender = Some(exe);
    let _ = std::fs::remove_file(&jobs_file);
    let _ = std::fs::remove_dir_all(&recipe_dir);

    let all_written = missing
        .iter()
        .all(|k| outputs.iter().all(|(ext, _)| staged(k, ext).is_file()));
    let failure = match &run {
        Err(e) => Some(e.to_string()),
        Ok(out) if !out.status.success() || !all_written => Some(tail(&out.stderr, &out.stdout)),
        Ok(_) => None,
    };
    if let Some(why) = failure {
        for key in &missing {
            for (ext, _) in &outputs {
                let _ = std::fs::remove_file(staged(key, ext));
            }
        }
        return Err(Box::new(fail(
            "E_HORNEADO_FALLIDO",
            why,
            "Pruebe la receta a mano: blender -b --factory-startup --python-exit-code 1 --python <receta.py> -- <params.json>.",
        )));
    }
    // The cache only ever holds complete files: each one is written aside and renamed in.
    for key in &missing {
        for (ext, _) in &outputs {
            std::fs::rename(staged(key, ext), cached(key, ext)).map_err(permission_failure)?;
        }
    }
    Ok(report)
}

/// Copies the recipe's files into `dir` and gives the script Blender runs there: the folder the
/// recipe was read from (the official layer's, read-only) is left without a `__pycache__`.
fn stage_recipe(loaded: &LoadedRecipe, dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    for (name, bytes) in loaded.run_files() {
        std::fs::write(dir.join(name), bytes)?;
    }
    Ok(dir.join(format!("{}.py", loaded.name)))
}

/// Where this process writes a piece file before renaming it into `cache`.
fn staged_path(cache: &Path, key: &str, ext: &str) -> PathBuf {
    api::biblioteca::staged_piece(cache, key, ext, std::process::id())
}

/// The cache of the baked demo library the portable package ships next to `redes.exe` (D17).
fn packaged_cache() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(PACKAGED_CACHE))
}

/// Copies into the project's cache the pieces the package already has baked, so the same key
/// needs no Blender (D17: without Blender the network still gets its baked pieces).
fn copy_packaged_pieces<'a>(
    keys: impl Iterator<Item = &'a String>,
    cache: &Path,
) -> std::io::Result<()> {
    let Some(packaged) = packaged_cache().filter(|dir| dir.is_dir()) else {
        return Ok(());
    };
    if std::path::absolute(&packaged)? == std::path::absolute(cache)? {
        return Ok(());
    }
    for key in keys {
        for ext in ["glb", BREAKDOWN_EXT] {
            let (from, to) = (
                packaged.join(format!("{key}.{ext}")),
                cache.join(format!("{key}.{ext}")),
            );
            if from.is_file() && !to.is_file() {
                std::fs::create_dir_all(cache)?;
                std::fs::copy(&from, &to)?;
            }
        }
    }
    Ok(())
}

/// Copies a cached piece (`.glb`, breakdown and, if there, `.blend`) from one cache folder to
/// another that lacks it. Each file is written aside and renamed in, so a cache only ever holds
/// complete files, even with two projects baking at once.
fn copy_piece(from: &Path, to: &Path, key: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for ext in ["glb", BREAKDOWN_EXT, "blend"] {
        let (source, target) = (
            from.join(format!("{key}.{ext}")),
            to.join(format!("{key}.{ext}")),
        );
        if !source.is_file() || target.is_file() {
            continue;
        }
        let staged = staged_path(to, key, ext);
        std::fs::copy(&source, &staged)?;
        std::fs::rename(&staged, &target)?;
    }
    Ok(())
}

/// Leaves the shared pieces of a project's bake in the shared library and lists them in its
/// manifest, so the next project needs no Blender for them (F20-13).
fn publish_shared(
    root: &Path,
    library: &Path,
    loaded: &LoadedRecipe,
    sets: &BTreeMap<String, ParamSet>,
    shared_keys: &BTreeSet<String>,
) -> Result<(), RedesError> {
    if shared_keys.is_empty() {
        return Ok(());
    }
    let shared_cache = root.join(api::biblioteca::CACHE_DIR);
    for key in shared_keys {
        copy_piece(
            &library.join(api::biblioteca::CACHE_DIR),
            &shared_cache,
            key,
        )
        .map_err(|e| RedesError::io_at(&shared_cache, &e))?;
    }
    let shared_sets: BTreeMap<String, ParamSet> = sets
        .iter()
        .filter(|(key, _)| shared_keys.contains(*key))
        .map(|(k, s)| (k.clone(), s.clone()))
        .collect();
    api::biblioteca::record_baked_pieces(&api::DiskStorage, root, loaded, &shared_sets)
}

/// `redes biblioteca hornear --catalogo X`: the whole set of a manufacturer's catalogue, baked
/// without a project into the shared library (F20-13). Each recipe of a piece on a line gives its
/// rows (elbows, tees, reducers) and, with `--material-valvulas`, the valves of every DN of the
/// catalogue's pipes; rows of a kind no recipe draws are listed, not guessed.
pub fn from_catalogue(args: &HornearArgs, catalogue_path: &Path, dry: bool) -> Envelope {
    let Some(root) = shared_root(args) else {
        return fail(
            "E_BIBLIOTECA_COMPARTIDA",
            "--catalogo hornea en la biblioteca compartida y no se indicó ninguna (o se pidió --sin-compartida)",
            "Indique la carpeta con --compartida o $REDES_BIBLIOTECA, sin --sin-compartida.",
        );
    };
    if let Some(why) = api::biblioteca::unreadable_manifest(&root) {
        return fail(
            "E_BIBLIOTECA_COMPARTIDA",
            format!("biblioteca compartida {}: {why}", root.display()),
            "Revise o borre su biblioteca.json: no se sobrescribe un manifiesto que no se puede leer.",
        );
    }
    let assigned = match read_catalogue(args, catalogue_path) {
        Ok(a) => a,
        Err(e) if e.code() == ErrorCode::CatalogueNetwork => {
            return fail(
                "E_CATALOGO_RED",
                e.to_string(),
                "--red es agua por defecto: indique la red que declara el catálogo, o pregunte al ingeniero si el catálogo no es para esa red.",
            );
        }
        Err(e) => {
            return fail(
                "E_CATALOGO_INVALIDO",
                e.to_string(),
                "Un archivo redes.catalogo/1 (ver la skill redes-catalogo) y --red agua o saneamiento.",
            );
        }
    };
    let recipes = match line_recipes(args) {
        Ok(r) => r,
        Err(e) => return from_core_error(&e),
    };
    let mut per_recipe = Vec::new();
    let mut drawn_kinds: BTreeSet<String> = BTreeSet::new();
    for loaded in &recipes {
        let sets = catalogue_sets_of(loaded, &assigned, args.material_valvulas.as_deref());
        if sets.is_empty() {
            continue;
        }
        drawn_kinds.extend(loaded.recipe.subtype.clone());
        let mut distinct: BTreeMap<String, ParamSet> = BTreeMap::new();
        let mut pieces = Vec::new();
        let mut left_out = Vec::new();
        for CatalogueSet { label, params } in sets {
            match params {
                Ok(set) => {
                    let key = loaded.key(&set);
                    pieces.push(json!({ "pieza": label, "clave": key }));
                    distinct.insert(key, set);
                }
                Err(why) => left_out.push(json!({ "pieza": label, "motivo": why })),
            }
        }
        let report = match bake_missing(loaded, &root, &distinct, args, dry, &SharedUse::none()) {
            Ok(r) => r,
            Err(env) => return *env,
        };
        if !dry
            && let Err(e) =
                api::biblioteca::record_baked_pieces(&api::DiskStorage, &root, loaded, &distinct)
        {
            return from_core_error(&e);
        }
        per_recipe.push(json!({
            "receta": loaded.name,
            "piezas": distinct.len(),
            "lista": pieces,
            "omitidas": left_out,
            "horneado": report.to_json(dry),
        }));
    }
    let mut without_recipe: BTreeMap<&str, usize> = BTreeMap::new();
    for row in &assigned.catalogo.fittings {
        if !drawn_kinds.contains(row.kind.key()) {
            *without_recipe.entry(row.kind.key()).or_default() += 1;
        }
    }
    Envelope::ok(CMD).with_data(json!({
        "catalogo": assigned.title(),
        "compartida": root.display().to_string(),
        "recetas": per_recipe,
        "sin_receta": without_recipe
            .iter()
            .map(|(kind, rows)| json!({ "tipo": kind, "filas": rows }))
            .collect::<Vec<_>>(),
        "valvulas": match &args.material_valvulas {
            Some(m) => json!({ "material": m }),
            None => json!({
                "material": null,
                "motivo": "sin --material-valvulas: el catálogo de tubos no dice de qué son las válvulas",
            }),
        },
        "guardado": !dry,
    }))
}

fn read_catalogue(args: &HornearArgs, path: &Path) -> Result<AssignedCatalogue, RedesError> {
    let red = Network::parse(&args.red).ok_or_else(|| {
        redes_err!(
            CatalogueInvalid,
            "--red {}: se espera agua o saneamiento",
            args.red
        )
    })?;
    let text = std::fs::read_to_string(path).map_err(|e| RedesError::io_at(path, &e))?;
    let catalogo = api::catalogo::parse_catalogue(text.trim_start_matches('\u{feff}'))?;
    api::catalogo::check_declared_network(&catalogo, red)?;
    Ok(AssignedCatalogue {
        red,
        asignacion: Assignment::Red,
        archivo: path.display().to_string(),
        catalogo,
    })
}

/// The recipe given, or every recipe of a piece on a line: those of `--recetas`, else the
/// official layer's (F25-12), else the package's.
fn line_recipes(args: &HornearArgs) -> Result<Vec<LoadedRecipe>, RedesError> {
    if args.receta.is_some() {
        return LoadedRecipe::load(&recipe_contract(args)).map(|r| vec![r]);
    }
    let official = official_recipes();
    let contracts = match args.recetas.clone() {
        None if !official.is_empty() => official.into_values().collect(),
        given => recipes_in(given.or_else(packaged_recipes))?,
    };
    let mut out = Vec::new();
    for contract in contracts {
        let loaded = LoadedRecipe::load(&contract)?;
        if loaded.recipe.placement == Placement::Ports {
            out.push(loaded);
        }
    }
    Ok(out)
}

/// The recipe contracts of a recipes folder, in order.
fn recipes_in(dir: Option<PathBuf>) -> Result<Vec<PathBuf>, RedesError> {
    let dir = dir.filter(|d| d.is_dir()).ok_or_else(|| {
        redes_err!(
            IoNotFound,
            "no se encontraron las recetas: indique --recetas tools/blender o --receta"
        )
    })?;
    let mut contracts: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| RedesError::io_at(&dir, &e))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(RECIPE_SUFFIX))
        .collect();
    contracts.sort();
    Ok(contracts)
}

fn catalogue_sets_of(
    loaded: &LoadedRecipe,
    assigned: &AssignedCatalogue,
    valve_material: Option<&str>,
) -> Vec<CatalogueSet> {
    if loaded.recipe.reads_catalogue() {
        return api::biblioteca::catalogue_sets(loaded, assigned);
    }
    match valve_material {
        Some(material) if !loaded.recipe.subtypes.is_empty() => {
            api::biblioteca::valve_sets(loaded, assigned, material)
        }
        _ => Vec::new(),
    }
}

fn permission_failure(e: std::io::Error) -> Box<Envelope> {
    Box::new(Envelope::from_error(
        CMD,
        &RedesError::io(&e),
        "Revise los permisos de la carpeta.",
    ))
}

fn tail(stderr: &[u8], stdout: &[u8]) -> String {
    let text = String::from_utf8_lossy(if stderr.is_empty() { stdout } else { stderr });
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(6)..].join(" | ")
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Blender given by the user, else the newest standard Windows install, else the `PATH`.
pub fn find_blender(given: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = given {
        return path.is_file().then(|| path.to_path_buf());
    }
    newest_standard_install().or_else(on_path)
}

fn newest_standard_install() -> Option<PathBuf> {
    let root = std::env::var_os("ProgramFiles").map(PathBuf::from)?;
    let mut installs: Vec<PathBuf> = std::fs::read_dir(root.join("Blender Foundation"))
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path().join("blender.exe")))
        .filter(|p| p.is_file())
        .collect();
    installs.sort();
    installs.pop()
}

fn on_path() -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        "blender.exe"
    } else {
        "blender"
    };
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(exe))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_bakes_stage_the_same_piece_under_different_names() {
        let cache = Path::new("cache");
        let staged = staged_path(cache, "abc", "glb");
        let name = staged.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(name, format!("abc.tmp.{}.glb", std::process::id()));
        assert_ne!(staged, cache.join("abc.tmp.glb"));
        assert_eq!(staged.extension().unwrap(), "glb");
    }
}
