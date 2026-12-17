//! The rescue file in the window (C5, D148): closing with changes not saved leaves them beside the
//! `.redes` (`<name>.redes.rescate`), and opening offers them back before the review goes on.
//!
//! Rune cannot cancel a close nor show anything once it starts, but it runs code on it: the
//! window waits for its saves and, with a file and changes left, writes the rescue through the
//! facade. On opening, a rescue written from the revision the `.redes` has on disk is offered
//! (Recuperar or Descartar); one from another revision is not loaded (Descartar or Conservar); a
//! damaged one is said in the bar and left where it is. Until the reviewer chooses, the review
//! waits: no rescue is ever overwritten or removed without that choice.

use std::path::Path;

use redes_core::api;
use rune::{El, col, row, text};

use super::{State, chip, look, saving};

/// A rescue found on opening that the reviewer has not decided on yet.
pub(crate) enum RescueOffer {
    /// Written from the revision the `.redes` has on disk: nobody saved since.
    Current(Box<api::Rescate>),
    /// Written from another revision: someone saved the `.redes` after it.
    Old { revision_base: u64, on_disk: u64 },
}

/// What the bar says to an action tried while a rescue waits for its choice.
pub(crate) const CHOOSE_FIRST: &str =
    "Elija primero qué hacer con el rescate (Recuperar o Descartar) para seguir revisando";

/// What opening the `.redes` at `path`, read at revision `opened_at`, finds beside it: an offer,
/// or the bar's notice of a rescue that does not read.
pub(crate) fn on_opening(path: &Path, opened_at: u64) -> (Option<RescueOffer>, Option<String>) {
    match api::leer_rescate(path) {
        Ok(None) => (None, None),
        Ok(Some(rescue)) if is_current(&rescue, opened_at) => {
            (Some(RescueOffer::Current(Box::new(rescue))), None)
        }
        Ok(Some(rescue)) => (
            Some(RescueOffer::Old {
                revision_base: rescue.revision_base,
                on_disk: opened_at,
            }),
            None,
        ),
        Err(e) => (None, Some(unreadable_notice(path, &e))),
    }
}

/// «Newer» is the revision, never the file's time (D148): the rescue started from what is on disk.
fn is_current(rescue: &api::Rescate, on_disk: u64) -> bool {
    rescue.revision_base == on_disk
}

fn unreadable_notice(path: &Path, e: &api::RedesError) -> String {
    format!(
        "El rescate {} no se puede leer ({e}): se abrió el .redes tal como está en disco y el \
         rescate sigue ahí; ábralo a mano si lo necesita, el próximo cierre con cambios lo reemplaza",
        api::ruta_de_rescate(path).display()
    )
}

impl State {
    /// A rescue waits for the reviewer's choice: the review actions do nothing meanwhile.
    pub(crate) fn rescue_pending(&self) -> bool {
        self.rescue_offer.is_some()
    }

    /// Closing or quitting (both may come; the second writes the same rescue again): waits for
    /// the saves asked for and, with a file and changes left (also after a failed or panicked
    /// save), writes the rescue from the window's base revision. Never writes the `.redes`. A
    /// rescue that cannot be written is said in a bar nobody will see: Rune cannot hold the close
    /// (D148); nothing is left half written.
    pub(crate) fn close_window(&mut self) {
        self.finish_saving();
        let Some(path) = self.path.clone() else {
            return;
        };
        if !self.dirty {
            return;
        }
        if let Err(e) = api::escribir_rescate(&self.project, &path, self.saver.base()) {
            self.aviso = Some(format!("No se pudo escribir el rescate: {e}"));
        }
    }

