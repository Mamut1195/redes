//! The inspector (F18-17): a card floating over the right of the view, as the approved redesign
//! draws it. The selected node or link: its kind and network, its code, its review state with
//! «Aprobar» and «Observar» on the journal, the validation finding about it, its geometry with
//! the unit apart right under those keys, and everything the panel showed before (observations,
//! sheets, breakdown, catalogue, imported data, attributes), then where its numbers come from and
//! its history. With
//! nothing selected, the project. It shows and reviews; it never edits the design (D12).

use super::*;
use redes_core::api::Comando;
use redes_core::api::escena::NetworkLayer;
use redes_core::api::inspector::SheetRow;
use redes_core::api::validar::{Hallazgo, Severidad};
use rune::Shadow;

use crate::view_room::{CARD_INSET, CARD_W};

const CARD_PADDING: f32 = 14.0;
const CARD_RADIUS: f32 = 16.0;
/// How many review changes of the object the history lists, newest first.
const HISTORY_ROWS: usize = 6;
/// The geometry's heading: right under «Aprobar» and «Observar» (F18-17b).
pub(crate) const GEOMETRY_KEY: &str = "inspector-geometria";
/// The card's scrolled body.
pub(crate) const CARD_SCROLL_KEY: &str = "inspector-cuerpo";
/// The height of a row of the geometry.
const VALUE_ROW_H: f32 = 24.0;

/// The card, pinned to the right of the view over the 3D pass.
pub(crate) fn card(s: &State) -> El {
    let lk = look::now();
    let dark = lk.theme == look::Theme::Dark;
    col()
        .key("inspector")
        .pin(None, Some(CARD_INSET), Some(CARD_INSET), Some(CARD_INSET))
        .w(CARD_W)
        .clip_rounded(CARD_RADIUS)
        .radius(CARD_RADIUS)
        .backdrop_blur(24.0)
        .fill(lk.panel.alpha(if dark { 0.84 } else { 0.9 }))
        .border(1.0, lk.panel_edge)
        .box_shadow(Shadow {
            y: 14.0,
            blur: 40.0,
            color: Color::BLACK.alpha(if dark { 0.45 } else { 0.16 }),
            ..Shadow::default()
        })
        // A press on the card's own ground stays on the card: under it the view would select.
        .on_press(|_: &mut State| {})
        // Bounded by the card, so what goes under its fold scrolls into view.
        .child(
            body(s)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .key(CARD_SCROLL_KEY)
                .grow(1.0)
                .min_h(0.0),
        )
}

fn body(s: &State) -> El {
    let column = col().w_full().padding(CARD_PADDING).gap(7.0);
    let sel_node = s.sel.as_deref().and_then(|c| s.project.node_by_code(c));
    let sel_link = s.sel.as_deref().and_then(|c| s.project.link_by_code(c));
    match (sel_node, sel_link) {
        (Some(n), _) => node_rows(s, n, column),
        (None, Some(l)) => link_rows(s, l, column),
        _ => project_rows(s, column),
    }
}

/// The code, with a key a `--tree` capture finds.
fn selected_code(code: &str) -> El {
    text(code.to_string())
        .font(look::sans(26.0, 680.0))
        .color(pal::ink())
        .key("inspector-codigo")
}

fn state_label(estado: EstadoObjeto) -> &'static str {
    match estado {
        EstadoObjeto::Aprobado => "Aprobado",
        EstadoObjeto::Pendiente => "Pendiente",
        EstadoObjeto::Observado => "Observado",
    }
}

fn state_pill(estado: EstadoObjeto) -> El {
    let c = look::now().state(estado);
    row()
        .key("inspector-estado")
        .h(24.0)
        .px(9.0)
        .gap(6.0)
        .items_center()
        .radius(12.0)
        .fill(c.alpha(0.14))
        .border(1.0, c.alpha(0.45))
        .child(el().size(6.0, 6.0).radius(3.0).fill(c))
        .child(
            text(state_label(estado))
                .font(look::sans(11.5, 600.0))
                .color(c),
        )
}

