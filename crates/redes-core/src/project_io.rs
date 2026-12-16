//! Lectura y escritura del archivo de proyecto.
//!
//! The `*.redes` is canonical JSON (readable, diffable, inspectable by an agent without tools)
//! with everything but the bulk of the terrain: its points, triangles and survey go to the
//! binary `redes.terreno/1` file beside it, which the `.redes` cites by name and hash, plus the
//! cached level-of-detail pyramid (`terrain_file`, F21-06), and the orthophoto's pyramid of tiles
//! (`ortho_file`, F21-03), which a save copies beside a `.redes` written elsewhere. The `schema` is
//! versioned; before v1 only the current version opens (D10).

use crate::error::RedesError;
use crate::redes_err;
use std::path::{Path, PathBuf};

use crate::base::SCHEMA_VERSION;
use crate::model::Project;
use crate::pinned_element::UndoCopies;
use crate::storage::{DiskStorage, Storage, StorageLock};
use crate::terrain::TerrainDataRef;

mod unused_copies;

pub const EXT: &str = "redes";

/// What a save that wrote its `.redes` left undone (F25-06, B2): the copies of elements it stopped
/// citing that it could not take out. The save is done all the same.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    pub copies_not_removed: Vec<CopyNotRemoved>,
}

/// A copy folder a save meant to take out and could not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyNotRemoved {
    /// The folder, relative to the project's folder (`biblioteca/elementos/<16 hex>`).
    pub copy: String,
    /// What the system answered, without the path.
    pub why: String,
}

impl Saved {
    /// What to tell whoever saved, when a copy stayed.
    pub fn notice(&self) -> Option<String> {
        if self.copies_not_removed.is_empty() {
            return None;
        }
        let copies: Vec<String> = self
            .copies_not_removed
            .iter()
            .map(|c| format!("{} ({})", c.copy, c.why))
            .collect();
        Some(format!(
            "el .redes se guardó; no se pudo borrar {}, que este proyecto ya no cita y ningún \
             .redes ni rescate de la carpeta cita: puede borrarse a mano",
            copies.join(", ")
        ))
    }
}

/// Guarda de forma atómica: el archivo del terreno primero (con su hash en el nombre) y luego el
/// `.redes` por temporal y renombrado. Un corte a mitad deja el par viejo o el nuevo.
///
/// No hay autoguardado: solo se llama cuando el usuario pulsa Guardar o desde la CLI.
pub fn save(p: &Project, path: &Path) -> Result<(), RedesError> {
    save_in(&DiskStorage, p, path)
}

/// [`save`] into `storage` (F15-08b, D61): the `.redes` and its sidecar files, without the disk
/// when `storage` is a [`crate::storage::MemoryStorage`]. Only once the `.redes` is written do the
/// files it no longer cites go, element copies included (F25-06); a copy that cannot go stays and
/// the save is done all the same ([`save_held`] names it).
pub fn save_in(storage: &dyn Storage, p: &Project, path: &Path) -> Result<(), RedesError> {
    save_keeping(storage, p, path, &UndoCopies::default()).map(|_| ())
}

/// [`save_in`] that also keeps the element copies `kept` names: those a session's undo and redo
/// steps can bring back (F25-06, DAT-01).
fn save_keeping(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
    kept: &UndoCopies,
) -> Result<Saved, RedesError> {
    // From the first copy written to the last one taken out (B1).
    let _copies = unused_copies::hold_copies(storage, p, path)?;
    refuse_missing_copies(storage, p, path)?;
    let stopped_citing = unused_copies::StoppedCiting::before_saving(storage, p, path, kept);
    let (json, stored) =
        store_beside_and_serialize(storage, p, path, || serde_json::to_string_pretty(p))?;
    storage
        .write(path, json.as_bytes())
        .map_err(|e| RedesError::io(&e))?;
    remove_stale_sidecars(storage, p, path, stored);
    Ok(Saved {
        copies_not_removed: stopped_citing.remove(storage, path),
    })
}

/// Holds the folder of element copies beside `path` for a rescue file (D148), which writes copies
/// as a save does (B1).
pub(crate) fn hold_copies(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
) -> Result<Option<StorageLock>, RedesError> {
    unused_copies::hold_copies(storage, p, path)
}

/// Refuses, before anything is written, a save of `p` that would cite a copy that is not beside
/// `path` and that `p` has no bytes to write again (B1): a tree undone after another project of
/// the folder took its copy out. A copy already missing or damaged on opening stays as it is,
/// warned (DAT-14).
fn refuse_missing_copies(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
) -> Result<(), RedesError> {
    let folder = crate::storage::folder_of(path);
    for pinned in p.elementos.values() {
        let copies = &pinned.copies;
        let elsewhere = copies
            .opened_beside
            .as_ref()
            .is_some_and(|from| from.as_path() != folder);
        if copies.damaged.is_some() || elsewhere {
            continue;
        }
        let missing = pinned.tree.iter().flat_map(|e| &e.files).find(|file| {
            !copies.pending.contains_key(&file.path)
                && !storage
                    .len(&folder.join(&file.path))
                    .is_ok_and(|len| len == file.bytes)
        });
        if let Some(file) = missing {
            return Err(redes_err!(
                ProjectCopyDamaged,
                "la copia {} que cita el proyecto ya no está junto al .redes (otro guardado de la \
                 carpeta la quitó) y el proyecto no trae sus bytes para escribirla otra vez; no se \
                 escribió nada: vuelva a la versión del elemento que está guardada (en la app, \
                 Ctrl Y) o {RESTORE_COPY_HINT}",
                file.path
            ));
        }
    }
    Ok(())
}

/// What a save writes before the `.redes` itself: refuses a non-finite number, writes beside
/// `path` the terrain, orthophoto and element copies `p` cites that are not there yet, and runs
/// `serialize` citing them by the names just written. Returns the text and the terrain files
/// cited. Shared by the save and the rescue file (D148), which never removes anything.
pub(crate) fn store_beside_and_serialize(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
    serialize: impl FnOnce() -> serde_json::Result<String>,
) -> Result<(String, Vec<TerrainDataRef>), RedesError> {
    // Blindaje: `serde_json` escribe `null` para NaN/infinito y el archivo deja de poder abrirse.
    // Se rechaza antes de tocar el disco.
    validar_finito(p)?;
    let stored = p
        .surfaces()
        .map(|(t, _)| crate::terrain_file::store(storage, path, t))
        .collect::<Result<Vec<_>, _>>()?;
    let photo_name = match p.ortofoto.as_ref() {
        Some(o) => match &o.pending {
            Some(built) => Some(crate::ortho_file::store(storage, path, built)?.file),
            None => crate::ortho_file::place_beside(storage, path, &o.data, o.store.as_deref())?,
        },
        None => None,
    };
    store_element_copies(storage, path, p)?;
    let json = crate::terrain_file::citing(stored.clone(), || {
        crate::ortho_file::naming(photo_name, serialize)
    })
    .map_err(|e| redes_err!(FormatParse, "{e}"))?;
    Ok((json, stored))
}