    /// Recuperar: the window holds the rescue's project with its changes not saved, and saves
    /// from the rescue's base revision, so a `.redes` changed meanwhile is refused (D147). The
    /// rescue stays on disk until a save leaves the window clean. Nothing is written here.
    pub(crate) fn recover_rescue(&mut self) {
        let (Some(RescueOffer::Current(_)), Some(path)) = (&self.rescue_offer, self.path.clone())
        else {
            return;
        };
        let Some(RescueOffer::Current(rescue)) = self.rescue_offer.take() else {
            return;
        };
        let changes = rescue.changes();
        let mut window = State::open_window(rescue.project, Some(path), None);
        window.saver = saving::Saver::opened_at(rescue.revision_base).waking_like(&self.saver);
        // The view stays as the reviewer had it: camera, selection, layers, modes and ribbon.
        std::mem::swap(&mut window.cam, &mut self.cam);
        std::mem::swap(&mut window.sel, &mut self.sel);
        std::mem::swap(&mut window.layers, &mut self.layers);
        std::mem::swap(&mut window.opts, &mut self.opts);
        std::mem::swap(&mut window.ribbon, &mut self.ribbon);
        std::mem::swap(&mut window.viewport, &mut self.viewport);
        std::mem::swap(&mut window.canvas_rect, &mut self.canvas_rect);
        std::mem::swap(&mut window.fitted, &mut self.fitted);
        // And the halo, with the file it is kept in: the preference is read once, at launch.
        std::mem::swap(&mut window.halo, &mut self.halo);
        std::mem::swap(&mut window.preferences, &mut self.preferences);
        window.rebuild();
        window.mark_edited();
        window.remove_rescue_once_saved = true;
        window.aviso = Some(format!(
            "Recuperados {} del rescate: siguen sin guardar; guarde para pasarlos al .redes",
            changes_said(changes)
        ));
        *self = window;
    }

    /// Descartar: the rescue is removed and the window keeps the `.redes` as it is on disk.
    pub(crate) fn discard_rescue(&mut self) {
        let Some(path) = self.path.clone() else {
            return;
        };
        if self.rescue_offer.take().is_none() {
            return;
        }
        let file = api::ruta_de_rescate(&path);
        self.aviso = Some(match api::borrar_rescate(&path) {
            Ok(()) => format!("Rescate descartado: se borró {}", file.display()),
            Err(e) => format!("No se pudo borrar el rescate {}: {e}", file.display()),
        });
    }

    /// Conservar (an old rescue): it stays on disk, unread; the next close with changes
    /// replaces it.
    pub(crate) fn keep_rescue(&mut self) {
        let Some(path) = self.path.clone() else {
            return;
        };
        if self.rescue_offer.take().is_none() {
            return;
        }
        self.aviso = Some(format!(
            "Rescate conservado en {}: el próximo cierre con cambios sin guardar lo reemplaza",
            api::ruta_de_rescate(&path).display()
        ));
    }

    /// After Recuperar, the save that leaves the window clean removes the rescue (D148).
    pub(crate) fn remove_rescue_after_clean_save(&mut self, path: &Path) -> Option<String> {
        if !std::mem::take(&mut self.remove_rescue_once_saved) {
            return None;
        }
        api::borrar_rescate(path).err().map(|e| {
            format!(
                "; no se pudo borrar el rescate {}: {e}",
                api::ruta_de_rescate(path).display()
            )
        })
    }
}

/// «1 cambio», «3 cambios».
fn changes_said(n: u64) -> String {
    if n == 1 {
        "1 cambio".into()
    } else {
        format!("{n} cambios")
    }
}