/// The library element a node uses (F25-05, docs/28 §8.4, §15 UX): its reference with layer and
/// version, its licence and the plan's source; «elemento no encontrado» in amber with the
/// reference asked when it is drawn with its fallback piece. Under it, the picker that changes it
/// (F25-06).
fn element_rows(s: &State, n: &api::Node) -> Vec<El> {
    let mut rows = vec![el().h(6.0), section("Elemento")];
    rows.extend(pinned_element_rows(&s.project, n));
    rows.extend(element_picker::rows(s, n));
    rows
}

fn pinned_element_rows(p: &Project, n: &api::Node) -> Vec<El> {
    let Some(asked) = n.elemento.as_ref() else {
        return vec![
            text("sin elemento de la biblioteca")
                .key("elemento-ninguno")
                .font(type_::LABEL)
                .color(pal::muted()),
        ];
    };
    let mut rows = Vec::new();
    let (line, key, color) = match redes_core::api::biblioteca::pinned_element_of(p, n) {
        Some((reference, pinned)) => (
            format!("{reference} · {} · {}", pinned.name, pinned.licence),
            "elemento-referencia",
            pal::ink(),
        ),
        None => (
            format!("elemento no encontrado: {}", asked.asked),
            "elemento-no-encontrado",
            pal::pending(),
        ),
    };
    rows.push(text(line).key(key).font(type_::LABEL).color(color).wrap());
    rows.push(
        text(format!("fuente: {}", asked.source))
            .font(type_::LABEL)
            .color(pal::muted())
            .wrap(),
    );
    rows
}

/// Family · network over the code and its state, the subtype under them.
fn title_block(code: &str, family_key: &str, ty: &str, estado: EstadoObjeto) -> El {
    let lk = look::now();
    let network = NetworkLayer::of(family_key);
    let subtype = family(family_key)
        .and_then(|f| f.ty(ty))
        .map_or_else(|| ty.to_string(), |t| t.label.to_string());
    col()
        .w_full()
        .gap(4.0)
        .child(
            row()
                .gap(7.0)
                .items_center()
                .child(
                    el().size(7.0, 7.0)
                        .radius(3.5)
                        .fill(network_colour(network)),
                )
                .child(
                    text(format!(
                        "{} · {}",
                        family_label(family_key),
                        network.label()
                    ))
                    .key("inspector-familia")
                    .font(look::eyebrow())
                    .color(lk.faint),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .child(selected_code(code))
                .child(el().grow(1.0))
                .child(state_pill(estado)),
        )
        .child(
            text(subtype)
                .key("inspector-subtipo")
                .font(look::sans(12.5, 450.0))
                .color(lk.muted),
        )
}

/// A raised key of the card: green and lit for the primary action.
fn action_key(label: &str, primary: bool, on: bool) -> El {
    let lk = look::now();
    let (fill, ink, edge) = if primary {
        (
            lk.approved,
            Color::BLACK.alpha(0.82),
            Color::WHITE.alpha(0.25),
        )
    } else if on {
        (lk.observed.alpha(0.18), lk.ink, lk.observed.alpha(0.55))
    } else {
        (lk.key_top, lk.ink, lk.key_edge)
    };
    let mut key = row()
        .grow(1.0)
        .h(34.0)
        .center()
        .radius(10.0)
        .fill(fill)
        .border(1.0, edge)
        .cursor(rune::Cursor::Pointer)
        .box_shadow(Shadow {
            y: 2.0,
            blur: 6.0,
            color: Color::BLACK.alpha(0.3),
            ..Shadow::default()
        });
    if primary && on {
        key = key.box_shadow(Shadow {
            blur: 18.0,
            color: lk.approved.alpha(0.45),
            ..Shadow::default()
        });
    }
    key.child(
        text(label.to_string())
            .font(look::sans(13.0, 620.0))
            .color(ink),
    )
}

/// Approve, observe and reopen, on the journal, and nothing else: the review does not edit the
/// design.
fn review_buttons(code: &str, estado: EstadoObjeto) -> El {
    let code_a = code.to_string();
    let code_o = code.to_string();
    let code_r = code.to_string();
    col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    action_key("Aprobar", true, estado == EstadoObjeto::Aprobado)
                        .key("btn-aprobar")
                        .on_press(move |s: &mut State| s.aprobar(&code_a)),
                )
                .child(
                    action_key("Observar", false, estado == EstadoObjeto::Observado)
                        .key("btn-observar")
                        .on_press(move |s: &mut State| s.observar(&code_o)),
                ),
        )
        .child(
            row().w_full().child(el().grow(1.0)).child(
                chip("Reabrir", false)
                    .key("btn-reabrir")
                    .on_press(move |s: &mut State| s.reopen(&code_r)),
            ),
        )
}

