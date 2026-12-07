//! The inspector: the right-hand panel with the selected node, link or, with nothing selected,
//! the project. It shows and reviews; it never edits the design (D12).

use super::*;

pub(crate) fn panel(s: &State) -> El {
    let right = col()
        .w(292.0)
        .h_full()
        .padding(12.0)
        .gap(6.0)
        .fill(PANEL)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(text("Inspector").font(type_::TITLE).color(INK));
    let sel_node = s.sel.as_deref().and_then(|c| s.project.node_by_code(c));
    let sel_link = s.sel.as_deref().and_then(|c| s.project.link_by_code(c));
    match (sel_node, sel_link) {
        (Some(n), _) => node_rows(s, n, right),
        (None, Some(l)) => link_rows(s, l, right),
        _ => project_rows(s, right),
    }
}

fn node_rows(s: &State, n: &api::Node, mut right: El) -> El {
    right = right
        .child(text(n.code.clone()).font(type_::TITLE).color(OK))
        .child(kv("familia", family_label(&n.family).to_string()))
        .child(kv("subtipo", n.ty.clone()))
        .child(kv("estado", n.estado.key().to_string()))
        .children(sheet_link::rows(&n.family, &n.ty));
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
        .child(kv("cota terreno", metros(n.cota_terreno(), 3)))
        .children(survey_density_row(s, n.pos))
        .child(kv("cota tapa", metros(n.cota_tapa(), 3)))
        .child(kv("cota solera", metros(n.cota_solera(), 3)))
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
    attribute_rows(n, right)
}

/// Approve and observe buttons, and nothing else: the review does not edit the design.
fn review_buttons(code: &str, estado: EstadoObjeto) -> El {
    let code_a = code.to_string();
    let code_o = code.to_string();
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
    for (k, d) in datos {
        right = right.child(kv(k, format!("{:.2} {} · {}", d.valor, d.unidad, d.fuente)));
    }
    right
}

fn attribute_rows(n: &api::Node, mut right: El) -> El {
    let Some(def) = family(&n.family) else {
        return right;
    };
    right = right.child(el().h(6.0)).child(section("Atributos"));
    for a in def.attrs.iter().take(10) {
        let v = n
            .attrs
            .get(a.key)
            .map(|v| match v {
                api::familias::Value::Num(x) => format!("{x:.3}"),
                api::familias::Value::Int(x) => x.to_string(),
                api::familias::Value::Bool(b) => b.to_string(),
                api::familias::Value::Text(t) => t.clone(),
            })
            .unwrap_or_else(|| "—".into());
        right = right.child(kv(a.label, format!("{v} {}", a.unit.symbol())));
    }
    right
}

fn link_rows(s: &State, l: &api::Link, mut right: El) -> El {
    let code_p = l.code.clone();
    right = right
        .child(text(l.code.clone()).font(type_::TITLE).color(OK))
        .child(kv("familia", family_label(&l.family).to_string()))
        .child(kv("subtipo", l.ty.clone()))
        .child(kv("estado", l.estado.key().to_string()))
        .children(sheet_link::rows(&l.family, &l.ty))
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
        ));
    for (label, value) in length_rows(l) {
        right = right.child(kv(label, value));
    }
    let cotas = l.cotas_trazado();
    right = right
        .child(
            text(length_note(l))
                .key("inspector-longitud-nota")
                .font(type_::LABEL)
                .color(DIM)
                .wrap(),
        )
        .child(kv("cota inicial", metros(cotas.map(|c| c.0), 3)))
        .child(kv("cota final", metros(cotas.map(|c| c.1), 3)))
        .child(kv(
            "referencia de Z",
            l.height_reference.as_ref().map_or_else(
                || redes_core::api::SIN_DATO.to_string(),
                |r| format!("{} · {}", r.value.key(), r.source),
            ),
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
    right
}

/// With nothing selected: how to move around, and the project with its provenance.
fn project_rows(s: &State, mut right: El) -> El {
    right = right
        .child(text("Nada seleccionado").font(type_::BODY).color(DIM))
        .child(
            text("Gire con el botón izquierdo, desplace con el derecho, acerque con la rueda.")
                .font(type_::LABEL)
                .color(DIM)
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
    for f in &s.project.fuentes {
        right = right.child(kv(&f.app, f.archivo.clone()));
    }
    right
}
