//! The library of catalogue pieces shared between projects (F20-13, precision of D17).
//!
//! A fitting or a valve that sits on a line is the same piece wherever it is: its key holds its
//! catalogue row, DN, material and angle, never where its pipes come from (see
//! [`crate::bake::Recipe::is_shared`]). Such pieces are baked once into a folder of the user and
//! every project copies them into its own cache, so a project still opens on its own (D17).
//! Manholes and structures depend on their site and stay in their project's cache.
//!
//! The full set of a catalogue is resolved through a small project per row, with the same code a
//! real project goes through: a set made here and one made from a project can only share a key.

use crate::error::RedesError;
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::bake::{LoadedRecipe, ParamSet};
use crate::catalogue::{AssignedCatalogue, Assignment, FittingType, Network};
use crate::families::Value;
use crate::family_key::Family;
use crate::geom::{P2, P3};
use crate::model::{ElementId, EstadoObjeto, Link, Node, Project};

/// Environment variable that names the shared library folder. There is no default folder: the
/// library is used only when this or `--compartida` names one (consejo de F20-13, Q1, until it is
/// ratified). Its manifest is `biblioteca.json` and its pieces live in `biblioteca/horneado/`,
/// the same layout as a project's library.
pub const SHARED_LIBRARY_ENV: &str = "REDES_BIBLIOTECA";

/// The shared library folder the value of [`SHARED_LIBRARY_ENV`] names, if any: the caller reads
/// the variable (F15-08), an empty value names none.
pub fn library_root(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|d| !d.is_empty()).map(PathBuf::from)
}

/// Why the manifest of a shared library cannot be read, if it cannot. A missing one is an empty
/// library; a truncated or corrupt one makes the caller leave the library aside for that run, so
/// it never breaks a project (consejo de F20-13, B3).
pub fn unreadable_manifest(root: &std::path::Path) -> Option<RedesError> {
    crate::biblioteca::Biblioteca::cargar(&root.join("biblioteca.json")).err()
}

/// One piece of a catalogue's set: what it is, and its parameters or why it cannot be baked.
#[derive(Clone, Debug)]
pub struct CatalogueSet {
    pub label: String,
    pub params: Result<ParamSet, String>,
}

/// One pipe that reaches the piece in a row's project: towards the piece or away from it, its
/// direction in the piece's frame (degrees) and its DN.
struct RowPipe {
    incoming: bool,
    azimuth_deg: f64,
    dn_mm: u32,
}

/// The sets of every fitting row of the catalogue that this recipe draws (an elbow recipe, its
/// elbows; a tee recipe, its tees…). A reducer is baked both ways, since the design says which
/// end is the inlet. Rows of other kinds are left out: another recipe draws them.
pub fn catalogue_sets(loaded: &LoadedRecipe, assigned: &AssignedCatalogue) -> Vec<CatalogueSet> {
    let Some(kind) = loaded
        .recipe
        .subtype
        .as_deref()
        .and_then(FittingType::parse)
    else {
        return Vec::new();
    };
    let material = assigned.material().key();
    let mut out = Vec::new();
    for row in assigned.catalogo.fittings.iter().filter(|f| f.kind == kind) {
        let dns: Vec<u32> = row.ports.iter().map(|q| q.dn.round() as u32).collect();
        let label = |extra: &str| format!("{} DN {}{extra}", kind.key(), join_dns(&dns));
        let layouts = match row_layouts(kind, &dns, row.angle_deg) {
            Ok(layouts) => layouts,
            Err(why) => {
                out.push(CatalogueSet {
                    label: label(""),
                    params: Err(why),
                });
                continue;
            }
        };
        for (suffix, attrs, pipes) in layouts {
            let params = params_of_row(loaded, assigned, kind.key(), material, &attrs, &pipes);
            out.push(CatalogueSet {
                label: label(&suffix),
                params,
            });
        }
    }
    out
}

