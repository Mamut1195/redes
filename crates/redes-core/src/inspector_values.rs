//! What the inspector shows of an object or of the terrain beyond the rows of its sheet
//! (`object_sheet`): the flume's declared function, the review history of the object, what the
//! terrain counts and the survey's density at a spot. The app's inspector and the CLI read them
//! here, so both say the same (Paridad CLI–app).

use crate::base::Comando;
use crate::families::Value;
use crate::family_key::Family;
use crate::model::{JournalEntry, Node, Project, SIN_DATO};
use crate::terrain::Terrain;

/// How many review changes of the object the inspector lists, newest first.
pub const HISTORY_ROWS: usize = 6;
/// What the inspector says of an object the review has not touched.
pub const NO_HISTORY: &str = "Sin cambios de revisión";

/// Whether a flume measures or mixes, as the design declares it, or `—` (council of 01/12 on
/// F20-08, Q3): never inferred from where the unit sits. `None` for any other family.
pub fn flume_function(n: &Node) -> Option<String> {
    Family::FlowGauge
        .is(&n.family)
        .then(|| match n.get("funcion") {
            Some(Value::Text(f)) if !f.trim().is_empty() => f.clone(),
            _ => SIN_DATO.to_string(),
        })
}

/// What a review change did, as the history says it.
pub fn history_label(c: &Comando) -> &'static str {
    match c {
        Comando::AprobarObjeto { .. } => "Aprobado",
        Comando::Observar { .. } => "Observado",
        Comando::CerrarObservacion { .. } => "Observación cerrada",
        Comando::ReabrirObjeto { .. } => "Reabierto",
        Comando::AsignarElemento { .. } => "Elemento fijado",
        other => other.op(),
    }
}

/// Whether `c` is a review change of an object whose code `matches`.
fn is_about(c: &Comando, matches: impl Fn(&str) -> bool) -> bool {
    match c {
        Comando::AprobarObjeto { codigo, .. }
        | Comando::Observar { codigo, .. }
        | Comando::CerrarObservacion { codigo, .. }
        | Comando::ReabrirObjeto { codigo } => matches(codigo),
        Comando::AsignarElemento { codigos, .. } => codigos.iter().any(|c| matches(c)),
        _ => false,
    }
}

/// The review changes of the object `code` in the journal, newest first, at most `limit`. It
/// reads the journal only: an object since deleted from the project keeps its history.
pub fn object_history<'a>(p: &'a Project, code: &str, limit: usize) -> Vec<&'a JournalEntry> {
    p.journal
        .iter()
        .rev()
        .filter(|e| is_about(&e.command, |c| c == code))
        .take(limit)
        .collect()
}

/// The whole history of a code as a reader typed it, found like every code of the CLI, without
/// regard to case (D11), with the code it settled on. A live object's own code is compared as the
/// inspector compares it, so both list the same; a code no longer in the project is compared
/// against the journal without regard to case.
pub fn typed_code_history<'a>(p: &'a Project, typed: &str) -> (String, Vec<&'a JournalEntry>) {
    let live = p
        .node_by_code(typed)
        .map(|n| n.code.as_str())
        .or_else(|| p.link_by_code(typed).map(|l| l.code.as_str()));
    match live {
        Some(code) => (code.to_string(), object_history(p, code, usize::MAX)),
        None => {
            let entries = p
                .journal
                .iter()
                .rev()
                .filter(|e| is_about(&e.command, |c| c.eq_ignore_ascii_case(typed)))
                .collect();
            (typed.to_string(), entries)
        }
    }
}

/// A history entry as the inspector writes it: what, and when and who if the journal says (D2).
pub fn history_line(e: &JournalEntry) -> String {
    let who = [e.cuando.as_deref(), e.usuario.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let what = history_label(&e.command);
    if who.is_empty() {
        what.to_string()
    } else {
        format!("{what} · {who}")
    }
}

/// What the project inspector counts of the terrain: every point that entered the TIN, surveyed
/// or taken from an elevation grid, and how many of them came from the grid. Counting only the
/// surveyed points said «0» for a TIN built from a grid alone (F17-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerrainCounts {
    pub points: usize,
    /// The elevation grid's nodes among them; `None` without a grid.
    pub grid_nodes: Option<usize>,
}