/// A section heading: small capitals and a rule to the edge.
fn heading(label: &str) -> El {
    let lk = look::now();
    row()
        .w_full()
        .pt(6.0)
        .gap(8.0)
        .items_center()
        .child(
            text(label.to_uppercase())
                .font(look::eyebrow())
                .color(lk.faint),
        )
        .child(el().grow(1.0).h(1.0).fill(lk.rule))
}

/// A value and its unit apart: `3029.890 m` as `3029.890` and a grey `m`; anything else whole.
fn split_unit(value: &str) -> (String, String) {
    let numeric = value.starts_with(|c: char| c.is_ascii_digit() || c == '-') && value != "-";
    match value.rsplit_once(' ') {
        Some((number, unit)) if numeric && !unit.chars().any(|c| c.is_ascii_digit()) => {
            (number.to_string(), unit.to_string())
        }
        _ => (value.to_string(), String::new()),
    }
}

/// A row of the geometry: label, the value in tabular figures and its unit in grey.
fn value_row(label: &str, value: String) -> El {
    let lk = look::now();
    let (number, unit) = split_unit(&value);
    row()
        .w_full()
        .h(VALUE_ROW_H)
        .items_center()
        .child(
            text(label.to_string())
                .font(look::sans(12.5, 450.0))
                .color(lk.muted),
        )
        .child(el().grow(1.0))
        .child(text(number).font(look::figures(13.0, 560.0)).color(lk.ink))
        .child(
            text(unit)
                .font(look::sans(11.5, 500.0))
                .color(lk.faint)
                .w(26.0)
                .pl(4.0),
        )
}

fn rule() -> El {
    el().w_full().h(1.0).fill(look::now().rule)
}

/// The rows with a rule between each two.
fn ruled(rows: Vec<El>) -> El {
    let mut out = col().w_full();
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            out = out.child(rule());
        }
        out = out.child(r);
    }
    out
}

/// The finding the card speaks of: the one the reviewer went to when it names `code`, else the
/// first failure of the last validation that names it.
fn finding_of<'a>(s: &'a State, code: &str) -> Option<&'a Hallazgo> {
    let report = s.validacion.informe.as_ref()?;
    let names = |h: &&Hallazgo| h.objetos.iter().any(|o| o == code);
    s.validacion
        .chosen
        .and_then(|i| report.hallazgos.get(i))
        .filter(names)
        .or_else(|| {
            report
                .hallazgos
                .iter()
                .filter(|h| matches!(h.severidad, Severidad::Grave | Severidad::Aviso))
                .find(names)
        })
}

/// What a finding measured or allows, with its unit, or `—`.
fn finding_figure(v: Option<f64>, unit: &str) -> String {
    match v {
        Some(x) if unit.is_empty() => format!("{x:.2}"),
        Some(x) => format!("{x:.2} {unit}"),
        None => redes_core::api::SIN_DATO.to_string(),
    }
}