/// Removes the terrain and orthophoto files beside `path` that neither `p` nor a rescue file
/// beside it cites (D148): a rescue that cannot be read could cite any of them, so then none goes.
fn remove_stale_sidecars(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
    mut keep: Vec<TerrainDataRef>,
) {
    let photo = p.ortofoto.as_ref().map(|o| o.data.blake3.as_str());
    let rescued_photo = match rescue_citations(storage, path) {
        RescueCites::None => None,
        RescueCites::Unreadable => return,
        RescueCites::Cited { terrains, photo } => {
            keep.extend(terrains);
            photo
        }
    };
    crate::terrain_file::remove_stale(storage, path, &keep);
    if rescued_photo.is_none() || rescued_photo.as_deref() == photo {
        crate::ortho_file::remove_stale(storage, path, photo);
    }
}

/// The rescue file of the `.redes` at `project_path` (D148): its whole file name followed by
/// `.rescate` (`la-esperanza.redes` → `la-esperanza.redes.rescate`). Taken from the path only,
/// never from a file's content; it does not end in `.redes`, so nothing opens it as a project.
pub fn rescue_path(project_path: &Path) -> PathBuf {
    let mut name = project_path
        .file_name()
        .map_or_else(|| "proyecto.redes".into(), std::ffi::OsStr::to_os_string);
    name.push(".rescate");
    project_path.with_file_name(name)
}

/// The schema of the rescue file (D148).
pub const RESCUE_SCHEMA: &str = "redes.rescate/1";

/// What a rescue file beside a `.redes` cites, as far as pruning needs it.
enum RescueCites {
    None,
    Unreadable,
    Cited {
        terrains: Vec<TerrainDataRef>,
        photo: Option<String>,
    },
}

/// Reads only the citations of the rescue file beside `path`: the objects are skipped, never
/// built.
fn rescue_citations(storage: &dyn Storage, path: &Path) -> RescueCites {
    #[derive(serde::Deserialize)]
    struct Rescue {
        schema: String,
        proyecto: Cited,
    }
    #[derive(serde::Deserialize)]
    struct Cited {
        #[serde(default)]
        terrain: Option<Surface>,
        #[serde(rename = "superficies", default)]
        other_surfaces: Vec<Surface>,
        #[serde(default)]
        ortofoto: Option<Photo>,
    }
    #[derive(serde::Deserialize)]
    struct Surface {
        #[serde(default)]
        datos: Option<TerrainDataRef>,
    }
    #[derive(serde::Deserialize)]
    struct Photo {
        datos: PhotoData,
    }
    #[derive(serde::Deserialize)]
    struct PhotoData {
        blake3: String,
    }
    let text = match storage.read_to_string(&rescue_path(path)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return RescueCites::None,
        Err(_) => return RescueCites::Unreadable,
    };
    match serde_json::from_str::<Rescue>(&text) {
        Ok(rescue) if rescue.schema == RESCUE_SCHEMA => {
            let cited = rescue.proyecto;
            RescueCites::Cited {
                terrains: cited
                    .terrain
                    .into_iter()
                    .chain(cited.other_surfaces)
                    .filter_map(|s| s.datos)
                    .collect(),
                photo: cited.ortofoto.map(|o| o.datos.blake3),
            }
        }
        _ => RescueCites::Unreadable,
    }
}

/// A `.redes` held against the other writers while this value lives (D147): see [`hold`].
#[derive(Debug)]
pub struct ProjectHold {
    _lock: StorageLock,
    path: PathBuf,
}

impl ProjectHold {
    /// The `.redes` held.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Holds the `.redes` at `path` against the other writers (CLI commands, the app's save): waits
/// while another holds it, and ends with `E_IO_BLOQUEADO` naming the lock file once one same
/// holder has kept it 10 s. A holder that dies releases it.
pub fn hold(storage: &dyn Storage, path: &Path) -> Result<ProjectHold, RedesError> {
    Ok(ProjectHold {
        _lock: storage.lock_project(path)?,
        path: path.to_path_buf(),
    })
}

/// Saves `p` into the `.redes` that `held` holds. With `opened`, the revision the project was
/// opened at or last saved as, it first checks that the `.redes` on disk is still that revision
/// and refuses with `E_PROJ_CAMBIO_EN_DISCO` otherwise, before any file is written: neither the
/// `.redes` nor the terrain, orthophoto or element copies beside it. A `.redes` no longer there has
/// no revision to protect and is written; one whose head is not a project's is refused with that
/// error. `None` is a project just created: nothing to compare.
pub fn save_held(
    storage: &dyn Storage,
    held: &ProjectHold,
    p: &Project,
    opened: Option<u64>,
) -> Result<Saved, RedesError> {
    if let Some(opened) = opened {
        refuse_if_changed(storage, &held.path, opened)?;
    }
    save_keeping(storage, p, &held.path, &UndoCopies::default())
}

fn refuse_if_changed(storage: &dyn Storage, path: &Path, opened: u64) -> Result<(), RedesError> {
    match revision_on_disk(storage, path)? {
        Some(on_disk) if on_disk != opened => Err(redes_err!(
            ProjectChangedOnDisk,
            "{}: el .redes en disco está en la revisión {on_disk} y se abrió en la {opened}: otro \
             proceso lo guardó después; no se escribió nada",
            path.display()
        )),
        _ => Ok(()),
    }
}

/// [`hold`], [`save_held`] with `opened` and release: the app's save, which holds the `.redes`
/// only while it writes.
pub fn save_if_unchanged(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
    opened: u64,
) -> Result<Saved, RedesError> {
    save_if_unchanged_keeping(storage, p, path, opened, &UndoCopies::default())
}

/// [`save_if_unchanged`] from a session with history: it also keeps the element copies its undo
/// and redo steps cite ([`crate::undo::History::cited_copies`]), so undoing after this save and
/// saving again finds them beside the project (F25-06, DAT-01).
pub fn save_if_unchanged_keeping(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
    opened: u64,
    kept: &UndoCopies,
) -> Result<Saved, RedesError> {
    let held = hold(storage, path)?;
    refuse_if_changed(storage, &held.path, opened)?;
    save_keeping(storage, p, &held.path, kept)
}

/// The revision of the `.redes` at `path`, `None` if there is none. Only its head is read, up to
/// `revision`: the terrain, the objects and whatever follows are never parsed, so a project of
/// any size answers at once. A head that is not a project's (loose text, another schema, no
/// `revision`) is the error opening it would give.
pub fn revision_on_disk(storage: &dyn Storage, path: &Path) -> Result<Option<u64>, RedesError> {
    let file = match storage.open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(RedesError::io_at(path, &e)),
    };
    let mut head = Head::default();
    let mut reader = serde_json::Deserializer::from_reader(std::io::BufReader::new(file));
    // The visitor stops once it has both fields, so the parser then complains about the rest it
    // did not read: that complaint is no error of the head.
    let read = serde::Deserializer::deserialize_map(&mut reader, HeadVisitor(&mut head));
    match (head.schema, head.revision) {
        (Some(schema), Some(revision)) => {
            validar_esquema(&schema)?;
            Ok(Some(revision))
        }
        (schema, _) => {
            validar_esquema(&schema.unwrap_or_default())?;
            Err(match read {
                Err(e) => redes_err!(FormatParse, "{}: {e}", path.display()),
                Ok(()) => redes_err!(FormatParse, "{}: falta `revision`", path.display()),
            })
        }
    }
}

/// The two fields of a `.redes` that [`revision_on_disk`] reads.
#[derive(Default)]
struct Head {
    schema: Option<String>,
    revision: Option<u64>,
}

struct HeadVisitor<'a>(&'a mut Head);

