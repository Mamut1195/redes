//! Typed errors of the engine (F15-06).
//!
//! Every error the engine or the CLI can end with has one row in [`error_codes!`]: its stable
//! code (`E_*`, the user contract), its exit code and the description `redes esquema` publishes.
//! The envelope's exit code and the catalogue both read that row, so they cannot disagree
//! (RD-T4c). The CLI picks hints by matching [`ErrorCode`], never by parsing the message.

use std::fmt;
use std::path::{Path, PathBuf};

/// Exit codes of the contract; the envelope reads them from here because each error row names one.
pub mod exit {
    pub const OK: i32 = 0;
    pub const ERROR: i32 = 1;
    pub const ARG: i32 = 2;
    pub const STATE: i32 = 3;
    pub const NOT_FOUND: i32 = 4;
    pub const CONFLICT: i32 = 5;
    pub const IO: i32 = 7;
}

macro_rules! error_codes {
    ($($variant:ident => $code:literal, $exit:ident, $description:literal;)*) => {
        /// Stable error code of the contract; `as_str` is what the envelope carries.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum ErrorCode {
            $($variant),*
        }

        impl ErrorCode {
            /// Every code, in catalogue order.
            pub const ALL: &'static [ErrorCode] = &[$(ErrorCode::$variant),*];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(ErrorCode::$variant => $code),*
                }
            }

            pub fn exit_code(self) -> i32 {
                match self {
                    $(ErrorCode::$variant => exit::$exit),*
                }
            }

            /// What the code means, as `redes esquema` publishes it.
            pub fn description(self) -> &'static str {
                match self {
                    $(ErrorCode::$variant => $description),*
                }
            }
        }
    };
}

