//! The fields of every `op` of [`Comando`](super::Comando), as `redes esquema` publishes them and
//! as a `redes.comandos/1` batch is checked before it is read (F15-14f, D58).
//!
//! The table is data beside the enum and a test keeps them equal: each required field is one
//! serde cannot do without, each optional one it can, and every field a command writes is listed.

/// One field of an `op`: its JSON name, whether the command needs it and what it holds, in the
/// user's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandField {
    pub name: &'static str,
    pub required: bool,
    pub kind: &'static str,
}

/// An `op` of the closed list (D46 P2, D49) with its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    pub op: &'static str,
    pub description: &'static str,
    pub fields: &'static [CommandField],
}

impl CommandSpec {
    pub fn field(&self, name: &str) -> Option<&CommandField> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// The spec of `op`, if it is one of the closed list.
pub fn command_spec(op: &str) -> Option<&'static CommandSpec> {
    COMMAND_SPECS.iter().find(|s| s.op == op)
}

const fn required(name: &'static str, kind: &'static str) -> CommandField {
    CommandField {
        name,
        required: true,
        kind,
    }
}

const fn optional(name: &'static str, kind: &'static str) -> CommandField {
    CommandField {
        name,
        required: false,
        kind,
    }
}

const TEXT: &str = "texto";
const FILE: &str = "objeto {ruta}: el archivo que se lee; en un lote, relativo a su carpeta";
const CRS: &str = "objeto {crs?, transformacion?, epoca?}: el CRS de la entrega, como --crs, --transformacion y --epoca";
const LIBRARY: &str = "texto: ruta del biblioteca.json; relativa a la carpeta del proyecto, o a la del lote en un lote";
const BOOL: &str = "booleano";
const METRES: &str = "número (m)";

