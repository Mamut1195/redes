//! `redes objeto lista`: the live nodes and links with their review state, each with the network
//! the app's tree puts it under (`red`, D-1 of Paridad CLI–app), filtered by family, state,
//! network and the start of the code. Only reads: the project is not changed.

use redes_core::api::escena::NetworkLayer;
use redes_core::api::{self, Envelope, ErrorCode, Project, RedesError};
use serde_json::{Value, json};

use crate::round;

pub const CMD: &str = "objeto.lista";

// What `objeto lista` keeps: every filter given must hold. A doc comment here would become the
// command's help in place of the variant's.
#[derive(clap::Args)]
pub struct ListaArgs {
    #[arg(long)]
    pub familia: Option<String>,
    #[arg(long)]
    pub estado: Option<String>,
    /// Red, como la pone el árbol de la app por la categoría de la familia: agua, saneamiento
    /// o comun (las estructuras que comparten las dos).
    #[arg(long)]
    pub red: Option<String>,
    /// Comienzo del código, sin distinguir mayúsculas, como la búsqueda de la app (`vl`, `PZ-2`).
    #[arg(long)]
    pub codigo_prefijo: Option<String>,
}

/// The filters of `args`, read: the network named and the lowered state and prefix.
struct Filter<'a> {
    family: Option<&'a str>,
    state: Option<String>,
    network: Option<NetworkLayer>,
    prefix: Option<String>,
}

impl Filter<'_> {
    fn keeps(&self, code: &str, family: &str, state: &str) -> bool {
        self.family.is_none_or(|f| family.contains(f))
            && self.state.as_deref().is_none_or(|s| s == state)
            && self.network.is_none_or(|n| n == NetworkLayer::of(family))
            && self
                .prefix
                .as_deref()
                .is_none_or(|q| code.to_lowercase().starts_with(q))
    }
}

fn filter(args: &ListaArgs) -> Result<Filter<'_>, RedesError> {
    let network = match args.red.as_deref().map(str::to_lowercase) {
        None => None,
        Some(name) => Some(NetworkLayer::from_key(&name).ok_or_else(|| {
            RedesError::new(
                ErrorCode::ArgInvalid,
                format!("--red {name}: no es una red"),
            )
        })?),
    };
    Ok(Filter {
        family: args.familia.as_deref(),
        state: args.estado.as_deref().map(str::to_ascii_lowercase),
        network,
        prefix: args
            .codigo_prefijo
            .as_deref()
            .map(|q| q.trim().to_lowercase()),
    })
}

fn networks_hint() -> String {
    let names: Vec<&str> = NetworkLayer::ALL.iter().map(|n| n.key()).collect();
    format!(
        "Use --red {} (la red de cada objeto sale en `red` de `redes objeto lista`).",
        names.join(", ")
    )
}

pub fn ejecutar(p: &Project, args: &ListaArgs) -> Envelope {
    let filter = match filter(args) {
        Ok(filter) => filter,
        Err(e) => return Envelope::from_error(CMD, &e, &networks_hint()),
    };
    let mut items: Vec<Value> = Vec::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if filter.keeps(&n.code, &n.family, n.estado.key()) {
            items.push(json!({
                "codigo": n.code, "familia": n.family, "subtipo": n.ty,
                "estado": n.estado.key(), "e": round(n.pos.x, 3), "n": round(n.pos.y, 3),
                "cota_solera": n.cota_solera().map(|z| round(z, 3)), "nota": n.nota_vigente(),
                "red": NetworkLayer::of(&n.family).key(),
            }));
        }
    }
    for l in p.links.iter().filter(|l| !l.deleted) {
        if filter.keeps(&l.code, &l.family, l.estado.key()) {
            let (medida, longitud) = api::cantidades::LengthMeasure::of(l);
            items.push(json!({
                "codigo": l.code, "familia": l.family, "subtipo": l.ty,
                "estado": l.estado.key(), "diametro_mm": l.dn(), "nota": l.nota_vigente(),
                "longitud_m": round(longitud, 2), "longitud_medida": medida.label(),
                "longitud_planta_m": round(l.length_2d(), 2),
                "referencia_z": l.height_reference().map(|r| r.key()),
                "dibujo_como_linea": l.line_reason(),
                "red": NetworkLayer::of(&l.family).key(),
            }));
        }
    }
    Envelope::ok(CMD).with_data(json!({ "total": items.len(), "items": items }))
}