impl<'de> serde::de::Visitor<'de> for HeadVisitor<'_> {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("un proyecto (objeto JSON con `schema` y `revision`)")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "schema" => self.0.schema = Some(map.next_value()?),
                "revision" => self.0.revision = Some(map.next_value()?),
                _ => {
                    map.next_value::<serde::de::IgnoredAny>()?;
                }
            }
            if self.0.schema.is_some() && self.0.revision.is_some() {
                return Ok(());
            }
        }
        Ok(())
    }
}

/// Writes the copy of every pinned library element beside the project (F25-05, docs/28 §6.3): the
/// bytes the import read, or, for a project opened from another folder, the copy found there. A
/// file already in place with its size and fingerprint is left alone: a published version never
/// changes, and its copy is named by its fingerprint. Only the pinned bytes are written: a copy
/// changed since the project opened is refused, not spread (audit SEG-04, DAT-05). A save into
/// the folder it opened from has nothing to copy and hashes nothing; a copy already damaged on
/// opening stays where it is and does not travel, so no folder gets it as the pinned one (DAT-11).
fn store_element_copies(storage: &dyn Storage, path: &Path, p: &Project) -> Result<(), RedesError> {
    let folder = crate::storage::folder_of(path);
    for pinned in p.elementos.values() {
        for file in pinned.tree.iter().flat_map(|e| &e.files) {
            let bytes = match pinned.copies.pending.get(&file.path) {
                Some(bytes) => bytes.clone(),
                None => match &pinned.copies.opened_beside {
                    Some(from) if from.as_path() != folder => {
                        match storage.read(&from.join(&file.path)) {
                            Ok(bytes) => bytes,
                            // Missing on opening already (DAT-14): it stays missing, warned.
                            Err(_) if pinned.copies.damaged.is_some() => continue,
                            Err(e) => return Err(RedesError::io(&e)),
                        }
                    }
                    _ => continue,
                },
            };
            let target = folder.join(&file.path);
            if storage.len(&target).is_ok_and(|len| len == file.bytes)
                && storage
                    .read(&target)
                    .is_ok_and(|b| is_pinned_copy(&b, file))
            {
                continue;
            }
            if !is_pinned_copy(&bytes, file) {
                if pinned.copies.damaged.is_some() {
                    continue;
                }
                return Err(damaged_copy(file));
            }
            storage
                .write(&target, &bytes)
                .map_err(|e| RedesError::io(&e))?;
        }
    }
    Ok(())
}

/// Remembers where an opened project's element copies are, so a save elsewhere takes them along,
/// and which of them are not the pinned bytes (audit DAT-05): a copy changed with its size opens
/// as a warning, drawn with the node's fallback piece, never as the pinned element. A missing copy
/// warns the same way (DAT-14): an opened project has no bytes pending, so every copy it cites
/// should be beside it, and one that is not cannot be drawn nor carried to another folder.
fn note_element_copies(storage: &dyn Storage, p: &mut Project, path: &Path) {
    let folder = crate::storage::folder_of(path).to_path_buf();
    for pinned in p.elementos.values_mut() {
        pinned.copies.opened_beside = Some(folder.clone());
        pinned.copies.damaged = pinned.tree.iter().flat_map(|e| &e.files).find_map(|file| {
            let why = match storage.read(&folder.join(&file.path)) {
                Ok(copy) if is_pinned_copy(&copy, file) => return None,
                Ok(_) => format!(
                    "no tiene el tamaño ({} bytes) ni la huella BLAKE3 que cita el .redes",
                    file.bytes
                ),
                Err(_) => "falta".to_string(),
            };
            Some(format!(
                "la copia {} en {} {why}: se dibuja el respaldo de la pieza; {RESTORE_COPY_HINT}",
                file.path,
                folder.display(),
            ))
        });
    }
}

/// How a damaged or missing copy is mended: importing the plan again does not, since the import
/// keeps an element already pinned (`library_pin`).
const RESTORE_COPY_HINT: &str = "restaure la copia (p. ej. desde git, sin core.autocrlf) o cree el proyecto de nuevo con `redes proyecto nuevo` e `importar plan`";

/// Writes the pyramid cache of an opened project's surfaces, once the app has built them in the
/// background: the next opening reads them instead of building them again.
pub fn store_pyramid_cache(path: &Path, p: &Project) -> Result<(), RedesError> {
    store_pyramid_cache_in(&DiskStorage, path, p)
}

/// [`store_pyramid_cache`] into `storage`.
pub fn store_pyramid_cache_in(
    storage: &dyn Storage,
    path: &Path,
    p: &Project,
) -> Result<(), RedesError> {
    for (t, _) in p.surfaces() {
        if let (Some(stored), Some(pyramid)) = (&t.stored, t.pyramid()) {
            crate::terrain_file::store_pyramid(storage, path, stored, pyramid)?;
        }
    }
    Ok(())
}

/// Comprueba que no haya NaN ni infinitos en cotas, posiciones ni números de atributos/datos.
///
/// `serde_json` serializa esos valores como `null`, y un proyecto con `null` en un `f64` ya no se
/// puede volver a abrir. Es preferible rechazar el guardado a corromper el archivo.
pub fn validar_finito(p: &Project) -> Result<(), RedesError> {
    fn fin(v: f64, que: &str, code: &str) -> Result<(), RedesError> {
        if v.is_finite() {
            Ok(())
        } else {
            Err(redes_err!(NonFiniteValue, "{que} en {code} ({v})"))
        }
    }
    let valor = |v: &crate::families::Value, que: &str, code: &str| -> Result<(), RedesError> {
        match v {
            crate::families::Value::Num(x) => fin(*x, que, code),
            _ => Ok(()),
        }
    };

    for n in p.nodes.iter().filter(|n| !n.deleted) {
        fin(n.pos.x, "E", &n.code)?;
        fin(n.pos.y, "N", &n.code)?;
        fin(n.z_terrain, "cota de terreno", &n.code)?;
        fin(n.z_rim, "cota de tapa", &n.code)?;
        fin(n.z_invert, "cota de solera", &n.code)?;
        for (k, v) in &n.attrs {
            valor(v, k, &n.code)?;
        }
        for (k, d) in &n.datos {
            fin(d.valor, k, &n.code)?;
        }
    }
    for l in p.links.iter().filter(|l| !l.deleted) {
        for q in &l.path {
            fin(q.x, "E del trazado", &l.code)?;
            fin(q.y, "N del trazado", &l.code)?;
            fin(q.z, "cota del trazado", &l.code)?;
        }
        for (k, v) in &l.attrs {
            valor(v, k, &l.code)?;
        }
        for (k, d) in &l.datos {
            fin(d.valor, k, &l.code)?;
        }
    }
    for (t, _) in p.surfaces() {
        for q in &t.points {
            fin(q.e, "E del terreno", &t.name)?;
            fin(q.n, "N del terreno", &t.name)?;
            fin(q.z, "cota del terreno", &t.name)?;
        }
    }
    // Everything else the `.redes` writes (deleted objects, remarks, bounding boxes, journal...):
    // the fields above only give the object's code in the message (audit DAT-03).
    match non_finite::first_in(p) {
        Some((path, v)) => Err(redes_err!(NonFiniteValue, "{path} ({v})")),
        None => Ok(()),
    }
}

/// Finds the first non-finite `f64`/`f32` that serde would write as `null`, walking the value
/// through its own `Serialize` and writing nothing: the check covers every serialized field,
/// present and future, with its path (`nodes[3].z_rim`).
mod non_finite {
    use serde::ser::{self, Serialize};