// Exit codes of codes whose catalogue row disagreed with the binary (E_TOPO_*, E_LAS_*,
// E_ORTOFOTO*) keep what the binary returned: the catalogue was the side that was wrong (D41).
error_codes! {
    ArgMissing => "E_ARG_MISSING", ARG, "falta un argumento requerido";
    ArgInvalid => "E_ARG_INVALID", ARG, "valor de argumento no admitido";
    ProjectNotFound => "E_PROJ_NOT_FOUND", NOT_FOUND, "no hay proyecto resoluble";
    ProjectSchema => "E_PROJ_SCHEMA", NOT_FOUND, "el .redes no es de la versión vigente (redes.project/11): antes de v1 no se convierte; se regenera reimportando la entrega";
    ProjectPathOutside => "E_PROJ_RUTA_FUERA", ERROR, "una ruta que escribe el .redes (biblioteca, elementos[].modelo, elementos[].arbol[].archivos[].ruta) o el biblioteca.json del proyecto (piezas[].archivo) sale de su carpeta: ruta vacía, absoluta, con unidad, UNC o con «..»; no se lee ni se escribe";
    ProjectCopyDamaged => "E_PROJ_COPIA_DANADA", ERROR, "una copia de un elemento fijado (elementos[].arbol[].archivos[]) no tiene el tamaño o la huella BLAKE3 que cita el .redes: cambió después de abrir el proyecto y no se copia a otra carpeta; se restaura la copia (p. ej. desde git, sin core.autocrlf) o se crea el proyecto de nuevo con `proyecto nuevo` e `importar plan` (reimportar sobre el mismo proyecto conserva el elemento fijado). Al abrir no es error, tampoco si la copia falta: el elemento se dibuja con el respaldo de su pieza y `proyecto info` lo avisa en copias_danadas";
    ProjectChangedOnDisk => "E_PROJ_CAMBIO_EN_DISCO", CONFLICT, "guardar: el .redes en disco ya no es la revisión que se abrió (otro proceso lo guardó después); no se escribió nada; el mensaje dice la revisión en disco y la abierta";
    StateNotFound => "E_STATE_NOT_FOUND", NOT_FOUND, "el objeto no existe";
    StateCrsMismatch => "E_STATE_CRS_DISTINTO", STATE, "las dos entregas usan CRS distinto: no se comparan";
    StateDuplicateName => "E_STATE_DUPLICATE_NAME", STATE, "código duplicado";
    StateDuplicateId => "E_STATE_DUPLICATE_ID", STATE, "el .redes repite el id interno de un objeto";
    StateDanglingLink => "E_STATE_TRAMO_SIN_EXTREMO", STATE, "el .redes tiene un tramo vivo cuyo nodo extremo no existe o está dado de baja";
    StatePending => "E_STATE_PENDING", STATE, "quedan objetos sin revisar";
    StateObserved => "E_STATE_OBSERVED", STATE, "quedan objetos observados sin resolver";
    StateReferenced => "E_STATE_REFERENCED", STATE, "borrar dejaría referencias colgando";
    StateOpenRemarks => "E_STATE_OBS_ABIERTAS", STATE, "el objeto tiene observaciones abiertas (al aprobar o reabrir)";
    StateRemarkClosed => "E_STATE_OBS_CERRADA", STATE, "la observación ya estaba cerrada";
    StateRemovalsWithReview => "E_STATE_BAJAS_CON_REVISION", STATE, "reimportar: la entrega ya no trae objetos con revisión; se aceptan con --aceptar-bajas";
    TopoOrphanLink => "E_TOPO_ORPHAN_LINK", STATE, "arco con extremo inexistente";
    TopoSelfLoop => "E_TOPO_SELF_LOOP", STATE, "arco con el mismo nodo en ambos extremos";
    TopoNotConsecutive => "E_TOPO_NO_CONSECUTIVO", STATE, "perfil: los tramos no se siguen en el sentido declarado";
    TopoNoRoute => "E_TOPO_SIN_RUTA", STATE, "perfil: no hay recorrido entre los pozos siguiendo el sentido declarado";
    FormatParse => "E_FMT_PARSE", IO, "archivo ilegible";
    FormatUnsupported => "E_FMT_UNSUPPORTED", IO, "formato no soportado";
    FormatVersion => "E_FMT_VERSION", IO, "el plan no es redes.plan/1 (otra versión, anterior o futura): no se importa";
    FormatField => "E_FMT_CAMPO", IO, "el plan o el lote de comandos usa un campo que no es de su contrato (redes.plan/1, redes.comandos/1): se perdería; el mensaje sugiere o lista los válidos. También un dato del plan sin unidad o sin fuente (ausente, vacía o solo espacios; un adimensional lleva la unidad «-», D146); el mensaje nombra cada objeto y clave. También una clave de implantación de un nodo (cota_implantacion, margen_implantacion en m; talud_corte, talud_relleno en H/V) con otra unidad, un margen negativo o un talud ≤ 0 (D96); el mensaje nombra el objeto y la clave. En redes.catalogo/1, un dato de junta o de brida (D106) sin valor, sin unidad, en otra unidad o sin referencia; el mensaje nombra la fila y la clave";
    FormatNotRedes => "E_FMT_NOT_REDES", IO, "DXF que no exportó Redes (sin capa REDES_INFO): adáptelo con la skill de ingesta";
    IoNotFound => "E_IO_NOT_FOUND", IO, "archivo inexistente";
    IoPermission => "E_IO_PERMISSION", IO, "el sistema negó el permiso para leer o escribir el archivo";
    IoFailed => "E_IO_FALLO", IO, "fallo de lectura o escritura que no es ni archivo inexistente ni permiso denegado (disco lleno, ruta inválida, archivo en uso…); el mensaje trae el del sistema";
    IoLocked => "E_IO_BLOQUEADO", IO, "el mismo dueño retiene más de 10 s el cerrojo de un archivo que varios procesos escriben (esperar mientras el cerrojo pasa de mano no cuenta): el biblioteca.json de una biblioteca, cuyo mensaje nombra su .lock, o el cerrojo del .redes, que cada orden de redes retiene de abrir a guardar (salvo --dry-run) y la app mientras guarda, cuyo mensaje nombra su .cerrojo; una orden larga (hornear, exportar blender, una topografía grande) hace fallar así a otra sobre el mismo .redes: se espera a que termine y se vuelve a correr";
    IoTooLarge => "E_IO_TOO_LARGE", IO, "el .glb pasaría de 4 GB, el máximo del formato: exporte sin terreno o por partes";
    Crs => "E_CRS", ERROR, "CRS ausente, ilegible o fuera de la tabla (EPSG de WGS 84/UTM, SIRGAS 2000 y 1995, MAGNA-SIRGAS y 2018, PSAD56; o cadena PROJ o WKT 1 con datum que llegue a WGS 84), proyecto o DXF en grados, coordenadas que no casan con el CRS declarado, PSAD56 sin la transformación publicada (`transformacion`, --transformacion), una transformación que no hace falta o no está en la tabla, o declarado distinto en el archivo y en --crs";
    CrsOutOfArea => "E_CRS_FUERA_DE_AREA", ERROR, "importar plan, topografía u ortofoto: coordenadas fuera del área de uso de EPSG de la zona UTM declarada, con una zona vecina (6°) de margen al oeste, al este y al otro lado del ecuador: números de otra zona, de otro hemisferio u otro sistema";
    Datum => "E_DATUM", ERROR, "el datum vertical declarado no es el de la red o el terreno del proyecto: Redes no convierte cotas entre datums";
    TopoElevation => "E_TOPO_COTA", STATE, "topografía o nube LAS: una cota de más de 100 000 m en valor absoluto (un «sin dato» no declarado o cotas en otra unidad); no se recorta";
    TopoPoint => "E_TOPO_PUNTO", STATE, "topografía: punto sin número o número repetido";
    TopoCoincident => "E_TOPO_COINCIDENTES", STATE, "topografía: dos puntos del TIN en la misma planta con distinta cota";
    TopoReference => "E_TOPO_REFERENCIA", STATE, "topografía: una línea de quiebre, el contorno o un hueco cita un punto que no existe o de una clase que no vale ahí";
    TopoGeometry => "E_TOPO_GEOMETRIA", STATE, "topografía: línea o polígono corto, que se corta a sí mismo, hueco fuera del contorno o líneas de quiebre que se cruzan";
    TopoGrid => "E_TOPO_MALLA", STATE, "topografía: malla de elevación incoherente (filas × columnas ≠ valores, celda no positiva) o demasiado grande";
    TopoTooLarge => "E_TOPO_GRANDE", STATE, "topografía: más puntos de los que entran al TIN (50 millones); se parte por zonas o se aligera en origen";
    TopoEmpty => "E_TOPO_VACIA", STATE, "topografía: menos de 3 puntos entran al TIN, o no queda ningún triángulo";
    TinInvalid => "E_TIN_INVALIDO", ERROR, "el terreno guardado junto al .redes (o el que se importa) es incoherente: índices fuera de rango, tamaños que no casan o más puntos de los admitidos";
    NonFiniteValue => "E_VALOR_NO_FINITO", ERROR, "un número no finito (NaN o infinito) en lo que se guarda o se lee; no se escribe";
    LasFormat => "E_LAS_FORMATO", ERROR, "nube LAS ilegible o fuera del estándar ASPRS que lee Redes (versiones 1.2–1.4, formatos de punto 0–10), cabecera incoherente o archivo cortado";
    LasCompressed => "E_LAS_LAZ", ERROR, "nube LAZ (comprimida): se descomprime fuera de Redes (PDAL, laszip) y se importa el .las";
    LasNoClasses => "E_LAS_SIN_CLASES", ERROR, "nube LAS sin ningún punto de las clases pedidas (2, suelo, por omisión): Redes no clasifica la nube";
    CatalogueMissing => "E_CATALOGO_FALTA", ERROR, "catálogo: falta un dato del contrato redes.catalogo/1, o un tubo no publica ni espesor ni diámetro interior; el mensaje dice cuál y en qué DN (lo que el fabricante no publica se declara no_publicado)";
    CatalogueValue => "E_CATALOGO_VALOR", ERROR, "catálogo: valor fuera de la lista del contrato o incoherente (no positivo, interior mayor que el exterior, bocas que no son las del accesorio)";
    CatalogueDuplicate => "E_CATALOGO_DUPLICADO", ERROR, "catálogo: dos filas de tubo con el mismo DN y clase";
    CatalogueNetwork => "E_CATALOGO_RED", ERROR, "catálogo: declara \"red\" y --red pide otra (importar catalogo, biblioteca hornear --catalogo; --red es agua por defecto en hornear)";
    CatalogueAssignment => "E_CATALOGO_ASIGNACION", ERROR, "catálogo: la zona no está declarada en el plan, o un tramo o accesorio de --tramos (o que nombra su catálogo en el plan) no existe, es de otra red o declara otro material";
    CatalogueInvalid => "E_CATALOGO_INVALIDO", ERROR, "el archivo de --catalogo no es un redes.catalogo/1 válido, o --red no es agua ni saneamiento";
    Orthophoto => "E_ORTOFOTO", ERROR, "importar ortofoto: la imagen no se lee (no es PNG, JPEG ni TIFF de 8 o 16 bits por canal, un TIFF YCbCr que no es de 8 bits con compresión JPEG, o está dañada); conviértala fuera de la app (gdal_translate)";
    OrthophotoGeoref => "E_ORTOFOTO_GEORREF", ERROR, "importar ortofoto: sin georreferencia (ni world file junto a la imagen o en --world, ni etiquetas GeoTIFF) o con una ilegible o degenerada; no se supone";
    OrthophotoTooLarge => "E_ORTOFOTO_GRANDE", ERROR, "importar ortofoto: la imagen (o su remuestreo al CRS del proyecto) pasa de 600 millones de píxeles; pártala en hojas o bájele la resolución en origen";
    OrthophotoInvalid => "E_ORTOFOTO_INVALIDA", ERROR, "el archivo de la ortofoto junto al .redes (redes.ortofoto/1) falta, está dañado o es de otra; el proyecto abre sin ella y se vuelve a importar";
    Zone => "E_ZONA", ERROR, "plan: zona sin nombre, repetida, sin códigos ni polígono, con los dos o con un polígono de menos de 3 vértices";
    SurfaceMissing => "E_SUPERFICIE_NO_EXISTE", ERROR, "superficie: no hay ninguna con ese nombre (el mensaje lista las del proyecto)";
    SurfaceName => "E_SUPERFICIE_NOMBRE", ERROR, "superficie: nombre vacío, de más de 64 caracteres o con caracteres de control, o dos superficies con el mismo nombre en el .redes";
    SurfaceAmbiguous => "E_SUPERFICIE_AMBIGUA", ERROR, "superficie: el proyecto tiene varias y ninguna es la de referencia; importar topografia necesita --superficie";
    SurfaceMerge => "E_SUPERFICIE_AGREGAR", ERROR, "importar topografia --agregar: la superficie no guarda los puntos de su levantamiento, una de las dos es una malla de elevación o las dos traen contorno";
    SharedLibrary => "E_BIBLIOTECA_COMPARTIDA", ERROR, "--catalogo hornea en la biblioteca compartida y no se indicó ninguna (--compartida o $REDES_BIBLIOTECA), se pidió --sin-compartida o su biblioteca.json no se puede leer";
    LibrarySchema => "E_BIB_SCHEMA", ERROR, "el biblioteca.json del proyecto no es redes.biblioteca.proyecto/1 (redes.biblioteca/1 es el manifiesto de un elemento, D135; sin conversión)";
    LibraryElementInvalid => "E_BIB_ELEMENTO_INVALIDO", ERROR, "biblioteca validar: el elemento.json no cumple redes.biblioteca/1 (esquema, campo obligatorio que falta o vacío, campo ajeno, id o versión distintos de la carpeta <familia>/<nombre>/<MAYOR.MENOR>, nivel, familia, licencia, ficha, parámetros, archivo nombrado que no está, o triángulos declarados distintos de los medidos); el mensaje nombra el archivo y el campo";
    LibraryUnits => "E_BIB_UNIDADES", ERROR, "biblioteca validar: el elemento no está en metros (unidades distinto de \"m\") o una conexión cae a más de 1 cm fuera de la caja de su .glb";
    LibraryConnection => "E_BIB_CONEXION", ERROR, "biblioteca validar: una conexión del elemento sin nombre o con nombre repetido, con eje no unitario, sin DN o con una unión fuera de la lista (brida, espiga, campana, rosca, soldada)";
    LibraryPathOutside => "E_BIB_RUTA_FUERA", ERROR, "biblioteca validar: una ruta que nombra el elemento.json (modelo, modelo_simple, origen.fuente) o un archivo de su carpeta sale de la carpeta del elemento: ruta absoluta, con unidad, UNC, con «..» o un enlace que lleva fuera (se comprueba la ruta canónica); no se lee";
    LibraryFileNotAdmitted => "E_BIB_ARCHIVO_NO_ADMITIDO", ERROR, "biblioteca validar: la carpeta del elemento trae un archivo fuera de la lista blanca (.json, .glb, .txt y .md, y en fuente/ también .blend, .sc y .py); un elemento solo trae datos y nada de lo que trae se ejecuta al validar";
    LibraryElementTooLarge => "E_BIB_ELEMENTO_GRANDE", ERROR, "biblioteca validar: el elemento.json pasa de 8 MB, su .glb de 64 MB o la carpeta de 256 MB, o el .glb pide medir más de 2 millones de triángulos o leer más de 128 MB de accesores (nodos o primitivas que repiten uno grande); no se lee entero";
    LibraryVersionPublished => "E_BIB_VERSION_PUBLICADA", CONFLICT, "biblioteca importar --elemento: la capa ya tiene esa versión del elemento con otro contenido; una versión publicada no se toca: publique otra MAYOR.MENOR (D140). Si el contenido es el mismo, no es error: no se copia nada. biblioteca fijar o un lote con asignar_elemento: la huella pedida no es la del manifiesto de esa versión en la capa (sus bytes cambiaron); el proyecto no cambia";
    LibraryReference => "E_BIB_REFERENCIA", ERROR, "biblioteca validar, resolver, arbol o fijar: un componente o una unión del elemento no se sostiene: referencia mal formada ([capa/]familia/nombre@MAYOR[.MENOR]), elemento o versión que no está en las capas encendidas, componente de nivel mayor que el elemento que lo usa, parámetro que el componente no declara o fuera de sus valores o de su rango (nunca se ajusta), cantidad 0 o distinta del número de instancias, instancia con posición no finita o giro no unitario, o unión que nombra una parte o una conexión que no hay; el mensaje nombra el archivo y el campo. En fijar, también la versión sin menor (se fija una exacta), sin capas una referencia que el proyecto no tiene fijada, y los parámetros de un nodo fuera de lo que declara el elemento: el mensaje nombra el elemento y el nodo";
    LibraryCycle => "E_BIB_CICLO", ERROR, "biblioteca resolver o arbol: el árbol de un ensamble vuelve a un elemento que ya lo contiene (A usa B y B usa A); el mensaje nombra los elementos del ciclo";
    LibraryAssemblyTooLarge => "E_BIB_ENSAMBLE_GRANDE", ERROR, "biblioteca resolver o arbol: el ensamble pasa de 6 niveles de referencias o de 10⁶ instancias resueltas (cantidad de cada componente por la de su padre, hasta las piezas base); se rechaza antes de armarlo (D129)";
    LibraryStrict => "E_BIB_ESTRICTO", ERROR, "biblioteca validar --estricto: el elemento o la capa no tienen errores pero sí avisos (W_*), y en modo estricto un aviso falla; así se valida la capa oficial en el CI (F25-12). Con --indexar no se escribe el índice";
    LibraryLayer => "E_BIB_CAPA", ARG, "biblioteca importar --elemento o lista --capa: la capa pedida no tiene carpeta (empresa sin $REDES_BIBLIOTECA; usuario sin $REDES_BIBLIOTECA_USUARIO ni %APPDATA%) o la oficial está apagada con --sin-oficial (D142)";
    RecipeInvalid => "E_RECETA_INVALIDA", ERROR, "la receta no es redes.receta/1, no se llama X.receta.json o le falta su guion X.py";
    ParameterMissing => "E_PARAMETRO_FALTANTE", ERROR, "un juego de parámetros no trae todos los datos de la receta: no se hornea ni se rellena";
    BlenderNotFound => "E_BLENDER_NO_ENCONTRADO", ERROR, "hacía falta Blender (piezas sin hornear, la escena de exportar blender o el IFC de exportar ifc) y no se encontró (--blender, $REDES_BLENDER, instalación estándar o PATH); no se escribió nada";
    BakeFailed => "E_HORNEADO_FALLIDO", ERROR, "Blender salió con error o no escribió todo (las piezas de hornear, el .blend de exportar blender o el .ifc de exportar ifc); la caché y la salida quedan como estaban";
    IfcOpenShellNotFound => "E_IFCOPENSHELL_NO_ENCONTRADO", ERROR, "exportar ifc: el Python de Blender no importa IfcOpenShell (ni el de la extensión Bonsai ni el de --ifcopenshell / $REDES_IFCOPENSHELL); no se escribió nada";
    BreakdownInvalid => "E_DESPIECE_INVALIDO", ERROR, "el despiece que escribió la receta no cumple su contrato (componente sin declarar, otra unidad o cantidad imposible)";
    GlbInvalid => "E_GLB_INVALIDO", ERROR, "el .glb no se puede medir o leer como modelo de Redes";
    GlbShort => "E_GLB_CORTO", ERROR, "el .glb es más corto que su cabecera";
    GlbMagic => "E_GLB_MAGIA", ERROR, "el archivo no empieza como un .glb (glTF binario)";
    GlbVersion => "E_GLB_VERSION", ERROR, "el .glb no es glTF 2";
    GlbTruncated => "E_GLB_TRUNCADO", ERROR, "el .glb está cortado: un bloque declara más bytes de los que trae";
    GlbJson => "E_GLB_JSON", ERROR, "el JSON del .glb es ilegible o incoherente (accesores, vistas o nodos fuera de rango)";
    GlbPositions => "E_GLB_POSICIONES", ERROR, "una malla del .glb sin posiciones de vértices legibles";
    GlbNoMeshes => "E_GLB_SIN_MALLAS", ERROR, "el .glb no trae ninguna malla";
    GlbCycle => "E_GLB_CICLO", ERROR, "los nodos del .glb forman un ciclo";
    PipeNoBody => "E_TUBO_SIN_CUERPO", ERROR, "el modelo del tubo no trae el cuerpo que se estira a lo largo del tramo";
    PipeNoAnchors => "E_TUBO_SIN_ANCLAS", ERROR, "el modelo del tubo no trae sus dos anclas de extremo";
    PipeNoLength => "E_TUBO_SIN_LARGO", ERROR, "las anclas del modelo del tubo están en el mismo punto: no hay largo que estirar";
    FamilyRegistry => "E_REGISTRO_FAMILIAS", ERROR, "el registro de familias (redes.familias/1, embebido en Redes) es ilegible o incoherente: campo desconocido (también un valor por omisión: el registro no trae diseño), unidad, tipo o grupo fuera de la lista, clave o prefijo repetido, o un subtipo que pide un atributo que la familia no declara";
    Internal => "E_INTERNO", ERROR, "fallo interno de Redes: un caso que el código da por imposible; repórtelo con la salida completa";
}

