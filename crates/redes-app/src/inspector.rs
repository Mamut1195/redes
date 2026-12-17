//! The inspector (F18-17): a card floating over the right of the view, as the approved redesign
//! draws it. The selected node or link: its kind and network, its code, its review state with
//! «Aprobar» and «Observar» on the journal, «Acercar» to its review view, the validation finding
//! about it, its geometry with the unit apart right under those keys, and everything the panel
//! showed before (observations, sheets, breakdown, catalogue, imported data, attributes), then
//! where its numbers come from and its history. With nothing selected, the project. It shows and
//! reviews; it never edits the design (D12).

use super::*;
use redes_core::api::escena::NetworkLayer;
use redes_core::api::inspector::SheetRow;
use redes_core::api::validar::{Hallazgo, Severidad};
use rune::Shadow;

use crate::view_room::{CARD_INSET, CARD_W};

const CARD_PADDING: f32 = 14.0;
const CARD_RADIUS: f32 = 16.0;
/// The geometry's heading: right under «Aprobar» and «Observar» (F18-17b).
pub(crate) const GEOMETRY_KEY: &str = "inspector-geometria";
/// «Acercar», the key a `--script` presses (contract of `--script` and `--tree`).
pub(crate) const ZOOM_KEY: &str = "btn-acercar";
/// The card's scrolled body.
pub(crate) const CARD_SCROLL_KEY: &str = "inspector-cuerpo";
/// The height of a row of the geometry.
const VALUE_ROW_H: f32 = 24.0;
/// Prefix of the keys of the node's measures: `inspector-medida-<row key>` (`node_measures`).
pub(crate) const MEASURE: &str = "inspector-medida";
/// The heading «Atributos (N de M declarados)».
pub(crate) const ATTRIBUTES_SUMMARY: &str = "inspector-atributos";
/// Prefix of the keys of the history's entries: `historial-<revision>`, one per journal entry.
pub(crate) const HISTORY_ENTRY: &str = "historial";
/// The history's line when the object has no review change.
pub(crate) const HISTORY_NONE: &str = "historial-ninguno";
/// Prefix of the keys of the project's provenance rows, in their order.
pub(crate) const PROJECT_PROVENANCE: &str = "proyecto-procedencia";
/// Prefixes of the keys of the baked piece's lines, in their order: its catalogue values
/// (`piece_lines`) and its measures adaptable to the site (`adaptable_lines`).
pub(crate) const PIECE_VALUE: &str = "pieza-valor";
pub(crate) const PIECE_SHAPE: &str = "pieza-forma";
/// The keys of the terrain's counts, in the order of `TerrainCounts::rows`.
const TERRAIN_COUNT_KEYS: [&str; 2] = ["terreno-puntos", "terreno-nodos-malla"];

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
        text(element_source_line(&asked.source))
            .key("elemento-fuente")
            .font(type_::LABEL)
            .color(pal::muted())
            .wrap(),
    );
    rows
}

/// Where the plan took the element from, or «—» when it does not say (revisar, observación 2).
pub(crate) fn element_source_line(source: &str) -> String {
    let source = source.trim();
    if source.is_empty() {
        format!("fuente: {}", api::SIN_DATO)
    } else {
        format!("fuente: {source}")
    }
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
            row()
                .w_full()
                .child(zoom_key())
                .child(el().grow(1.0))
                .child(
                    chip("Reabrir", false)
                        .key("btn-reabrir")
                        .on_press(move |s: &mut State| s.reopen(&code_r)),
                ),
        )
}