/// The choice a rescue waits for, over an inert window: what it carries and what each button does.
pub(crate) fn dialog(s: &State, kit: &rune_kit::Kit, layer: &mut Vec<El>) {
    let (Some(offer), Some(path)) = (&s.rescue_offer, s.path.as_deref()) else {
        return;
    };
    let file = api::ruta_de_rescate(path);
    let (title, said, buttons) = match offer {
        RescueOffer::Current(rescue) => (
            "Hay una revisión sin guardar",
            format!(
                "Al cerrar quedaron {} sin guardar en {}: de la revisión {} a la {}. \
                 Recuperar los pone en la ventana, todavía sin guardar; el rescate se borra cuando \
                 guarde. Descartar borra el rescate y abre el .redes tal como está en disco.",
                changes_said(rescue.changes()),
                file.display(),
                rescue.revision_base,
                rescue.project.revision
            ),
            row()
                .gap(8.0)
                .child(
                    chip("Recuperar", true)
                        .key("btn-rescate-recuperar")
                        .on_press(|s: &mut State| s.recover_rescue()),
                )
                .child(
                    chip("Descartar", false)
                        .key("btn-rescate-descartar")
                        .on_press(|s: &mut State| s.discard_rescue()),
                ),
        ),
        RescueOffer::Old {
            revision_base,
            on_disk,
        } => (
            "Rescate de otra revisión",
            format!(
                "Junto al .redes hay un rescate ({}) que partió de la revisión {revision_base}, \
                 pero el .redes ya está en la {on_disk}: se guardó después, así que no se recupera. \
                 Conservar lo deja en disco, sin abrirlo; el próximo cierre con cambios sin guardar \
                 lo reemplaza. Descartar lo borra.",
                file.display()
            ),
            row()
                .gap(8.0)
                .child(
                    chip("Conservar", true)
                        .key("btn-rescate-conservar")
                        .on_press(|s: &mut State| s.keep_rescue()),
                )
                .child(
                    chip("Descartar", false)
                        .key("btn-rescate-descartar")
                        .on_press(|s: &mut State| s.discard_rescue()),
                ),
        ),
    };
    let lk = look::now();
    rune_kit::Dialog::new("rescate", title)
        .open(true)
        .fit()
        .width(520.0)
        .click_outside(false)
        // No choice is no choice: Escape and the cross leave the rescue waiting and say why.
        .on_close(|s: &mut State| s.aviso = Some(CHOOSE_FIRST.into()))
        .child(
            col()
                .key("rescate-texto")
                .w_full()
                .padding(16.0)
                .gap(12.0)
                .child(
                    text(said)
                        .font(look::sans(13.0, 450.0))
                        .color(lk.ink)
                        .wrap(),
                )
                .child(buttons),
        )
        .build(kit, layer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;

    fn observe(st: &mut State, code: &str) {
        st.apply(api::Comando::Observar {
            codigo: code.to_string(),
            texto: "Tapa rota".into(),
            ubicacion: None,
        })
        .unwrap();
    }

    fn remarks(p: &api::Project, code: &str) -> usize {
        p.node_by_code(code).unwrap().observaciones.len()
    }

    /// `p` saved at `dir/p.redes` and opened in a window from there, as the app opens it.
    fn window_over(dir: &Path, p: api::Project) -> (State, PathBuf) {
        let path = dir.join("p.redes");
        api::guardar(&p, &path).unwrap();
        let opened = api::abrir(&path).unwrap();
        (State::open(opened, Some(path.clone()), None), path)
    }

    fn demo_window(name: &str) -> (State, PathBuf, PathBuf) {
        let dir = crate::scratch::scratch_dir(name);
        let (s, path) = window_over(&dir, api::demos::project().unwrap());
        (s, path, dir)
    }

    fn rescue_of(path: &Path) -> Option<api::Rescate> {
        api::leer_rescate(path).unwrap()
    }

    /// CA-01: closing with a remark not saved leaves `p.redes.rescate` with its schema, the base
    /// revision and the remark; the `.redes` is the same byte for byte.
    #[test]
    fn ca01_closing_with_changes_leaves_the_rescue_beside_the_redes() {
        let (mut s, path, dir) = demo_window("rescate_cierre");
        let base = s.project.revision;
        let code = s.project.nodes[0].code.clone();
        observe(&mut s, &code);
        let redes = std::fs::read(&path).unwrap();
        s.close_window();
        let file = dir.join("p.redes.rescate");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"schema\": \"redes.rescate/1\""), "{text}");
        let rescue = rescue_of(&path).unwrap();
        assert_eq!(rescue.revision_base, base);
        assert_eq!(rescue.project.revision, s.project.revision);
        assert_eq!(remarks(&rescue.project, &code), 1);
        assert!(std::fs::read(&path).unwrap() == redes, "the .redes changed");
        // Closing and quitting may both come: the same rescue again.
        s.close_window();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-02: no changes, or no file (the demonstration): no rescue.
    #[test]
    fn ca02_closing_clean_or_without_a_file_writes_no_rescue() {
        let (mut s, path, dir) = demo_window("rescate_limpio");
        s.close_window();
        assert!(rescue_of(&path).is_none());
        let mut demo = State::open(api::demos::project().unwrap(), None, None);
        let code = demo.project.nodes[0].code.clone();
        observe(&mut demo, &code);
        demo.close_window();
        assert!(demo.dirty);
        let rescues: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".rescate"))
            .collect();
        assert!(rescues.is_empty(), "{rescues:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-03: a save in flight on closing that ends well and leaves the window clean writes no
    /// rescue; one that fails, or with changes made after it was asked for, does.
    #[test]
    fn ca03_a_save_in_flight_decides_the_rescue() {
        let (mut s, path, dir) = demo_window("rescate_en_vuelo");
        let base = s.project.revision;
        let (writer, gate) = crate::saving::tests::gated_writer();
        s.saver = saving::Saver::with_writer(writer).based_on(base);
        let code = s.project.nodes[0].code.clone();
        observe(&mut s, &code);
        s.save();
        gate.started
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        gate.release.send(()).unwrap();
        s.close_window();
        assert!(!s.dirty);
        assert!(rescue_of(&path).is_none(), "a clean window left a rescue");

        let other = s.project.nodes[1].code.clone();
        observe(&mut s, &other);
        s.save();
        observe(&mut s, &code);
        gate.release.send(()).unwrap();
        s.close_window();
        let rescue = rescue_of(&path).expect("changes after the save");
        assert_eq!(rescue.project.revision, s.project.revision);
        assert_eq!(remarks(&rescue.project, &code), 2);
        api::borrar_rescate(&path).unwrap();

        s.saver = saving::Saver::with_writer(Arc::new(|_, _, _| {
            Err(api::redes_err!(IoLocked, "disco ocupado"))
        }));
        s.save();
        s.close_window();
        assert!(rescue_of(&path).is_some(), "a failed save left no rescue");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-13: with a writer that panics, closing does not panic and writes the rescue.
    #[test]
    fn ca13_closing_over_a_panicking_save_writes_the_rescue() {
        let (mut s, path, dir) = demo_window("rescate_panico");
        s.saver = saving::Saver::with_writer(crate::saving::tests::panicking_writer());
        let code = s.project.nodes[0].code.clone();
        observe(&mut s, &code);
        s.save();
        s.close_window();
        assert!(
            s.aviso.as_deref().unwrap_or("").contains("E_INTERNO"),
            "{:?}",
            s.aviso
        );
        let rescue = rescue_of(&path).expect("the panic left no rescue");
        assert_eq!(remarks(&rescue.project, &code), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-08 (app): an orthophoto imported and not saved is cited by the rescue and lies beside
    /// the `.redes`, where the rescue opens it.
    #[test]
    fn ca08_an_orthophoto_left_in_memory_goes_with_the_rescue() {
        let dir = crate::scratch::scratch_dir("rescate_orto");
        let (mut s, path) = window_over(&dir, api::Project::new("orto", "EPSG:32717"));
        let png = dir.join("foto.png");
        api::ortofoto::RgbaImage::from_pixel(4, 4, api::ortofoto::Rgba([10, 20, 30, 255]))
            .save(&png)
            .unwrap();
        std::fs::write(dir.join("foto.pgw"), "1\n0\n0\n-1\n500000.5\n9800000.5\n").unwrap();
        s.apply_reading(
            api::Comando::ImportarOrtofoto {
                archivo: api::ImportedFile::at(png.to_string_lossy()),
                world: None,
                crs: api::importar::SourceCrs {
                    crs: Some("EPSG:32717".into()),
                    ..Default::default()
                },
                nota: None,
            },
            &api::FuentesDisco,
        )
        .unwrap();
        s.close_window();
        let rescue = rescue_of(&path).unwrap();
        let photo = rescue
            .project
            .ortofoto
            .as_ref()
            .expect("the rescue cites it");
        assert!(
            photo.store.is_some() && photo.problem.is_none(),
            "{:?}",
            photo.problem
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A rescue written from the window: closing with a remark on node `i`.
    fn closed_with_a_remark(name: &str) -> (PathBuf, PathBuf, String) {
        let (mut s, path, dir) = demo_window(name);
        let code = s.project.nodes[0].code.clone();
        observe(&mut s, &code);
        s.close_window();
        (path, dir, code)
    }

    fn reopened(path: &Path) -> State {
        State::open(api::abrir(path).unwrap(), Some(path.to_path_buf()), None)
    }

    fn runtime(st: State) -> rune::Runtime<State> {
        let mut rt = rune::Runtime::new(
            st,
            crate::view,
            (1280.0, 800.0),
            rune::Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.on_key = crate::app_spec().on_key;
        rt.frame(0.0);
        rt.frame(1.0);
        rt
    }

    /// Every text the window shows.
    fn shown_text(rt: &rune::Runtime<State>) -> String {
        let texts: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
        texts.join(" · ")
    }

    fn press(rt: &mut rune::Runtime<State>, key: &str) -> bool {
        rt.frame(1.0);
        let Some((x, y)) = rt.find(key) else {
            return false;
        };
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        true
    }

    /// CA-04: opening a `.redes` with a current rescue shows the choice with the changes and both
    /// revisions, and observing, approving, saving, undoing and redoing do nothing until then.
    #[test]
    fn ca04_a_current_rescue_is_offered_and_the_review_waits() {
        let (path, dir, code) = closed_with_a_remark("rescate_oferta");
        let s = reopened(&path);
        let base = s.project.revision;
        let Some(RescueOffer::Current(rescue)) = &s.rescue_offer else {
            panic!("no offer");
        };
        assert_eq!(rescue.revision_base, base);
        let shown = (rescue.changes(), rescue.project.revision);
        let mut st = s;
        st.sel = Some(code.clone());
        st.rebuild();
        let mut rt = runtime(st);
        let on_screen = shown_text(&rt);
        let revisions = format!("de la revisión {base} a la {}", shown.1);
        assert!(on_screen.contains(&revisions), "{on_screen}");
        assert_eq!(shown.0, 1, "one remark");
        assert!(
            on_screen.contains("quedaron 1 cambio sin guardar"),
            "{on_screen}"
        );
        assert!(rt.find("btn-rescate-recuperar").is_some());
        assert!(rt.find("btn-rescate-descartar").is_some());
        let revision = rt.state.project.revision;
        for key in [
            "btn-anadir-obs",
            "btn-aprobar",
            "btn-guardar",
            "btn-deshacer",
        ] {
            press(&mut rt, key);
        }
        let ctrl = rune::Mods {
            ctrl: true,
            cmd: true,
            ..rune::Mods::default()
        };
        for letter in ['s', 'z', 'y'] {
            rt.key(rune::KeyEvent {
                key: rune::Key::Command(letter),
                mods: ctrl,
            });
            rt.frame(1.0 / 60.0);
        }
        rt.state.save();
        rt.state.deshacer();
        rt.state.rehacer();
        assert_eq!(rt.state.project.revision, revision);
        assert!(!rt.state.saver.is_saving() && !rt.state.dirty);
        assert_eq!(rt.state.aviso.as_deref(), Some(CHOOSE_FIRST));
        assert!(rt.state.rescue_pending());
        rt.state.aviso = None;
        assert!(press(&mut rt, "close"), "the cross is there");
        assert!(rt.state.rescue_pending(), "the cross is no choice");
        assert_eq!(rt.state.aviso.as_deref(), Some(CHOOSE_FIRST));
        assert!(rt.find("btn-rescate-recuperar").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-05: Recuperar shows the remark with changes not saved and the rescue still on disk; a
    /// good save then writes the remark into the `.redes` and removes the rescue. A save that
    /// fails first leaves it.
    #[test]
    fn ca05_recover_then_a_good_save_removes_the_rescue() {
        let (path, dir, code) = closed_with_a_remark("rescate_recuperar");
        let mut rt = runtime(reopened(&path));
        assert!(press(&mut rt, "btn-rescate-recuperar"));
        assert!(!rt.state.rescue_pending());
        assert!(
            rt.find("btn-rescate-recuperar").is_none(),
            "the choice closed"
        );
        assert_eq!(remarks(&rt.state.project, &code), 1);
        assert!(rt.state.dirty);
        assert_eq!(crate::unsaved_label(&rt.state), "cambios sin guardar");
        assert!(rescue_of(&path).is_some(), "the rescue stays until a save");

        let good = std::mem::replace(
            &mut rt.state.saver,
            saving::Saver::with_writer(Arc::new(|_, _, _| {
                Err(api::redes_err!(IoLocked, "disco ocupado"))
            })),
        );
        rt.state.save();
        rt.state.finish_saving();
        assert!(
            rescue_of(&path).is_some(),
            "a failed save removed the rescue"
        );
        rt.state.saver = good;
        rt.state.save();
        rt.state.finish_saving();
        assert!(!rt.state.dirty, "{:?}", rt.state.aviso);
        assert_eq!(remarks(&api::abrir(&path).unwrap(), &code), 1);
        assert!(rescue_of(&path).is_none(), "the clean save left the rescue");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-05 with D147: after Recuperar, a `.redes` saved meanwhile by another process refuses the
    /// save and the rescue stays.
    #[test]
    fn ca05_recover_saves_from_the_rescues_base() {
        let (path, dir, _) = closed_with_a_remark("rescate_base");
        let mut s = reopened(&path);
        s.recover_rescue();
        let mut theirs = api::abrir(&path).unwrap();
        let opened = theirs.revision;
        let code = theirs.nodes[2].code.clone();
        api::aplicar(
            &mut theirs,
            api::Comando::Observar {
                codigo: code,
                texto: "otra".into(),
                ubicacion: None,
            },
        )
        .unwrap();
        api::guardar_si_no_cambio(&api::DiskStorage, &theirs, &path, opened).unwrap();
        s.save();
        s.finish_saving();
        assert!(s.dirty);
        assert!(
            s.aviso
                .as_deref()
                .unwrap_or("")
                .contains("E_PROJ_CAMBIO_EN_DISCO"),
            "{:?}",
            s.aviso
        );
        assert!(rescue_of(&path).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Vista de cerca (B1, one owner of the preference): Recuperar keeps the halo as the reviewer
    /// had it and the file it is kept in; the preference is read once, at launch.
    #[test]
    fn recover_keeps_the_halo_and_its_file() {
        let (path, dir, _) = closed_with_a_remark("rescate_halo");
        let mut s = reopened(&path);
        let kept_in = dir.join("preferencias.json");
        s.halo = false;
        s.preferences = Some(kept_in.clone());
        s.recover_rescue();
        assert!(!s.halo, "the halo stays off");
        assert_eq!(s.preferences, Some(kept_in));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-06: Descartar removes the rescue and the window shows the `.redes` without the remark.
    #[test]
    fn ca06_discard_removes_the_rescue() {
        let (path, dir, code) = closed_with_a_remark("rescate_descartar");
        let mut rt = runtime(reopened(&path));
        assert!(press(&mut rt, "btn-rescate-descartar"));
        assert!(!rt.state.rescue_pending());
        assert!(rescue_of(&path).is_none());
        assert_eq!(remarks(&rt.state.project, &code), 0);
        assert!(!rt.state.dirty);
        assert!(
            rt.state
                .aviso
                .as_deref()
                .unwrap_or("")
                .contains("descartado")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The `.redes` saved by another process after the rescue was written.
    fn saved_after(path: &Path) {
        let mut p = api::abrir(path).unwrap();
        let opened = p.revision;
        p.revision += 1;
        api::guardar_si_no_cambio(&api::DiskStorage, &p, path, opened).unwrap();
    }

    /// CA-07: a rescue from another revision is not loaded; the choice says where it is, why and
    /// that the next close replaces it; Conservar keeps it, Descartar removes it.
    #[test]
    fn ca07_an_old_rescue_is_kept_or_discarded_never_loaded() {
        let (path, dir, code) = closed_with_a_remark("rescate_viejo");
        saved_after(&path);
        let mut rt = runtime(reopened(&path));
        assert!(matches!(
            rt.state.rescue_offer,
            Some(RescueOffer::Old { .. })
        ));
        assert_eq!(
            remarks(&rt.state.project, &code),
            0,
            "the old rescue was loaded"
        );
        let on_screen = shown_text(&rt);
        for said in ["p.redes.rescate", "no se recupera", "lo reemplaza"] {
            assert!(on_screen.contains(said), "{said}: {on_screen}");
        }
        assert!(rt.find("btn-rescate-recuperar").is_none());
        assert!(press(&mut rt, "btn-rescate-conservar"));
        assert!(!rt.state.rescue_pending());
        assert!(rescue_of(&path).is_some(), "Conservar removed it");
        assert!(
            rt.state
                .aviso
                .as_deref()
                .unwrap_or("")
                .contains("lo reemplaza")
        );

        let mut rt = runtime(reopened(&path));
        assert!(press(&mut rt, "btn-rescate-descartar"));
        assert!(rescue_of(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-09: a cut or foreign rescue opens the `.redes`, the bar says it does not read and where
    /// it is, and it stays on disk, unchanged.
    #[test]
    fn ca09_a_damaged_rescue_is_said_and_left() {
        let (path, dir, code) = closed_with_a_remark("rescate_danado");
        let file = dir.join("p.redes.rescate");
        let good = std::fs::read_to_string(&file).unwrap();
        for damaged in [
            good[..good.len() / 2].to_string(),
            good.replace("redes.rescate/1", "redes.rescate/9"),
        ] {
            std::fs::write(&file, &damaged).unwrap();
            let s = reopened(&path);
            assert!(!s.rescue_pending());
            assert_eq!(remarks(&s.project, &code), 0);
            let notice = s.aviso.clone().unwrap_or_default();
            assert!(notice.contains("no se puede leer"), "{notice}");
            assert!(notice.contains("p.redes.rescate"), "{notice}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), damaged);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