/// The validation finding about the object, on top of the card (F18-17): its message, what was
/// measured against the threshold, the rule and where the threshold comes from (D28).
fn finding_card(h: &Hallazgo) -> El {
    let lk = look::now();
    let c = if h.severidad == Severidad::Grave {
        lk.observed
    } else {
        lk.pending
    };
    let figure = |label: &str, key: &str, value: String, ink: Color| {
        col()
            .grow(1.0)
            .gap(2.0)
            .child(
                text(label.to_string())
                    .font(look::sans(11.0, 500.0))
                    .color(lk.muted),
            )
            .child(
                text(value)
                    .key(key.to_string())
                    .font(look::figures(16.0, 640.0))
                    .color(ink),
            )
    };
    let mut card = col()
        .key("inspector-hallazgo")
        .w_full()
        .padding(11.0)
        .gap(7.0)
        .radius(12.0)
        .fill(c.alpha(0.11))
        .border(1.0, c.alpha(0.4))
        .child(
            text("▲ Hallazgo de validación")
                .font(look::sans(12.5, 640.0))
                .color(c),
        )
        .child(
            text(h.mensaje.clone())
                .key("inspector-hallazgo-mensaje")
                .font(look::sans(12.0, 450.0))
                .color(lk.ink)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(figure(
                    "Medido",
                    "inspector-hallazgo-medido",
                    finding_figure(h.medido, &h.unidad),
                    c,
                ))
                .child(figure(
                    "Umbral",
                    "inspector-hallazgo-umbral",
                    finding_figure(h.umbral, &h.unidad),
                    lk.ink,
                )),
        );
    if let Some(chainage) = h.abscisa.filter(|a| a.is_finite()) {
        card = card.child(
            text(format!("abscisa {chainage:.2} m"))
                .font(look::figures(11.0, 500.0))
                .color(lk.muted),
        );
    }
    card.child(
        text(format!("regla {} · redes validar", h.regla))
            .key("inspector-hallazgo-regla")
            .font(look::mono(10.5, 500.0))
            .color(lk.muted),
    )
    .child(
        text(format!("umbral: {}", h.threshold_source))
            .font(look::sans(10.5, 450.0))
            .color(lk.muted)
            .wrap(),
    )
}

fn node_rows(s: &State, n: &api::Node, mut right: El) -> El {
    let mut geometry = vec![
        value_row("Este (E)", format!("{:.3} m", n.pos.x)),
        value_row("Norte (N)", format!("{:.3} m", n.pos.y)),
    ];
    geometry.extend(latitude_longitude_rows(&s.project, n.pos));
    geometry.push(value_row("Cota terreno", elevation(n.cota_terreno())));
    geometry.extend(survey_density_row(s, n.pos));
    geometry.extend([
        value_row("Cota tapa", elevation(n.cota_tapa())),
        value_row("Cota solera", elevation(n.cota_solera())),
    ]);
    geometry.extend(measure_rows(s, n));
    geometry.push(value_row("Diámetro interior", inner_diameter_text(n)));
    // The prototype's order (F18-17b): the geometry right under «Aprobar» and «Observar», the
    // observations, sheets and the rest after it; at 1280 × 800 the geometry fell under the fold.
    right = right
        .children(finding_of(s, &n.code).map(finding_card))
        .child(title_block(&n.code, &n.family, &n.ty, n.estado))
        .child(review_buttons(&n.code, n.estado))
        .child(heading("Geometría").key(GEOMETRY_KEY))
        .child(ruled(geometry))
        .children(drawing_note_rows(&s.project, n))
        .child(observaciones::panel(s, &n.code, &n.observaciones))
        .children(sheet_link::rows(&n.family, &n.ty))
        .children(sheet_link::topic_rows(&n.family, n.attrs.keys()));
    if let Some(function) = flume_function_text(n) {
        right = right.child(kv("función", function).key("aforador-funcion"));
    }
    right = right
        // The breakdown goes first: the catalogue's source lines are long and would push it out
        // of view.
        .children(element_rows(s, n))
        .children(breakdown_rows(s, &n.code))
        .children(library_rows(s, n.modelo.as_deref()));
    // The only nodes a catalogue row describes: pipe fittings (D22).
    if Family::Fitting.is(&n.family) {
        let assigned = redes_core::api::catalogo::catalogue_of_node(&s.project, n);
        right = right.children(catalogue_rows(&s.project, assigned));
    }
    right = right.children(piece_source_rows(s, n.modelo.as_deref()));
    right = library_model_choice(s, n, right);
    if !n.datos.is_empty() {
        right = imported_data_rows(&n.datos, right);
        if let Some(weight) = weight_row(n) {
            right = right.child(kv("peso", weight).key("inspector-peso"));
        }
    }
    right = attribute_rows(api::inspector::node_attributes(&s.project, n), right);
    object_provenance(s, &n.code, &n.sin_dato, right)
}

