//! A review remark on an object and its history (F13-03): they are added and closed, never
//! overwritten. The rules that change a project's review live in [`crate::revision`].

use serde::{Deserialize, Serialize};

use crate::geom::P3;

/// Estado de una observación.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoObservacion {
    Abierta,
    Cerrada,
}

impl EstadoObservacion {
    pub fn key(self) -> &'static str {
        match self {
            EstadoObservacion::Abierta => "abierta",
            EstadoObservacion::Cerrada => "cerrada",
        }
    }
}

/// Una observación de la revisión sobre un objeto: qué hay que corregir en la app de origen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observacion {
    /// Correlativo dentro del objeto (1, 2, 3…); no se reutiliza.
    pub id: u32,
    /// Cuándo se abrió (UTC, `YYYY-MM-DDTHH:MM:SSZ`). `None` si el reloj del sistema no la da.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fecha_utc: Option<String>,
    pub texto: String,
    pub estado: EstadoObservacion,
    /// Cuándo se cerró (UTC).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cerrada_utc: Option<String>,
    /// Texto de cierre (qué se hizo), opcional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cierre: Option<String>,
    /// Revisión del proyecto en la que se abrió (la del `commit` que la registró).
    #[serde(default)]
    pub revision: u64,
    /// Revisión del proyecto en la que se cerró.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_cierre: Option<u64>,
    /// Punto concreto del objeto al que se refiere (coordenadas del proyecto), si se indicó.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ubicacion: Option<P3>,
    /// Usuario del sistema que la abrió; solo con `REDES_JOURNAL_USUARIO=1` (D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autor: Option<String>,
    /// Usuario del sistema que la cerró; solo con `REDES_JOURNAL_USUARIO=1` (D2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autor_cierre: Option<String>,
}

impl Observacion {
    pub fn abierta(&self) -> bool {
        self.estado == EstadoObservacion::Abierta
    }
}

/// Texto de la última observación abierta (lo que antes era la `nota`).
pub fn nota_vigente(obs: &[Observacion]) -> Option<&str> {
    obs.iter()
        .rev()
        .find(|o| o.abierta())
        .map(|o| o.texto.as_str())
}
