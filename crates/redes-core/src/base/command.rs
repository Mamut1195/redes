//! The closed list of changes a project accepts (F15-14a, docs/25 §2.3, D46 P2).
//!
//! A [`Comando`] is what the journal stores and what `api::Sesion::aplicar` receives. None of them
//! creates, moves, deletes or re-measures an object of the design (D4, D12): a new `op` needs a
//! decision of the user. It lives in the bottom layer because the project stores it in its
//! journal (D47).

use serde::{Deserialize, Serialize};

use std::io::Read;

use super::{DeliveryFormat, LasOptions, QualityOptions, ReglasValidacion, SourceCrs, TerrainLook};
use crate::geom::P3;

/// One change to a project, serialised as `{"op": "observar", "codigo": …}`.
///
/// The review group goes through `api::Sesion::aplicar` since F15-14a; the surfaces, the rules
/// and the terrain's look since F15-14c; the imports, which read their files through the
/// `Fuentes` port, since F15-14d. The models (F15-14e) are journalled with their request until
/// their ticket moves them in.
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
    /// A `redes.plan/1` delivery (D5), with the catalogues it names beside it.
    ImportarPlan {
        archivo: ImportedFile,
        #[serde(default, skip_serializing_if = "SourceCrs::is_empty")]
        crs: SourceCrs,
        /// Flips the false terraces of the terrain the plan brings (F21-08c), as
        /// `importar topografia --sin-terrazas` does.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        sin_terrazas: bool,
    },
    /// The DXF Redes exported (layer `REDES_INFO`).
    ImportarDxf {
        archivo: ImportedFile,
        #[serde(default, skip_serializing_if = "SourceCrs::is_empty")]
        crs: SourceCrs,
    },
    /// A `redes.topografia/1` or a classified LAS cloud into a surface (D18, F21-07).
    ImportarTopografia {
        archivo: ImportedFile,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        superficie: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        agregar: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        sin_terrazas: bool,
        #[serde(default, skip_serializing_if = "SourceCrs::is_empty")]
        crs: SourceCrs,
        #[serde(default, skip_serializing_if = "LasOptions::is_default")]
        nube: LasOptions,
        #[serde(default, skip_serializing_if = "QualityOptions::is_default")]
        calidad: QualityOptions,
    },
    /// A manufacturer's catalogue (D22) for a network, a zone of the plan or some links.
    ImportarCatalogo {
        archivo: ImportedFile,
        red: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zona: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tramos: Vec<String>,
    },
    /// An orthophoto (F21-03); `world` is its world file when it is not beside the image.
    ImportarOrtofoto {
        archivo: ImportedFile,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        world: Option<String>,
        #[serde(default, skip_serializing_if = "SourceCrs::is_empty")]
        crs: SourceCrs,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nota: Option<String>,
    },
    /// A new delivery of the same network (D9); the tolerances are the user's, in metres.
    Reimportar {
        archivo: ImportedFile,
        formato: DeliveryFormat,
        aceptar_bajas: bool,
        tolerancia_pos: f64,
        tolerancia_cota: f64,
        #[serde(default, skip_serializing_if = "SourceCrs::is_empty")]
        crs: SourceCrs,
        /// Flips the false terraces of the terrain a plan delivery brings (F21-08c), as
        /// `importar topografia --sin-terrazas` does.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        sin_terrazas: bool,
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
        /// The library manifest, as the project records it: relative to the project's folder.
        biblioteca: String,
    },
    /// A library element, or another version of it, for some nodes, by code or by family and
    /// subtype (F25-06, D136). The channel reads it in the layers the caller gives and journals
    /// the full reference, with the layer that won, and the fingerprint of its manifest.
    AsignarElemento {
        /// `[capa/]familia/nombre@MAYOR.MENOR`, exact.
        elemento: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        codigos: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        familia: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtipo: Option<String>,
        /// BLAKE3 of the element's manifest: a request that brings one is refused when the layer's
        /// differs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        huella: Option<String>,
    },
    /// Presentation: the pieces baked with Blender from a recipe (D14–D16), by the recipe's
    /// contract (`X.receta.json`), which the channel reads with its script.
    AsignarPiezasHorneadas {
        receta: String,
        biblioteca: String,
    },
    /// Presentation: how the terrain is drawn (D46 P7), saved as the project's `vista_terreno`.
    AspectoTerreno {
        aspecto: TerrainLook,
    },
}

impl Comando {
    /// The file an import command reads, which `aplicar` fingerprints.
    pub fn imported_file_mut(&mut self) -> Option<&mut ImportedFile> {
        match self {
            Comando::ImportarPlan { archivo, .. }
            | Comando::ImportarDxf { archivo, .. }
            | Comando::ImportarTopografia { archivo, .. }
            | Comando::ImportarCatalogo { archivo, .. }
            | Comando::ImportarOrtofoto { archivo, .. }
            | Comando::Reimportar { archivo, .. } => Some(archivo),
            _ => None,
        }
    }

    /// Whether it imports a file: it may replace the design, a surface and the sources at once.
    pub fn imports(&self) -> bool {
        matches!(
            self,
            Comando::ImportarPlan { .. }
                | Comando::ImportarDxf { .. }
                | Comando::ImportarTopografia { .. }
                | Comando::ImportarCatalogo { .. }
                | Comando::ImportarOrtofoto { .. }
                | Comando::Reimportar { .. }
        )
    }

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
            Comando::AsignarElemento { .. } => "asignar_elemento",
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
    /// What `aplicar` read through the sources port (F15-14d); `None` in a command not applied.
    #[serde(rename = "huella", default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<Fingerprint>,
}

