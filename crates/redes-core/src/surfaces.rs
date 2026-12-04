//! Several named surfaces in one project (F21-07): the existing ground, a proposed grading, a
//! later survey.
//!
//! [`Project::terrain`] is the **reference** surface: the one `z_at`, `validar`, the cover and
//! depth readings, the profile's ground line and the shaded view read. The others live in
//! [`Project::other_surfaces`]; they are drawn and profiled, never read for a height. With one
//! surface it is the reference; with several the user chooses (`redes superficie referencia`,
//! the Terreno panel). When the reference is removed and more than one surface is left, none is
//! chosen and nothing is compared against a ground the user did not pick (D21).

use crate::error::RedesError;
use crate::redes_err;
use serde::Serialize;

use crate::model::Project;
use crate::terrain::Terrain;

/// Longest surface name, in characters.
const MAX_NAME_CHARS: usize = 64;

/// The colours of the surfaces other than the reference, in their order, linear RGB: the same in
/// the GPU view, the painter, the profile panel and the profile SVG. None is the ground's ochre,
/// the water's blue or the sewer's green.
pub const SURFACE_COLOURS: [[f32; 3]; 4] = [
    [0.78, 0.16, 0.62],
    [0.05, 0.62, 0.70],
    [0.90, 0.55, 0.05],
    [0.45, 0.30, 0.85],
];

/// How opaque the surfaces other than the reference are drawn: the ground shows through them.
pub const SURFACE_OPACITY: f32 = 0.55;

/// The colour of the `index`-th surface other than the reference.
pub fn surface_colour(index: usize) -> [f32; 3] {
    SURFACE_COLOURS[index % SURFACE_COLOURS.len()]
}

/// [`surface_colour`] as `#rrggbb` (sRGB) for the SVG.
pub fn surface_colour_hex(index: usize) -> String {
    let encode = |c: f32| {
        let s = if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    let [r, g, b] = surface_colour(index).map(encode);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// What `redes superficie listar` says of one surface.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SurfaceSummary {
    pub nombre: String,
    pub referencia: bool,
    pub puntos: usize,
    pub triangulos: usize,
    /// Its `redes.terreno/1` file beside the `.redes`, once saved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archivo: Option<String>,
    /// The survey files imported into it, from `fuentes`.
    pub fuentes: Vec<String>,
}

/// Which surface a survey import writes, and whether it adds to it instead of replacing it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceImport {
    /// `--superficie`; `None`: the reference surface (or the first one, in an empty project).
    pub name: Option<String>,
    /// `--agregar`: the survey's points join the surface's and the union is triangulated again.
    pub add: bool,
    /// `--sin-terrazas` (F21-08): the flat triangles of the new TIN are flipped where an equivalent
    /// triangulation of the same points exists (`terrain_terraces`).
    pub flip_terraces: bool,
}

/// The surface an import goes into, resolved against the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportTarget {
    /// The surface's name; `None`: a first surface named after its file.
    pub name: Option<String>,
    /// The surface is there already: the import replaces it, or adds to it.
    pub exists: bool,
    pub add: bool,
}

/// A surface name is trimmed, not empty, at most [`MAX_NAME_CHARS`] characters and without
/// control characters.
pub fn checked_name(name: &str) -> Result<String, RedesError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(redes_err!(
            SurfaceName,
            "el nombre de la superficie está vacío"
        ));
    }
    if name.chars().count() > MAX_NAME_CHARS || name.chars().any(char::is_control) {
        return Err(redes_err!(
            SurfaceName,
            "«{name}» no vale como nombre de superficie (hasta {MAX_NAME_CHARS} caracteres, sin caracteres de control)"
        ));
    }
    Ok(name.to_string())
}

fn missing(p: &Project, name: &str) -> RedesError {
    let names = p.surface_names();
    if names.is_empty() {
        redes_err!(
            SurfaceMissing,
            "el proyecto no tiene superficies y se pidió «{name}»"
        )
    } else {
        redes_err!(
            SurfaceMissing,
            "no hay una superficie «{name}»; las del proyecto son: {}",
            names.join(", ")
        )
    }
}

