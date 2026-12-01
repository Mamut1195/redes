//! `redes biblioteca hornear`: bakes a Blender family recipe for the objects of a project, or for
//! parameter sets given by hand, into the `.glb` cache (D16, docs/17 section F17-02).
//!
//! Every parameter set is looked up in the cache first; only the missing ones go to Blender,
//! all of them in one process. Without Blender the cache still serves what it has, and the
//! viewer keeps drawing the fallback piece of `parts.rs` for the rest.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use redes_core::bake::{self, LoadedRecipe, ParamSet};
use redes_core::biblioteca::Biblioteca;
use redes_core::catalogue::NO_MANUFACTURER_SPEC;
use redes_core::envelope::{Diagnostic, Envelope, Severity};
use redes_core::model::Project;
use serde_json::json;

pub const CMD: &str = "biblioteca.hornear";

pub const CODIGOS: &[(&str, &str, i32)] = &[
    (
        "E_RECETA_INVALIDA",
        "la receta no es redes.receta/1, no se llama X.receta.json o le falta su guion X.py",
        1,
    ),
    (
        "E_PARAMETRO_FALTANTE",
        "un juego de parámetros no trae todos los datos de la receta: no se hornea ni se rellena",
        1,
    ),
    (
        "E_BLENDER_NO_ENCONTRADO",
        "hay piezas sin hornear y no se encontró Blender (--blender, $REDES_BLENDER, instalación estándar o PATH)",
        1,
    ),
    (
        "E_HORNEADO_FALLIDO",
        "Blender salió con error o no escribió todas las piezas; la caché queda como estaba",
        1,
    ),
    (
        "E_DESPIECE_INVALIDO",
        "el despiece que escribió la receta no cumple su contrato (componente sin declarar, otra unidad o cantidad imposible)",
        1,
    ),
];

#[derive(clap::Args)]
pub struct HornearArgs {
    /// Contrato de la receta (`tools/blender/X.receta.json`, junto a su guion `X.py`), o solo su
    /// nombre (`build_manhole`). Si la ruta no existe, se busca por nombre en `--recetas` y en
    /// `tools/blender/` junto al ejecutable (paquete portable, D23).
    #[arg(long)]
    pub receta: PathBuf,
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

fn from_core_error(e: &str) -> Envelope {
    let code = e.split(':').next().unwrap_or("E_RECETA_INVALIDA");
    fail(
        code,
        e,
        "La receta es `X.receta.json` con su guion `X.py` y `redes_bake.py` al lado: dé su ruta, su nombre con `--recetas <carpeta>` o use las de `tools/blender/` junto a `redes.exe`.",
    )
}

const RECIPE_SUFFIX: &str = ".receta.json";
/// Extension of the breakdown next to `<key>.glb` (`<key>.despiece.json`, D24).
const BREAKDOWN_EXT: &str = "despiece.json";
/// Where the portable package keeps the recipes, next to `redes.exe` (D23).
const PACKAGED_RECIPES: &str = "tools/blender";
/// Where the package keeps the baked demo library (the chain demo's cache, F17-10).
const PACKAGED_CACHE: &str = "demo/biblioteca/horneado";

/// The recipe contract to load: the given path if it exists, else the file of that name in
/// `--recetas` or in the package next to the executable. Without the repo, an agent following a
/// skill still writes `tools/blender/X.receta.json` or just `X` (F17-10).
fn recipe_contract(args: &HornearArgs) -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    find_recipe(
        &args.receta,
        args.recetas.as_deref(),
        exe_dir.map(|d| d.join(PACKAGED_RECIPES)).as_deref(),
    )
}

fn find_recipe(given: &Path, recipes: Option<&Path>, packaged: Option<&Path>) -> PathBuf {
    if given.is_file() {
        return given.to_path_buf();
    }
    let Some(name) = given.file_name().and_then(|n| n.to_str()) else {
        return given.to_path_buf();
    };
    let file = if name.ends_with(RECIPE_SUFFIX) {
        name.to_string()
    } else {
        format!("{name}{RECIPE_SUFFIX}")
    };
    [recipes, packaged]
        .into_iter()
        .flatten()
        .map(|dir| dir.join(&file))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| given.to_path_buf())
}