    pub(super) fn first_in<T: Serialize>(value: &T) -> Option<(String, f64)> {
        let mut finder = Finder::default();
        match value.serialize(&mut finder) {
            Err(Found::NonFinite(v)) => {
                let path = finder.path.concat();
                Some((path.trim_start_matches('.').to_string(), v))
            }
            _ => None,
        }
    }

    #[derive(Default)]
    struct Finder {
        path: Vec<String>,
    }

    #[derive(Debug)]
    enum Found {
        NonFinite(f64),
        /// A serializer error of the value itself: the real save reports it.
        Other,
    }

    impl std::fmt::Display for Found {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{self:?}")
        }
    }
    impl std::error::Error for Found {}
    impl ser::Error for Found {
        fn custom<M: std::fmt::Display>(_: M) -> Self {
            Found::Other
        }
    }

    type Done = Result<(), Found>;

    fn finite(v: f64) -> Done {
        if v.is_finite() {
            Ok(())
        } else {
            Err(Found::NonFinite(v))
        }
    }

    impl Finder {
        /// Serializes `value` under the path step `step`; the step stays when a number is found.
        fn under<T: Serialize + ?Sized>(&mut self, step: String, value: &T) -> Done {
            self.path.push(step);
            value.serialize(&mut *self)?;
            self.path.pop();
            Ok(())
        }
    }

    macro_rules! ignore {
        ($($name:ident: $t:ty),*) => {
            $(fn $name(self, _: $t) -> Done { Ok(()) })*
        };
    }

    impl<'a> ser::Serializer for &'a mut Finder {
        type Ok = ();
        type Error = Found;
        type SerializeSeq = Seq<'a>;
        type SerializeTuple = Seq<'a>;
        type SerializeTupleStruct = Seq<'a>;
        type SerializeTupleVariant = Seq<'a>;
        type SerializeMap = Map<'a>;
        type SerializeStruct = &'a mut Finder;
        type SerializeStructVariant = &'a mut Finder;

        ignore!(serialize_bool: bool, serialize_i8: i8, serialize_i16: i16, serialize_i32: i32,
            serialize_i64: i64, serialize_u8: u8, serialize_u16: u16, serialize_u32: u32,
            serialize_u64: u64, serialize_char: char, serialize_str: &str, serialize_bytes: &[u8]);

        fn serialize_f32(self, v: f32) -> Done {
            finite(f64::from(v))
        }
        fn serialize_f64(self, v: f64) -> Done {
            finite(v)
        }
        fn serialize_none(self) -> Done {
            Ok(())
        }
        fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Done {
            v.serialize(self)
        }
        fn serialize_unit(self) -> Done {
            Ok(())
        }
        fn serialize_unit_struct(self, _: &'static str) -> Done {
            Ok(())
        }
        fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Done {
            Ok(())
        }
        fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, v: &T) -> Done {
            v.serialize(self)
        }
        fn serialize_newtype_variant<T: Serialize + ?Sized>(
            self,
            _: &'static str,
            _: u32,
            variant: &'static str,
            v: &T,
        ) -> Done {
            self.under(format!(".{variant}"), v)
        }
        fn serialize_seq(self, _: Option<usize>) -> Result<Seq<'a>, Found> {
            Ok(Seq::over(self))
        }
        fn serialize_tuple(self, _: usize) -> Result<Seq<'a>, Found> {
            Ok(Seq::over(self))
        }
        fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Seq<'a>, Found> {
            Ok(Seq::over(self))
        }
        fn serialize_tuple_variant(
            self,
            _: &'static str,
            _: u32,
            _: &'static str,
            _: usize,
        ) -> Result<Seq<'a>, Found> {
            Ok(Seq::over(self))
        }
        fn serialize_map(self, _: Option<usize>) -> Result<Map<'a>, Found> {
            let key = String::new();
            Ok(Map { finder: self, key })
        }
        fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self, Found> {
            Ok(self)
        }
        fn serialize_struct_variant(
            self,
            _: &'static str,
            _: u32,
            _: &'static str,
            _: usize,
        ) -> Result<Self, Found> {
            Ok(self)
        }
    }

    struct Seq<'a> {
        finder: &'a mut Finder,
        at: usize,
    }

    impl<'a> Seq<'a> {
        fn over(finder: &'a mut Finder) -> Self {
            Seq { finder, at: 0 }
        }
        fn element<T: Serialize + ?Sized>(&mut self, v: &T) -> Done {
            self.at += 1;
            self.finder.under(format!("[{}]", self.at - 1), v)
        }
    }

    macro_rules! seq_like {
        ($($tr:ident :: $method:ident),*) => {$(
            impl ser::$tr for Seq<'_> {
                type Ok = ();
                type Error = Found;
                fn $method<T: Serialize + ?Sized>(&mut self, v: &T) -> Done {
                    self.element(v)
                }
                fn end(self) -> Done {
                    Ok(())
                }
            }
        )*};
    }
    seq_like!(
        SerializeSeq::serialize_element,
        SerializeTuple::serialize_element,
        SerializeTupleStruct::serialize_field,
        SerializeTupleVariant::serialize_field
    );

    struct Map<'a> {
        finder: &'a mut Finder,
        key: String,
    }

    impl ser::SerializeMap for Map<'_> {
        type Ok = ();
        type Error = Found;
        fn serialize_key<T: Serialize + ?Sized>(&mut self, k: &T) -> Done {
            self.key = serde_json::to_string(k).unwrap_or_default();
            k.serialize(&mut *self.finder)
        }
        fn serialize_value<T: Serialize + ?Sized>(&mut self, v: &T) -> Done {
            let step = format!("[{}]", self.key);
            self.finder.under(step, v)
        }
        fn end(self) -> Done {
            Ok(())
        }
    }

    macro_rules! struct_like {
        ($($tr:ident),*) => {$(
            impl ser::$tr for &mut Finder {
                type Ok = ();
                type Error = Found;
                fn serialize_field<T: Serialize + ?Sized>(&mut self, k: &'static str, v: &T) -> Done {
                    self.under(format!(".{k}"), v)
                }
                fn end(self) -> Done {
                    Ok(())
                }
            }
        )*};
    }
    struct_like!(SerializeStruct, SerializeStructVariant);
}

/// Solo el campo `schema`: se mira cuando el proyecto no se pudo leer, para que un archivo de
/// otra versión dé `E_PROJ_SCHEMA` y no un `E_FMT_PARSE` confuso sobre un campo que cambió.
#[derive(serde::Deserialize)]
struct Cabecera {
    #[serde(default)]
    schema: Option<serde_json::Value>,
}

fn schema_of(text: &str) -> String {
    match serde_json::from_str::<Cabecera>(text).map(|c| c.schema) {
        Ok(Some(serde_json::Value::String(s))) => s,
        Ok(Some(otro)) => otro.to_string(),
        _ => String::new(),
    }
}

/// Carga un proyecto y lo valida antes de devolverlo.
///
/// Un archivo de disco no es de fiar: puede venir de otra versión, de una edición manual o
/// de un proceso interrumpido. Aquí se rechaza lo irrecuperable con un código estable en vez de
/// reventar más adelante (revisión adversarial D-03, D-04, D-07, D-08). The text is parsed once;
/// only when it does not read as a project is its `schema` looked at for a better error.
pub fn load(path: &Path) -> Result<Project, RedesError> {
    load_from(&DiskStorage, path)
}

