//! The table of the profile's manholes and pipes (F18-18c), dropped from the strip's header: the
//! panel of F13-02 had it beside the drawing and the strip has no room for it. The same figures
//! `redes perfil` prints, as the files bring them; a missing one is `—`.

use redes_core::api::SIN_DATO;
use redes_core::api::perfil::{Perfil, PozoPerfil, TramoPerfil};
use rune::{El, ScrollSpec, col, row, text};
use rune_kit::{Kit, Placement, Popover};

use crate::State;
use crate::look::{self, Look};

pub(crate) const KEY: &str = "perfil-tabla";
pub(crate) const PANEL_KEY: &str = "perfil-tabla-panel";
pub(crate) const BODY_KEY: &str = "perfil-tabla-cuerpo";
/// rune-kit's popover is at most 320 wide: the six columns fit inside it and its 8 of padding.
const TABLE_W: f32 = 300.0;
const PANEL_PADDING: f32 = 8.0;
const TABLE_MAX_H: f32 = 360.0;
const CELL_W: f32 = 49.0;
const CODE_W: f32 = 52.0;

pub(crate) fn manhole_row_key(code: &str) -> String {
    format!("perfil-tabla-pozo-{code}")
}

pub(crate) fn link_row_key(code: &str) -> String {
    format!("perfil-tabla-tramo-{code}")
}

fn level(v: Option<f64>) -> String {
    v.map_or(SIN_DATO.to_string(), |v| format!("{v:.2}"))
}

fn cell(value: String, w: f32, lk: &Look) -> El {
    row()
        .w(w)
        .justify_end()
        .child(text(value).font(look::figures(11.0, 500.0)).color(lk.ink))
}

fn code_cell(code: &str, lk: &Look) -> El {
    row().w(CODE_W).child(
        text(code.to_string())
            .font(look::mono(11.0, 500.0))
            .color(lk.ink),
    )
}

fn header_row(labels: &[&str], lk: &Look) -> El {
    let mut out = row().w_full().pt(6.0);
    for (i, label) in labels.iter().enumerate() {
        let face = text(label.to_string())
            .font(look::eyebrow())
            .color(lk.faint);
        out = out.child(if i == 0 {
            row().w(CODE_W).child(face)
        } else {
            row().w(CELL_W).justify_end().child(face)
        });
    }
    out
}

fn manhole_row(pz: &PozoPerfil, lk: &Look) -> El {
    row()
        .key(manhole_row_key(&pz.codigo))
        .w_full()
        .h(20.0)
        .items_center()
        .child(code_cell(&pz.codigo, lk))
        .child(cell(format!("{:.1}", pz.abscisa), CELL_W, lk))
        .child(cell(level(pz.terreno), CELL_W, lk))
        .child(cell(level(pz.tapa), CELL_W, lk))
        .child(cell(level(pz.solera), CELL_W, lk))
        .child(cell(level(pz.profundidad), CELL_W, lk))
}

fn link_row(t: &TramoPerfil, lk: &Look) -> El {
    let dn = t.dn_mm.map_or(SIN_DATO.to_string(), |d| format!("DN {d}"));
    row()
        .key(link_row_key(&t.codigo))
        .w_full()
        .h(20.0)
        .items_center()
        .child(code_cell(&t.codigo, lk))
        .child(cell(dn, CELL_W, lk))
        .child(cell(format!("{:.1}", t.longitud), CELL_W, lk))
        .child(cell(level(t.pendiente.map(|s| s * 100.0)), CELL_W, lk))
        .child(cell(level(t.solera_ini), CELL_W, lk))
        .child(cell(level(t.solera_fin), CELL_W, lk))
}

/// The manholes and the pipes of `pf`, in the order of the run.
pub(crate) fn table(pf: &Perfil) -> El {
    let lk = look::now();
    col()
        .key(BODY_KEY)
        .w(TABLE_W)
        .gap(1.0)
        .child(header_row(
            &["Pozo", "Abscisa", "Terreno", "Tapa", "Solera", "Prof."],
            &lk,
        ))
        .children(pf.pozos.iter().map(|pz| manhole_row(pz, &lk)))
        .child(header_row(
            &["Tramo", "DN", "L", "S %", "Sol. ini", "Sol. fin"],
            &lk,
        ))
        .children(pf.tramos.iter().map(|t| link_row(t, &lk)))
        .child(
            text("abscisas, cotas, profundidades y longitudes en m, como las traen los archivos; `redes perfil` da lo mismo")
                .font(look::sans(10.5, 450.0))
                .color(lk.faint)
                .pt(6.0)
                .wrap(),
        )
}

/// «Tabla ▴» in the strip's header: the table drops up over the view, one drop at a time with
/// the ribbon's.
pub(crate) fn drop_up(s: &State, kit: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let pf = s.profile.profile()?;
    let down = s.ribbon.dropped == Some(KEY);
    let trigger = crate::button("Tabla ▴")
        .key(KEY)
        .on_press(|s: &mut State| s.toggle_drop(KEY));
    let mut panel = Popover::new(PANEL_KEY)
        .trigger(trigger)
        .title("Pozos y tramos del perfil".to_string())
        .open(down)
        .placement(Placement::TopEnd)
        .padding(PANEL_PADDING)
        .on_close(|s: &mut State| s.ribbon.dropped = None);
    if down {
        let rows = table(pf)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .grow(1.0)
            .min_h(0.0);
        panel = panel.child(col().max_h(TABLE_MAX_H).child(rows));
    }
    Some(panel.build(kit, layer))
}