/// Latitude and longitude on the project's own datum (F21-10), rows of the geometry like the
/// others, the degree sign apart as a unit (F18-17c); nothing when its CRS cannot be read, never
/// a guess.
fn latitude_longitude_rows(p: &Project, at: redes_core::api::P2) -> Vec<El> {
    let Some((lat, lon, datum)) = redes_core::api::crs::latitude_longitude(&p.crs, at.x, at.y)
    else {
        return Vec::new();
    };
    vec![
        value_row(&format!("Latitud ({datum})"), format!("{lat:.7} °")).key("inspector-latitud"),
        value_row(&format!("Longitud ({datum})"), format!("{lon:.7} °")).key("inspector-longitud"),
    ]
}

/// The height between the node's elevations and the box of its library piece, each label saying
/// where its figure comes from (the core's `node_measures`).
fn measure_rows(s: &State, n: &api::Node) -> Vec<El> {
    let piece = n.modelo.as_deref().and_then(|id| {
        let (_, bib) = s.bib.as_ref()?;
        bib.piezas.iter().find(|x| x.id == id)
    });
    api::inspector::node_measures(n, piece)
        .iter()
        .map(|row| value_row(&row.label, row.value_text()))
        .collect()
}

/// An elevation as the inspector writes it everywhere (D65), or `—`.
fn elevation(z: Option<f64>) -> String {
    z.map(api::inspector::elevation)
        .unwrap_or_else(|| redes_core::api::SIN_DATO.to_string())
}

/// The library models of the node's family: chosen here, without the CLI.
fn library_model_choice(s: &State, n: &api::Node, mut right: El) -> El {
    let Some((_, bib)) = s.bib.clone() else {
        return right;
    };
    let candidatos: Vec<String> = bib
        .piezas
        .iter()
        .filter(|x| x.familia == n.family)
        .map(|x| x.id.clone())
        .collect();
    if candidatos.is_empty() {
        return right;
    }
    right = right.child(heading("Modelos de la biblioteca"));
    for id in candidatos {
        let actual = n.modelo.as_deref() == Some(id.as_str());
        let elegido = id.clone();
        let etiqueta = if actual {
            format!("{id} *")
        } else {
            id.clone()
        };
        right = right.child(
            chip(&etiqueta, actual).on_press(move |s: &mut State| s.aplicar_modelo(&elegido)),
        );
    }
    right
}

fn imported_data_rows(datos: &std::collections::BTreeMap<String, api::Dato>, right: El) -> El {
    right
        .child(heading("Datos importados (no calculados)"))
        .children(sheet_rows(
            &api::inspector::imported_data(datos),
            IMPORTED_DATUM,
        ))
}

/// Prefix of the keys of the imported data rows.
pub(crate) const IMPORTED_DATUM: &str = "dato";

/// Every attribute of the family (F18-03): the declared ones with their unit and source, then
/// the ones the delivery did not bring, as `—`.
fn attribute_rows(rows: Vec<SheetRow>, mut right: El) -> El {
    if rows.is_empty() {
        return right;
    }
    let declared = rows.iter().filter(|r| r.value.is_some()).count();
    let (with_value, without_value) = rows.split_at(declared);
    right = right
        .child(heading(&format!(
            "Atributos ({declared} de {} declarados)",
            rows.len()
        )))
        .children(sheet_rows(with_value, ATTRIBUTE));
    if !without_value.is_empty() {
        right = right
            .child(
                text("sin dato en el origen")
                    .key("attr-sin-dato")
                    .font(type_::LABEL)
                    .color(pal::muted()),
            )
            .children(sheet_rows(without_value, ATTRIBUTE));
    }
    right
}

/// Prefix of the keys of the attribute rows: `attr-<clave>` is the value, `attr-fuente-<clave>`
/// the source line after it.
pub(crate) const ATTRIBUTE: &str = "attr";
/// Prefix of the keys of the link's length rows.
pub(crate) const LENGTH: &str = "longitud";
/// Prefix of the keys of the link's own fields.
pub(crate) const LINK_FIELD: &str = "tramo";