impl ImportedFile {
    /// The path alone, as a command asks for it: `aplicar` adds the fingerprint of what it read.
    pub fn at(path: impl Into<String>) -> ImportedFile {
        ImportedFile {
            path: path.into(),
            fingerprint: None,
        }
    }

    /// The same file named without its folder, as the project keeps it (D86).
    pub fn named_only(&self) -> ImportedFile {
        ImportedFile {
            path: delivery_file_name(&self.path),
            fingerprint: self.fingerprint.clone(),
        }
    }
}

/// What the project keeps of a delivery's path: its file name, never the folder it came from
/// (D86); the fingerprint says which delivery it was. Both separators count, whatever the system.
pub fn delivery_file_name(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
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

    /// The fingerprint of everything `reader` holds, read once without keeping it.
    pub fn of_reader(reader: &mut dyn Read) -> std::io::Result<Fingerprint> {
        let mut hasher = blake3::Hasher::new();
        let mut buffer = vec![0u8; 1 << 16];
        let mut size = 0u64;
        loop {
            let n = match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            hasher.update(&buffer[..n]);
            size += n as u64;
        }
        Ok(Fingerprint {
            size,
            blake3: hasher.finalize().to_hex().to_string(),
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn file() -> ImportedFile {
        ImportedFile {
            path: "entrega/plan.json".into(),
            fingerprint: Some(Fingerprint::of(b"plan")),
        }
    }

    /// Every variant, each with all its fields written.
    pub(in crate::base) fn every_variant() -> Vec<Comando> {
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
                texto: Some("resuelta".into()),
            },
            Comando::ReabrirObjeto {
                codigo: "CL-1".into(),
            },
            Comando::AprobarProyecto,
            Comando::ImportarPlan {
                archivo: file(),
                crs: SourceCrs {
                    crs: Some("EPSG:32717".into()),
                    ..SourceCrs::default()
                },
                sin_terrazas: true,
            },
            Comando::ImportarDxf {
                archivo: file(),
                crs: SourceCrs {
                    crs: Some("EPSG:32717".into()),
                    ..SourceCrs::default()
                },
            },
            Comando::ImportarTopografia {
                archivo: file(),
                superficie: Some("proyectada".into()),
                agregar: true,
                sin_terrazas: true,
                crs: SourceCrs {
                    transformation: Some("EPSG:1234".into()),
                    ..SourceCrs::default()
                },
                nube: LasOptions {
                    classes: Some(vec![2, 9]),
                    step_m: Some(0.5),
                    thinning_rule: crate::base::ThinningRule::Lowest,
                    exclude_overlap: true,
                    vertical_datum: Some(crate::base::VerticalDatum::Egm2008),
                },
                calidad: QualityOptions {
                    spike_m: 1.5,
                    ..QualityOptions::default()
                },
            },
            Comando::ImportarCatalogo {
                archivo: file(),
                red: "agua".into(),
                zona: Some("Norte".into()),
                tramos: vec!["CL-1".into()],
            },
            Comando::ImportarOrtofoto {
                archivo: file(),
                world: Some("foto.pgw".into()),
                crs: SourceCrs {
                    crs: Some("EPSG:32717".into()),
                    ..SourceCrs::default()
                },
                nota: Some("vuelo 2024".into()),
            },
            Comando::Reimportar {
                archivo: file(),
                formato: DeliveryFormat::Dxf,
                aceptar_bajas: true,
                tolerancia_pos: 0.01,
                tolerancia_cota: 0.005,
                crs: SourceCrs {
                    epoch: Some(2016.4),
                    ..SourceCrs::default()
                },
                sin_terrazas: true,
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
                familia: Some("familia.de_prueba".into()),
                subtipo: Some("inspeccion".into()),
                biblioteca: "biblioteca.json".into(),
            },
            Comando::AsignarElemento {
                elemento: "oficial/valvulas/compuerta-bridada@1.1".into(),
                codigos: vec!["VL-111".into()],
                familia: Some("familia.de_prueba".into()),
                subtipo: Some("compuerta".into()),
                huella: Some("0".repeat(64)),
            },
            Comando::AsignarPiezasHorneadas {
                receta: "tools/blender/build_manhole.receta.json".into(),
                biblioteca: "biblioteca.json".into(),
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

    #[test]
    fn a_delivery_keeps_its_file_name_and_drops_its_folder() {
        for (path, name) in [
            ("C:\\Users\\ana\\entregas\\red.json", "red.json"),
            ("/home/ana/entregas/red.json", "red.json"),
            ("entregas/sub\\malla.las", "malla.las"),
            ("plan.json", "plan.json"),
        ] {
            assert_eq!(delivery_file_name(path), name, "{path}");
        }
        let named = file().named_only();
        assert_eq!(named.path, "plan.json");
        assert_eq!(named.fingerprint, file().fingerprint);
    }

    #[test]
    fn the_fingerprint_of_a_reader_is_the_one_of_its_bytes() {
        let bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let read = Fingerprint::of_reader(&mut bytes.as_slice()).unwrap();
        assert_eq!(read, Fingerprint::of(&bytes));
        assert_eq!(read.size, 200_000);
    }

    #[test]
    fn an_import_with_nothing_declared_journals_only_its_file() {
        let c = Comando::ImportarTopografia {
            archivo: ImportedFile::at("t.json"),
            superficie: None,
            agregar: false,
            sin_terrazas: false,
            crs: SourceCrs::default(),
            nube: LasOptions::default(),
            calidad: QualityOptions::default(),
        };
        let json = r#"{"op":"importar_topografia","archivo":{"ruta":"t.json"}}"#;
        assert_eq!(serde_json::to_string(&c).unwrap(), json);
        assert_eq!(serde_json::from_str::<Comando>(json).unwrap(), c);
    }
}
