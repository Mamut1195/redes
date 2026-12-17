//! `redes objeto ver --codigo X`: the object's card (Paridad CLI–app, D-0), what the inspector of
//! the app shows of a node or a link. The core builds it (`api::inspector::object_card`); here it
//! only finds what the core does not read by itself (the library, the sheets folder, the terrain's
//! look in force) and puts the card in the envelope. A reading: nothing changes and nothing is
//! written; a sheet it names is read, never opened with a program.

use std::path::Path;

use redes_core::api::inspector::{
    CardContext, CardElement, CardKind, CardRow, CardSection, CardValue, ObjectCard, object_card,
};
use redes_core::api::{Envelope, Project, redes_err};
use serde_json::{Value as Json, json};

use crate::ficha::sheets_dir;
use crate::project_library;

const COMMAND: &str = "objeto.ver";
const NOT_FOUND_HINT: &str =
    "Use el código de un nodo o tramo del proyecto: `redes objeto lista` los lista.";

pub fn ejecutar(p: &Project, path: &Path, codigo: &str, fichas: Option<&Path>) -> Envelope {
    let bib = project_library(p, path);
    let ctx = CardContext {
        sheets_dir: sheets_dir(fichas),
        density_max_edge_m: p
            .terrain
            .as_ref()
            .map(|_| p.effective_terrain_look().density.max_edge_m),
    };
    match object_card(p, bib.as_ref(), codigo, &ctx) {
        Some(card) => Envelope::ok(COMMAND).with_data(card_json(&card)),
        None => Envelope::from_error(
            COMMAND,
            &redes_err!(
                StateNotFound,
                "no hay un nodo ni un tramo con el código {codigo}"
            ),
            NOT_FOUND_HINT,
        ),
    }
}

fn card_json(card: &ObjectCard) -> Json {
    let mut data = json!({
        "codigo": card.code,
        "tipo": card.kind.key(),
        "familia": card.family,
        "subtipo": card.subtype,
        "estado": card.state.key(),
        "red": card.network.key(),
    });
    match card.kind {
        CardKind::Link => {
            data["desde"] = json!(card.from);
            data["hasta"] = json!(card.to);
        }
        CardKind::Node => data["elemento"] = card.element.as_ref().map_or(Json::Null, element_json),
    }
    data["secciones"] = card.sections.iter().map(section_json).collect();
    data
}

/// The element a node asks for: found, with its reference, name and licence; or not found, with
/// what was asked (D149).
fn element_json(e: &CardElement) -> Json {
    match e {
        CardElement::Found {
            reference,
            name,
            licence,
            source,
        } => json!({
            "encontrado": true,
            "referencia": reference,
            "nombre": name,
            "licencia": licence,
            "fuente": source,
        }),
        CardElement::NotFound { asked, source } => json!({
            "encontrado": false,
            "pedido": asked,
            "fuente": source,
        }),
    }
}

fn section_json(s: &CardSection) -> Json {
    json!({
        "clave": s.key,
        "titulo": s.title,
        "filas": s.rows.iter().map(row_json).collect::<Vec<_>>(),
    })
}

fn row_json(r: &CardRow) -> Json {
    let value = match &r.value {
        Some(CardValue::Number(x)) => json!(x),
        Some(CardValue::Text(t)) => json!(t),
        None => Json::Null,
    };
    json!({
        "clave": r.key,
        "etiqueta": r.label,
        "texto": r.text,
        "valor": value,
        "unidad": r.unit,
        "fuente": r.source,
    })
}