/// [`load`] from `storage` (F15-08b, D61).
pub fn load_from(storage: &dyn Storage, path: &Path) -> Result<Project, RedesError> {
    let text = storage
        .read_to_string(path)
        .map_err(|e| RedesError::io(&e))?;
    let p: Project = match serde_json::from_str(&text) {
        Ok(p) => p,
        Err(e) => {
            validar_esquema(&schema_of(&text))?;
            return Err(redes_err!(FormatParse, "{e}"));
        }
    };
    drop(text);
    complete_opened(storage, p, path)
}

/// What opening does to a project just read as text from the `.redes` at `path` or from its
/// rescue file (D148): checks its schema, identity, paths and surface names, and reads its
/// terrain, orthophoto and element copies from beside `path`.
pub(crate) fn complete_opened(
    storage: &dyn Storage,
    mut p: Project,
    path: &Path,
) -> Result<Project, RedesError> {
    validar_esquema(&p.schema)?;
    validar_identidad(&mut p)?;
    validate_paths(&p)?;
    p.check_surface_names()?;
    p.promote_single_surface();
    for t in p.terrain.iter_mut().chain(p.other_surfaces.iter_mut()) {
        crate::terrain_file::load_into(storage, path, t)?;
    }
    // A missing or damaged orthophoto file does not stop the project: it opens without the photo
    // and `problem` says why (F21-03).
    if let Some(photo) = p.ortofoto.as_mut() {
        photo.open_beside(storage, path);
    }
    note_element_copies(storage, &mut p, path);
    // Tampoco los de búsqueda del proyecto (F14-01).
    p.reindexar();
    Ok(p)
}

/// Acepta **solo** `redes.project/{SCHEMA_VERSION}` (D10). Una versión anterior, futura o
/// desconocida se rechaza con `E_PROJ_SCHEMA`: antes de v1 no hay migraciones.
pub fn validar_esquema(schema: &str) -> Result<(), RedesError> {
    let vigente = format!("redes.project/{SCHEMA_VERSION}");
    if schema == vigente {
        return Ok(());
    }
    let trae = if schema.is_empty() {
        "no declara versión (falta `schema`)".to_string()
    } else {
        format!("es `{schema}`")
    };
    Err(redes_err!(
        ProjectSchema,
        "el archivo {trae} y esta app solo abre `{vigente}`. Antes de v1 no se convierten versiones: regenere el .redes reimportando la entrega (`redes importar plan --archivo plan.json` o `redes importar dxf --archivo entrega.dxf` sobre un proyecto nuevo de `redes proyecto nuevo`)"
    ))
}

/// Repara `next_slot` y rechaza identificadores o códigos duplicados.
///
/// Un `ElementId` repetido hace que se apruebe el objeto equivocado; un código repetido deja un
/// objeto inalcanzable y bloquea `proyecto aprobar` para siempre. Los ids son únicos entre todos
/// los objetos, borrados incluidos; los códigos, solo entre los vivos: un código dado de baja se
/// puede volver a usar (las búsquedas por código ya ignoran los borrados).
fn validar_identidad(p: &mut Project) -> Result<(), RedesError> {
    use std::collections::HashSet;

    let mut ids: HashSet<(u32, u32)> = HashSet::new();
    let mut codigos: HashSet<&str> = HashSet::new();
    let mut max_slot = 0u32;

    for (que, id, code, borrado) in p
        .nodes
        .iter()
        .map(|n| ("nodo", n.id, n.code.as_str(), n.deleted))
        .chain(
            p.links
                .iter()
                .map(|l| ("arco", l.id, l.code.as_str(), l.deleted)),
        )
    {
        max_slot = max_slot.max(id.slot);
        if !ids.insert((id.slot, id.generation)) {
            return Err(redes_err!(
                StateDuplicateId,
                "el {que} {code} repite el identificador {}/{}",
                id.slot,
                id.generation
            ));
        }
        if !borrado && !codigos.insert(code) {
            return Err(redes_err!(StateDuplicateName, "código duplicado {code}"));
        }
    }

    validate_link_ends(p)?;

    // `next_slot` no es de fiar: se recalcula para que los objetos nuevos nunca colisionen.
    let esperado = max_slot.saturating_add(1);
    if p.next_slot <= max_slot {
        p.next_slot = esperado;
    }
    Ok(())
}

/// Every live link ends at two live nodes (audit DAT-08): a link that cites a missing or deleted
/// node is a damaged file, refused on opening like a repeated id, not left for the views to guess.
fn validate_link_ends(p: &Project) -> Result<(), RedesError> {
    use std::collections::HashSet;
    let live: HashSet<_> = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.id)
        .collect();
    for l in p.links.iter().filter(|l| !l.deleted) {
        if let Some(end) = [l.from, l.to].into_iter().find(|id| !live.contains(id)) {
            return Err(redes_err!(
                StateDanglingLink,
                "el tramo {} termina en el nodo {}/{}, que no existe o está dado de baja: el .redes está dañado; regenérelo reimportando la entrega",
                l.code,
                end.slot,
                end.generation
            ));
        }
    }
    Ok(())
}

