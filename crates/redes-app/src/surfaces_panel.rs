//! «Superficies» in the Terreno panel (F21-07): every surface of the project, which one is the
//! reference (heights, `validar`, the profile's ground line and the shaded view) and which of the
//! others are shown, translucent in their colour. Choosing the reference changes the project (it
//! is saved with it); showing or hiding a surface is the view's only.

use std::collections::BTreeSet;
use std::sync::Arc;

use redes_core::api::Project;
use redes_core::api::escena::SurfaceOverlay;
use redes_core::api::terreno::{Terrain, surface_colour};
use rune::tok::type_;
use rune::{El, col, row, text};

use crate::surface_gpu::SurfaceDraw;
use crate::{DIM, INK, State, chip};

/// `--superficies-ocultas a,b`: surfaces a capture or the bench starts with hidden.
pub fn hidden_from_args(args: &[String]) -> BTreeSet<String> {
    args.iter()
        .position(|a| a == "--superficies-ocultas")
        .and_then(|i| args.get(i + 1))
        .map(|list| {
            list.split(',')
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The surfaces other than the reference the user shows, each with the colour of its place.
pub fn shown_others<'a>(
    p: &'a Project,
    hidden: &'a BTreeSet<String>,
) -> impl Iterator<Item = (&'a Terrain, [f32; 3])> {
    p.other_surfaces
        .iter()
        .enumerate()
        .filter(|(_, t)| !hidden.contains(&t.name))
        .map(|(k, t)| (t, surface_colour(k)))
}

/// Builds what a shown surface lacks for the view off the UI thread: its pyramid (cached beside
/// the project afterwards) and its shading normals. Small ones are built on the spot.
fn prepare_in_background(
    project: &Arc<Project>,
    names: Vec<String>,
    path: Option<std::path::PathBuf>,
) {
    let mut missing = Vec::new();
    for name in names {
        match project.surface(&name) {
            Some(t) if t.pyramid().is_some() => {}
            Some(t) if t.tris.len() <= crate::TERRAIN_BUILT_IN_PLACE => {
                t.ensure_pyramid();
            }
            Some(_) => missing.push(name),
            None => {}
        }
    }
    if missing.is_empty() {
        return;
    }
    let project = Arc::clone(project);
    std::thread::spawn(move || {
        for name in &missing {
            if let Some(t) = project.surface(name) {
                t.ensure_pyramid();
                t.shading();
            }
        }
        if let Some(path) = path {
            let _ = redes_core::api::store_pyramid_cache(&path, &project);
        }
    });
}

impl State {
    /// What the 3D pass draws besides the reference surface.
    pub(crate) fn surface_draws(&self) -> Vec<SurfaceDraw> {
        shown_others(&self.project, &self.hidden_surfaces)
            .map(|(t, colour)| SurfaceDraw {
                name: t.name.clone(),
                colour,
            })
            .collect()
    }

    /// The painter's cut of each shown surface, made once (again when its pyramid arrives).
    pub(crate) fn painter_surfaces(&mut self) -> Vec<SurfaceOverlay> {
        let shown: Vec<(String, [f32; 3])> = shown_others(&self.project, &self.hidden_surfaces)
            .map(|(t, c)| (t.name.clone(), c))
            .collect();
        let mut overlays = Vec::new();
        for (name, colour) in shown {
            let Some(t) = self.project.surface(&name) else {
                continue;
            };
            let ready = t.pyramid().is_some();
            let cut = match self.surface_displays.get(&name) {
                Some((from_pyramid, cut)) if *from_pyramid || !ready => Arc::clone(cut),
                _ => {
                    let cut = Arc::new(crate::painter_terrain(t));
                    self.surface_displays
                        .insert(name.clone(), (ready, Arc::clone(&cut)));
                    cut
                }
            };
            overlays.push(SurfaceOverlay {
                terrain: cut,
                colour,
            });
        }
        overlays
    }

    /// The shown surfaces get their pyramids; called whenever what is shown may have changed.
    pub(crate) fn prepare_shown_surfaces(&self) {
        let names = self.surface_draws().into_iter().map(|d| d.name).collect();
        prepare_in_background(&self.project, names, self.path.clone());
    }

    pub(crate) fn toggle_surface(&mut self, name: &str) {
        if !self.hidden_surfaces.remove(name) {
            self.hidden_surfaces.insert(name.to_string());
        }
        self.prepare_shown_surfaces();
        self.rebuild();
    }

    /// The user picks the reference surface: the project changes and is saved with it.
    pub(crate) fn choose_reference_surface(&mut self, name: &str) {
        let project = Arc::make_mut(&mut self.project);
        if let Err(e) = project.set_reference_surface(name) {
            self.aviso = Some(e.to_string());
            return;
        }
        project.commit(redes_core::api::Comando::ElegirSuperficieReferencia {
            nombre: name.to_string(),
        });
        self.mark_edited();
        self.hidden_surfaces.remove(name);
        self.surface_displays.clear();
        self.reference_changed();
        self.prepare_shown_surfaces();
        self.aviso = Some(format!(
            "Superficie de referencia: {name}. Las cotas, validar y la rasante del perfil la leen."
        ));
        self.rebuild();
    }
}

fn swatch(colour: [f32; 3]) -> El {
    rune::el().w(12.0).h(12.0).radius(2.0).fill(rune::Color {
        r: colour[0],
        g: colour[1],
        b: colour[2],
        a: 1.0,
    })
}

/// The «Superficies» block, with two surfaces or more.
pub fn section(s: &State) -> Option<El> {
    let p = &s.project;
    if p.surface_count() < 2 {
        return None;
    }
    let mut block = col()
        .gap(3.0)
        .key("superficies")
        .child(text("Superficies").font(type_::LABEL).color(DIM));
    if p.reference_unchosen() {
        block = block.child(
            text("Ninguna es la de referencia: ninguna cota se lee del terreno.")
                .font(type_::MONO_CAPTION)
                .color(DIM)
                .key("superficies-sin-referencia"),
        );
    }
    for (k, t) in p.terrain.iter().chain(p.other_surfaces.iter()).enumerate() {
        let reference = k == 0 && p.terrain.is_some();
        let name = t.name.clone();
        let line = if reference {
            row()
                .gap(4.0)
                .items_center()
                .child(swatch(redes_core::api::terreno::SINGLE_COLOUR))
                .child(text(name.clone()).font(type_::LABEL).color(INK))
                .child(
                    text("referencia · sombreada")
                        .font(type_::MONO_CAPTION)
                        .color(DIM),
                )
        } else {
            let place = k - usize::from(p.terrain.is_some());
            let shown = !s.hidden_surfaces.contains(&name);
            let (toggle, choose) = (name.clone(), name.clone());
            row()
                .gap(4.0)
                .items_center()
                .child(swatch(surface_colour(place)))
                .child(text(name.clone()).font(type_::LABEL).color(INK))
                .child(
                    chip(if shown { "Visible" } else { "Oculta" }, shown)
                        .key(format!("superficie-ver-{name}"))
                        .on_press(move |s: &mut State| s.toggle_surface(&toggle)),
                )
                .child(
                    chip("Referencia", false)
                        .key(format!("superficie-referencia-{name}"))
                        .on_press(move |s: &mut State| s.choose_reference_surface(&choose)),
                )
        };
        block = block.child(line);
    }
    Some(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hidden_surfaces_come_from_the_command_line() {
        let args: Vec<String> = ["--snap", "x.png", "--superficies-ocultas", "a, b,"]
            .map(String::from)
            .to_vec();
        let hidden = hidden_from_args(&args);
        assert_eq!(hidden.into_iter().collect::<Vec<_>>(), ["a", "b"]);
        assert!(hidden_from_args(&[]).is_empty());
    }

    #[test]
    fn hidden_surfaces_are_not_drawn_and_keep_their_colour_slot() {
        let mut p = redes_core::api::demos::cadena().unwrap();
        redes_core::api::demos::add_proposed_surface(&mut p).unwrap();
        let mut third = p.other_surfaces[0].clone();
        third.name = "ampliacion".into();
        p.other_surfaces.push(third);
        let none = BTreeSet::new();
        let all: Vec<_> = shown_others(&p, &none)
            .map(|(t, c)| (t.name.clone(), c))
            .collect();
        assert_eq!(all.len(), 2);
        let hidden: BTreeSet<String> = ["proyectada".to_string()].into();
        let shown: Vec<_> = shown_others(&p, &hidden)
            .map(|(t, c)| (t.name.clone(), c))
            .collect();
        assert_eq!(shown, [("ampliacion".to_string(), surface_colour(1))]);
    }
}
