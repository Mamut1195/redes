//! The inspector: the right-hand panel with the selected node, link or, with nothing selected,
//! the project. It shows and reviews; it never edits the design (D12).

use super::*;
use redes_core::api::inspector::SheetRow;

pub(crate) const INSPECTOR_W: f32 = 292.0;

pub(crate) fn panel(s: &State) -> El {
    let right = col()
        .w(INSPECTOR_W)
        .h_full()
        .padding(12.0)
        .gap(6.0)
        .fill(pal::panel())
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(text("Inspector").font(type_::TITLE).color(pal::ink()));
    let sel_node = s.sel.as_deref().and_then(|c| s.project.node_by_code(c));
    let sel_link = s.sel.as_deref().and_then(|c| s.project.link_by_code(c));
    match (sel_node, sel_link) {
        (Some(n), _) => node_rows(s, n, right),
        (None, Some(l)) => link_rows(s, l, right),
        _ => project_rows(s, right),
    }
}

/// The inspector's title: the selected object's code, with a key a `--tree` capture finds.
fn selected_code(code: &str) -> El {
    text(code.to_string())
        .font(type_::TITLE)
        .color(pal::approved())
        .key("inspector-codigo")
}

fn node_rows(s: &State, n: &api::Node, mut right: El) -> El {
    right = right
        .child(selected_code(&n.code))
        .child(kv("familia", family_label(&n.family).to_string()))
        .child(kv("subtipo", n.ty.clone()))
        .child(kv("estado", n.estado.key().to_string()))
        .children(sheet_link::rows(&n.family, &n.ty))
        .children(sheet_link::topic_rows(&n.family, n.attrs.keys()));
    if let Some(function) = flume_function_text(n) {
        right = right.child(kv("función", function).key("aforador-funcion"));
    }
    right = right
        .child(review_buttons(&n.code, n.estado))
        .child(observaciones::panel(s, &n.code, &n.observaciones))
        .child(el().h(6.0))
        .child(section("Geometría"))
        .child(kv("E", format!("{:.3}", n.pos.x)))
        .child(kv("N", format!("{:.3}", n.pos.y)))
        .children(latitude_longitude_rows(&s.project, n.pos))
        .child(kv("cota terreno", elevation(n.cota_terreno())))
        .children(survey_density_row(s, n.pos))
        .child(kv("cota tapa", elevation(n.cota_tapa())))
        .child(kv("cota solera", elevation(n.cota_solera())))
        .child(kv("altura", metros(n.altura_dato(), 2)))
        .child(kv("diámetro", inner_diameter_text(n)))
        .children(drawing_note_rows(&s.project, n))
        // The breakdown goes first: the catalogue's source lines are long and would push it out
        // of view.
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
    attribute_rows(api::inspector::node_attributes(&s.project, n), right)
}

/// An elevation as the inspector writes it everywhere (D65), or `—`.
fn elevation(z: Option<f64>) -> String {
    z.map(api::inspector::elevation)
        .unwrap_or_else(|| redes_core::api::SIN_DATO.to_string())
}

/// Approve, observe and reopen, and nothing else: the review does not edit the design.
fn review_buttons(code: &str, estado: EstadoObjeto) -> El {
    let code_a = code.to_string();
    let code_o = code.to_string();
    let code_r = code.to_string();
    row()
        .gap(4.0)
        .child(
            chip("Aprobar", estado == EstadoObjeto::Aprobado)
                .key("btn-aprobar")
                .on_press(move |s: &mut State| s.aprobar(&code_a)),
        )
        .child(
            chip("Observar", estado == EstadoObjeto::Observado)
                .key("btn-observar")
                .on_press(move |s: &mut State| s.observar(&code_o)),
        )
        .child(
            chip("Reabrir", false)
                .key("btn-reabrir")
                .on_press(move |s: &mut State| s.reopen(&code_r)),
        )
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
    right = right
        .child(el().h(6.0))
        .child(section("Modelos de la biblioteca"));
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

fn imported_data_rows(datos: &std::collections::BTreeMap<String, api::Dato>, mut right: El) -> El {
    right = right
        .child(el().h(6.0))
        .child(section("Datos importados (no calculados)"));
    right.children(sheet_rows(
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
        .child(el().h(6.0))
        .child(section(&format!(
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

fn link_rows(s: &State, l: &api::Link, mut right: El) -> El {
    let code_p = l.code.clone();
    right = right
        .child(selected_code(&l.code))
        .child(kv("familia", family_label(&l.family).to_string()))
        .child(kv("subtipo", l.ty.clone()))
        .child(kv("estado", l.estado.key().to_string()))
        .children(sheet_link::rows(&l.family, &l.ty))
        .children(sheet_link::topic_rows(&l.family, l.attrs.keys()))
        .child(review_buttons(&l.code, l.estado))
        .child(observaciones::panel(s, &l.code, &l.observaciones))
        .child(
            button("Perfil")
                .key("btn-perfil")
                .on_press(
                    move |s: &mut State| match perfil_panel::abrir(&s.project, &code_p) {
                        Ok(pf) => s.perfil = Some(pf),
                        Err(e) => s.aviso = Some(e),
                    },
                ),
        )
        .child(el().h(6.0))
        .child(section("Geometría"))
        .child(kv(
            "DN",
            l.dn()
                .map(|d| format!("{d} mm"))
                .unwrap_or_else(|| redes_core::api::SIN_DATO.to_string()),
        ))
        .children(sheet_rows(
            &api::inspector::link_lengths(&s.project, l),
            LENGTH,
        ));
    let cotas = l.cotas_trazado();
    right = right
        .child(
            text(length_note())
                .key("inspector-longitud-nota")
                .font(type_::LABEL)
                .color(pal::muted())
                .wrap(),
        )
        .child(kv("cota inicial", elevation(cotas.map(|c| c.0))))
        .child(kv("cota final", elevation(cotas.map(|c| c.1))))
        .children(sheet_rows(&[height_reference_row(l)], LINK_FIELD))
        .children(sheet_rows(
            &api::inspector::link_fields(&s.project, l),
            LINK_FIELD,
        ));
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
    attribute_rows(api::inspector::link_attributes(&s.project, l), right)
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

/// With nothing selected: how to move around, and the project with its provenance.
fn project_rows(s: &State, mut right: El) -> El {
    right = right
        .child(
            text("Nada seleccionado")
                .font(type_::BODY)
                .color(pal::muted()),
        )
        .child(
            text("Gire con el botón izquierdo, desplace con el derecho, acerque con la rueda.")
                .font(type_::LABEL)
                .color(pal::muted())
                .wrap(),
        )
        .child(el().h(10.0))
        .child(section("Proyecto"))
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
        .child(el().h(8.0))
        .child(section("Procedencia"));
    for r in redes_core::api::inspector::provenance_rows(&s.project) {
        right = right.child(kv(&r.label, r.value_text()));
    }
    right
}