/// Label and value per row; after each run of rows with one source, that source once, so a long
/// source does not push the values out of the panel.
fn sheet_rows(rows: &[SheetRow], prefix: &str) -> Vec<El> {
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        out.push(
            row()
                .w_full()
                .justify_between()
                .gap(8.0)
                .child(text(r.label.clone()).font(type_::LABEL).color(pal::muted()))
                .child(figure(r.value_text()).key(format!("{prefix}-{}", r.key))),
        );
        let next_source = rows.get(i + 1).and_then(|n| n.source.as_deref());
        if let Some(source) = r.source.as_deref().filter(|s| Some(*s) != next_source) {
            out.push(
                text(format!("fuente: {source}"))
                    .key(format!("{prefix}-fuente-{}", r.key))
                    .font(type_::LABEL)
                    .color(pal::muted())
                    .wrap(),
            );
        }
    }
    out
}

/// The code of a link's end node, or `—`.
fn end_code(p: &Project, id: ElementId) -> String {
    p.node(id)
        .map_or_else(|| redes_core::api::SIN_DATO.to_string(), |n| n.code.clone())
}

fn link_rows(s: &State, l: &api::Link, mut right: El) -> El {
    let dn = l.dn().map_or_else(
        || redes_core::api::SIN_DATO.to_string(),
        |d| format!("DN {d}"),
    );
    let cotas = l.cotas_trazado();
    right = right
        .children(finding_of(s, &l.code).map(finding_card))
        .child(title_block(&l.code, &l.family, &l.ty, l.estado))
        .child(review_buttons(&l.code, l.estado))
        .child(heading("Geometría").key(GEOMETRY_KEY))
        .child(ruled(vec![
            value_row("Desde", end_code(&s.project, l.from)),
            value_row("Hasta", end_code(&s.project, l.to)),
            value_row("Diámetro nominal", dn),
            value_row("Cota inicial", elevation(cotas.map(|c| c.0))),
            value_row("Cota final", elevation(cotas.map(|c| c.1))),
        ]))
        .children(sheet_rows(
            &api::inspector::link_lengths(&s.project, l),
            LENGTH,
        ))
        .child(
            text(length_note())
                .key("inspector-longitud-nota")
                .font(type_::LABEL)
                .color(pal::muted())
                .wrap(),
        )
        .children(sheet_rows(&[height_reference_row(l)], LINK_FIELD))
        .children(sheet_rows(
            &api::inspector::link_fields(&s.project, l),
            LINK_FIELD,
        ))
        .child(observaciones::panel(s, &l.code, &l.observaciones))
        .children(sheet_link::rows(&l.family, &l.ty))
        .children(sheet_link::topic_rows(&l.family, l.attrs.keys()));
    if let Some(reason) = l.line_reason() {
        right = right.child(kv("dibujo", reason.to_string()));
    }
    let assigned = redes_core::api::catalogo::catalogue_of_link(&s.project, l);
    right = right
        .children(breakdown_rows(s, &l.code))
        .children(catalogue_rows(&s.project, assigned))
        .children(piece_source_rows(s, l.modelo.as_deref()));
    if !l.datos.is_empty() {
        right = imported_data_rows(&l.datos, right);
    }
    right = attribute_rows(api::inspector::link_attributes(&s.project, l), right);
    object_provenance(s, &l.code, &l.sin_dato, right)
}

/// What the heights of the path are (D27), with its source on a line of its own like the other
/// rows: a long source no longer cuts the value (F18-03c).
fn height_reference_row(l: &api::Link) -> SheetRow {
    SheetRow {
        key: "referencia_z".into(),
        label: "referencia de Z".into(),
        value: l
            .height_reference
            .as_ref()
            .map(|r| r.value.key().to_string()),
        source: l.height_reference.as_ref().map(|r| r.source.clone()),
    }
}

/// The files the project was read from, each under its app, format and date.
fn delivery_rows(p: &Project) -> Vec<El> {
    let lk = look::now();
    p.fuentes
        .iter()
        .enumerate()
        .map(|(i, f)| {
            col()
                .key(format!("procedencia-{i}"))
                .w_full()
                .gap(1.0)
                .child(
                    text(f.archivo.clone())
                        .font(look::mono(11.0, 500.0))
                        .color(lk.ink)
                        .truncate(),
                )
                .child(
                    text(format!("{} · {} · {}", f.app, f.formato, f.importado_en))
                        .font(look::sans(11.0, 450.0))
                        .color(lk.faint),
                )
        })
        .collect()
}