impl TerrainCounts {
    /// The inspector's rows: label and count.
    pub fn rows(self) -> Vec<(&'static str, usize)> {
        let mut rows = vec![("puntos de terreno", self.points)];
        rows.extend(self.grid_nodes.map(|n| ("de ellos, nodos de malla", n)));
        rows
    }
}

pub fn terrain_counts(t: &Terrain) -> TerrainCounts {
    let Some(survey) = &t.survey else {
        return TerrainCounts {
            points: t.points.len(),
            grid_nodes: None,
        };
    };
    match &survey.grid {
        Some(grid) => TerrainCounts {
            points: survey.points.len() + grid.nodes_used,
            grid_nodes: Some(grid.nodes_used),
        },
        None => TerrainCounts {
            points: survey.points.len(),
            grid_nodes: None,
        },
    }
}

/// What the inspector writes of the survey's density at a spot: `N pts/ha`, or `—` off the
/// surface.
pub fn survey_density_text(points_per_ha: Option<f64>) -> String {
    points_per_ha.map_or_else(|| SIN_DATO.to_string(), |d| format!("{d:.0} pts/ha"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::families::{AttrType, family};

    fn chain() -> Project {
        crate::demo_cadena::cadena().unwrap()
    }

    #[test]
    fn the_inspector_counts_the_grid_nodes_of_the_terrain() {
        let p = chain();
        let terrain = p.terrain.as_ref().expect("the chain lies on its crop");
        let grid = terrain.survey.as_ref().and_then(|s| s.grid.as_ref());
        let nodes = grid.expect("the crop is a grid").nodes_used;
        assert!(nodes > 0);
        let counts = terrain_counts(terrain).rows();
        assert_eq!(counts[0].0, "puntos de terreno");
        assert!(
            counts[0].1 >= nodes,
            "{counts:?} with {nodes} grid nodes in the TIN"
        );
        assert!(counts.contains(&("de ellos, nodos de malla", nodes)));
    }

    #[test]
    fn a_flume_shows_the_function_the_design_declares_or_a_dash() {
        let mut p = chain();
        let flume = p.node_by_code_mut("AF-001").unwrap();
        flume.attrs.remove("funcion");
        assert_eq!(flume_function(flume).as_deref(), Some(SIN_DATO));
        flume
            .attrs
            .insert("funcion".into(), Value::Text("mezcla".into()));
        assert_eq!(flume_function(flume).as_deref(), Some("mezcla"));
        let tank = p.node_by_code("TQ-002").unwrap();
        assert_eq!(flume_function(tank), None);

        let declared = family("comun.aforador").unwrap().attr("funcion").unwrap();
        assert!(!declared.required);
        assert!(matches!(
            declared.ty,
            AttrType::Enum(options) if options == ["aforo", "mezcla"]
        ));
    }

    fn entry(revision: u64, command: Comando, cuando: Option<&str>) -> JournalEntry {
        JournalEntry {
            revision,
            command,
            usuario: cuando.map(|_| "ana".to_string()),
            cuando: cuando.map(str::to_string),
        }
    }

    /// Paridad CLI–app (ticket 02): every review change of the object, newest first and with the
    /// inspector's labels; another object's changes and the rest of the journal do not count.
    #[test]
    fn the_history_of_an_object_is_its_review_changes_newest_first() {
        let mut p = chain();
        let code = "VL-111";
        p.journal = vec![
            entry(
                1,
                Comando::Observar {
                    codigo: code.into(),
                    texto: "x".into(),
                    ubicacion: None,
                },
                Some("2026-12-01T10:00:00Z"),
            ),
            entry(
                2,
                Comando::CerrarObservacion {
                    codigo: code.into(),
                    id: 1,
                    texto: None,
                },
                None,
            ),
            entry(
                3,
                Comando::AprobarObjeto {
                    codigo: "TB-112".into(),
                    cerrar_todas: None,
                },
                None,
            ),
            entry(4, Comando::AprobarProyecto, None),
            entry(
                5,
                Comando::AsignarElemento {
                    elemento: "oficial/valvulas/valvula-bridada@1.0".into(),
                    codigos: vec!["VL-110".into(), code.into()],
                    familia: None,
                    subtipo: None,
                    huella: None,
                },
                None,
            ),
            entry(
                6,
                Comando::AprobarObjeto {
                    codigo: code.into(),
                    cerrar_todas: None,
                },
                None,
            ),
            entry(
                7,
                Comando::ReabrirObjeto {
                    codigo: code.into(),
                },
                Some("2026-12-02T08:30:00Z"),
            ),
        ];
        let history = object_history(&p, code, HISTORY_ROWS);
        let revisions: Vec<u64> = history.iter().map(|e| e.revision).collect();
        assert_eq!(revisions, [7, 6, 5, 2, 1]);
        let lines: Vec<String> = history.iter().map(|e| history_line(e)).collect();
        assert_eq!(
            lines,
            [
                "Reabierto · 2026-12-02T08:30:00Z · ana",
                "Aprobado",
                "Elemento fijado",
                "Observación cerrada",
                "Observado · 2026-12-01T10:00:00Z · ana",
            ]
        );
        assert_eq!(object_history(&p, code, 2).len(), 2, "the inspector's cap");
        assert_eq!(history_label(&Comando::AprobarProyecto), "aprobar_proyecto");
    }

    /// Paridad CLI–app (ticket 02): the history reads the journal, so an object deleted from the
    /// project still has the changes the journal cites.
    #[test]
    fn a_deleted_object_keeps_its_history() {
        let mut p = chain();
        p.node_by_code_mut("VL-111").unwrap().deleted = true;
        p.journal = vec![entry(
            9,
            Comando::AprobarObjeto {
                codigo: "VL-111".into(),
                cerrar_todas: None,
            },
            None,
        )];
        let history = object_history(&p, "VL-111", HISTORY_ROWS);
        assert_eq!(history.len(), 1);
        assert_eq!(history_line(history[0]), "Aprobado");
        assert!(object_history(&p, "TB-112", HISTORY_ROWS).is_empty());
    }

    /// Paridad CLI–app (ticket 11, D11): a typed code is found without regard to case. A live
    /// object lists what the inspector lists under its own code, not the changes of a former object
    /// whose code differed only in case; a code no longer in the project finds its entries in any
    /// case.
    #[test]
    fn a_typed_code_is_found_without_regard_to_case() {
        let mut p = chain();
        let approve = |codigo: &str| Comando::AprobarObjeto {
            codigo: codigo.into(),
            cerrar_todas: None,
        };
        p.journal = vec![
            entry(1, approve("vl-111"), None),
            entry(2, approve("VL-111"), None),
            entry(3, approve("PZ-999"), None),
            entry(4, approve("TB-112"), None),
        ];
        let revisions = |entries: Vec<&JournalEntry>| -> Vec<u64> {
            entries.iter().map(|e| e.revision).collect()
        };

        let (code, live) = typed_code_history(&p, "vL-111");
        assert_eq!(code, "VL-111", "the live object's own code");
        assert_eq!(revisions(live), [2]);
        assert_eq!(
            revisions(object_history(&p, "VL-111", HISTORY_ROWS)),
            [2],
            "the inspector's list"
        );

        let (code, gone) = typed_code_history(&p, "pz-999");
        assert_eq!(code, "pz-999", "no live object: the code as typed");
        assert_eq!(revisions(gone), [3]);
        let (_, none) = typed_code_history(&p, "ＰＺ-999");
        assert!(none.is_empty(), "only ASCII letters fold, like the codes");
    }

    #[test]
    fn the_density_reads_points_per_hectare_or_a_dash() {
        assert_eq!(survey_density_text(Some(121.4)), "121 pts/ha");
        assert_eq!(survey_density_text(None), SIN_DATO);
    }
}