/// The valves of a recipe for every DN of the catalogue's pipes, in the material the user names:
/// a catalogue of pipes and fittings does not say what its valves are made of.
pub fn valve_sets(
    loaded: &LoadedRecipe,
    assigned: &AssignedCatalogue,
    valve_material: &str,
) -> Vec<CatalogueSet> {
    let mut dns: Vec<u32> = assigned
        .catalogo
        .pipes
        .iter()
        .map(|p| p.dn.round() as u32)
        .collect();
    dns.sort_unstable();
    dns.dedup();
    let mut out = Vec::new();
    for subtype in &loaded.recipe.subtypes {
        for dn in &dns {
            let pipes = [
                RowPipe {
                    incoming: true,
                    azimuth_deg: 180.0,
                    dn_mm: *dn,
                },
                RowPipe {
                    incoming: false,
                    azimuth_deg: 0.0,
                    dn_mm: *dn,
                },
            ];
            let attrs = [("diametro_nominal", f64::from(*dn))];
            out.push(CatalogueSet {
                label: format!("válvula {subtype} DN {dn}"),
                params: params_of_row(loaded, assigned, subtype, valve_material, &attrs, &pipes),
            });
        }
    }
    out
}

type Layout = (String, Vec<(&'static str, f64)>, Vec<RowPipe>);

/// How the pipes of a row reach the piece, and the attributes the design would declare.
fn row_layouts(kind: FittingType, dns: &[u32], angle: Option<f64>) -> Result<Vec<Layout>, String> {
    let pipe = |incoming, azimuth_deg, dn_mm| RowPipe {
        incoming,
        azimuth_deg,
        dn_mm,
    };
    match (kind, dns) {
        (FittingType::Codo, [a, b]) if a == b => {
            let angle = angle.ok_or("el codo del catálogo no trae su ángulo")?;
            Ok(vec![(
                format!(" a {}°", trim_number(angle)),
                vec![("diametro_nominal", f64::from(*a))],
                vec![pipe(true, 180.0, *a), pipe(false, angle, *a)],
            )])
        }
        (FittingType::Tee, [_, _, _]) => {
            let (run, branch) = tee_run_and_branch(dns)?;
            Ok(vec![(
                String::new(),
                vec![
                    ("diametro_nominal", f64::from(run)),
                    ("dn_ramal", f64::from(branch)),
                ],
                vec![
                    pipe(true, 180.0, run),
                    pipe(false, 0.0, run),
                    pipe(false, 90.0, branch),
                ],
            )])
        }
        (FittingType::Reduccion, [a, b]) if a != b => Ok([(*a, *b), (*b, *a)]
            .into_iter()
            .map(|(inlet, outlet)| {
                (
                    format!(" de {inlet} a {outlet}"),
                    vec![
                        ("diametro_nominal", f64::from(inlet)),
                        ("dn_salida", f64::from(outlet)),
                    ],
                    vec![pipe(true, 180.0, inlet), pipe(false, 0.0, outlet)],
                )
            })
            .collect()),
        _ => Err(format!(
            "la receta no dibuja este {} (bocas DN {})",
            kind.key(),
            join_dns(dns)
        )),
    }
}

/// The run of a tee is the DN two of its ports share; the third is the branch.
fn tee_run_and_branch(dns: &[u32]) -> Result<(u32, u32), String> {
    match dns {
        [a, b, c] if a == b => Ok((*a, *c)),
        [a, b, c] if a == c => Ok((*a, *b)),
        [a, b, c] if b == c => Ok((*b, *a)),
        _ => Err(format!(
            "la tee DN {} no tiene dos bocas iguales: el catálogo no dice cuál es el ramal",
            join_dns(dns)
        )),
    }
}

/// The parameters of a row, resolved like an object of a project: a piece at the origin with its
/// pipes, the catalogue assigned to the network for its material.
fn params_of_row(
    loaded: &LoadedRecipe,
    assigned: &AssignedCatalogue,
    subtype: &str,
    material: &str,
    attrs: &[(&str, f64)],
    pipes: &[RowPipe],
) -> Result<ParamSet, String> {
    let mut p = Project::new("biblioteca compartida", "EPSG:32717");
    p.catalogos.push(AssignedCatalogue {
        asignacion: Assignment::Red,
        ..assigned.clone()
    });
    let mut piece = node(&loaded.recipe.family, subtype, "PZ-1", 0.0, 0.0);
    for (key, value) in attrs {
        piece.attrs.insert((*key).into(), Value::Num(*value));
    }
    piece
        .attrs
        .insert("material".into(), Value::Text(material.into()));
    let piece_id = p.add_node(piece).map_err(|e| e.to_string())?;
    for (i, pipe) in pipes.iter().enumerate() {
        let (dx, dy) = (
            PIPE_LENGTH_M * pipe.azimuth_deg.to_radians().cos(),
            PIPE_LENGTH_M * pipe.azimuth_deg.to_radians().sin(),
        );
        let far = p
            .add_node(node(END_FAMILY, END_SUBTYPE, &format!("EX-{i}"), dx, dy))
            .map_err(|e| e.to_string())?;
        let at = |x: f64, y: f64| P3::new(ORIGIN_E + x, ORIGIN_N + y, INVERT_M);
        let (from, to, path) = if pipe.incoming {
            (far, piece_id, vec![at(dx, dy), at(0.0, 0.0)])
        } else {
            (piece_id, far, vec![at(0.0, 0.0), at(dx, dy)])
        };
        let mut link_attrs = BTreeMap::new();
        link_attrs.insert("material".into(), Value::Text(material.into()));
        p.add_link(Link {
            id: ElementId::new(0, 0),
            family: pipe_family(assigned.red).into(),
            ty: PIPE_SUBTYPE.into(),
            code: format!("TB-{i}"),
            from,
            to,
            path,
            d_mm: pipe.dn_mm,
            attrs: link_attrs,
            datos: BTreeMap::new(),
            estado: EstadoObjeto::Pendiente,
            observaciones: Vec::new(),
            cota_solera_inicio: None,
            cota_solera_fin: None,
            modelo: None,
            deleted: false,
            sin_dato: Vec::new(),
            height_reference: Some(crate::model::DeclaredHeightReference::new(
                crate::model::HeightReference::Solera,
                "biblioteca compartida",
            )),
        })
        .map_err(|e| e.to_string())?;
    }
    let piece = p
        .node(piece_id)
        .ok_or_else(|| format!("la pieza {piece_id:?} no quedó en el proyecto"))?
        .clone();
    loaded
        .recipe
        .params_for_node(&p, &piece)
        .map_err(|missing| format!("faltan {}", missing.join(", ")))
}

const ORIGIN_E: f64 = 500_000.0;
const ORIGIN_N: f64 = 9_800_000.0;
const INVERT_M: f64 = 100.0;
const PIPE_LENGTH_M: f64 = 10.0;
/// The far end of each pipe: any family with a point, it is never baked.
const END_FAMILY: &str = Family::MeterBox.key();
const END_SUBTYPE: &str = "medidor";
/// A subtype both pipe families have; the network is what the catalogue looks at.
const PIPE_SUBTYPE: &str = "ramal";

fn pipe_family(network: Network) -> &'static str {
    match network {
        Network::Agua => Family::WaterPipe.key(),
        Network::Saneamiento => Family::SewerPipe.key(),
    }
}

fn node(family: &str, ty: &str, code: &str, x: f64, y: f64) -> Node {
    Node {
        id: ElementId::new(0, 0),
        family: family.into(),
        ty: ty.into(),
        code: code.into(),
        pos: P2::new(ORIGIN_E + x, ORIGIN_N + y),
        z_terrain: INVERT_M + 1.2,
        z_rim: INVERT_M + 1.2,
        z_invert: INVERT_M,
        attrs: BTreeMap::new(),
        datos: BTreeMap::new(),
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        modelo: None,
        elemento: None,
        deleted: false,
        sin_dato: Vec::new(),
    }
}

fn join_dns(dns: &[u32]) -> String {
    dns.iter().map(u32::to_string).collect::<Vec<_>>().join("×")
}

fn trim_number(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        v.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn recipe(name: &str) -> LoadedRecipe {
        LoadedRecipe::load(&repo().join(format!("tools/blender/{name}.receta.json"))).unwrap()
    }

    fn pvc() -> AssignedCatalogue {
        let file = "pvc-plastigama-presion-ec.catalogo.json";
        let text = std::fs::read_to_string(repo().join("demo/catalogos").join(file)).unwrap();
        AssignedCatalogue {
            red: Network::Agua,
            asignacion: Assignment::Red,
            archivo: file.into(),
            catalogo: crate::catalogue::parse_catalogue(&text).unwrap(),
        }
    }

    #[test]
    fn a_catalogue_gives_one_set_per_fitting_row_its_recipe_draws() {
        let catalogue = pvc();
        let elbows = catalogue_sets(&recipe("build_elbow"), &catalogue);
        assert_eq!(elbows.len(), 8, "45° and 90° in four DN");
        assert!(elbows.iter().all(|s| s.params.is_ok()), "{elbows:?}");
        assert!(elbows.iter().any(|s| s.label == "codo DN 110×110 a 90°"));
        let tees = catalogue_sets(&recipe("build_tee"), &catalogue);
        assert_eq!(tees.len(), 4);
        assert!(catalogue_sets(&recipe("build_reducer"), &catalogue).is_empty());
        assert!(catalogue_sets(&recipe("build_manhole"), &catalogue).is_empty());

        let valves = valve_sets(&recipe("build_valve"), &catalogue, "hierro_ductil");
        assert_eq!(valves.len(), 3 * 4, "gate, butterfly and check in four DN");
        assert!(valves.iter().all(|s| s.params.is_ok()), "{valves:?}");
    }

    /// The set a catalogue gives is the set of the same elbow in a project somewhere else, turned
    /// the other way and written otherwise: the shared library serves both.
    #[test]
    fn a_catalogue_set_has_the_key_of_the_same_piece_in_a_project() {
        let elbow = recipe("build_elbow");
        let from_catalogue = elbow_set_of(&elbow, &pvc());
        let p = elbow_project(vec![pvc()]);
        let n = p.node_by_code("CD-9").unwrap();
        let from_project = elbow.recipe.params_for_node(&p, n).unwrap();
        assert_eq!(from_project, from_catalogue);
        assert!(elbow.recipe.is_shared(&from_project));
        assert_eq!(
            elbow.recipe.source_line(&from_project),
            elbow.recipe.source_line(&from_catalogue)
        );
    }

    fn elbow_set_of(elbow: &LoadedRecipe, catalogue: &AssignedCatalogue) -> ParamSet {
        catalogue_sets(elbow, catalogue)
            .into_iter()
            .find(|s| s.label == "codo DN 110×110 a 90°")
            .unwrap()
            .params
            .unwrap()
    }

    fn another_manufacturer() -> AssignedCatalogue {
        let mut other = pvc();
        other.catalogo.manufacturer = "Otro fabricante".into();
        other.archivo = "otro.catalogo.json".into();
        other
    }

    /// F20-13d: an elbow takes the catalogue that names its own code; one that names only its
    /// pipes is theirs, not the elbow's, so the elbow falls back to its network's.
    #[test]
    fn an_elbow_takes_the_catalogue_naming_its_own_code_not_its_pipes() {
        let elbow = recipe("build_elbow");
        let key_in = |own_codes: &[&str]| {
            let mut other = another_manufacturer();
            other.asignacion = Assignment::Tramos {
                codigos: own_codes.iter().map(|c| c.to_string()).collect(),
            };
            let p = elbow_project(vec![pvc(), other]);
            let n = p.node_by_code("CD-9").unwrap();
            elbow.key(&elbow.recipe.params_for_node(&p, n).unwrap())
        };
        let network_key = elbow.key(&elbow_set_of(&elbow, &pvc()));
        let other_key = elbow.key(&elbow_set_of(&elbow, &another_manufacturer()));
        assert_eq!(key_in(&["ZZ-1", "AA-1"]), network_key);
        assert_eq!(key_in(&["CD-9"]), other_key);
    }

    /// F20-13d: the level a catalogue was assigned at and its file name are not in the key: the
    /// same catalogue for a zone in one project and for the network in another is one piece.
    #[test]
    fn the_assignment_level_and_file_of_a_catalogue_leave_the_key_alone() {
        let elbow = recipe("build_elbow");
        let mut zonal = pvc();
        zonal.asignacion = Assignment::Zona {
            zona: "Barrio Alto".into(),
        };
        zonal.archivo = "copia/pvc.json".into();
        assert_eq!(
            elbow.key(&elbow_set_of(&elbow, &zonal)),
            elbow.key(&elbow_set_of(&elbow, &pvc()))
        );
    }

    /// Elbow CD-9 (DN 110, PVC) at 90° between pipes ZZ-1 and AA-1, with these catalogues.
    fn elbow_project(catalogues: Vec<AssignedCatalogue>) -> Project {
        let mut p = Project::new("otro", "EPSG:32717");
        p.catalogos = catalogues;
        let at = |x: f64, y: f64| P2::new(720_000.0 + x, 9_700_000.0 + y);
        let mut piece = node("comun.accesorio", "codo", "CD-9", 0.0, 0.0);
        piece.pos = at(0.0, 0.0);
        piece.z_invert = 2_710.0;
        piece
            .attrs
            .insert("diametro_nominal".into(), Value::Int(110));
        piece
            .attrs
            .insert("material".into(), Value::Text("PVC".into()));
        let piece_id = p.add_node(piece).unwrap();
        for (code, incoming, heading) in [("ZZ-1", false, 270.0_f64), ("AA-1", true, 0.0)] {
            let (dx, dy) = (
                8.0 * f64::cos(heading.to_radians()),
                8.0 * f64::sin(heading.to_radians()),
            );
            let mut end = node(END_FAMILY, END_SUBTYPE, &format!("E-{code}"), 0.0, 0.0);
            end.pos = at(dx, dy);
            let far = p.add_node(end).unwrap();
            let z = |x: f64, y: f64| P3::new(720_000.0 + x, 9_700_000.0 + y, 2_710.0);
            let (from, to, path) = if incoming {
                (far, piece_id, vec![z(dx, dy), z(0.0, 0.0)])
            } else {
                (piece_id, far, vec![z(0.0, 0.0), z(dx, dy)])
            };
            p.add_link(Link {
                id: ElementId::new(0, 0),
                family: "agua.tuberia".into(),
                ty: PIPE_SUBTYPE.into(),
                code: code.into(),
                from,
                to,
                path,
                d_mm: 110,
                attrs: BTreeMap::from([("material".to_string(), Value::Text("Pvc".into()))]),
                datos: BTreeMap::new(),
                estado: EstadoObjeto::Pendiente,
                observaciones: Vec::new(),
                cota_solera_inicio: None,
                cota_solera_fin: None,
                modelo: None,
                deleted: false,
                sin_dato: Vec::new(),
                height_reference: Some(crate::model::DeclaredHeightReference::new(
                    crate::model::HeightReference::Solera,
                    "biblioteca compartida",
                )),
            })
            .unwrap();
        }
        p
    }

    /// The same elbow row of another catalogue is another shared piece: the catalogue is in the
    /// key (consejo de F20-13).
    #[test]
    fn another_catalogue_gives_its_elbow_another_key() {
        let elbow = recipe("build_elbow");
        let key_of = |catalogue: &AssignedCatalogue| elbow.key(&elbow_set_of(&elbow, catalogue));
        let mut other = pvc();
        other.catalogo.manufacturer = "Otro fabricante".into();
        assert_ne!(key_of(&pvc()), key_of(&other));
    }

    #[test]
    fn a_corrupt_manifest_is_unreadable_and_a_missing_one_is_empty() {
        let dir = crate::scratch::scratch_dir("compartida-rota");
        assert_eq!(unreadable_manifest(&dir), None);
        std::fs::write(dir.join("biblioteca.json"), "{\"schema\": \"redes.bibliot").unwrap();
        assert!(unreadable_manifest(&dir).is_some());
    }
}