impl Project {
    /// Every surface, the reference first, with whether it is the reference.
    pub fn surfaces(&self) -> impl Iterator<Item = (&Terrain, bool)> {
        self.terrain
            .iter()
            .map(|t| (t, true))
            .chain(self.other_surfaces.iter().map(|t| (t, false)))
    }

    pub fn surface_count(&self) -> usize {
        usize::from(self.terrain.is_some()) + self.other_surfaces.len()
    }

    pub fn surface_names(&self) -> Vec<String> {
        self.surfaces().map(|(t, _)| t.name.clone()).collect()
    }

    pub fn surface(&self, name: &str) -> Option<&Terrain> {
        self.surfaces().map(|(t, _)| t).find(|t| t.name == name)
    }

    /// The reference surface's name, if one is chosen.
    pub fn reference_surface_name(&self) -> Option<&str> {
        self.terrain.as_ref().map(|t| t.name.as_str())
    }

    /// Several surfaces and none chosen: heights are not read from any of them.
    pub fn reference_unchosen(&self) -> bool {
        self.terrain.is_none() && !self.other_surfaces.is_empty()
    }

    /// Makes `name` the reference surface; the former reference takes its place among the others.
    pub fn set_reference_surface(&mut self, name: &str) -> Result<(), RedesError> {
        if self.reference_surface_name() == Some(name) {
            return Ok(());
        }
        let i = self
            .other_surfaces
            .iter()
            .position(|t| t.name == name)
            .ok_or_else(|| missing(self, name))?;
        match self.terrain.take() {
            Some(former) => {
                self.terrain = Some(std::mem::replace(&mut self.other_surfaces[i], former));
            }
            None => self.terrain = Some(self.other_surfaces.remove(i)),
        }
        Ok(())
    }

    /// Takes the surface `name` out of the project. A single surface left becomes the reference;
    /// with several left and the reference gone, none is chosen.
    pub fn remove_surface(&mut self, name: &str) -> Result<Terrain, RedesError> {
        let removed = if self.reference_surface_name() == Some(name) {
            self.terrain.take()
        } else {
            self.other_surfaces
                .iter()
                .position(|t| t.name == name)
                .map(|i| self.other_surfaces.remove(i))
        }
        .ok_or_else(|| missing(self, name))?;
        self.promote_single_surface();
        Ok(removed)
    }

    /// One surface is always the reference.
    pub(crate) fn promote_single_surface(&mut self) {
        if self.terrain.is_none() && self.other_surfaces.len() == 1 {
            self.terrain = self.other_surfaces.pop();
        }
    }

    /// Where an import of a survey goes (F21-07). Without a name it is the reference surface; with
    /// several surfaces and none chosen, the user must name one.
    pub fn import_target(&self, asked: &SurfaceImport) -> Result<ImportTarget, RedesError> {
        let name = match &asked.name {
            Some(n) => Some(checked_name(n)?),
            None if self.reference_unchosen() => {
                return Err(redes_err!(
                    SurfaceAmbiguous,
                    "el proyecto tiene {} superficies y ninguna es la de referencia; diga cuál con --superficie ({})",
                    self.surface_count(),
                    self.surface_names().join(", ")
                ));
            }
            None => self.reference_surface_name().map(str::to_string),
        };
        let exists = name.as_deref().is_some_and(|n| self.surface(n).is_some());
        if asked.add && !exists {
            return Err(missing(self, name.as_deref().unwrap_or("—")));
        }
        Ok(ImportTarget {
            name,
            exists,
            add: asked.add,
        })
    }

    /// Puts `t` in the surface of its name: it replaces that surface (keeping whether it is the
    /// reference) or joins the others; the first surface of a project is its reference.
    pub fn put_surface(&mut self, t: Terrain) {
        if self.reference_surface_name() == Some(t.name.as_str()) {
            self.terrain = Some(t);
        } else if let Some(slot) = self.other_surfaces.iter_mut().find(|o| o.name == t.name) {
            *slot = t;
        } else if self.surface_count() == 0 {
            self.terrain = Some(t);
        } else {
            self.other_surfaces.push(t);
        }
    }