/// Every path the `.redes` writes stays inside its folder (audit SEG-02): a project received from
/// someone else reads nothing from wherever its text says, neither a drive, an absolute path, a
/// UNC share nor a climb with `..`.
fn validate_paths(p: &Project) -> Result<(), RedesError> {
    use crate::storage::confined;
    if let Some(library) = &p.biblioteca {
        confined("biblioteca", library)?;
    }
    for (reference, pinned) in &p.elementos {
        if let Some(model) = &pinned.model {
            confined(&format!("elementos[{reference}].modelo"), model)?;
        }
        // A copy lives in its element's copy folder, the one a save into another folder writes
        // it to (audit SEG-04).
        for element in &pinned.tree {
            let folder = format!(
                "{}/",
                crate::pinned_element::copy_folder(&element.fingerprint)
            );
            for file in &element.files {
                let field = format!(
                    "elementos[{reference}].arbol[{}].archivos",
                    element.reference
                );
                confined(&field, &file.path)?;
                if !file.path.starts_with(&folder) {
                    return Err(redes_err!(
                        ProjectPathOutside,
                        "{field} «{}»: no está en la carpeta de su copia ({folder})",
                        file.path
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Whether `bytes` are the pinned file `file`: its size and its BLAKE3 (audit DAT-05).
fn is_pinned_copy(bytes: &[u8], file: &crate::pinned_element::PinnedFile) -> bool {
    bytes.len() as u64 == file.bytes && blake3::hash(bytes).to_hex().as_str() == file.blake3
}

fn damaged_copy(file: &crate::pinned_element::PinnedFile) -> RedesError {
    redes_err!(
        ProjectCopyDamaged,
        "la copia {} cambió desde que se abrió el proyecto: no tiene el tamaño ({} bytes) ni la huella BLAKE3 que cita el .redes y no se copia a otra carpeta; {RESTORE_COPY_HINT}",
        file.path,
        file.bytes
    )
}

/// Busca un `*.redes` subiendo por el árbol de directorios.
pub fn find_upwards(start: &Path) -> Option<PathBuf> {
    find_upwards_in(&DiskStorage, start)
}

/// [`find_upwards`] in `storage`.
pub fn find_upwards_in(storage: &dyn Storage, start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        if let Ok(entries) = storage.entries(d) {
            let mut hits: Vec<PathBuf> = entries
                .into_iter()
                .filter(|p| p.extension().map(|x| x == EXT).unwrap_or(false))
                .collect();
            hits.sort();
            if let Some(first) = hits.into_iter().next() {
                return Some(first);
            }
        }
        dir = d.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    /// F15-08b: a project with its terrain saves to and opens from memory, sidecars included,
    /// and a second save with another terrain removes the stale ones.
    #[test]
    fn a_project_saves_and_opens_without_the_disk() {
        use crate::storage::{MemoryStorage, Storage};
        use std::path::Path;
        let storage = MemoryStorage::new();
        let path = Path::new("obra/cadena.redes");
        let mut p = crate::demo_cadena::cadena().unwrap();
        super::save_in(&storage, &p, path).unwrap();
        let names: Vec<String> = storage
            .paths()
            .iter()
            .map(|q| q.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().any(|n| n == "cadena.redes"), "{names:?}");
        assert!(
            names.iter().any(|n| n.ends_with(".redes-terreno")),
            "{names:?}"
        );
        assert_eq!(
            super::find_upwards_in(&storage, Path::new("obra")),
            Some(path.to_path_buf())
        );
        let back = super::load_from(&storage, path).unwrap();
        assert_eq!(back.count(), p.count());
        let (a, b) = (p.terrain.as_ref().unwrap(), back.terrain.as_ref().unwrap());
        assert_eq!((&a.points, &a.tris), (&b.points, &b.tris));

        let terrain_files = |s: &MemoryStorage| {
            s.paths()
                .into_iter()
                .filter(|q| q.to_string_lossy().ends_with(".redes-terreno"))
                .count()
        };
        p.terrain.as_mut().unwrap().points[0].z += 1.0;
        super::save_in(&storage, &p, path).unwrap();
        assert_eq!(terrain_files(&storage), 1, "the old terrain file goes");
        let missing = super::load_from(&storage, Path::new("otra.redes")).unwrap_err();
        assert_eq!(missing.code(), crate::error::ErrorCode::IoNotFound);
        assert!(!storage.exists(Path::new("otra.redes")));
    }

    /// Un NaN no puede llegar al disco: `serde_json` lo escribe como `null` y el proyecto deja de
    /// abrirse. `save` debe rechazarlo y no tocar el archivo.
    #[test]
    fn no_guarda_valores_no_finitos() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        let ruta = crate::scratch::scratch_dir("nan").join("nan.redes");
        let _ = std::fs::remove_file(&ruta);
        crate::project_io::save(&p, &ruta).expect("guardado inicial");
        let antes = std::fs::read(&ruta).expect("leer");
        // Se inyecta un NaN como el que dejaría un DXF/CSV hostil.
        p.nodes[0].z_rim = f64::NAN;
        let err = crate::project_io::save(&p, &ruta).expect_err("debe rechazar el NaN");
        assert_eq!(err.code(), crate::error::ErrorCode::NonFiniteValue, "{err}");
        let despues = std::fs::read(&ruta).expect("leer otra vez");
        assert_eq!(antes, despues, "el archivo no debe cambiar");
        let _ = std::fs::remove_file(&ruta);
    }

    fn ruta_temporal(nombre: &str) -> std::path::PathBuf {
        crate::scratch::scratch_dir(nombre).join(format!("{nombre}.redes"))
    }

    fn escribir_temporal(nombre: &str, valor: &serde_json::Value) -> std::path::PathBuf {
        let ruta = ruta_temporal(nombre);
        escribir(&ruta, valor);
        ruta
    }

    fn escribir(ruta: &std::path::Path, valor: &serde_json::Value) {
        std::fs::write(ruta, serde_json::to_string(valor).unwrap()).unwrap();
    }

    /// `p` saved (with its terrain file beside it) and its `.redes` read back as JSON to edit.
    fn en_disco(nombre: &str, p: Project) -> (std::path::PathBuf, serde_json::Value) {
        let ruta = ruta_temporal(nombre);
        save(&p, &ruta).unwrap();
        let v = serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
        (ruta, v)
    }

    /// El modelo asignado y la ruta de la biblioteca sobreviven a guardar y abrir.
    #[test]
    fn conserva_el_modelo_y_la_biblioteca() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        p.biblioteca = Some("biblioteca.json".into());
        p.nodes[0].modelo = Some("pozo-tipo".into());
        p.nodes[0].datos.insert(
            "volumen_m3".to_string(),
            crate::model::Dato {
                valor: 2.5,
                unidad: "m3".into(),
                fuente: "modelo:pozo-tipo".into(),
            },
        );
        let ruta = crate::scratch::scratch_dir("modelo").join("modelo.redes");
        crate::project_io::save(&p, &ruta).expect("guarda");
        let q = crate::project_io::load(&ruta).expect("carga");
        assert_eq!(q.biblioteca.as_deref(), Some("biblioteca.json"));
        assert_eq!(q.nodes[0].modelo.as_deref(), Some("pozo-tipo"));
        let d = q.nodes[0].datos.get("volumen_m3").expect("dato");
        assert!((d.valor - 2.5).abs() < 1e-9);
        assert_eq!(d.fuente, "modelo:pozo-tipo");
        let _ = std::fs::remove_file(&ruta);
    }

    /// Carga el catálogo con otro `schema` y devuelve el error.
    fn error_con_esquema(nombre: &str, schema: Option<serde_json::Value>) -> String {
        let (ruta, mut v) = en_disco(nombre, crate::demo_catalog::catalogo().unwrap());
        match schema {
            Some(s) => v["schema"] = s,
            None => {
                v.as_object_mut().unwrap().remove("schema");
            }
        }
        escribir(&ruta, &v);
        let err = crate::project_io::load(&ruta).unwrap_err();
        let _ = std::fs::remove_file(&ruta);
        err.to_string()
    }

    #[test]
    fn rechaza_un_esquema_futuro() {
        let err = error_con_esquema("futuro", Some(serde_json::json!("redes.project/99")));
        assert!(err.starts_with("E_PROJ_SCHEMA:"), "{err}");
        assert!(
            err.contains("redes.project/99"),
            "dice qué versión trae: {err}"
        );
        assert!(
            err.contains(&format!("redes.project/{SCHEMA_VERSION}")),
            "dice cuál entiende: {err}"
        );
    }

    /// D10: antes de v1 no hay migraciones; un `/2` no abre y el mensaje dice cómo regenerarlo.
    #[test]
    fn rechaza_un_esquema_anterior_sin_migrar() {
        for (nombre, schema) in [
            ("v2", serde_json::json!("redes.project/2")),
            ("v1", serde_json::json!("redes.project/1")),
            ("ajeno", serde_json::json!("otra.cosa/3")),
            ("numero", serde_json::json!(3)),
        ] {
            let err = error_con_esquema(nombre, Some(schema));
            assert!(err.starts_with("E_PROJ_SCHEMA:"), "{nombre}: {err}");
            assert!(err.contains("redes importar"), "sugiere reimportar: {err}");
        }
        let err = error_con_esquema("sin", None);
        assert!(err.starts_with("E_PROJ_SCHEMA:"), "sin schema: {err}");
    }

    /// Un `/2` cuyo contenido ya no deserializa como `Project` da `E_PROJ_SCHEMA`, no
    /// `E_FMT_PARSE`: la versión se mira antes que los campos.
    #[test]
    fn la_version_se_comprueba_antes_que_los_campos() {
        let ruta = escribir_temporal(
            "v2-roto",
            &serde_json::json!({"schema": "redes.project/2", "nodes": "no es una lista"}),
        );
        let err = crate::project_io::load(&ruta).unwrap_err();
        let _ = std::fs::remove_file(&ruta);
        assert!(err.to_string().starts_with("E_PROJ_SCHEMA:"), "{err}");
    }

    #[test]
    fn conserva_los_campos_desconocidos() {
        let (ruta, mut v) = en_disco("extra", crate::demo_catalog::catalogo().unwrap());
        v["cota_rasante_municipal"] = serde_json::json!(2500.75);
        escribir(&ruta, &v);
        let p = crate::project_io::load(&ruta).expect("carga");
        crate::project_io::save(&p, &ruta).expect("guarda");
        let texto = std::fs::read_to_string(&ruta).unwrap();
        assert!(
            texto.contains("cota_rasante_municipal"),
            "el campo desconocido se perdió al guardar"
        );
        let _ = std::fs::remove_file(&ruta);
    }

    /// The terrain file's hash is right but a triangle cites a vertex that is not there.
    #[test]
    fn rechaza_un_tin_con_indice_fuera_de_rango() {
        let mut p = crate::demo_city::ciudad().unwrap();
        p.terrain.as_mut().unwrap().tris[0][2] = 999_999;
        let ruta = ruta_temporal("tin");
        save(&p, &ruta).unwrap();
        let err = crate::project_io::load(&ruta).unwrap_err();
        assert_eq!(err.code(), crate::error::ErrorCode::TinInvalid, "{err}");
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn rechaza_codigos_duplicados() {
        let (ruta, mut v) = en_disco("codigos", crate::demo_catalog::catalogo().unwrap());
        let primero = v["nodes"][0]["code"].clone();
        v["nodes"][1]["code"] = primero;
        escribir(&ruta, &v);
        let err = crate::project_io::load(&ruta).unwrap_err();
        assert_eq!(
            err.code(),
            crate::error::ErrorCode::StateDuplicateName,
            "{err}"
        );
        let _ = std::fs::remove_file(&ruta);
    }

    /// Borrar `PZ-001`, dar de alta otro `PZ-001` y guardar: el archivo vuelve a abrir y la
    /// búsqueda por código devuelve el vivo.
    #[test]
    fn un_codigo_dado_de_baja_se_puede_reutilizar() {
        let mut p = crate::demo_catalog::catalogo().unwrap();
        let viejo = p
            .nodes
            .iter()
            .find(|n| !n.deleted && p.tramos_de(n.id).next().is_none())
            .cloned()
            .expect("un nodo sin tramos");
        p.remove(viejo.id).expect("baja");
        let mut nuevo = viejo.clone();
        nuevo.pos.x += 5.0;
        let id_nuevo = p.add_node(nuevo).expect("re-alta con el mismo código");
        assert_ne!(id_nuevo, viejo.id);
        let ruta = crate::scratch::scratch_dir("realta").join("realta.redes");
        crate::project_io::save(&p, &ruta).expect("guarda");
        let q = crate::project_io::load(&ruta).expect("abre con el código reutilizado");
        let _ = std::fs::remove_file(&ruta);
        assert_eq!(q.node_by_code(&viejo.code).map(|n| n.id), Some(id_nuevo));
        assert!(q.node(viejo.id).is_none(), "el borrado sigue borrado");
    }

    /// Los ids sí son únicos entre todos los objetos, también los borrados.
    #[test]
    fn rechaza_un_id_repetido_aunque_este_borrado() {
        let (ruta, mut v) = en_disco("id-borrado", crate::demo_catalog::catalogo().unwrap());
        let id = v["nodes"][0]["id"].clone();
        v["nodes"][1]["id"] = id;
        v["nodes"][1]["deleted"] = serde_json::json!(true);
        escribir(&ruta, &v);
        let err = crate::project_io::load(&ruta).unwrap_err();
        assert_eq!(
            err.code(),
            crate::error::ErrorCode::StateDuplicateId,
            "{err}"
        );
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn repara_next_slot_al_cargar() {
        let (ruta, mut v) = en_disco("slot", crate::demo_catalog::catalogo().unwrap());
        v["next_slot"] = serde_json::json!(0);
        escribir(&ruta, &v);
        let mut p = crate::project_io::load(&ruta).expect("carga");
        // Todos los objetos tienen id; el siguiente debe ser distinto de cualquiera.
        let n = crate::model::Node {
            id: crate::model::ElementId::new(0, 0),
            family: "saneamiento.pozo".into(),
            ty: "inspeccion".into(),
            code: String::new(),
            pos: crate::geom::P2::new(0.0, 0.0),
            z_terrain: 0.0,
            z_rim: 0.0,
            z_invert: -1.0,
            attrs: Default::default(),
            datos: Default::default(),
            estado: crate::model::EstadoObjeto::Pendiente,
            observaciones: Vec::new(),
            modelo: None,
            elemento: None,
            deleted: false,
            sin_dato: Vec::new(),
        };
        let id = p.add_node(n).expect("añade");
        assert!(
            !p.nodes
                .iter()
                .filter(|x| x.id != id)
                .any(|x| x.id.slot == id.slot),
            "el id nuevo colisiona"
        );
        let _ = std::fs::remove_file(&ruta);
    }

    /// A NaN point never reaches the TIN nor the saved project (the NaN-on-save bug).
    #[test]
    fn a_non_finite_terrain_point_is_dropped_before_saving() {
        use crate::terrain::{SurfacePoint, Terrain};
        let mut p = crate::model::Project::new("nan", "EPSG:32717");
        let pts = vec![
            SurfacePoint::new(758000.0, 9797000.0, 2500.0),
            SurfacePoint::new(f64::NAN, 9797001.0, 2501.0),
            SurfacePoint::new(758002.0, 9797002.0, 2502.0),
            SurfacePoint::new(758010.0, 9797010.0, 2505.0),
        ];
        p.terrain = Some(Terrain::build("nan", pts));
        assert_eq!(p.terrain.as_ref().map(|t| t.points.len()).unwrap_or(0), 3);
        assert!(crate::project_io::validar_finito(&p).is_ok());
    }

    use super::*;

    #[test]
    fn guardar_y_abrir_conserva_el_documento() {
        let dir = crate::scratch::scratch_dir("io");
        let path = dir.join("p.redes");
        let mut p = Project::new("La Esperanza", "EPSG:32717");
        p.name = "La Esperanza 2".into();
        p.commit(crate::base::Comando::AprobarProyecto);
        save(&p, &path).unwrap();
        let q = load(&path).unwrap();
        assert_eq!(q.name, p.name);
        assert_eq!(q.name, "La Esperanza 2");
        assert_eq!(q.revision, 1);
        assert_eq!(q.journal, p.journal);
        assert_eq!(q.schema, format!("redes.project/{SCHEMA_VERSION}"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// F21-01: the terrain's look is saved with the project and comes back as it was; a project
    /// without it says nothing and opens with the defaults.
    #[test]
    fn the_terrain_look_is_saved_with_the_project() {
        use crate::terrain_look::{Ramp, TerrainLook};
        let dir = crate::scratch::scratch_dir("io-look");
        let path = dir.join("p.redes");
        let mut p = Project::new("vista", "EPSG:32717");
        save(&p, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("vista_terreno"),
            "nothing written by default"
        );
        assert_eq!(load(&path).unwrap().terrain_look, None);
        let look = TerrainLook {
            shading: false,
            light_azimuth_deg: 270.0,
            light_altitude_deg: 30.0,
            ramp: Ramp::GreenOchre,
            ramp_min: Some(2_450.0),
            ramp_max: Some(2_550.0),
            ramp_opacity: 0.6,
            contours: crate::terrain_contours::ContourSettings {
                shown: true,
                interval_m: 2.0,
                index_every: 10,
                labels: false,
            },
            density: crate::terrain_quality::DensitySettings {
                shown: true,
                max_edge_m: 30.0,
            },
            photo: crate::orthophoto::PhotoSettings {
                shown: false,
                opacity: 0.6,
                shading: true,
            },
            smoothing: true,
        };
        p.terrain_look = Some(look);
        save(&p, &path).unwrap();
        assert_eq!(load(&path).unwrap().terrain_look, Some(look));
        assert_eq!(load(&path).unwrap().effective_terrain_look(), look);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// One writer per `.redes` (D147, change C4): the held save and the revision on disk.
#[cfg(test)]
mod hold_tests {
    use super::{hold, revision_on_disk, save_held, save_if_unchanged, save_in};
    use crate::error::ErrorCode;
    use crate::model::Project;
    use crate::storage::{MemoryStorage, Storage};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    const PATH: &str = "obra/cadena.redes";

    fn everything(storage: &MemoryStorage) -> BTreeMap<PathBuf, Vec<u8>> {
        storage
            .paths()
            .into_iter()
            .map(|p| {
                let bytes = storage.get(&p).unwrap();
                (p, bytes)
            })
            .collect()
    }

    /// The chain with its terrain and an orthophoto whose tiles are still in memory.
    fn with_surface_and_photo() -> Project {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let fuentes = crate::sources::FuentesMemoria::new()
            .con("foto.png", png)
            .con("foto.pgw", "1\n0\n0\n-1\n500000.5\n9800000.5\n");
        let mut p = crate::demo_cadena::cadena().unwrap();
        let request = crate::orthophoto::OrthoRequest {
            image: PathBuf::from("foto.png"),
            world: None,
            crs: crate::base::SourceCrs {
                crs: Some(p.crs.clone()),
                ..Default::default()
            },
            note: None,
        };
        crate::orthophoto::import_orthophoto(&mut p, &fuentes, &request).unwrap();
        p
    }

    /// CA-10: a project opened at N, saved at N+1 by another writer; saving the first with base N
    /// is refused and memory stays as it was, byte for byte, sidecars included.
    #[test]
    fn ca10_a_save_over_a_newer_revision_is_refused_and_writes_nothing() {
        let storage = MemoryStorage::new();
        let path = Path::new(PATH);
        let opened = with_surface_and_photo();
        save_in(&storage, &opened, path).unwrap();
        let mut other = opened.clone();
        other.revision += 1;
        other.name = "guardado por otro".into();
        save_in(&storage, &other, path).unwrap();
        let before = everything(&storage);

        let mut mine = opened.clone();
        mine.revision += 1;
        mine.terrain.as_mut().unwrap().points[0].z += 1.0;
        let held = hold(&storage, path).unwrap();
        let err = save_held(&storage, &held, &mine, Some(opened.revision)).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ProjectChangedOnDisk, "{err}");
        let message = err.to_string();
        assert!(
            message.contains(&format!("revisión {}", other.revision))
                && message.contains(&format!("la {}", opened.revision))
                && message.contains("no se escribió nada"),
            "{message}"
        );
        assert_eq!(everything(&storage), before, "nothing written nor removed");
    }

    /// CA-05 in the core: the base is the revision on disk, so a save on it goes in.
    #[test]
    fn a_save_on_the_revision_on_disk_goes_in() {
        let storage = MemoryStorage::new();
        let path = Path::new(PATH);
        let mut p = crate::demo_cadena::cadena().unwrap();
        save_in(&storage, &p, path).unwrap();
        let base = p.revision;
        p.revision += 1;
        save_if_unchanged(&storage, &p, path, base).unwrap();
        assert_eq!(revision_on_disk(&storage, path).unwrap(), Some(base + 1));
    }

    /// A `.redes` no longer there has no revision to protect: it is written.
    #[test]
    fn a_missing_redes_is_written() {
        let storage = MemoryStorage::new();
        let path = Path::new(PATH);
        let p = crate::demo_cadena::cadena().unwrap();
        assert_eq!(revision_on_disk(&storage, path).unwrap(), None);
        save_if_unchanged(&storage, &p, path, 7).unwrap();
        assert_eq!(revision_on_disk(&storage, path).unwrap(), Some(p.revision));
    }

    /// CA-06 in the core: a head that is not a project's refuses the save with that error, and
    /// nothing is written.
    #[test]
    fn a_head_that_is_not_a_project_refuses_the_save() {
        let p = crate::demo_cadena::cadena().unwrap();
        for (text, code) in [
            ("esto no es un proyecto", ErrorCode::ProjectSchema),
            (
                "{\"schema\": \"redes.project/1\", \"revision\": 3}",
                ErrorCode::ProjectSchema,
            ),
            ("{\"schema\": \"redes.project/10\"}", ErrorCode::FormatParse),
            ("{\"revision\": 3}", ErrorCode::ProjectSchema),
        ] {
            let text = text.replace(
                "redes.project/10",
                &format!("redes.project/{}", crate::base::SCHEMA_VERSION),
            );
            let storage = MemoryStorage::new().with(PATH, text.clone());
            let err = save_if_unchanged(&storage, &p, Path::new(PATH), p.revision).unwrap_err();
            assert_eq!(err.code(), code, "{text}: {err}");
            assert_eq!(storage.paths(), vec![PathBuf::from(PATH)], "{text}");
            assert_eq!(storage.get(Path::new(PATH)).unwrap(), text.as_bytes());
        }
    }

    /// REN: the revision comes from the head alone; a body cut right after it still answers.
    #[test]
    fn the_revision_is_read_from_the_head_without_the_body() {
        let storage = MemoryStorage::new();
        let mut p = crate::demo_cadena::cadena().unwrap();
        p.revision = 41;
        save_in(&storage, &p, Path::new(PATH)).unwrap();
        let text = String::from_utf8(storage.get(Path::new(PATH)).unwrap()).unwrap();
        let cut = text.find("\"revision\": 41,").unwrap() + "\"revision\": 41,".len();
        let head = &text[..cut];
        for rest in [" \"estado\": [[[", " \"estado\": 0, \"revision\": 99}"] {
            let storage = MemoryStorage::new().with(PATH, format!("{head}{rest}"));
            assert_eq!(
                revision_on_disk(&storage, Path::new(PATH)).unwrap(),
                Some(41),
                "nothing after `revision` is read: {rest}"
            );
        }
    }

    /// Memory simulates the lock: a second hold of a held project fails at once, and the
    /// project is free again once the first is dropped.
    #[test]
    fn memory_holds_a_project_once_at_a_time() {
        let storage = MemoryStorage::new();
        let path = Path::new(PATH);
        let first = hold(&storage, path).unwrap();
        assert_eq!(first.path(), path);
        let err = hold(&storage, path).unwrap_err();
        assert_eq!(err.code(), ErrorCode::IoLocked, "{err}");
        assert!(hold(&storage, Path::new("otra.redes")).is_ok());
        drop(first);
        assert!(hold(&storage, path).is_ok());
        assert!(storage.lock_project(path).is_ok());
    }
}