/// Every `op`, in the order of [`Comando`](super::Comando).
pub const COMMAND_SPECS: &[CommandSpec] = &[
    CommandSpec {
        op: "aprobar_objeto",
        description: "aprueba un objeto (redes objeto aprobar); con observaciones abiertas, cerrar_todas es el texto con que se cierran todas",
        fields: &[required("codigo", TEXT), optional("cerrar_todas", TEXT)],
    },
    CommandSpec {
        op: "observar",
        description: "añade una observación abierta a un objeto (redes objeto observar)",
        fields: &[
            required("codigo", TEXT),
            required("texto", TEXT),
            optional(
                "ubicacion",
                "objeto {x, y, z}: punto en el CRS del proyecto (m)",
            ),
        ],
    },
    CommandSpec {
        op: "cerrar_observacion",
        description: "cierra una observación de un objeto (redes objeto cerrar-observacion)",
        fields: &[
            required("codigo", TEXT),
            required("id", "entero: el número de la observación"),
            optional("texto", TEXT),
        ],
    },
    CommandSpec {
        op: "reabrir_objeto",
        description: "devuelve a pendiente un objeto sin observaciones abiertas (redes objeto reabrir)",
        fields: &[required("codigo", TEXT)],
    },
    CommandSpec {
        op: "aprobar_proyecto",
        description: "aprueba el proyecto: nada pendiente ni observado (redes proyecto aprobar)",
        fields: &[],
    },
    CommandSpec {
        op: "importar_plan",
        description: "importa una entrega redes.plan/1 (redes importar plan)",
        fields: &[
            required("archivo", FILE),
            optional("crs", CRS),
            optional("sin_terrazas", BOOL),
        ],
    },
    CommandSpec {
        op: "importar_dxf",
        description: "importa el DXF que exportó Redes, capa REDES_INFO (redes importar dxf)",
        fields: &[required("archivo", FILE), optional("crs", CRS)],
    },
    CommandSpec {
        op: "importar_topografia",
        description: "importa redes.topografia/1 o una nube LAS clasificada a una superficie (redes importar topografia)",
        fields: &[
            required("archivo", FILE),
            optional("superficie", TEXT),
            optional("agregar", BOOL),
            optional("sin_terrazas", BOOL),
            optional("crs", CRS),
            optional(
                "nube",
                "objeto {clases?, paso_m?, punto_de_celda?, sin_solape?, datum_vertical?}: las opciones de nube LAS de la orden",
            ),
            optional(
                "calidad",
                "objeto {lado_max_m?, espiga_m?, tolerancia_planta_m?, celda_densidad_m?}: umbrales del informe de calidad (m)",
            ),
        ],
    },
    CommandSpec {
        op: "importar_catalogo",
        description: "importa un catálogo del fabricante redes.catalogo/1 para una red, una zona o unos tramos (redes importar catalogo)",
        fields: &[
            required("archivo", FILE),
            required("red", "`agua` o `saneamiento`"),
            optional("zona", TEXT),
            optional("tramos", "lista de códigos de tramo"),
        ],
    },
    CommandSpec {
        op: "importar_ortofoto",
        description: "importa una ortofoto PNG/JPEG con world file o GeoTIFF (redes importar ortofoto)",
        fields: &[
            required("archivo", FILE),
            optional(
                "world",
                "texto: ruta del world file si no está junto a la imagen",
            ),
            optional("crs", CRS),
            optional("nota", TEXT),
        ],
    },
    CommandSpec {
        op: "reimportar",
        description: "carga una entrega nueva de la misma red sin perder la revisión (redes importar reimportar)",
        fields: &[
            required("archivo", FILE),
            required("formato", "`plan` o `dxf`"),
            required("aceptar_bajas", BOOL),
            required("tolerancia_pos", METRES),
            required("tolerancia_cota", METRES),
            optional("crs", CRS),
            optional("sin_terrazas", BOOL),
        ],
    },
    CommandSpec {
        op: "elegir_superficie_referencia",
        description: "elige la superficie de referencia (redes superficie referencia)",
        fields: &[required("nombre", TEXT)],
    },
    CommandSpec {
        op: "quitar_superficie",
        description: "quita una superficie del proyecto (redes superficie quitar)",
        fields: &[required("nombre", TEXT)],
    },
    CommandSpec {
        op: "guardar_reglas_validacion",
        description: "guarda los umbrales de revisión del usuario (redes validar --guardar)",
        fields: &[required(
            "reglas",
            "objeto con los umbrales de redes validar, como los guarda el .redes",
        )],
    },
    CommandSpec {
        op: "asignar_modelo",
        description: "presentación: un modelo de la biblioteca para unos objetos, por código o por familia y subtipo (redes biblioteca aplicar)",
        fields: &[
            optional("modelo", TEXT),
            optional("codigos", "lista de códigos"),
            optional("familia", TEXT),
            optional("subtipo", TEXT),
            required("biblioteca", LIBRARY),
        ],
    },
    CommandSpec {
        op: "asignar_elemento",
        description: "cambia el elemento de la biblioteca de unos nodos, o su versión, por código o por familia y subtipo, con las capas encendidas; todo o nada; el journal guarda la referencia completa y la huella (redes biblioteca fijar)",
        fields: &[
            required(
                "elemento",
                "texto: referencia [capa/]familia/nombre@MAYOR.MENOR; en el journal, la completa con la capa que ganó",
            ),
            optional(
                "codigos",
                "lista de códigos de nodo; en el journal, los canónicos",
            ),
            optional(
                "familia",
                "texto: familia Redes de los nodos; excluye codigos",
            ),
            optional("subtipo", "texto: solo con familia"),
            optional(
                "huella",
                "texto: BLAKE3 del manifiesto del elemento; la escribe el canal en el journal; si la trae la petición y no coincide, se rechaza",
            ),
        ],
    },
    CommandSpec {
        op: "asignar_piezas_horneadas",
        description: "presentación: las piezas horneadas con Blender desde una receta (redes biblioteca hornear)",
        fields: &[
            required(
                "receta",
                "texto: ruta del contrato .receta.json; en un lote, relativa a su carpeta",
            ),
            required("biblioteca", LIBRARY),
        ],
    },
    CommandSpec {
        op: "aspecto_terreno",
        description: "presentación: cómo se dibuja el terreno",
        fields: &[required(
            "aspecto",
            "objeto vista_terreno, como lo guarda el .redes",
        )],
    },
];

#[cfg(test)]
mod tests {
    use super::super::command::tests::every_variant;
    use super::*;
    use crate::base::Comando;

    #[test]
    fn there_is_one_spec_per_variant_in_the_same_order() {
        let ops: Vec<&str> = every_variant().iter().map(Comando::op).collect();
        let specs: Vec<&str> = COMMAND_SPECS.iter().map(|s| s.op).collect();
        assert_eq!(ops, specs);
    }

    /// serde is the judge: a required field is one it cannot read the command without, an
    /// optional one it can, and every field a command writes is in the table.
    #[test]
    fn the_table_says_what_serde_reads() {
        for c in every_variant() {
            let spec = command_spec(c.op()).unwrap();
            let json = serde_json::to_value(&c).unwrap();
            let object = json.as_object().unwrap();
            for key in object.keys().filter(|k| *k != "op") {
                assert!(spec.field(key).is_some(), "{}: `{key}` not listed", c.op());
            }
            for field in spec.fields {
                if !object.contains_key(field.name) {
                    assert!(!field.required, "{}: `{}` not written", c.op(), field.name);
                    continue;
                }
                let mut without = object.clone();
                without.remove(field.name);
                let read = serde_json::from_value::<Comando>(without.into());
                assert_eq!(
                    read.is_err(),
                    field.required,
                    "{}: `{}` required = {}",
                    c.op(),
                    field.name,
                    field.required
                );
            }
        }
    }

    #[test]
    fn an_op_outside_the_list_has_no_spec() {
        assert!(command_spec("borrar_objeto").is_none());
        let spec = command_spec("observar").unwrap();
        assert!(spec.field("texto").unwrap().required);
        assert!(spec.field("color").is_none());
    }
}