/// «Acercar» (VR-02): the review view of the selection, the one Foco and the search give.
fn zoom_key() -> El {
    chip("Acercar", false)
        .key(ZOOM_KEY)
        .on_press(|s: &mut State| s.enfocar())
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
        value_row("Este (E)", format!("{:.3} m", n.pos.x)).key("inspector-este"),
        value_row("Norte (N)", format!("{:.3} m", n.pos.y)).key("inspector-norte"),
    ];
    geometry.extend(latitude_longitude_rows(&s.project, n.pos));
    geometry
        .push(value_row("Cota terreno", elevation(n.cota_terreno())).key("inspector-cota-terreno"));
    geometry.extend(survey_density_row(s, n.pos));
    geometry.extend([
        value_row("Cota tapa", elevation(n.cota_tapa())).key("inspector-cota-tapa"),
        value_row("Cota solera", elevation(n.cota_solera())).key("inspector-cota-solera"),
    ]);
    geometry.extend(measure_rows(s, n));
    geometry.push(
        value_row("Diámetro interior", inner_diameter_text(n)).key("inspector-diametro-interior"),
    );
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
    if let Some(function) = api::inspector::flume_function(n) {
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
    if !n.datos.is_empty() {
        right = imported_data_rows(&n.datos, right);
        if let Some(weight) = api::inspector::node_weight_text(n) {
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
        .map(|row| value_row(&row.label, row.value_text()).key(format!("{MEASURE}-{}", row.key)))
        .collect()
}

/// An elevation as the inspector writes it everywhere (D65), or `—`.
fn elevation(z: Option<f64>) -> String {
    z.map(api::inspector::elevation)
        .unwrap_or_else(|| redes_core::api::SIN_DATO.to_string())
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
        .child(
            heading(&format!(
                "Atributos ({declared} de {} declarados)",
                rows.len()
            ))
            .key(ATTRIBUTES_SUMMARY),
        )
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
            value_row("Desde", end_code(&s.project, l.from)).key("inspector-desde"),
            value_row("Hasta", end_code(&s.project, l.to)).key("inspector-hasta"),
            value_row("Diámetro nominal", dn).key("inspector-dn"),
            value_row("Cota inicial", elevation(cotas.map(|c| c.0))).key("inspector-cota-inicial"),
            value_row("Cota final", elevation(cotas.map(|c| c.1))).key("inspector-cota-final"),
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
        right = right.child(kv("dibujo", reason.to_string()).key("inspector-dibujo"));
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

/// The object's review changes in the journal, newest first: who and when (D2), or that there
/// are none.
fn history_rows(p: &Project, code: &str) -> Vec<El> {
    let lk = look::now();
    let entries: Vec<El> = api::inspector::object_history(p, code, api::inspector::HISTORY_ROWS)
        .into_iter()
        .map(|e| {
            text(api::inspector::history_line(e))
                .key(format!("{HISTORY_ENTRY}-{}", e.revision))
                .font(look::sans(11.0, 450.0))
                .color(lk.muted)
                .wrap()
        })
        .collect();
    if entries.is_empty() {
        return vec![
            text(api::inspector::NO_HISTORY)
                .key(HISTORY_NONE)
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
        .child(kv("nombre", s.project.name.clone()).key("proyecto-nombre"))
        .child(kv("CRS", crs_label(&s.project).to_string()).key("proyecto-crs"))
        .child(
            kv(
                "datum de la red",
                s.project.vertical_datum.label().to_string(),
            )
            .key("proyecto-datum-red"),
        );
    if let Some(t) = &s.project.terrain {
        right = right.child(
            kv("datum del terreno", t.vertical_datum.label().to_string())
                .key("proyecto-datum-terreno"),
        );
        // `rows()` gives the points, then the grid's nodes among them when there is a grid.
        let counts = api::inspector::terrain_counts(t).rows();
        for ((label, count), key) in counts.into_iter().zip(TERRAIN_COUNT_KEYS) {
            right = right.child(kv(label, count.to_string()).key(key));
        }
    }
    right = right
        .child(kv("estado", s.project.estado.key().to_string()).key("proyecto-estado"))
        .child(kv("objetos", s.project.count().to_string()).key("proyecto-objetos"))
        .child(heading("Procedencia"));
    let provenance = redes_core::api::inspector::provenance_rows(&s.project);
    for (i, r) in provenance.iter().enumerate() {
        right = right.child(kv(&r.label, r.value_text()).key(format!("{PROJECT_PROVENANCE}-{i}")));
    }
    right
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod value_keys_tests;