/// What a review change did, as the history says it.
fn history_label(c: &Comando) -> &'static str {
    match c {
        Comando::AprobarObjeto { .. } => "Aprobado",
        Comando::Observar { .. } => "Observado",
        Comando::CerrarObservacion { .. } => "Observación cerrada",
        Comando::ReabrirObjeto { .. } => "Reabierto",
        Comando::AsignarModelo { .. } => "Modelo asignado",
        Comando::AsignarElemento { .. } => "Elemento fijado",
        other => other.op(),
    }
}

/// The object's review changes in the journal, newest first: who and when (D2), or that there
/// are none.
fn history_rows(p: &Project, code: &str) -> Vec<El> {
    let lk = look::now();
    let about = |c: &Comando| match c {
        Comando::AprobarObjeto { codigo, .. }
        | Comando::Observar { codigo, .. }
        | Comando::CerrarObservacion { codigo, .. }
        | Comando::ReabrirObjeto { codigo } => codigo == code,
        Comando::AsignarModelo { codigos, .. } | Comando::AsignarElemento { codigos, .. } => {
            codigos.iter().any(|c| c == code)
        }
        _ => false,
    };
    let entries: Vec<El> = p
        .journal
        .iter()
        .rev()
        .filter(|e| about(&e.command))
        .take(HISTORY_ROWS)
        .map(|e| {
            let who = [e.cuando.as_deref(), e.usuario.as_deref()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            let what = history_label(&e.command);
            text(if who.is_empty() {
                what.to_string()
            } else {
                format!("{what} · {who}")
            })
            .font(look::sans(11.0, 450.0))
            .color(lk.muted)
            .wrap()
        })
        .collect();
    if entries.is_empty() {
        return vec![
            text("Sin cambios de revisión")
                .font(look::sans(11.0, 450.0))
                .color(lk.faint),
        ];
    }
    entries
}

/// Where the object's numbers come from (the deliveries, and what the origin did not bring) and
/// what the review did with it.
fn object_provenance(s: &State, code: &str, missing: &[String], right: El) -> El {
    let lk = look::now();
    let mut right = right
        .child(heading("Procedencia"))
        .children(delivery_rows(&s.project));
    if !missing.is_empty() {
        right = right.child(
            text(format!("Sin dato en el origen: {}", missing.join(", ")))
                .key("procedencia-sin-dato")
                .font(look::sans(11.0, 500.0))
                .color(lk.pending)
                .wrap(),
        );
    }
    right.child(heading("Historial")).child(
        col()
            .key("historial")
            .w_full()
            .gap(3.0)
            .children(history_rows(&s.project, code)),
    )
}

/// With nothing selected: how to move around, and the project with its provenance.
fn project_rows(s: &State, mut right: El) -> El {
    let lk = look::now();
    right = right
        .child(
            text("Proyecto")
                .font(look::eyebrow())
                .color(lk.faint),
        )
        .child(
            text(s.project.name.clone())
                .font(look::sans(18.0, 640.0))
                .color(lk.ink)
                .wrap(),
        )
        .child(
            text("Nada seleccionado. Gire con el botón izquierdo, desplace con el derecho, acerque con la rueda.")
                .font(type_::LABEL)
                .color(pal::muted())
                .wrap(),
        )
        .child(heading("Proyecto"))
        .child(kv("nombre", s.project.name.clone()))
        .child(kv("CRS", crs_label(&s.project).to_string()))
        .child(kv(
            "datum de la red",
            s.project.vertical_datum.label().to_string(),
        ));
    if let Some(t) = &s.project.terrain {
        right = right.child(kv(
            "datum del terreno",
            t.vertical_datum.label().to_string(),
        ));
        for (label, count) in terrain_counts(t) {
            right = right.child(kv(label, count.to_string()));
        }
    }
    right = right
        .child(kv("estado", s.project.estado.key().to_string()))
        .child(kv("objetos", s.project.count().to_string()))
        .child(heading("Procedencia"));
    for r in redes_core::api::inspector::provenance_rows(&s.project) {
        right = right.child(kv(&r.label, r.value_text()));
    }
    right
}

#[cfg(test)]
mod tests;
