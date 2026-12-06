//! The closed list of changes a project accepts (F15-14a, docs/25 §2.3, D46 P2).
//!
//! A [`Comando`] is what the journal stores and what `api::Sesion::aplicar` receives. None of them
//! creates, moves, deletes or re-measures an object of the design (D4, D12): a new `op` needs a
//! decision of the user. It lives in the bottom layer because the project stores it in its
//! journal (D47).

use serde::{Deserialize, Serialize};

use super::{ReglasValidacion, TerrainLook};
use crate::geom::P3;

/// One change to a project, serialised as `{"op": "observar", "codigo": …}`.
///
/// The review group goes through `api::Sesion::aplicar` since F15-14a; the surfaces, the rules
/// and the terrain's look since F15-14c. The imports (F15-14d) and the models (F15-14e) are
/// journalled with their request until their ticket moves them in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Comando {
    /// Approves an object; with open remarks it needs `cerrar_todas`, the closing text for all.
    AprobarObjeto {
        codigo: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cerrar_todas: Option<String>,
    },
    /// Adds an open remark to an object, never overwriting the earlier ones.
    Observar {
        codigo: String,
        texto: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ubicacion: Option<P3>,
    },
    /// Closes the remark `id` of an object, with an optional closing text.
    CerrarObservacion {
        codigo: String,
        id: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        texto: Option<String>,
    },
    /// Takes an object without open remarks back to pending.
    ReabrirObjeto {
        codigo: String,
    },
    /// Approves the project: nothing pending and nothing observed.
    AprobarProyecto,
    ImportarPlan {
        archivo: ImportedFile,
    },
    ImportarDxf {
        archivo: ImportedFile,
    },
    ImportarTopografia {
        archivo: ImportedFile,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        superficie: Option<String>,
    },
    ImportarCatalogo {
        archivo: ImportedFile,
        red: String,
    },
    ImportarOrtofoto {
        archivo: ImportedFile,
    },
    /// A new delivery of the same network (D9); the tolerances are the user's, in metres.
    Reimportar {
        archivo: ImportedFile,
        aceptar_bajas: bool,
        tolerancia_pos: f64,
        tolerancia_cota: f64,
    },
    ElegirSuperficieReferencia {
        nombre: String,
    },
    QuitarSuperficie {
        nombre: String,
    },
    GuardarReglasValidacion {
        reglas: ReglasValidacion,
    },
    /// Presentation: a library model for some objects, by code or by family and subtype.
    AsignarModelo {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        modelo: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        codigos: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        familia: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtipo: Option<String>,
    },
    /// Presentation: the pieces baked with Blender from a recipe (D14–D16).
    AsignarPiezasHorneadas {
        receta: String,
    },
    /// Presentation: how the terrain is drawn (D46 P7), saved as the project's `vista_terreno`.
    AspectoTerreno {
        aspecto: TerrainLook,
    },
}

impl Comando {
    /// The `op` key of the JSON form.
    pub fn op(&self) -> &'static str {
        match self {
            Comando::AprobarObjeto { .. } => "aprobar_objeto",
            Comando::Observar { .. } => "observar",
            Comando::CerrarObservacion { .. } => "cerrar_observacion",
            Comando::ReabrirObjeto { .. } => "reabrir_objeto",
            Comando::AprobarProyecto => "aprobar_proyecto",
            Comando::ImportarPlan { .. } => "importar_plan",
            Comando::ImportarDxf { .. } => "importar_dxf",
            Comando::ImportarTopografia { .. } => "importar_topografia",
            Comando::ImportarCatalogo { .. } => "importar_catalogo",
            Comando::ImportarOrtofoto { .. } => "importar_ortofoto",
            Comando::Reimportar { .. } => "reimportar",
            Comando::ElegirSuperficieReferencia { .. } => "elegir_superficie_referencia",
            Comando::QuitarSuperficie { .. } => "quitar_superficie",
            Comando::GuardarReglasValidacion { .. } => "guardar_reglas_validacion",
            Comando::AsignarModelo { .. } => "asignar_modelo",
            Comando::AsignarPiezasHorneadas { .. } => "asignar_piezas_horneadas",
            Comando::AspectoTerreno { .. } => "aspecto_terreno",
        }
    }
}

/// A file an import read: its path as given and, for provenance, its fingerprint (D46 P4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportedFile {
    #[serde(rename = "ruta")]
    pub path: String,
    /// `None` until the import reads through the sources port (F15-14d).
    #[serde(rename = "huella", default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<Fingerprint>,
}

