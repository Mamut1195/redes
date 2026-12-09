//! Inspector: historial de observaciones de un objeto, añadir y cerrar (F13-03).
//!
//! La lógica (estado derivado, aprobar bloqueado con abiertas) está en el núcleo; aquí solo se
//! dibuja y se manda el `Comando` por la sesión, como la CLI (F15-14c): cada acción queda en el
//! journal y en el historial de deshacer, y marca el documento como sucio.

use redes_core::api::{Comando, Observacion};
use rune::tok::type_;
use rune::{El, TextEdit, col, row, text, text_input};

use crate::look::pal;
use crate::{State, chip, section};

/// Texto con que se observa si el campo está vacío (el chip «Observar» del inspector).
pub const TEXTO_POR_DEFECTO: &str = "Observado en revisión";

impl State {
    /// Applies a review command; a refusal is told in the status bar and changes nothing.
    fn review(&mut self, comando: Comando) {
        match self.apply(comando) {
            Ok(_) => {
                self.aviso = None;
                self.rebuild();
            }
            Err(e) => self.aviso = Some(crate::project_actions::error_text(&e)),
        }
    }

    /// Añade una observación con el texto del campo (o el texto por defecto) y vacía el campo.
    pub(crate) fn observar(&mut self, code: &str) {
        let texto = self.obs_texto.text.trim().to_string();
        let texto = if texto.is_empty() {
            TEXTO_POR_DEFECTO.to_string()
        } else {
            texto
        };
        self.review(Comando::Observar {
            codigo: code.to_string(),
            texto,
            ubicacion: None,
        });
        self.obs_texto = TextEdit::new("");
    }

    /// Cierra una observación; el texto del campo, si lo hay, es el cierre.
    pub(crate) fn cerrar_observacion(&mut self, code: &str, id: u32) {
        let cierre = self.obs_texto.text.trim().to_string();
        self.review(Comando::CerrarObservacion {
            codigo: code.to_string(),
            id,
            texto: (!cierre.is_empty()).then_some(cierre),
        });
        self.obs_texto = TextEdit::new("");
    }

    /// Aprueba; con observaciones abiertas el dominio lo impide y se avisa.
    pub(crate) fn aprobar(&mut self, code: &str) {
        self.review(Comando::AprobarObjeto {
            codigo: code.to_string(),
            cerrar_todas: None,
        });
    }
}