impl ErrorCode {
    /// The code an envelope carries back into the typed code; `None` for warnings and codes the
    /// contract does not know.
    pub fn from_code(code: &str) -> Option<ErrorCode> {
        ErrorCode::ALL.iter().copied().find(|c| c.as_str() == code)
    }

    /// The code of a failed read or write, by what the operating system said.
    pub fn of_io(kind: std::io::ErrorKind) -> ErrorCode {
        match kind {
            std::io::ErrorKind::NotFound => ErrorCode::IoNotFound,
            std::io::ErrorKind::PermissionDenied => ErrorCode::IoPermission,
            _ => ErrorCode::IoFailed,
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An error of the engine: its code, what happened in Spanish (user contract) and context.
#[derive(Clone, Debug, PartialEq)]
pub enum RedesError {
    /// Reading or writing a file failed; the code says why (not found, permission, other).
    Io {
        code: ErrorCode,
        path: Option<PathBuf>,
        detail: String,
    },
    /// The input or the project state breaks the contract.
    Rejected {
        code: ErrorCode,
        message: String,
        hint: Option<String>,
    },
}

impl RedesError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> RedesError {
        RedesError::Rejected {
            code,
            message: message.into(),
            hint: None,
        }
    }

    /// A failed read or write with no path worth naming (the system message already has it).
    pub fn io(error: &std::io::Error) -> RedesError {
        RedesError::Io {
            code: ErrorCode::of_io(error.kind()),
            path: None,
            detail: error.to_string(),
        }
    }

    /// A failed read or write of `path`.
    pub fn io_at(path: &Path, error: &std::io::Error) -> RedesError {
        RedesError::Io {
            code: ErrorCode::of_io(error.kind()),
            path: Some(path.to_path_buf()),
            detail: error.to_string(),
        }
    }

    pub fn code(&self) -> ErrorCode {
        match self {
            RedesError::Io { code, .. } | RedesError::Rejected { code, .. } => *code,
        }
    }

    pub fn exit_code(&self) -> i32 {
        self.code().exit_code()
    }

    pub fn path(&self) -> Option<&Path> {
        match self {
            RedesError::Io { path, .. } => path.as_deref(),
            RedesError::Rejected { .. } => None,
        }
    }

    pub fn hint(&self) -> Option<&str> {
        match self {
            RedesError::Rejected { hint, .. } => hint.as_deref(),
            RedesError::Io { .. } => None,
        }
    }

    /// The text after the code.
    pub fn message(&self) -> String {
        match self {
            RedesError::Io {
                path: Some(path),
                detail,
                ..
            } => format!("{}: {detail}", path.display()),
            RedesError::Io { detail, .. } => detail.clone(),
            RedesError::Rejected { message, .. } => message.clone(),
        }
    }

    pub fn with_hint(self, hint: impl Into<String>) -> RedesError {
        match self {
            RedesError::Rejected { code, message, .. } => RedesError::Rejected {
                code,
                message,
                hint: Some(hint.into()),
            },
            io => io,
        }
    }

    /// The same error with `context` before its message (`E_CRS: plan.json: …`).
    pub fn context(self, context: impl fmt::Display) -> RedesError {
        self.map_message(|m| format!("{context}: {m}"))
    }

    /// The same error and code with its message rewritten (the path of an IO error stays).
    pub fn map_message(self, rewrite: impl FnOnce(String) -> String) -> RedesError {
        match self {
            RedesError::Rejected {
                code,
                message,
                hint,
            } => RedesError::Rejected {
                code,
                message: rewrite(message),
                hint,
            },
            RedesError::Io { code, path, detail } => RedesError::Io {
                code,
                path,
                detail: rewrite(detail),
            },
        }
    }
}

impl fmt::Display for RedesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for RedesError {}

/// `redes_err!(Crs, "EPSG:{code} no está en la tabla")`: a [`RedesError`] with that code and the
/// formatted message.
#[macro_export]
macro_rules! redes_err {
    ($code:ident, $($message:tt)+) => {
        $crate::error::RedesError::new($crate::error::ErrorCode::$code, format!($($message)+))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_keeps_the_code_before_the_message() {
        let e = redes_err!(Crs, "EPSG:{} no está", 4326);
        assert_eq!(e.to_string(), "E_CRS: EPSG:4326 no está");
        assert_eq!(e.code(), ErrorCode::Crs);
    }

    #[test]
    fn io_kinds_get_their_own_code() {
        let path = Path::new("x.redes");
        let not_found = std::io::Error::from(std::io::ErrorKind::NotFound);
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let other = std::io::Error::from(std::io::ErrorKind::StorageFull);
        assert_eq!(
            RedesError::io_at(path, &not_found).code(),
            ErrorCode::IoNotFound
        );
        assert_eq!(RedesError::io(&denied).code(), ErrorCode::IoPermission);
        assert_eq!(RedesError::io(&other).code(), ErrorCode::IoFailed);
        assert!(
            RedesError::io_at(path, &not_found)
                .to_string()
                .starts_with("E_IO_NOT_FOUND: x.redes: ")
        );
        assert_eq!(RedesError::io_at(path, &denied).path(), Some(path));
    }

    #[test]
    fn every_code_reads_back_and_is_unique() {
        for code in ErrorCode::ALL {
            assert_eq!(ErrorCode::from_code(code.as_str()), Some(*code));
            assert!(code.as_str().starts_with("E_"), "{code}");
            assert!(!code.description().is_empty(), "{code}");
        }
        assert_eq!(ErrorCode::from_code("W_OBJETO_DESCARTADO"), None);
    }

    #[test]
    fn exit_codes_follow_the_contract_areas() {
        assert_eq!(ErrorCode::ArgMissing.exit_code(), exit::ARG);
        assert_eq!(ErrorCode::ProjectSchema.exit_code(), exit::NOT_FOUND);
        assert_eq!(ErrorCode::StateNotFound.exit_code(), exit::NOT_FOUND);
        assert_eq!(ErrorCode::TopoPoint.exit_code(), exit::STATE);
        assert_eq!(ErrorCode::FormatParse.exit_code(), exit::IO);
        assert_eq!(ErrorCode::IoPermission.exit_code(), exit::IO);
        assert_eq!(ErrorCode::LasFormat.exit_code(), exit::ERROR);
    }

    #[test]
    fn context_and_hint_survive() {
        let e = redes_err!(Crs, "sin CRS")
            .context("plan.json")
            .with_hint("declare --crs");
        assert_eq!(e.to_string(), "E_CRS: plan.json: sin CRS");
        assert_eq!(e.hint(), Some("declare --crs"));
        assert!(e.exit_code() != 0);
    }
}