    /// A terrain that comes with a plan replaces the reference surface and keeps its name; with no
    /// reference it becomes the reference and takes the place of any surface of its name.
    pub fn replace_reference(&mut self, mut t: Terrain) {
        match self.reference_surface_name() {
            Some(name) => t.name = name.to_string(),
            None => self.other_surfaces.retain(|o| o.name != t.name),
        }
        self.terrain = Some(t);
    }

    pub fn surface_summaries(&self) -> Vec<SurfaceSummary> {
        self.surfaces()
            .map(|(t, reference)| SurfaceSummary {
                nombre: t.name.clone(),
                referencia: reference,
                puntos: t.points.len(),
                triangulos: t.tris.len(),
                archivo: t.stored.as_ref().map(|s| s.file.clone()),
                fuentes: self
                    .fuentes
                    .iter()
                    .filter(|f| f.superficie.as_deref() == Some(t.name.as_str()))
                    .map(|f| f.archivo.clone())
                    .collect(),
            })
            .collect()
    }

    /// Surface names are unique: a profile line, a panel row and a command name one surface.
    pub(crate) fn check_surface_names(&self) -> Result<(), RedesError> {
        let mut seen = std::collections::HashSet::new();
        for (t, _) in self.surfaces() {
            if !seen.insert(t.name.as_str()) {
                return Err(redes_err!(
                    SurfaceName,
                    "dos superficies se llaman «{}»",
                    t.name
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::SurfacePoint;

    fn surface(name: &str, z: f64) -> Terrain {
        Terrain::build(
            name,
            vec![
                SurfacePoint::new(0.0, 0.0, z),
                SurfacePoint::new(10.0, 0.0, z),
                SurfacePoint::new(0.0, 10.0, z),
                SurfacePoint::new(10.0, 10.0, z),
            ],
        )
    }

    fn two_surfaces() -> Project {
        let mut p = Project::new("dos", "EPSG:32717");
        p.put_surface(surface("existente", 100.0));
        p.put_surface(surface("proyectada", 95.0));
        p
    }

    #[test]
    fn the_first_surface_is_the_reference_and_the_next_ones_are_not() {
        let p = two_surfaces();
        assert_eq!(p.reference_surface_name(), Some("existente"));
        assert_eq!(p.surface_names(), ["existente", "proyectada"]);
        let z = p
            .terrain
            .as_ref()
            .unwrap()
            .z_at(crate::geom::P2::new(5.0, 5.0));
        assert_eq!(z, Some(100.0));
    }

    #[test]
    fn a_surface_of_the_same_name_is_replaced_in_its_place() {
        let mut p = two_surfaces();
        p.put_surface(surface("proyectada", 90.0));
        p.put_surface(surface("existente", 101.0));
        assert_eq!(p.surface_count(), 2);
        assert_eq!(p.reference_surface_name(), Some("existente"));
        assert_eq!(p.surface("proyectada").unwrap().points[0].z, 90.0);
        assert_eq!(p.terrain.as_ref().unwrap().points[0].z, 101.0);
    }

    #[test]
    fn choosing_the_reference_swaps_it_with_the_former_one() {
        let mut p = two_surfaces();
        p.set_reference_surface("proyectada").unwrap();
        assert_eq!(p.reference_surface_name(), Some("proyectada"));
        assert_eq!(p.other_surfaces[0].name, "existente");
        let e = p.set_reference_surface("otra").unwrap_err();
        assert!(
            e.code() == crate::error::ErrorCode::SurfaceMissing
                && e.to_string().contains("existente"),
            "{e}"
        );
    }

    #[test]
    fn removing_the_reference_of_two_leaves_the_other_as_reference() {
        let mut p = two_surfaces();
        p.remove_surface("existente").unwrap();
        assert_eq!(p.reference_surface_name(), Some("proyectada"));
        assert!(p.other_surfaces.is_empty());
    }

    #[test]
    fn removing_the_reference_of_three_leaves_none_chosen() {
        let mut p = two_surfaces();
        p.put_surface(surface("ampliacion", 99.0));
        p.remove_surface("existente").unwrap();
        assert!(p.reference_unchosen());
        assert!(p.terrain.is_none());
        let e = p.import_target(&SurfaceImport::default()).unwrap_err();
        assert_eq!(e.code(), crate::error::ErrorCode::SurfaceAmbiguous, "{e}");
        let named = SurfaceImport {
            name: Some("proyectada".into()),
            add: false,
            ..SurfaceImport::default()
        };
        assert!(p.import_target(&named).unwrap().exists);
    }

    #[test]
    fn an_import_without_a_name_goes_to_the_reference() {
        let p = two_surfaces();
        let target = p.import_target(&SurfaceImport::default()).unwrap();
        assert_eq!(target.name.as_deref(), Some("existente"));
        assert!(target.exists);
        let empty = Project::new("vacío", "EPSG:32717");
        let first = empty.import_target(&SurfaceImport::default()).unwrap();
        assert_eq!(first.name, None);
        assert!(!first.exists);
    }

    #[test]
    fn adding_to_a_surface_that_is_not_there_fails() {
        let p = two_surfaces();
        let asked = SurfaceImport {
            name: Some("nueva".into()),
            add: true,
            ..SurfaceImport::default()
        };
        let e = p.import_target(&asked).unwrap_err();
        assert_eq!(e.code(), crate::error::ErrorCode::SurfaceMissing, "{e}");
    }

    #[test]
    fn names_are_trimmed_and_checked() {
        assert_eq!(checked_name("  proyectada ").unwrap(), "proyectada");
        assert!(
            checked_name("   ")
                .unwrap_err()
                .to_string()
                .starts_with("E_SUPERFICIE_NOMBRE")
        );
        assert!(checked_name("a\nb").is_err());
        assert!(checked_name(&"x".repeat(65)).is_err());
        assert!(checked_name(&"x".repeat(64)).is_ok());
    }

    #[test]
    fn the_surface_colours_cycle_and_encode_to_srgb() {
        assert_eq!(surface_colour(0), surface_colour(SURFACE_COLOURS.len()));
        assert_ne!(surface_colour(0), surface_colour(1));
        assert_eq!(surface_colour_hex(0), "#e56fce");
    }

    fn terrain_files(d: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".redes-terreno"))
            .collect();
        names.sort();
        names
    }

    /// Each surface travels in its own terrain file; the reference comes back as the reference,
    /// and a removed surface's file goes at the next save.
    #[test]
    fn every_surface_comes_back_from_its_own_file() {
        let d = std::env::temp_dir().join(format!("redes-superficies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join("dos.redes");
        let mut p = two_surfaces();
        p.set_reference_surface("proyectada").unwrap();
        crate::project_io::save(&p, &path).unwrap();
        assert_eq!(terrain_files(&d).len(), 2, "{:?}", terrain_files(&d));
        let mut q = crate::project_io::load(&path).unwrap();
        assert_eq!(q.reference_surface_name(), Some("proyectada"));
        assert_eq!(q.surface_names(), ["proyectada", "existente"]);
        assert_eq!(q.surface("existente").unwrap().points[0].z, 100.0);
        assert_eq!(q.terrain.as_ref().unwrap().points[0].z, 95.0);
        let kept = q.terrain.as_ref().unwrap().stored.clone().unwrap().file;
        q.remove_surface("existente").unwrap();
        crate::project_io::save(&q, &path).unwrap();
        assert_eq!(terrain_files(&d), [kept]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn repeated_names_are_refused() {
        let mut p = two_surfaces();
        p.other_surfaces.push(surface("existente", 1.0));
        assert!(
            p.check_surface_names()
                .unwrap_err()
                .to_string()
                .contains("existente")
        );
    }
}