/// Bakes hand-given parameter sets; does not need a project.
pub fn from_given_params(args: &HornearArgs, dry: bool) -> Envelope {
    let loaded = match LoadedRecipe::load(&recipe_contract(args)) {
        Ok(l) => l,
        Err(e) => return from_core_error(&e),
    };
    let path = args.parametros.as_ref().expect("given-params mode");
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
    let report = match bake_missing(&loaded, &library, &distinct, args, dry) {
        Ok(r) => r,
        Err(env) => return *env,
    };
    Envelope::ok(CMD).with_data(json!({
        "receta": loaded.name,
        "carpeta": library.display().to_string(),
        "juegos": keyed.iter().map(|(key, set)| json!({
            "clave": key,
            "fuente": loaded.recipe.source_line(set),
            "archivo": absolute(&bake::cached_glb(&library, key)).display().to_string(),
            "blend": (!args.sin_blend)
                .then(|| absolute(&bake::cached_blend(&library, key)).display().to_string()),
        })).collect::<Vec<_>>(),
        "horneado": report.to_json(dry),
    }))
}

/// Bakes the project objects the recipe draws, records the pieces in the manifest and points
/// each object at its piece. Objects with missing data keep the fallback piece.
pub fn from_project(
    p: &mut Project,
    project_path: &Path,
    args: &HornearArgs,
    dry: bool,
) -> Envelope {
    let loaded = match LoadedRecipe::load(&recipe_contract(args)) {
        Ok(l) => l,
        Err(e) => return from_core_error(&e),
    };
    let project_dir = project_path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let library = args.carpeta.clone().unwrap_or_else(|| project_dir.clone());

    let mut objects: Vec<Baked> = Vec::new();
    let mut distinct: BTreeMap<String, ParamSet> = BTreeMap::new();
    let mut unanchored: Vec<(String, bake::Unanchored)> = Vec::new();
    let mut keyed = |set: ParamSet| {
        let key = loaded.key(&set);
        distinct.insert(key.clone(), set);
        key
    };
    for n in p.nodes.iter().filter(|n| loaded.recipe.applies_to(n)) {
        let outcome = loaded.recipe.params_for_node(p, n).map(&mut keyed);
        if outcome.is_ok() && loaded.recipe.uses_connections() {
            for u in bake::node_connections(p, n).unanchored {
                unanchored.push((n.code.clone(), u));
            }
        }
        objects.push(Baked {
            target: Target::Node,
            code: n.code.clone(),
            outcome,
            source: loaded.recipe.catalogue_source_for_node(p, n),
        });
    }
    // A pipe recipe bakes one segment per DN, wall and material, not one per link (F17-04).
    for l in p.links.iter().filter(|l| loaded.recipe.applies_to_link(l)) {
        objects.push(Baked {
            target: Target::Link,
            code: l.code.clone(),
            outcome: loaded.recipe.params_for_link(p, l).map(&mut keyed),
            source: loaded.recipe.catalogue_source_for_link(p, l),
        });
    }

    let report = match bake_missing(&loaded, &library, &distinct, args, dry) {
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

    if !dry && let Err(env) = record_pieces(p, project_path, &library, &loaded, &objects, &distinct)
    {
        return *env;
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
    Envelope::ok(CMD)
        .with_data(json!({
            "receta": loaded.name,
            "carpeta": library.display().to_string(),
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

/// Whether a baked object is a node or a link: both point at their piece with `modelo`.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Node,
    Link,
}

/// One object the recipe draws: the key of its piece, or the data it lacks.
struct Baked {
    target: Target,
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

fn record_pieces(
    p: &mut Project,
    project_path: &Path,
    library: &Path,
    loaded: &LoadedRecipe,
    objects: &[Baked],
    distinct: &BTreeMap<String, ParamSet>,
) -> Result<(), Box<Envelope>> {
    let io = |e: String| Box::new(from_core_error(&e));
    let stale_prefix = format!("{}-", loaded.id_prefix());
    let piece_for = |outcome: &Result<String, Vec<String>>, current: &Option<String>| {
        match outcome {
            Ok(key) => Some(loaded.piece_id(key)),
            // A piece baked from older data would show a shape the data no longer supports.
            Err(_)
                if current
                    .as_deref()
                    .is_some_and(|m| m.starts_with(&stale_prefix)) =>
            {
                None
            }
            Err(_) => current.clone(),
        }
    };
    for b in objects {
        let modelo = match b.target {
            Target::Node => p.node_by_code_mut(&b.code).map(|n| &mut n.modelo),
            Target::Link => p
                .links
                .iter_mut()
                .find(|l| !l.deleted && l.code == b.code)
                .map(|l| &mut l.modelo),
        };
        if let Some(modelo) = modelo {
            *modelo = piece_for(&b.outcome, modelo);
        }
    }

    let manifest_path = library.join("biblioteca.json");
    let mut manifest = Biblioteca::cargar(&manifest_path).map_err(io)?;
    for (key, set) in distinct {
        let read = |path: PathBuf| {
            std::fs::read(&path).map_err(|e| io(format!("E_IO_NOT_FOUND: {}: {e}", path.display())))
        };
        let glb = read(bake::cached_glb(library, key))?;
        let breakdown = read(bake::cached_breakdown(library, key))?;
        manifest.insertar(bake::baked_entry(loaded, key, set, &glb, &breakdown).map_err(io)?);
    }
    let in_use: BTreeSet<&str> = p
        .nodes
        .iter()
        .filter_map(|n| n.modelo.as_deref())
        .chain(p.links.iter().filter_map(|l| l.modelo.as_deref()))
        .collect();
    manifest
        .piezas
        .retain(|e| !e.id.starts_with(&stale_prefix) || in_use.contains(e.id.as_str()));
    manifest.guardar(&manifest_path).map_err(io)?;

    let project_dir = project_path.parent().unwrap_or(Path::new(""));
    p.biblioteca = Some(
        manifest_path
            .strip_prefix(project_dir)
            .unwrap_or(&manifest_path)
            .to_string_lossy()
            .replace('\\', "/"),
    );
    p.commit(&format!("{CMD} {}: {} piezas", loaded.name, distinct.len()));
    redes_core::project_io::save(p, project_path).map_err(io)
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
    baked: usize,
    blender: Option<PathBuf>,
    blender_seconds: f64,
}

impl BakeReport {
    fn to_json(&self, dry: bool) -> serde_json::Value {
        let baked_label = if dry { "por_hornear" } else { "horneadas" };
        let mut out = json!({
            "de_cache": self.from_cache,
            "blender": self.blender.as_ref().map(|b| b.display().to_string()),
            "segundos_blender": (self.blender_seconds * 1000.0).round() / 1000.0,
        });
        out[baked_label] = json!(self.baked);
        out
    }
}

/// Bakes, in one Blender process, the sets whose `.glb` is not cached yet.
fn bake_missing(
    loaded: &LoadedRecipe,
    library: &Path,
    sets: &BTreeMap<String, ParamSet>,
    args: &HornearArgs,
    dry: bool,
) -> Result<BakeReport, Box<Envelope>> {
    // The `.glb` is what the viewer draws, the breakdown is what `cantidades` sums (D24), and the
    // `.blend` is the same bake opened for review. The breakdown has no job key: the recipe
    // writes it next to the `.glb`.
    let mut outputs = vec![("glb", Some("output")), (BREAKDOWN_EXT, None)];
    if !args.sin_blend {
        outputs.push(("blend", Some("blend")));
    }
    let cached = |key: &str, ext: &str| library.join(bake::CACHE_DIR).join(format!("{key}.{ext}"));
    if !dry {
        copy_packaged_pieces(sets.keys(), &library.join(bake::CACHE_DIR))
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
    let missing: Vec<&String> = sets
        .keys()
        .filter(|k| outputs.iter().any(|(ext, _)| !available(k, ext)))
        .collect();
    let mut report = BakeReport {
        from_cache: sets.len() - missing.len(),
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
    let cache = library.join(bake::CACHE_DIR);
    std::fs::create_dir_all(&cache).map_err(permission_failure)?;

    let staged = |key: &str, ext: &str| cache.join(format!("{key}.tmp.{ext}"));
    let jobs: Vec<serde_json::Value> = missing
        .iter()
        .map(|key| {
            let mut job = serde_json::to_value(&sets[*key]).expect("params serialise");
            for (ext, job_key) in &outputs {
                if let Some(job_key) = job_key {
                    job[*job_key] = json!(absolute(&staged(key, ext)).display().to_string());
                }
            }
            job
        })
        .collect();
    let jobs_file = cache.join(format!("lote-{}.json", std::process::id()));
    std::fs::write(&jobs_file, json!({ "jobs": jobs }).to_string()).map_err(permission_failure)?;

    let t0 = Instant::now();
    let run = Command::new(&exe)
        .args([
            "-b",
            "--factory-startup",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(&loaded.script)
        .arg("--")
        .arg(&jobs_file)
        .output();
    report.blender_seconds = t0.elapsed().as_secs_f64();
    report.blender = Some(exe);
    let _ = std::fs::remove_file(&jobs_file);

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

fn permission_failure(e: std::io::Error) -> Box<Envelope> {
    Box::new(fail(
        "E_IO_PERMISSION",
        e.to_string(),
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
