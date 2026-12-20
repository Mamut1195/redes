//! The amber mark of a pipe that comes into a valve from the side (VR-06, D150, D154): the view
//! tints it (the core's scene and painter); the window keeps the marks of the project and its
//! layers, worked out when they change and not per frame, and names each one in its tree over
//! the canvas, with the key `marca-quiebre-<pipe>`, where the pipe meets its valve.

use redes_core::api;
use rune::{El, el};

use crate::State;

/// The key of a mark is this followed by the code of its pipe.
pub const KEY_PREFIX: &str = "marca-quiebre-";

/// The marks and what they were worked out for.
#[derive(Default)]
pub(crate) struct Memo {
    built_for: Option<crate::ClaveMalla>,
    marks: api::escena::SidePipeMarks,
}

impl Memo {
    /// Whether the marks are those of `key`: the same project, revision and layers.
    pub(crate) fn is_for(&self, key: crate::ClaveMalla) -> bool {
        self.built_for == Some(key)
    }

    pub(crate) fn set(&mut self, key: crate::ClaveMalla, marks: api::escena::SidePipeMarks) {
        self.built_for = Some(key);
        self.marks = marks;
    }
}

/// One element per mark, on the canvas where the pipe meets its valve: nothing is drawn (the
/// amber is the pipe's own colour), the tree names it.
pub fn marks(s: &State) -> Vec<El> {
    let p = &s.project;
    s.side_pipe_marks
        .marks
        .ends()
        .iter()
        .filter_map(|end| {
            let link = p.link(end.link)?;
            let at = if end.at_its_end {
                link.path.last()
            } else {
                link.path.first()
            }?;
            let [x, y] = crate::validacion::on_screen(p, &s.cam, *at)?;
            Some(
                el().key(format!("{KEY_PREFIX}{}", link.code))
                    .absolute(x - 1.0, y - 1.0)
                    .size(2.0, 2.0),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use redes_core::api;
    use redes_core::api::escena::pase3d::{GPU_BUDGET, Scene};
    use redes_core::api::escena::{CachePiezas, Layers, SidePipeMarks};

    use crate::look::{Look, Theme};

    /// Obs. 5 of r1 (UX: «el ámbar es el de aviso de la app»): the amber the core tints the pipes
    /// from the side with is the app's warning colour, `pending` of its dark theme, in linear
    /// light; the scene of the unbaked chain paints exactly its marked stretches so.
    #[test]
    fn the_amber_of_the_mark_is_the_warning_colour_of_the_app() {
        let pending = Look::new(Theme::Dark).pending;
        let warning = [pending.r, pending.g, pending.b];
        let p = api::demos::cadena().unwrap();
        let layers = Layers {
            terreno: false,
            ..Layers::default()
        };
        let scene = Scene::build(&p, layers, &[], &mut CachePiezas::default(), GPU_BUDGET);
        let tinted = scene
            .near_runs
            .iter()
            .filter(|run| {
                run.colour
                    .color
                    .iter()
                    .zip(warning)
                    .all(|(a, b)| (a - b).abs() <= 1e-3)
            })
            .count();
        let marks = SidePipeMarks::of(&p, |_| true).ends().len();
        assert!(marks > 0, "the chain has pipes from the side");
        assert_eq!(
            tinted, marks,
            "the marked stretches, in the app's warning colour"
        );
    }
}