impl ImportedFile {
    /// The path alone, before F15-14d hands the bytes to the fingerprint.
    pub fn at(path: impl Into<String>) -> ImportedFile {
        ImportedFile {
            path: path.into(),
            fingerprint: None,
        }
    }
}

/// Size and BLAKE3 hash of the bytes read: «this `.redes` comes from this delivery».
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fingerprint {
    #[serde(rename = "bytes")]
    pub size: u64,
    /// Lower-case hexadecimal.
    pub blake3: String,
}

impl Fingerprint {
    pub fn of(bytes: &[u8]) -> Fingerprint {
        Fingerprint {
            size: bytes.len() as u64,
            blake3: blake3::hash(bytes).to_hex().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> ImportedFile {
        ImportedFile {
            path: "entrega/plan.json".into(),
            fingerprint: Some(Fingerprint::of(b"plan")),
        }
    }

    fn every_variant() -> Vec<Comando> {
        vec![
            Comando::AprobarObjeto {
                codigo: "PZ-1".into(),
                cerrar_todas: Some("corregido".into()),
            },
            Comando::Observar {
                codigo: "PZ-1".into(),
                texto: "tapa".into(),
                ubicacion: Some(P3::new(1.0, 2.0, 3.0)),
            },
            Comando::CerrarObservacion {
                codigo: "PZ-1".into(),
                id: 2,
                texto: None,
            },
            Comando::ReabrirObjeto {
                codigo: "CL-1".into(),
            },
            Comando::AprobarProyecto,
            Comando::ImportarPlan { archivo: file() },
            Comando::ImportarDxf { archivo: file() },
            Comando::ImportarTopografia {
                archivo: file(),
                superficie: Some("proyectada".into()),
            },
            Comando::ImportarCatalogo {
                archivo: file(),
                red: "agua".into(),
            },
            Comando::ImportarOrtofoto { archivo: file() },
            Comando::Reimportar {
                archivo: file(),
                aceptar_bajas: true,
                tolerancia_pos: 0.01,
                tolerancia_cota: 0.005,
            },
            Comando::ElegirSuperficieReferencia {
                nombre: "terreno".into(),
            },
            Comando::QuitarSuperficie {
                nombre: "terreno".into(),
            },
            Comando::GuardarReglasValidacion {
                reglas: ReglasValidacion::default(),
            },
            Comando::AsignarModelo {
                modelo: Some("pozo-tipo".into()),
                codigos: vec!["PZ-1".into()],
                familia: None,
                subtipo: None,
            },
            Comando::AsignarPiezasHorneadas {
                receta: "pozo".into(),
            },
            Comando::AspectoTerreno {
                aspecto: TerrainLook {
                    ramp_min: Some(2400.0),
                    smoothing: true,
                    ..TerrainLook::default()
                },
            },
        ]
    }

    #[test]
    fn every_variant_reads_back_the_same_with_its_op_tag() {
        for c in every_variant() {
            let json = serde_json::to_value(&c).unwrap();
            assert_eq!(json["op"], c.op(), "{json}");
            let back: Comando = serde_json::from_value(json).unwrap();
            assert_eq!(back, c);
        }
    }

    #[test]
    fn the_json_form_is_the_one_docs_25_shows() {
        let c: Comando = serde_json::from_str(
            r#"{"op": "observar", "codigo": "PZ-003", "texto": "falta la cota de tapa", "ubicacion": null}"#,
        )
        .unwrap();
        assert_eq!(
            c,
            Comando::Observar {
                codigo: "PZ-003".into(),
                texto: "falta la cota de tapa".into(),
                ubicacion: None,
            }
        );
        assert_eq!(
            serde_json::to_string(&Comando::AprobarProyecto).unwrap(),
            r#"{"op":"aprobar_proyecto"}"#
        );
    }

    #[test]
    fn the_fingerprint_is_the_size_and_the_blake3_of_the_bytes() {
        let f = Fingerprint::of(b"abc");
        assert_eq!(f.size, 3);
        assert_eq!(
            f.blake3,
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
        );
        let json = serde_json::to_value(file()).unwrap();
        assert_eq!(json["ruta"], "entrega/plan.json");
        assert_eq!(json["huella"]["bytes"], 4);
        assert!(ImportedFile::at("x").fingerprint.is_none());
    }
}