/// Bloque del inspector: historial, campo de texto y botones.
pub fn panel(s: &State, code: &str, obs: &[Observacion]) -> El {
    let mut c = col().w_full().gap(4.0).child(section("Observaciones"));
    if obs.is_empty() {
        c = c.child(
            text("Sin observaciones")
                .font(type_::LABEL)
                .color(pal::muted()),
        );
    }
    for o in obs.iter().rev() {
        let cab = format!(
            "#{} · {} · rev. {}{}",
            o.id,
            o.estado.key(),
            o.revision,
            o.fecha_utc
                .as_deref()
                .map(|f| format!(" · {}", &f[..f.len().min(10)]))
                .unwrap_or_default()
        );
        let mut fila =
            row()
                .w_full()
                .justify_between()
                .gap(4.0)
                .child(text(cab).font(type_::LABEL).color(if o.abierta() {
                    pal::pending()
                } else {
                    pal::muted()
                }));
        if o.abierta() {
            let (cc, id) = (code.to_string(), o.id);
            fila = fila.child(
                chip("Cerrar", false)
                    .key(format!("btn-cerrar-obs-{id}"))
                    .on_press(move |s: &mut State| s.cerrar_observacion(&cc, id)),
            );
        }
        let mut item = col()
            .w_full()
            .gap(2.0)
            .padding(4.0)
            .radius(4.0)
            .border(1.0, pal::edge())
            .child(fila)
            .child(
                text(o.texto.clone())
                    .font(type_::LABEL)
                    .color(if o.abierta() {
                        pal::ink()
                    } else {
                        pal::muted()
                    })
                    .wrap(),
            );
        if let Some(cierre) = &o.cierre {
            item = item.child(
                text(format!("Cierre: {cierre}"))
                    .font(type_::LABEL)
                    .color(pal::approved())
                    .wrap(),
            );
        }
        c = c.child(item);
    }
    let ca = code.to_string();
    c.child(
        text_input(&s.obs_texto, type_::LABEL)
            .key("obs-texto")
            .label("Texto de la observación o del cierre")
            .w_full()
            .padding(4.0)
            .radius(4.0)
            .fill(pal::panel())
            .border(1.0, pal::edge())
            .placeholder("Texto de la observación o del cierre", pal::muted())
            .on_edit(|s: &mut State| &mut s.obs_texto),
    )
    .child(
        chip("Añadir observación", false)
            .key("btn-anadir-obs")
            .on_press(move |s: &mut State| s.observar(&ca)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use redes_core::api::EstadoObjeto;
    use rune::{Env, Runtime};

    fn pulsa(rt: &mut Runtime<State>, clave: &str) {
        crate::ribbon::testing::open_tab_holding(rt, clave);
        // F18-17b: the observations go under the geometry, below the card's fold.
        let wanted = clave.to_string();
        rt.update(move |_, tx| {
            tx.instant();
            tx.scroll_into_view(wanted);
        });
        // Pausa entre pulsaciones: varias seguidas cuentan como multiclic y la cuarta se pierde.
        rt.frame(1.0);
        rt.frame(1.0 / 60.0);
        let (x, y) = rt
            .find(clave)
            .unwrap_or_else(|| panic!("{clave} debe estar montado"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    /// El inspector añade observaciones con el texto del campo, no deja aprobar con abiertas y
    /// las cierra desde su historial.
    #[test]
    fn el_inspector_anade_y_cierra_observaciones() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            crate::view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        rt.state.obs_texto = TextEdit::new("Tapa desplazada");
        pulsa(&mut rt, "btn-anadir-obs");
        rt.state.obs_texto = TextEdit::new("Falta escalera");
        pulsa(&mut rt, "btn-anadir-obs");
        let obs = rt.state.project.observaciones_de("PZ-001").unwrap();
        assert_eq!(obs.len(), 2, "se añaden, no se sobrescriben");
        assert_eq!(obs[0].texto, "Tapa desplazada");
        assert!(rt.state.obs_texto.text.is_empty(), "el campo se vacía");

        // Aprobar con abiertas: el dominio lo impide y se avisa.
        pulsa(&mut rt, "btn-aprobar");
        let n = rt.state.project.node_by_code("PZ-001").unwrap();
        assert_eq!(n.estado, EstadoObjeto::Observado);
        assert!(rt.state.aviso.as_deref().unwrap_or("").contains("abierta"));

        rt.state.obs_texto = TextEdit::new("Corregido");
        pulsa(&mut rt, "btn-cerrar-obs-1");
        pulsa(&mut rt, "btn-cerrar-obs-2");
        let n = rt.state.project.node_by_code("PZ-001").unwrap();
        assert_eq!(n.estado, EstadoObjeto::Pendiente);
        assert_eq!(n.observaciones[0].cierre.as_deref(), Some("Corregido"));
        pulsa(&mut rt, "btn-aprobar");
        let n = rt.state.project.node_by_code("PZ-001").unwrap();
        assert_eq!(n.estado, EstadoObjeto::Aprobado);
        assert!(rt.state.dirty);
    }

    fn serialized(rt: &Runtime<State>) -> String {
        serde_json::to_string(&*rt.state.project).unwrap()
    }

    /// Undo and Redo walk back and forth through observe, close and approve, leaving the project
    /// exactly as it was at each step (F14-08).
    #[test]
    fn undo_and_redo_buttons_restore_each_review_step() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            crate::view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        let mut states = vec![serialized(&rt)];
        for button in ["btn-anadir-obs", "btn-cerrar-obs-1", "btn-aprobar"] {
            pulsa(&mut rt, button);
            states.push(serialized(&rt));
        }
        assert_ne!(states[2], states[3], "approve changed the project");

        for expected in states[..3].iter().rev() {
            pulsa(&mut rt, "btn-deshacer");
            assert_eq!(&serialized(&rt), expected);
        }
        pulsa(&mut rt, "btn-deshacer");
        assert_eq!(rt.state.aviso.as_deref(), Some("Nada que deshacer"));

        for expected in &states[1..] {
            pulsa(&mut rt, "btn-rehacer");
            assert_eq!(&serialized(&rt), expected);
        }
        pulsa(&mut rt, "btn-rehacer");
        assert_eq!(rt.state.aviso.as_deref(), Some("Nada que rehacer"));
        let n = rt.state.project.node_by_code("PZ-001").unwrap();
        assert_eq!(n.estado, EstadoObjeto::Aprobado);
    }
}
