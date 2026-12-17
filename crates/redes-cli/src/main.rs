//! CLI de **Redes**: visor 3D de redes ya diseñadas.
//!
//! No calcula ingeniería. Importa lo que producen otras aplicaciones, lo deja revisar y aprobar,
//! y lo devuelve al CAD. Toda salida es un sobre JSON `redes.envelope/1`.

// F15-10: a malformed input or a poisoned lock never panics outside the tests; F15-10b: nor
// does an internal invariant (`unreachable!`).
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable
    )
)]

mod acta;
mod aplicar;
mod assembly;
mod cantidades;
mod crear;
mod diff;
mod element_check;
mod exportar;
mod exportar_blender;
mod exportar_ifc;
mod ficha;
mod fijar;
mod historial;
mod hornear;
mod layers;
mod limpiar;
mod loose_element;
mod objeto_ver;
mod observaciones;
mod perfil;
mod reimportar;
mod superficie;
mod svg;
mod terreno;
mod validar;
mod vista;

use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{Args, CommandFactory, Parser, Subcommand};
use redes_core::api::familias::caps;
use redes_core::api::{
    self, Comando, Diagnostic, ENGINE_VERSION, ENVELOPE_SCHEMA, Envelope, ErrorCode, Project,
    RedesError, Severity, journal_identity, redes_err,
};
use serde_json::json;

#[derive(Parser)]
#[command(
    name = "redes",
    version,
    about = "Redes — visor 3D de redes de agua potable y alcantarillado (CLI para IA y humanos)",
    long_about = "Importa modelos de otras aplicaciones, los deja revisar y aprobar en 3D, y los\nentrega en DXF para el detallado. No calcula hidráulica, hidrología ni movimientos de tierra:\nesos números vienen en el archivo de origen y se muestran con su procedencia."
)]
struct Cli {
    /// Proyecto (`*.redes`). Si se omite: $REDES_PROJECT o búsqueda ascendente.
    #[arg(
        short = 'p',
        long,
        global = true,
        env = "REDES_PROJECT",
        value_name = "ARCHIVO"
    )]
    project: Option<PathBuf>,

    #[arg(long, global = true)]
    pretty: bool,

    /// Valida y reporta sin escribir.
    #[arg(long, global = true)]
    dry_run: bool,

    #[arg(long, global = true)]
    quiet: bool,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Introspección: familias, comandos y códigos de error.
    Esquema {
        #[arg(long)]
        familia: Option<String>,
    },
    /// Alias de `esquema`.
    Capacidades,
    /// Aplica un lote de comandos `redes.comandos/1`: todos o ninguno (los `op`, en `redes esquema`).
    Aplicar(aplicar::AplicarArgs),
    /// Ficha de referencia (D20) de una familia y subtipo: ruta y estado de revisión.
    Ficha {
        /// Clave de la familia del registro (p. ej. saneamiento.pozo).
        familia: String,
        /// Subtipo del registro (p. ej. inspeccion); sin él, la ficha de toda la familia.
        subtipo: Option<String>,
        /// Carpeta de las fichas; por defecto docs/familias/fichas junto al ejecutable o en la
        /// carpeta actual y sus padres.
        #[arg(long)]
        fichas: Option<PathBuf>,
    },
    Proyecto {
        #[command(subcommand)]
        cmd: ProyectoCmd,
    },
    /// Entrada de datos desde otras aplicaciones.
    Importar {
        #[command(subcommand)]
        cmd: ImportarCmd,
    },
    /// Consulta y revisión de objetos.
    Objeto {
        #[command(subcommand)]
        cmd: ObjetoCmd,
    },
    /// Salida hacia CAD y SIG.
    Exportar {
        #[command(subcommand)]
        cmd: exportar::ExportarCmd,
    },
    /// Biblioteca de modelos 3D (piezas hechas en Blender).
    Biblioteca {
        #[command(subcommand)]
        cmd: BibliotecaCmd,
    },
    /// Listado de cantidades: objetos, longitudes, volúmenes y pesos, con su procedencia.
    ///
    /// No valora: emite cantidades. La hoja de precios es de otra aplicación.
    Cantidades(cantidades::CantidadesArgs),
    /// Perfil longitudinal de un colector (SVG y JSON): rasante, solera, clave, pozos, DN y pendiente.
    Perfil(perfil::PerfilArgs),
    /// Acta de revisión: estados y observaciones en CSV (Excel) o HTML imprimible (F13-04).
    Acta(acta::ActaArgs),
    /// Vista 3D del modelo en SVG (sin GPU, apta para agentes).
    Vista(vista::VistaArgs),
    /// Validación geométrica de la red importada: informe de hallazgos (no es hidráulica ni norma).
    Validar(validar::ValidarArgs),
    /// Superficies del proyecto (F21-07): terreno existente, proyectado, ampliaciones. Una es la
    /// de referencia (cotas, validar, rasante del perfil, sombreado); las demás solo se dibujan
    /// y se perfilan. Se importan con `importar topografia --superficie <nombre>`.
    Superficie {
        #[command(subcommand)]
        cmd: superficie::SuperficieCmd,
    },
    /// Terreno de referencia: su aspecto en las vistas (`vista_terreno`), como la pestaña Terreno
    /// de la app. Solo presentación: no cambia ninguna cota (D21).
    Terreno {
        #[command(subcommand)]
        cmd: terreno::TerrenoCmd,
    },
}

#[derive(Subcommand)]
enum ProyectoCmd {
    /// Crea un proyecto vacío.
    Nuevo {
        #[arg(long)]
        nombre: String,
        /// Obligatorio: CRS proyectado en metros (código EPSG, cadena PROJ o WKT). Nunca se supone.
        #[arg(long)]
        crs: Option<String>,
        #[arg(long)]
        salida: Option<PathBuf>,
    },
    /// Crea el proyecto de demostración (red pequeña).
    Demo {
        #[arg(long)]
        salida: Option<PathBuf>,
    },
    /// Crea la ciudad de demostración: topografía montañosa, calles, manzanas y redes.
    Ciudad {
        #[arg(long)]
        salida: Option<PathBuf>,
    },
    /// Plantilla: terreno y tres pozos con sus colectores, para empezar a dibujar.
    Plantilla {
        #[arg(long)]
        salida: Option<PathBuf>,
    },
    /// Cadena completa: captación, conducción, planta, reservorio, distribución y alcantarillado.
    Cadena {
        #[arg(long)]
        salida: Option<PathBuf>,
        /// Pinta una ortofoto SINTÉTICA de la demo (no es una fotografía) a estos m/px, la deja
        /// junto al proyecto (`<nombre>.ortofoto-sintetica.png` y `.pgw`) y la importa (F21-03).
        #[arg(long)]
        ortofoto_sintetica: Option<f64>,
        /// Llama «existente» al terreno y le suma una superficie «proyectada» SINTÉTICA (plataforma
        /// de la planta y vía de acceso con sus taludes; no es un diseño) para ver dos superficies
        /// (F21-07).
        #[arg(long)]
        superficie_proyectada_sintetica: bool,
    },
    /// Catálogo completo: una muestra de **todas** las familias del registro, en rejilla.
    ///
    /// Sirve como prueba de cobertura: si una familia no dibuja, se ve aquí.
    CatalogoTotal {
        #[arg(long)]
        salida: Option<PathBuf>,
    },
    /// Catálogo de piezas: una muestra de cada familia para ver el detalle de cerca.
    Catalogo {
        #[arg(long)]
        salida: Option<PathBuf>,
    },
    /// Resumen del proyecto.
    Info,
    /// El journal, la entrada más nueva primero: revisión, fecha UTC, usuario (solo si el journal
    /// lo anotó, D2), `op` y el comando completo, que se pega tal cual en un lote
    /// `redes.comandos/1`. Solo lee.
    Historial {
        /// Solo las entradas de este objeto, las del «Historial» de su ficha en la app; también de
        /// un código que ya no está en el proyecto.
        #[arg(long)]
        codigo: Option<String>,
        /// Cuántas entradas, las más nuevas; mayor que 0.
        #[arg(long, default_value_t = historial::DEFAULT_LIMIT, allow_negative_numbers = true)]
        limite: i64,
    },
    /// Compara dos entregas: altas, bajas y cambios por objeto (emparejados por código).
    Diff {
        /// Entrega anterior.
        #[arg(long = "a")]
        a: PathBuf,
        /// Entrega nueva.
        #[arg(long = "b")]
        b: PathBuf,
        /// Movimiento en planta que se ignora (m).
        #[arg(long, default_value_t = 0.01)]
        tolerancia_pos: f64,
        /// Solo cambios de `diseno` o de `revision` (estado, nota).
        #[arg(long)]
        solo: Option<String>,
        /// Escribe una fila por cambio en CSV (BOM y `;`).
        #[arg(long)]
        salida: Option<PathBuf>,
    },
    /// Cierra la revisión del proyecto: falla si quedan objetos pendientes (`E_STATE_PENDING`) u
    /// observados sin resolver (`E_STATE_OBSERVED`).
    Aprobar,
}

/// The delivery's CRS when the file does not declare it (F21-10).
#[derive(clap::Args, Clone, Default)]
pub struct SourceCrsArgs {
    /// CRS de la entrega si el archivo no lo declara: código EPSG (EPSG:24877), cadena PROJ o
    /// WKT. Si lo declara y es otro, error: no se elige uno en silencio.
    #[arg(long)]
    pub crs: Option<String>,
    /// Transformación de datum publicada (EPSG:3990…), obligatoria desde o hacia PSAD56.
    #[arg(long)]
    pub transformacion: Option<String>,
    /// Época de las coordenadas en año decimal (2016.43) si el archivo no la declara. Queda en
    /// `fuentes[].epoca`; una entrega en otra época que las del proyecto da W_EPOCA_DISTINTA.
    #[arg(long)]
    pub epoca: Option<f64>,
}

impl SourceCrsArgs {
    pub fn source(&self) -> api::importar::SourceCrs {
        api::importar::SourceCrs {
            crs: self.crs.clone(),
            transformation: self.transformacion.clone(),
            epoch: self.epoca,
            keep_project_crs: false,
        }
    }
}

/// Umbrales del informe de calidad del levantamiento (F21-04): convenciones de revisión, no norma.
#[derive(Args, Clone, Copy)]
pub struct QualityArgs {
    /// Lado de triángulo (m) por encima del cual la zona cuenta como escasa de puntos.
    #[arg(long, default_value_t = api::terreno::calidad::DEFAULT_MAX_EDGE_M)]
    pub lado_max: f64,
    /// Salto (m) sobre o bajo todos los vecinos que marca un vértice como posible espiga.
    #[arg(long, default_value_t = api::terreno::calidad::DEFAULT_SPIKE_M)]
    pub espiga: f64,
    /// Distancia en planta (m) por debajo de la cual dos vértices con distinta cota son el mismo sitio.
    #[arg(long, default_value_t = api::terreno::calidad::DEFAULT_SAME_PLACE_M)]
    pub tolerancia_planta: f64,
    /// Lado (m) de las celdas donde se cuenta la densidad de puntos.
    #[arg(long, default_value_t = api::terreno::calidad::DEFAULT_DENSITY_CELL_M)]
    pub celda_densidad: f64,
}

impl QualityArgs {
    pub fn options(&self) -> Result<api::terreno::calidad::QualityOptions, RedesError> {
        api::terreno::calidad::QualityOptions {
            max_edge_m: self.lado_max,
            spike_m: self.espiga,
            same_place_m: self.tolerancia_planta,
            density_cell_m: self.celda_densidad,
        }
        .checked()
    }
}

/// What `importar topografia` asks of a LAS cloud (F21-06d); a `redes.topografia/1` refuses them.
#[derive(clap::Args, Debug, Clone)]
pub struct CloudArgs {
    /// Clases ASPRS de la nube que entran como terreno, separadas por comas (2 = suelo). Solo
    /// para LAS.
    #[arg(long, value_delimiter = ',')]
    pub clases: Vec<u8>,
    /// Aligera la nube: conserva el punto más cercano al centro de cada celda de este lado en
    /// metros. Nunca se aplica sin pedirlo; queda en el sobre y en `fuentes`. Solo para LAS.
    #[arg(long)]
    pub paso: Option<f64>,
    /// Con --paso, conserva el punto más bajo de cada celda en vez del más cercano al centro.
    /// Solo para LAS.
    #[arg(long, requires = "paso")]
    pub paso_mas_bajo: bool,
    /// Deja fuera los puntos con la bandera de solape (overlap, LAS 1.4). Sin ella se conservan
    /// y el sobre los cuenta. Solo para LAS.
    #[arg(long)]
    pub sin_solape: bool,
    /// Datum vertical de la nube si no lo declara: egm2008, egm96, elipsoidal, nivelacion_igm o
    /// no_declarado. Solo para LAS.
    #[arg(long)]
    pub datum_vertical: Option<String>,
}

impl CloudArgs {
    pub fn options(&self) -> Result<redes_core::api::importar::LasOptions, String> {
        let vertical_datum = match self.datum_vertical.as_deref() {
            None => None,
            Some(key) => Some(serde_json::from_value(json!(key)).map_err(|_| {
                format!(
                    "--datum-vertical «{key}»: se espera {}",
                    redes_core::api::terreno::VerticalDatum::keys_listed()
                )
            })?),
        };
        Ok(redes_core::api::importar::LasOptions {
            classes: (!self.clases.is_empty()).then(|| self.clases.clone()),
            step_m: self.paso,
            thinning_rule: if self.paso_mas_bajo {
                redes_core::api::importar::ThinningRule::Lowest
            } else {
                redes_core::api::importar::ThinningRule::NearestCentre
            },
            exclude_overlap: self.sin_solape,
            vertical_datum,
        })
    }
}

#[derive(Subcommand)]
enum ImportarCmd {
    /// Plan JSON (`redes.plan/1`), el contrato que produce la skill de ingesta.
    Plan {
        #[arg(long)]
        archivo: PathBuf,
        #[command(flatten)]
        crs: SourceCrsArgs,
        /// Voltea las aristas de los triángulos planos del `terreno` que trae el plan (terrazas
        /// falsas de curvas de nivel), como `importar topografia --sin-terrazas`, antes de que
        /// los nodos lean de él su cota de terreno: no mueve puntos. Queda en `fuentes` (F21-08c).
        #[arg(long)]
        sin_terrazas: bool,
        /// Apaga la capa oficial de la biblioteca al buscar los `elemento` del plan (nunca en el
        /// proyecto; D142).
        #[arg(long)]
        sin_oficial: bool,
    },
    /// DXF exportado por Redes (capa `REDES_INFO`). Un DXF de otra aplicación se adapta con la
    /// skill `skills/redes-ingesta` y entra como plan.
    Dxf {
        #[arg(long)]
        archivo: PathBuf,
        #[command(flatten)]
        crs: SourceCrsArgs,
    },
    /// Topografía `redes.topografia/1` (D18): puntos clasificados, líneas de quiebre, contorno,
    /// huecos y malla de elevación. La escribe un agente con la skill `skills/redes-ingesta`
    /// (references/topografia.md) a partir del levantamiento; aquí se valida y se triangula. El
    /// sobre trae `calidad` (duplicados, triángulos largos, espigas, densidad) con avisos `W_TOPO_*`.
    ///
    /// Sin --superficie reemplaza la superficie de referencia (o crea la primera, con el nombre
    /// del archivo); con --superficie crea o reemplaza esa (F21-07). --agregar suma los puntos a
    /// los de la superficie y vuelve a triangular la unión.
    ///
    /// También lee nubes LAS 1.2–1.4 (ASPRS, formatos de punto 0 a 10) ya clasificadas: entran
    /// los puntos de --clases (2, suelo, por omisión) y nunca los retenidos; la app no clasifica.
    /// El CRS sale de la nube (WKT o claves GeoTIFF) o de --crs. LAZ se descomprime fuera
    /// (F21-06d, references/topografia.md).
    Topografia {
        #[arg(long)]
        archivo: PathBuf,
        #[command(flatten)]
        crs: SourceCrsArgs,
        #[command(flatten)]
        calidad: QualityArgs,
        #[command(flatten)]
        nube: CloudArgs,
        /// Superficie que crea o reemplaza (p. ej. `existente`, `proyectada`).
        #[arg(long)]
        superficie: Option<String>,
        /// Agrega los puntos a los de la superficie en vez de reemplazarla; los números de punto
        /// no se pueden repetir.
        #[arg(long)]
        agregar: bool,
        /// Voltea las aristas de los triángulos planos (terrazas falsas de un TIN de curvas de
        /// nivel) donde hay otra triangulación de los mismos puntos: no añade ni mueve puntos ni
        /// toca los quiebres, cambia la interpolación entre curvas. Queda en `fuentes` (F21-08).
        #[arg(long)]
        sin_terrazas: bool,
    },
    /// Catálogo del fabricante `redes.catalogo/1` (D22): diámetros, espesores, clases, juntas,
    /// deflexión, radio de curvatura y accesorios por DN. Lo escribe un agente con la skill
    /// `skills/redes-catalogo`; aquí se valida sin inventar y se asigna como dice la entrega:
    /// a la red y su material, a una zona del plan o a unos tramos. Un tramo toma el catálogo de
    /// su tramo, si no el de su zona y si no el de su red y material (F20-00e).
    Catalogo {
        #[arg(long)]
        archivo: PathBuf,
        /// Red que usa el catálogo: `agua` o `saneamiento`.
        #[arg(long)]
        red: String,
        /// Zona declarada en el plan (`zonas[].nombre`) cuyos tramos y accesorios lo usan.
        #[arg(long, conflicts_with = "tramos")]
        zona: Option<String>,
        /// Códigos de los tramos (y accesorios) que lo usan, separados por comas.
        #[arg(long, value_delimiter = ',')]
        tramos: Vec<String>,
    },
    /// Ortofoto sobre el terreno (F21-03): PNG o JPEG con su world file (.pgw, .jgw, .wld) o un
    /// GeoTIFF con sus etiquetas, en el CRS que se declare (nunca se supone, D25). Se coloca al
    /// norte en el CRS del proyecto (remuestreada si viene en otro o girada) y se guarda en
    /// teselas junto al `.redes`. Solo se dibuja: alturas, perfil, validar, cantidades y salidas
    /// no cambian.
    Ortofoto {
        /// La imagen: .png, .jpg/.jpeg o .tif/.tiff (GeoTIFF RGB o RGBA de 8 bits).
        archivo: PathBuf,
        /// World file de la imagen si no está a su lado con el nombre de siempre (.pgw, .jgw,
        /// .tfw, .wld).
        #[arg(long)]
        world: Option<PathBuf>,
        #[command(flatten)]
        crs: SourceCrsArgs,
    },
    /// Carga una entrega nueva (plan o DXF de Redes) sobre el proyecto sin perder la revisión:
    /// empareja por código, conserva estados, observaciones y el modelo de biblioteca, devuelve a
    /// pendiente el aprobado cuyo diseño cambió e informa altas, bajas y cambios.
    Reimportar(reimportar::ReimportarArgs),
}

#[derive(Subcommand)]
enum ObjetoCmd {
    /// Lista objetos con su estado de revisión.
    Lista {
        #[arg(long)]
        familia: Option<String>,
        #[arg(long)]
        estado: Option<String>,
    },
    /// Ficha de un objeto: lo que el inspector de la app muestra de él, por secciones, cada fila
    /// con su clave, su etiqueta, el texto del inspector («—» si falta) y, si es un número, su
    /// valor, unidad y fuente. Solo lee: no cambia el proyecto.
    Ver {
        /// Código del nodo o tramo (`redes objeto lista`); sin distinguir mayúsculas.
        #[arg(long)]
        codigo: String,
        /// Carpeta de las fichas de familia y de tema, como en `redes ficha`; por defecto
        /// docs/familias/fichas junto al ejecutable o en la carpeta actual y sus padres.
        #[arg(long)]
        fichas: Option<PathBuf>,
    },
    /// Revisión: aprobar, observar, cerrar observaciones, historial, reabrir (F13-03).
    #[command(flatten)]
    Revision(observaciones::RevisionCmd),
}

#[derive(Subcommand)]
enum BibliotecaCmd {
    /// Revisa un .glb: mallas, triángulos, medidas y avisos antes de integrarlo.
    Revisar {
        #[arg(long)]
        glb: PathBuf,
        /// Familia de destino (para validar la escala); por defecto, pieza genérica.
        #[arg(long)]
        familia: Option<String>,
    },
    /// Valida un elemento de biblioteca contra `redes.biblioteca/1` (F25-01, docs/28 §5 y §7):
    /// manifiesto, identidad de la carpeta, ficha, conexiones, despiece contra su .glb y
    /// triángulos. No escribe nada; los errores `E_BIB_*` lo rechazan y los avisos lo dejan
    /// entrar con el motivo.
    ///
    /// Con `--capa <raíz>` valida cada elemento de una capa y su `indice.json` (F25-03, docs/28
    /// §6.4); con `--indexar`, si ningún elemento queda rechazado, escribe el índice. Con
    /// `--estricto` también los avisos fallan (`E_BIB_ESTRICTO`): así se valida la capa oficial
    /// en el CI (F25-12).
    Validar {
        /// Carpeta del elemento: `<familia>/<nombre>/<MAYOR.MENOR>/` con su `elemento.json`.
        #[arg(long, required_unless_present = "capa", conflicts_with = "capa")]
        elemento: Option<PathBuf>,
        /// Raíz de una capa: sus elementos en `<familia>/<nombre>/<MAYOR.MENOR>/`.
        #[arg(long)]
        capa: Option<PathBuf>,
        /// Escribe `indice.json` en la capa (redes.biblioteca.indice/1) si ningún elemento queda
        /// rechazado.
        #[arg(long, requires = "capa")]
        indexar: bool,
        /// Un aviso (`W_*`) falla igual que un error: sale `E_BIB_ESTRICTO` y no se indexa.
        #[arg(long)]
        estricto: bool,
    },
    /// Importa un .glb: lo normaliza (base en 0, centrado, escala) y lo anota en el manifiesto.
    ///
    /// Con `--capa usuario|empresa`, el .glb suelto entra en cambio como elemento de
    /// `redes.biblioteca/1` de esa capa (F25-12): sin normalizar, con su despiece, sus anclas y
    /// la licencia que se indique.
    ///
    /// Con `--elemento <carpeta> --capa usuario|empresa` valida un elemento de
    /// `redes.biblioteca/1` y, si nada lo rechaza, lo copia a la capa y lo anota en su índice
    /// (F25-03, docs/28 §7); si lo rechaza, la capa queda como estaba. Una versión publicada no
    /// se toca (D140).
    Importar {
        #[arg(
            long,
            required_unless_present = "elemento",
            conflicts_with = "elemento"
        )]
        glb: Option<PathBuf>,
        /// Carpeta del elemento: `<familia>/<nombre>/<MAYOR.MENOR>/` con su `elemento.json`.
        #[arg(long, requires = "capa")]
        elemento: Option<PathBuf>,
        /// Capa a la que se copia el elemento: la de usuario (`$REDES_BIBLIOTECA_USUARIO` o
        /// `%APPDATA%\Redes\biblioteca`) o la de empresa (`$REDES_BIBLIOTECA/elementos`). La
        /// oficial solo crece por aportación revisada.
        #[arg(long, value_enum)]
        capa: Option<layers::WritableLayer>,
        /// Nivel del elemento que crea un .glb suelto con `--capa`: 0 pieza base, 1 equipo.
        #[arg(long, default_value_t = 1, requires = "capa", value_parser = clap::value_parser!(u8).range(0..=1))]
        nivel: u8,
        /// Familia a la que pertenece la pieza (`agua.valvula`, `saneamiento.pozo`…).
        #[arg(long, required_unless_present = "elemento")]
        familia: Option<String>,
        #[arg(long)]
        subtipo: Option<String>,
        #[arg(long)]
        dn: Option<u32>,
        /// Escala a aplicar (1.0 = dejar como viene).
        #[arg(long, default_value_t = 1.0)]
        escala: f64,
        /// Carpeta del proyecto (donde vive `biblioteca.json`); por defecto, el directorio actual.
        #[arg(long)]
        carpeta: Option<PathBuf>,
        /// Identificador de la pieza; por defecto, a partir del archivo.
        #[arg(long)]
        nombre: Option<String>,
        /// Licencia del modelo (MIT, CC-BY-4.0, propietaria…).
        #[arg(long)]
        licencia: Option<String>,
        /// Autor o estudio que modeló la pieza.
        #[arg(long)]
        autor: Option<String>,
    },
    /// Mide un .glb: volumen, área, materiales y datos declarados en Blender.
    Cantidades {
        #[arg(long)]
        glb: PathBuf,
        /// Densidad declarada (t/m³) para dar el peso; sin ella el peso es `—` (D26). Exige
        /// `--fuente-densidad`: Redes no tiene tabla de densidades.
        #[arg(long, requires = "fuente_densidad")]
        densidad: Option<f64>,
        /// De dónde sale la densidad (diseño, ficha del fabricante…).
        #[arg(long, requires = "densidad")]
        fuente_densidad: Option<String>,
    },
    /// Hornea con Blender una receta paramétrica (tools/blender/X.receta.json) para los objetos
    /// del proyecto o para juegos de parámetros dados, con caché de .glb por receta y parámetros.
    ///
    /// Un objeto sin todos los datos de la receta no se hornea ni se rellena: sigue con la pieza
    /// de respaldo y se avisa (D16).
    Hornear(hornear::HornearArgs),
    /// Resuelve un elemento de la biblioteca hasta sus piezas base (F25-04, D129, docs/28 §4):
    /// el árbol aplanado con cada instancia dibujada (subpieza `<parte>/<índice>`, ruta de
    /// ensamble y posición y giro compuestos en el marco del elemento) y los elementos que usa
    /// con su capa, versión exacta y huella. Solo lee manifiestos; no escribe nada.
    ///
    /// Una referencia mal formada, que no está, de nivel mayor que quien la usa o con un
    /// parámetro fuera de lo declarado da E_BIB_REFERENCIA; un ciclo, E_BIB_CICLO; más de 6
    /// niveles o de 10⁶ instancias resueltas, E_BIB_ENSAMBLE_GRANDE.
    Resolver(assembly::AssemblyArgs),
    /// Árbol de un elemento por niveles (F25-04, docs/28 §4 y §9.2): cada componente con su
    /// cantidad en el padre y en todo el árbol, las instancias que se dibujan, su ficha con la
    /// fuente, su despiece propio y sus uniones. Solo lectura; los mismos rechazos que
    /// `resolver` (E_BIB_REFERENCIA, E_BIB_CICLO, E_BIB_ENSAMBLE_GRANDE).
    Arbol(assembly::AssemblyArgs),
    /// Limpia la biblioteca compartida (F20-13c): lista las piezas que su manifiesto ya no
    /// anota, los temporales y el cerrojo de procesos que ya terminaron y, con `--proyectos`, las
    /// piezas que ninguno de esos proyectos dibuja; con `--borrar` las quita.
    ///
    /// Nunca toca la caché de un proyecto: cada proyecto guarda su copia de las piezas (D17).
    /// Si otro `redes` trabaja en la compartida (sus temporales o su cerrojo siguen vivos), solo
    /// quita lo de procesos terminados y avisa `W_COMPARTIDA_EN_USO`.
    Limpiar {
        /// La biblioteca compartida que indica `$REDES_BIBLIOTECA` (la única que se limpia).
        #[arg(long, required = true)]
        compartida: bool,
        /// Proyectos (`.redes`) cuyas piezas se conservan, separados por comas: con ellos, las
        /// piezas que ninguno dibuja también se quitan del manifiesto y de la carpeta.
        #[arg(long, value_delimiter = ',')]
        proyectos: Vec<PathBuf>,
        /// Quita lo listado; sin esta opción solo se lista.
        #[arg(long)]
        borrar: bool,
    },
    /// Lista las piezas de la biblioteca del proyecto, o de la compartida entre proyectos.
    ///
    /// Con `--capa`, `--nivel`, `--versiones` o `--sin-oficial` lista los elementos de las capas
    /// encendidas (F25-03, docs/28 §6): capa, versión, nivel, huella y la capa más cercana que lo
    /// sombrea, si alguna.
    Lista {
        #[arg(long)]
        carpeta: Option<PathBuf>,
        /// La biblioteca compartida (F20-13): la que indica `$REDES_BIBLIOTECA` (no hay carpeta
        /// por defecto).
        #[arg(long, conflicts_with = "carpeta")]
        compartida: bool,
        /// Capa de la que se listan elementos; `todas` las encendidas.
        #[arg(long, value_enum, conflicts_with_all = ["carpeta", "compartida"])]
        capa: Option<layers::ShownLayer>,
        /// Solo los elementos de ese nivel (0 pieza base, 1 equipo, 2 sala, 3 instalación).
        #[arg(long, conflicts_with_all = ["carpeta", "compartida"])]
        nivel: Option<u8>,
        /// Todas las versiones de cada elemento, no solo la más alta.
        #[arg(long, conflicts_with_all = ["carpeta", "compartida"])]
        versiones: bool,
        /// Apaga la capa oficial en esta orden (nunca en el proyecto; D142).
        #[arg(long, conflicts_with_all = ["carpeta", "compartida"])]
        sin_oficial: bool,
    },
    /// Retirada con F25-06 (D136, D-2 (a)): sigue reconocida solo para fallar con la pista de
    /// `biblioteca fijar`; no se publica en `redes esquema`.
    #[command(hide = true)]
    Aplicar {
        /// Lo que se pida: no se lee.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        ignorado: Vec<String>,
    },
    /// Fija en unos nodos (por código) o en los de una familia un elemento de las capas, con su
    /// versión exacta (F25-06, D136, docs/28 §6.3).
    ///
    /// Resuelve el árbol del elemento, lo valida y lo guarda en el proyecto con capa, versión y
    /// huella de cada nivel, y su copia junto al `.redes`. Cada nodo conserva sus parámetros y su
    /// fuente, que se comprueban contra el elemento nuevo. Todo o nada: si un nodo no puede
    /// recibirlo, ninguno cambia. Una entrada del journal (`asignar_elemento`) guarda la
    /// referencia completa y la huella; copiada a un lote (`redes aplicar --comandos`) fija lo
    /// mismo. Sin capas encendidas solo acepta una referencia con capa que el proyecto ya fijó.
    Fijar {
        /// Referencia `[capa/]familia/nombre@MAYOR.MENOR`, con la versión exacta
        /// (`biblioteca lista --versiones` dice cuáles hay).
        #[arg(long)]
        elemento: String,
        /// Código de un nodo que recibe el elemento; se repite para varios. Excluye --familia.
        #[arg(long = "codigo")]
        codigos: Vec<String>,
        /// Familia Redes de los nodos que lo reciben (`agua.valvula`…). Excluye --codigo.
        #[arg(long)]
        familia: Option<String>,
        /// Restringe --familia a un subtipo.
        #[arg(long)]
        subtipo: Option<String>,
        /// Apaga la capa oficial en esta orden (nunca en el proyecto; D142).
        #[arg(long)]
        sin_oficial: bool,
    },
}

fn main() {
    let cli = Cli::parse();
    let t0 = Instant::now();
    let code = run(cli, t0);
    std::process::exit(code);
}

fn run(cli: Cli, t0: Instant) -> i32 {
    let (pretty, quiet, dry) = (cli.pretty, cli.quiet, cli.dry_run);
    if let Some(answer) = run_without_project(&cli, dry) {
        return emit(answer.timed(t0), pretty, quiet);
    }
    let cmd_name = command_id(&cli.cmd).to_string();
    // Held from before the opening to after the save (or the decision not to save): no other
    // writer gets in between (D147). Dropped when `run` returns.
    let (mut p, path, held) = match open_project(&cli, dry) {
        Ok(v) => v,
        Err(env) => return emit(env.within(elapsed(t0)), pretty, quiet),
    };
    // Without the lock only a command that writes no file runs: a bake, an export or a view would
    // write beside the `.redes` unheld, and a bake would prune pieces another process cites (D147).
    if let Hold::Refused(why) = &held
        && writes_files_while_running(&cli.cmd)
    {
        return emit(refused_without_lock(&cmd_name, why), pretty, quiet);
    }
    // A pinned version the layers this command uses now index differently: warned, never rewritten
    // (F25-06, D-1 (a)).
    let altered = layers::altered_on_opening(&p, without_official(&cli.cmd));

    // With --dry-run every command works on a copy, so the opened project, the one the envelope
    // names and the one saved, stays as the file is (F15-14b, D50).
    let revision_on_disk = p.revision;
    let mut dry_copy;
    let work: &mut Project = if dry {
        dry_copy = p.clone();
        &mut dry_copy
    } else {
        &mut p
    };
    let (mut env, prune) = match run_on_project(cli.cmd, work, &path, dry) {
        Answer::Report(env) => (env, None),
        Answer::ReportThenPrune(env, prune) => (env, Some(prune)),
        Answer::AsIs(env) => return emit(env, pretty, quiet),
    };
    env.command = cmd_name;
    env = env.with_project(&p, &path.display().to_string());
    env.diagnostics.extend(altered.iter().cloned());
    env.warnings.extend(altered);

    // Whoever changes the project commits, and a commit moves the revision: that, not a list of
    // command names, says what is written (F15-14b, D50). Without the lock it is not written.
    let saves = env.ok && p.revision != revision_on_disk;
    if let Hold::Refused(why) = &held {
        if saves {
            return emit(refused_without_lock(&env.command, why), pretty, quiet);
        }
        env.warnings.push(without_lock_warning(why));
    }
    if saves && let Hold::Taken(held) = &held {
        match save(
            &p,
            SaveTo::Opened {
                held,
                revision: revision_on_disk,
            },
            &env.command,
        ) {
            Ok(saved) => env = with_copies_not_removed(env, &saved),
            Err(failed) => return emit(*failed, pretty, quiet),
        }
    }
    // Only now that the `.redes` on disk is `p`, and still held: a piece it cites stays (D147).
    if env.ok
        && let Hold::Taken(_) = &held
        && let Some(prune) = prune
        && let Some(failed) = hornear::prune(&prune, &p, &env.command)
    {
        return emit(failed, pretty, quiet);
    }
    emit(env.within(elapsed(t0)), pretty, quiet)
}

/// Whether `cmd` turns the official layer off (`--sin-oficial`, D142): the commands on a project
/// that take it.
fn without_official(cmd: &Cmd) -> bool {
    match cmd {
        Cmd::Importar {
            cmd: ImportarCmd::Plan { sin_oficial, .. },
        }
        | Cmd::Biblioteca {
            cmd: BibliotecaCmd::Fijar { sin_oficial, .. },
        } => *sin_oficial,
        _ => false,
    }
}

/// `W_SIN_CERROJO`: a command that did not save ran without the `.redes`'s lock, and why.
fn without_lock_warning(why: &RedesError) -> Diagnostic {
    Diagnostic::new(
        "W_SIN_CERROJO",
        Severity::Warning,
        format!("la orden leyó el proyecto sin su cerrojo, que no se pudo tomar: {why}"),
    )
    .hint(WITHOUT_LOCK_HINT)
}

/// A command that would write without the `.redes`'s lock: it fails with why the lock could not
/// be taken, having written nothing.
fn refused_without_lock(command: &str, why: &RedesError) -> Envelope {
    Envelope::from_error(command, why, WITHOUT_LOCK_HINT)
}

const WITHOUT_LOCK_HINT: &str = "Sin el cerrojo solo corre una orden que no escribe nada (validar, proyecto info, proyecto historial, objeto lista, superficie listar, terreno aspecto sin cambios; cantidades, perfil y acta sin archivo de salida). Una que guarde el proyecto o escriba un archivo (vista, exportar, biblioteca hornear, --csv, --salida) falla con este error sin escribir nada: córrala con el proyecto en una carpeta donde se pueda escribir.";

/// Whether `cmd` writes a file of its own while it runs, besides the `.redes` that `run` saves:
/// a bake's pieces and manifest, an export, a view, a CSV. Without the `.redes`'s lock such a
/// command does not run (C4-R3). Every command is named: a new one says what it writes.
fn writes_files_while_running(cmd: &Cmd) -> bool {
    match cmd {
        Cmd::Cantidades(args) => args.writes_csv(),
        Cmd::Perfil(args) => args.salida.is_some(),
        Cmd::Acta(args) => args.salida.is_some(),
        Cmd::Vista(_) | Cmd::Exportar { .. } => true,
        // `fijar` writes its copies in the save of `run`, under the lock (D147).
        Cmd::Biblioteca { cmd } => !matches!(cmd, BibliotecaCmd::Fijar { .. }),
        Cmd::Proyecto { cmd } => !matches!(
            cmd,
            ProyectoCmd::Info | ProyectoCmd::Historial { .. } | ProyectoCmd::Aprobar
        ),
        // They change the project only through the channel, and `run` alone saves it; an
        // import's terrain or orthophoto files are written by that save (D50).
        Cmd::Validar(_)
        | Cmd::Aplicar(_)
        | Cmd::Objeto { .. }
        | Cmd::Importar { .. }
        | Cmd::Superficie { .. }
        | Cmd::Terreno { .. } => false,
        Cmd::Esquema { .. } | Cmd::Capacidades | Cmd::Ficha { .. } => false,
    }
}

/// What a command answers before `run` emits it.
enum Answer {
    /// The report: `run` times it and, on an opened project, names the project and saves it if
    /// the revision moved.
    Report(Envelope),
    /// The report of a bake: after the save, `run` prunes the recipe's pieces the saved `.redes`
    /// no longer cites.
    ReportThenPrune(Envelope, Box<hornear::Prune>),
    /// Goes out as it is, untimed and unsaved: a write that failed, or the echo of a dry run.
    AsIs(Envelope),
}

impl Answer {
    fn timed(self, t0: Instant) -> Envelope {
        match self {
            Answer::Report(env) | Answer::ReportThenPrune(env, _) => env.within(elapsed(t0)),
            Answer::AsIs(env) => env,
        }
    }
}

/// The commands that need no project: `biblioteca` on a loose `.glb` or a catalogue, `esquema`,
/// `ficha`, `proyecto diff` and the commands that create a project. `None` for the rest.
fn run_without_project(cli: &Cli, dry: bool) -> Option<Answer> {
    let env = match &cli.cmd {
        Cmd::Biblioteca {
            cmd: BibliotecaCmd::Hornear(args),
        } => match (&args.catalogo, &args.parametros) {
            (Some(catalogue), _) => hornear::from_catalogue(args, catalogue, dry),
            (None, Some(params)) => hornear::from_given_params(args, params, dry),
            (None, None) => return None,
        },
        Cmd::Biblioteca {
            cmd: BibliotecaCmd::Fijar { .. },
        } => return None,
        Cmd::Biblioteca { cmd } => biblioteca(cmd, dry),
        Cmd::Esquema { familia } => esquema(familia.as_deref()),
        Cmd::Capacidades => esquema(None),
        Cmd::Ficha {
            familia,
            subtipo,
            fichas,
        } => ficha::ejecutar(familia, subtipo.as_deref(), fichas.as_deref()),
        Cmd::Proyecto { cmd } => return run_project_without_one(cmd, dry),
        _ => return None,
    };
    Some(Answer::Report(env))
}

/// `proyecto diff` and the `proyecto` commands that create one.
fn run_project_without_one(cmd: &ProyectoCmd, dry: bool) -> Option<Answer> {
    if let Some(demo) = crear::demo_of(cmd) {
        return Some(crear::write_demo(&demo, cmd, dry));
    }
    match cmd {
        ProyectoCmd::Diff {
            a,
            b,
            tolerancia_pos,
            solo,
            salida,
        } => Some(Answer::Report(diff::ejecutar(
            a,
            b,
            *tolerancia_pos,
            solo.as_deref(),
            salida.as_deref(),
            dry,
        ))),
        ProyectoCmd::Nuevo {
            nombre,
            crs,
            salida,
        } => Some(crear::new_project(
            nombre,
            crs.as_deref(),
            salida.as_deref(),
            dry,
        )),
        _ => None,
    }
}

/// The commands on an opened project; `p` is already the in-memory copy when `dry`.
fn run_on_project(cmd: Cmd, p: &mut Project, path: &Path, dry: bool) -> Answer {
    let env = match cmd {
        Cmd::Cantidades(args) => return cantidades::report(p, path, &args, dry),
        Cmd::Vista(args) => return vista::render(p, &args, dry),
        Cmd::Biblioteca {
            cmd: BibliotecaCmd::Hornear(args),
        } => return hornear::from_project(p, path, &args, dry),
        Cmd::Biblioteca {
            cmd:
                BibliotecaCmd::Fijar {
                    elemento,
                    codigos,
                    familia,
                    subtipo,
                    sin_oficial,
                },
        } => fijar::ejecutar(
            p,
            fijar::Pedido {
                elemento,
                codigos,
                familia,
                subtipo,
                sin_oficial,
            },
            dry,
        ),
        Cmd::Proyecto {
            cmd: ProyectoCmd::Info,
        } => project_info(p, path),
        Cmd::Proyecto {
            cmd: ProyectoCmd::Aprobar,
        } => approve_project(p, dry),
        Cmd::Proyecto {
            cmd: ProyectoCmd::Historial { codigo, limite },
        } => historial::ejecutar(p, codigo.as_deref(), limite),
        Cmd::Importar { cmd } => importar(p, path, cmd, dry),
        Cmd::Aplicar(a) => aplicar::ejecutar(p, &a, dry),
        Cmd::Objeto { cmd } => objeto(p, path, cmd, dry),
        Cmd::Exportar {
            cmd: exportar::ExportarCmd::Blender(args),
        } => exportar_blender::run(p, path, &args, dry),
        Cmd::Exportar {
            cmd: exportar::ExportarCmd::Ifc(args),
        } => exportar_ifc::run(p, path, &args, dry),
        Cmd::Exportar { cmd } => exportar::export(p, cmd, dry),
        Cmd::Biblioteca { cmd } => biblioteca(&cmd, dry),
        Cmd::Perfil(a) => perfil::ejecutar(p, &a, dry),
        Cmd::Acta(a) => acta::ejecutar(p, &a, dry),
        Cmd::Validar(args) => validar::ejecutar(p, &args, dry),
        Cmd::Superficie { cmd } => superficie::ejecutar(p, &cmd, dry),
        Cmd::Terreno { cmd } => terreno::ejecutar(p, &cmd, dry),
        // Commands without a project returned in `run_without_project`; reaching here is a
        // dispatch bug (F15-10b).
        other => {
            let name = command_id(&other);
            Envelope::from_error(
                name,
                &redes_err!(Internal, "{name} no se despacha con proyecto abierto"),
                "",
            )
        }
    };
    Answer::Report(env)
}

/// `proyecto aprobar`: the rule lives in the core (F15-14a); the CLI only picks the hint for each
/// refusal.
fn approve_project(p: &mut Project, dry: bool) -> Envelope {
    match api::aplicar(p, Comando::AprobarProyecto) {
        Ok(_) if dry => Envelope::ok("proyecto.aprobar").with_data(json!({ "dry_run": true })),
        Ok(efecto) => Envelope::ok("proyecto.aprobar")
            .with_data(json!({ "estado": efecto.estado_proyecto.map(|e| e.key()) })),
        Err(e) => Envelope::from_error("proyecto.aprobar", &e, approval_hint(e.code())),
    }
}

/// Where [`save`] writes.
enum SaveTo<'a> {
    /// The project `run` opened, held since before the opening, at the revision it opened.
    Opened {
        held: &'a api::ProyectoRetenido,
        revision: u64,
    },
    /// A project a command creates: held for the write, with no revision to compare.
    New(&'a Path),
}

/// The only place the CLI writes a project (F15-14b, D50): the end of `run` for an opened one, and
/// the commands that create one. Always under the `.redes`'s lock, and an opened one only if the
/// `.redes` on disk is still the revision it opened (D147).
/// The failure is boxed: an envelope is large and a save mostly goes in.
fn save(p: &Project, to: SaveTo<'_>, command: &str) -> Result<api::Saved, Box<Envelope>> {
    let storage = api::DiskStorage;
    let created;
    let (held, base) = match to {
        SaveTo::Opened { held, revision } => (held, Some(revision)),
        SaveTo::New(path) => match api::retener_proyecto(&storage, path) {
            Ok(hold) => {
                created = hold;
                (&created, None)
            }
            Err(e) => return Err(Box::new(io_error(command, &e))),
        },
    };
    api::guardar_retenido(&storage, held, p, base).map_err(|e| Box::new(io_error(command, &e)))
}

/// A copy the save could not take out once the `.redes` was written (B2): the order still went
/// in, `ok: true`, and `data.copias_sin_borrar` names each copy by its folder beside the project,
/// with what the system answered.
fn with_copies_not_removed(mut env: Envelope, saved: &api::Saved) -> Envelope {
    if saved.copies_not_removed.is_empty() {
        return env;
    }
    let left: Vec<serde_json::Value> = saved
        .copies_not_removed
        .iter()
        .map(|c| json!({ "copia": c.copy, "motivo": c.why }))
        .collect();
    let mut data = match env.data.take() {
        Some(serde_json::Value::Object(data)) => data,
        Some(other) => serde_json::Map::from_iter([("resultado".to_string(), other)]),
        None => serde_json::Map::new(),
    };
    data.insert("copias_sin_borrar".into(), json!(left));
    env.data = Some(serde_json::Value::Object(data));
    env
}

// ---------------------------------------------------------------------------------------------

/// Revisa un `.glb` de la biblioteca de modelos (no necesita proyecto).
/// Importa un `.glb` a la biblioteca del proyecto.
#[allow(clippy::too_many_arguments)]
fn biblioteca_importar(
    glb: &PathBuf,
    familia: &str,
    subtipo: Option<&str>,
    dn: Option<u32>,
    escala: f64,
    carpeta: Option<&std::path::Path>,
    nombre: Option<&str>,
    licencia: Option<&str>,
    autor: Option<&str>,
) -> Envelope {
    let bytes = match std::fs::read(glb) {
        Ok(b) => b,
        Err(e) => return io_error("biblioteca.importar", &RedesError::io_at(glb, &e)),
    };
    let user_breakdown = check_user_breakdown(glb, &bytes, escala);
    let dir = carpeta
        .map(|c| c.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let id = nombre.map(slug).unwrap_or_else(|| {
        let base = glb.file_stem().and_then(|s| s.to_str()).unwrap_or("pieza");
        slug(base)
    });
    let request = api::biblioteca::PieceRequest {
        id,
        family: familia.to_string(),
        subtype: subtipo.map(|s| s.to_string()),
        dn_mm: dn,
        scale: escala,
        licence: licencia.map(|s| s.to_string()),
        author: autor.map(|s| s.to_string()),
        breakdown: user_breakdown.rows.clone(),
        no_breakdown: user_breakdown.reason.clone(),
    };
    // The core writes the `.glb` atomically and the manifest under its lock (D147, ARQ-03).
    let imported = match api::biblioteca::import_piece(&api::DiskStorage, &dir, &bytes, request) {
        Ok(imported) => imported,
        Err(e) => return io_error("biblioteca.importar", &e),
    };
    let (entrada, archivo, info) = (&imported.entry, &imported.file, &imported.normalised);
    let ruta_manifiesto = &imported.manifest;

    let mut env = Envelope::ok("biblioteca.importar")
        .with_data(json!({
            "id": entrada.id,
            "familia": entrada.familia,
            "subtipo": entrada.subtipo,
            "dn_mm": entrada.dn_mm,
            "archivo": archivo.display().to_string(),
            "manifiesto": ruta_manifiesto.display().to_string(),
            "escala": entrada.escala,
            "triangulos": entrada.triangulos,
            "dimensiones_m": entrada.dimensiones_m,
            "bytes": entrada.bytes,
            "centro_previo": [round(info.centro_previo[0], 3), round(info.centro_previo[1], 3), round(info.centro_previo[2], 3)],
            "base_previa": round(info.base_previa, 3),
            "volumen_m3": entrada.volumen_m3,
            "area_m2": entrada.area_m2,
            "cerrada": entrada.cerrada,
            "extras": entrada.extras,
            "despiece": {
                "estado": user_breakdown.state,
                "componentes": entrada.despiece.len(),
                "archivo": user_breakdown.file.display().to_string(),
                "motivo": user_breakdown.reason,
            },
        }))
        .with_artifact("glb", &archivo.display().to_string());
    let mut diagnostics = user_breakdown.warnings;
    if info.triangulos > 60_000 {
        diagnostics.push(Diagnostic::new(
            "W_GLB_PESADO",
            Severity::Warning,
            format!(
                "{} triángulos: el visor 2D irá lento; conviene usar --gpu3d",
                info.triangulos
            ),
        ));
    }
    if !diagnostics.is_empty() {
        env = env.with_diagnostics(diagnostics);
    }
    env
}

/// What `biblioteca importar` found of a user's piece breakdown (F20-15).
struct UserBreakdownCheck {
    /// `valido`, `ausente` or `invalido`.
    state: &'static str,
    rows: Vec<redes_core::api::cantidades::Component>,
    file: PathBuf,
    reason: Option<String>,
    warnings: Vec<Diagnostic>,
}

/// Checks `<piece>.despiece.json` next to the `.glb` against the objects of the `.glb` as modelled.
fn check_user_breakdown(glb: &Path, bytes: &[u8], scale: f64) -> UserBreakdownCheck {
    use redes_core::api;
    use redes_core::api::biblioteca::Problem;
    let stem = glb.file_stem().and_then(|s| s.to_str()).unwrap_or("pieza");
    let file_name = format!("{stem}{}", redes_core::api::cantidades::BREAKDOWN_SUFFIX);
    let file = glb.with_file_name(&file_name);
    let warning = |code: &str, text: String| {
        Diagnostic::new(code, Severity::Warning, text)
            .hint("Vea skills/redes-modelado/references/despiece.md: la pieza se dibuja, pero no se cuenta.")
    };
    let Ok(text) = std::fs::read(&file) else {
        let reason = api::biblioteca::missing_breakdown_reason(&file_name);
        return UserBreakdownCheck {
            state: "ausente",
            rows: Vec::new(),
            file,
            warnings: vec![warning("W_DESPIECE_AUSENTE", reason.clone())],
            reason: Some(reason),
        };
    };
    let checked = redes_core::api::biblioteca::mesh_objects(bytes)
        .map_err(|e| vec![Problem::Invalid(format!("el .glb no se puede medir: {e}"))])
        .and_then(|objects| api::biblioteca::check_user_breakdown(&text, &objects, scale));
    match checked {
        Ok(rows) => UserBreakdownCheck {
            state: "valido",
            rows,
            file,
            reason: None,
            warnings: Vec::new(),
        },
        Err(problems) => UserBreakdownCheck {
            state: "invalido",
            rows: Vec::new(),
            file,
            reason: Some(api::biblioteca::invalid_breakdown_reason(&problems)),
            warnings: problems
                .iter()
                .map(|p| warning(p.code(), p.text().to_string()))
                .collect(),
        },
    }
}

/// The project's library manifest, if it declares one that can be read.
fn project_library(
    p: &redes_core::api::Project,
    path: &Path,
) -> Option<redes_core::api::biblioteca::Biblioteca> {
    let ruta = p.biblioteca.as_ref()?;
    let manifest = redes_core::api::folder_of(path).join(ruta);
    redes_core::api::biblioteca::Biblioteca::cargar(&manifest).ok()
}

/// Decimals of a bill quantity: a user's piece writes its volumes to 6 (1 cm³), so a small part is
/// not rounded to zero (council of 01/12 on F20-15).
const BILL_DECIMALS: i32 = 6;

/// `cantidades --grupo despiece`: the bill of materials of the baked pieces (D24, F20-11), the
/// rows of each object so the sums can be checked, and the objects left out with why. No prices.
fn bill_envelope(
    p: &redes_core::api::Project,
    path: &Path,
    bib: Option<&redes_core::api::biblioteca::Biblioteca>,
) -> Envelope {
    let bill = redes_core::api::cantidades::project_bill(p, bib);
    let row = |c: &redes_core::api::cantidades::Component| {
        json!({
            "componente": c.name,
            "descripcion": c.description,
            "cantidad": c.quantity.map(|q| round(q, BILL_DECIMALS)),
            "unidad": c.unit,
            "material": c.material,
            "dn_mm": c.dn_mm,
            "clase": c.class,
            "fuente": c.source,
            "motivo": c.reason,
            "densidad": c.density,
            "peso": c.weight().map(row_weight),
        })
    };
    Envelope::ok("cantidades")
        .with_project(p, &path.display().to_string())
        .with_data(json!({
            "grupo": "despiece",
            "despiece": bill.rows.iter().map(|r| json!({
                "componente": r.name,
                "descripcion": r.description,
                "material": r.material,
                "dn_mm": r.dn_mm,
                "clase": r.class,
                "unidad": r.unit,
                "cantidad": r.quantity.map(|q| round(q, BILL_DECIMALS)),
                "objetos": r.objects,
                "fuentes": r.sources,
                "motivos": r.reasons,
                "peso": r.weight.as_ref().map(|w| json!({
                    "peso_t": w.tonnes.map(|t| round(t, BILL_DECIMALS)),
                    "densidades": w.densities,
                    "motivos": w.reasons,
                })),
            })).collect::<Vec<_>>(),
            "objetos": bill.objects.iter().map(|(code, rows)| json!({
                "codigo": code,
                "filas": rows.iter().map(row).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "sin_despiece": bill.without_breakdown.iter().map(|(code, why)| json!({
                "codigo": code,
                "motivo": why,
            })).collect::<Vec<_>>(),
            "uniones": bill.joints.iter().map(|j| json!({
                "union": j.id,
                "nodo": j.node,
                "tramo": j.link,
                "discrepancia": j.mismatch,
                "falta": j.missing,
                "filas": j.rows.iter().map(row).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "precios": "fuera de alcance: la app emite cantidades, no valoraciones",
        }))
}

/// The weight of one volume row of an object's breakdown, or why it has none (D26, F15-11c).
fn row_weight(
    weight: Result<redes_core::api::cantidades::Weight, &'static str>,
) -> serde_json::Value {
    match weight {
        Ok(w) => json!({ "peso_t": round(w.tonnes, BILL_DECIMALS), "motivo": null }),
        Err(why) => json!({ "peso_t": null, "motivo": why }),
    }
}

fn biblioteca(cmd: &BibliotecaCmd, dry: bool) -> Envelope {
    match cmd {
        BibliotecaCmd::Limpiar {
            proyectos, borrar, ..
        } => limpiar::ejecutar(&limpiar::Pedido {
            projects: proyectos,
            remove: *borrar,
            dry,
        }),
        BibliotecaCmd::Importar {
            elemento: Some(folder),
            capa: Some(layer),
            ..
        } => layers::import(folder, *layer),
        BibliotecaCmd::Importar {
            glb: Some(glb),
            familia: Some(familia),
            capa: Some(layer),
            subtipo,
            escala,
            nombre,
            licencia,
            autor,
            nivel,
            ..
        } => loose_element::import(&loose_element::LooseGlb {
            glb,
            family: familia,
            subtype: subtipo.as_deref(),
            level: *nivel,
            scale: *escala,
            name: nombre.as_deref(),
            licence: licencia.as_deref(),
            author: autor.as_deref(),
            layer: *layer,
        }),
        BibliotecaCmd::Importar {
            glb: Some(glb),
            familia: Some(familia),
            subtipo,
            dn,
            escala,
            carpeta,
            nombre,
            licencia,
            autor,
            ..
        } => biblioteca_importar(
            glb,
            familia,
            subtipo.as_deref(),
            *dn,
            *escala,
            carpeta.as_deref(),
            nombre.as_deref(),
            licencia.as_deref(),
            autor.as_deref(),
        ),
        // `hornear` without `--catalogo`/`--parametros` needs the open project: the main flow
        // resolves it.
        BibliotecaCmd::Hornear(_) => Envelope::fail(
            hornear::CMD,
            vec![Diagnostic::new(
                "E_ARG_MISSING",
                Severity::Error,
                "biblioteca hornear sin --catalogo ni --parametros necesita un proyecto: use -p <archivo.redes>",
            )],
        ),
        BibliotecaCmd::Aplicar { .. } => retired_aplicar(),
        BibliotecaCmd::Fijar { .. } => Envelope::fail(
            fijar::CMD,
            vec![Diagnostic::new(
                "E_ARG_MISSING",
                Severity::Error,
                "biblioteca fijar necesita un proyecto: use -p <archivo.redes>",
            )],
        ),
        BibliotecaCmd::Importar { .. } => Envelope::fail(
            "biblioteca.importar",
            vec![Diagnostic::new(
                "E_ARG_MISSING",
                Severity::Error,
                "biblioteca importar pide --glb con --familia, o --elemento con --capa",
            )],
        ),
        BibliotecaCmd::Lista {
            capa,
            nivel,
            versiones,
            sin_oficial,
            ..
        } if capa.is_some() || nivel.is_some() || *versiones || *sin_oficial => {
            layers::list(&layers::ListRequest {
                layer: capa.unwrap_or(layers::ShownLayer::Todas),
                level: *nivel,
                versions: *versiones,
                without_official: *sin_oficial,
            })
        }
        BibliotecaCmd::Lista {
            carpeta,
            compartida,
            ..
        } => list_pieces(carpeta.as_deref(), *compartida),
        BibliotecaCmd::Revisar { glb, familia } => biblioteca_revisar(glb, familia.as_deref()),
        BibliotecaCmd::Resolver(args) => assembly::resolve(args),
        BibliotecaCmd::Arbol(args) => assembly::tree(args),
        BibliotecaCmd::Validar {
            capa: Some(root),
            indexar,
            estricto,
            ..
        } => layers::validate_layer(root, *indexar, *estricto),
        BibliotecaCmd::Validar {
            elemento: Some(folder),
            estricto,
            ..
        } => element_check::validate(folder, *estricto),
        BibliotecaCmd::Validar { .. } => Envelope::fail(
            element_check::CMD,
            vec![Diagnostic::new(
                "E_ARG_MISSING",
                Severity::Error,
                "biblioteca validar pide --elemento <carpeta> o --capa <raíz>",
            )],
        ),
        BibliotecaCmd::Cantidades {
            glb,
            densidad,
            fuente_densidad,
        } => {
            let density = densidad.zip(fuente_densidad.clone());
            biblioteca_cantidades(glb, density)
        }
    }
}

/// `biblioteca lista` of the pieces of the project's library, or of the shared one (F20-13).
fn list_pieces(carpeta: Option<&Path>, compartida: bool) -> Envelope {
    let shared = redes_core::api::biblioteca::library_root(std::env::var_os(
        redes_core::api::biblioteca::SHARED_LIBRARY_ENV,
    ));
    let dir = match (compartida, shared) {
        (true, Some(dir)) => dir,
        (true, None) => {
            return io_error(
                "biblioteca.lista",
                &redes_err!(
                    IoNotFound,
                    "no se indicó ninguna biblioteca compartida (no hay carpeta por defecto); indíquela con $REDES_BIBLIOTECA"
                ),
            );
        }
        (false, _) => carpeta.map_or_else(|| PathBuf::from("."), Path::to_path_buf),
    };
    let ruta = dir.join("biblioteca.json");
    let listed = redes_core::api::biblioteca::Biblioteca::cargar(&ruta).and_then(|b| {
        let piezas = b
            .piezas
            .iter()
            .map(listed_piece)
            .collect::<Result<Vec<_>, _>>()?;
        Ok((b, piezas))
    });
    match listed {
        Ok((b, piezas)) => {
            let sin_licencia = b
                .piezas
                .iter()
                .filter(|x| x.licencia.as_deref().unwrap_or("").trim().is_empty())
                .count();
            Envelope::ok("biblioteca.lista").with_data(json!({
                "carpeta": dir.display().to_string(),
                "compartida": compartida,
                "manifiesto": ruta.display().to_string(),
                "piezas": piezas,
                "sin_licencia": sin_licencia,
                "aviso_licencias": if sin_licencia > 0 {
                    format!("{sin_licencia} piezas no declaran licencia: anótela al importar con --licencia")
                } else {
                    String::new()
                },
            }))
        }
        Err(e) => io_error("biblioteca.lista", &e),
    }
}

/// A manifest entry as `lista` gives it, with the same origin line the inspector shows (F20-13):
/// which library and whether it was drawn from a catalogue row.
fn listed_piece(
    piece: &redes_core::api::biblioteca::Entrada,
) -> Result<serde_json::Value, RedesError> {
    let mut value = serde_json::to_value(piece)
        .map_err(|e| redes_err!(FormatParse, "pieza {}: {e}", piece.id))?;
    if let Some(line) = redes_core::api::biblioteca::piece_library_line(piece) {
        value["origen"] = json!(line);
    }
    Ok(value)
}

/// Mide un `.glb`: cantidades y datos maestros declarados.
fn biblioteca_cantidades(glb: &PathBuf, density: Option<(f64, String)>) -> Envelope {
    let bytes = match std::fs::read(glb) {
        Ok(b) => b,
        Err(e) => return io_error("biblioteca.cantidades", &RedesError::io_at(glb, &e)),
    };
    let modelo = match redes_core::api::biblioteca::leer_glb(&bytes) {
        Ok(m) => m,
        Err(e) => return io_error("biblioteca.cantidades", &redes_err!(GlbInvalid, "{e}")),
    };
    let c = match redes_core::api::biblioteca::cantidades_glb(&bytes) {
        Ok(c) => c,
        Err(e) => return io_error("biblioteca.cantidades", &redes_err!(GlbInvalid, "{e}")),
    };
    let dims = modelo.bbox.dimensiones();
    let por_material: Vec<_> = c
        .por_material
        .iter()
        .map(|(k, v)| json!({ "material": k, "volumen_m3": round(v.abs(), 4) }))
        .collect();
    Envelope::ok("biblioteca.cantidades").with_data(json!({
        "archivo": glb.display().to_string(),
        "triangulos": modelo.triangulos,
        "volumen_m3": round(c.volumen_m3.abs(), 4),
        "area_m2": round(c.area_m2, 3),
        "peso": declared_weight(c.volumen_m3.abs(), density),
        "cerrada": c.cerrada(),
        "aristas_abiertas": c.aristas_abiertas,
        "dimensiones_m": [round(dims[0], 3), round(dims[1], 3), round(dims[2], 3)],
        "por_material": por_material,
        "extras": modelo.extras,
    }))
}

/// The weight of a measured volume with the density the user declared and its source (D26), or
/// `—` and why: Redes keeps no table of densities.
fn declared_weight(volume_m3: f64, density: Option<(f64, String)>) -> serde_json::Value {
    match density {
        Some((t_m3, source)) if t_m3.is_finite() && t_m3 > 0.0 => json!({
            "peso_t": round(volume_m3 * t_m3, 3),
            "densidad": { "valor": t_m3, "unidad": "t/m3", "fuente": source },
        }),
        Some(_) => json!({ "peso_t": null, "motivo": "densidad no válida: un número > 0 en t/m³" }),
        None => {
            json!({ "peso_t": null, "motivo": redes_core::api::cantidades::NO_DECLARED_DENSITY })
        }
    }
}

/// Revisa un `.glb` sin integrarlo.
fn biblioteca_revisar(glb: &PathBuf, familia: Option<&str>) -> Envelope {
    let bytes = match std::fs::read(glb) {
        Ok(b) => b,
        Err(e) => return io_error("biblioteca.revisar", &RedesError::io_at(glb, &e)),
    };
    match redes_core::api::biblioteca::leer_glb(&bytes) {
        Ok(modelo) => {
            let esperado = match familia {
                Some(f) if f.contains("planta") => {
                    redes_core::api::biblioteca::Expectativa::planta()
                }
                _ => redes_core::api::biblioteca::Expectativa::pieza(),
            };
            let avisos = redes_core::api::biblioteca::revisar(&modelo, esperado);
            let errores = avisos
                .iter()
                .filter(|a| a.gravedad == redes_core::api::biblioteca::Gravedad::Error)
                .count();
            let dims = modelo.bbox.dimensiones();
            let mut env = Envelope::ok("biblioteca.revisar").with_data(json!({
                "archivo": glb.display().to_string(),
                "bytes": bytes.len(),
                "primitivas": modelo.primitivas.len(),
                "triangulos": modelo.triangulos,
                "materiales": modelo.materiales,
                "dimensiones_m": [round(dims[0], 3), round(dims[1], 3), round(dims[2], 3)],
                "base_z": round(modelo.bbox.min[2], 3),
                "giro_y_arriba": modelo.giro.is_some(),
                "anclas": redes_core::api::biblioteca::anclas_de_glb(&bytes).unwrap_or_default(),
                "errores": errores,
                "avisos": avisos.iter().map(|a| json!({
                    "gravedad": match a.gravedad {
                        redes_core::api::biblioteca::Gravedad::Error => "error",
                        redes_core::api::biblioteca::Gravedad::Aviso => "aviso",
                        redes_core::api::biblioteca::Gravedad::Info => "info",
                    },
                    "texto": a.texto,
                })).collect::<Vec<_>>(),
            }));
            if errores > 0 {
                env = env.with_diagnostics(
                    avisos
                        .iter()
                        .filter(|a| a.gravedad == redes_core::api::biblioteca::Gravedad::Error)
                        .map(|a| {
                            Diagnostic::new("E_GLB_INVALIDO", Severity::Error, a.texto.clone())
                                .hint(
                                    "Ajuste la escala o el origen en Blender y vuelva a exportar.",
                                )
                        })
                        .collect(),
                );
            }
            env
        }
        Err(e) => io_error("biblioteca.revisar", &redes_err!(GlbInvalid, "{e}")),
    }
}

fn emit(env: Envelope, pretty: bool, quiet: bool) -> i32 {
    if !quiet {
        println!("{}", env.to_json(pretty));
    }
    env.exit_code()
}

fn elapsed(t0: Instant) -> u64 {
    t0.elapsed().as_millis() as u64
}

/// The envelope of a demo that could not be built: a bug of Redes, not of the user's data.
fn demo_failure(command: &str, e: &RedesError) -> Envelope {
    Envelope::from_error(
        command,
        e,
        "La demostración no se pudo construir: es un fallo de Redes; repórtelo con este mensaje.",
    )
}

/// The envelope of a command that failed opening, reading or writing a file.
fn io_error(command: &str, e: &RedesError) -> Envelope {
    Envelope::from_error(command, e, io_hint(e.code()))
}

fn io_hint(code: ErrorCode) -> &'static str {
    match code {
        // D10: antes de v1 no hay migraciones; se regenera desde la entrega.
        ErrorCode::ProjectSchema => {
            "Regenere el proyecto: `redes proyecto nuevo --nombre X --crs EPSG:327NN --salida x.redes` y `redes -p x.redes importar plan --archivo plan.json` (o `importar dxf`)."
        }
        ErrorCode::ProjectChangedOnDisk => {
            "Vuelva a correr la orden: abrirá la revisión vigente del .redes y aplicará su cambio sobre ella."
        }
        ErrorCode::IoLocked => {
            "Otra orden de `redes` (o la app al guardar) retiene el archivo que nombra el mensaje: espere a que termine y vuelva a correr esta orden."
        }
        _ => "Verifique la ruta; use --dry-run para inspeccionar sin escribir.",
    }
}

fn command_id(c: &Cmd) -> &'static str {
    match c {
        Cmd::Esquema { .. } => "esquema",
        Cmd::Capacidades => "capacidades",
        Cmd::Aplicar(_) => aplicar::CMD,
        Cmd::Ficha { .. } => ficha::CMD,
        Cmd::Proyecto { cmd } => match cmd {
            ProyectoCmd::Nuevo { .. } => "proyecto.nuevo",
            ProyectoCmd::Demo { .. } => "proyecto.demo",
            ProyectoCmd::Plantilla { .. } => "proyecto.plantilla",
            ProyectoCmd::Cadena { .. } => "proyecto.cadena",
            ProyectoCmd::Ciudad { .. } => "proyecto.ciudad",
            ProyectoCmd::CatalogoTotal { .. } => "proyecto.catalogo_total",
            ProyectoCmd::Catalogo { .. } => "proyecto.catalogo",
            ProyectoCmd::Info => "proyecto.info",
            ProyectoCmd::Historial { .. } => historial::COMMAND,
            ProyectoCmd::Diff { .. } => "proyecto.diff",
            ProyectoCmd::Aprobar => "proyecto.aprobar",
        },
        Cmd::Importar { cmd } => match cmd {
            ImportarCmd::Plan { .. } => "importar.plan",
            ImportarCmd::Dxf { .. } => "importar.dxf",
            ImportarCmd::Topografia { .. } => "importar.topografia",
            ImportarCmd::Catalogo { .. } => "importar.catalogo",
            ImportarCmd::Ortofoto { .. } => "importar.ortofoto",
            ImportarCmd::Reimportar(_) => reimportar::CMD,
        },
        Cmd::Objeto { cmd } => match cmd {
            ObjetoCmd::Lista { .. } => "objeto.lista",
            ObjetoCmd::Ver { .. } => "objeto.ver",
            ObjetoCmd::Revision(c) => c.id(),
        },
        Cmd::Exportar { cmd } => cmd.id(),
        Cmd::Cantidades(_) => "cantidades",
        Cmd::Perfil(_) => "perfil",
        Cmd::Acta(_) => "acta",
        Cmd::Vista(_) => "vista",
        Cmd::Validar(_) => "validar",
        Cmd::Superficie { cmd } => superficie::id(cmd),
        Cmd::Terreno { cmd } => terreno::id(cmd),
        Cmd::Biblioteca { cmd } => match cmd {
            BibliotecaCmd::Revisar { .. } => "biblioteca.revisar",
            BibliotecaCmd::Validar { .. } => element_check::CMD,
            BibliotecaCmd::Importar { .. } => "biblioteca.importar",
            BibliotecaCmd::Lista { .. } => "biblioteca.lista",
            BibliotecaCmd::Limpiar { .. } => limpiar::CMD,
            BibliotecaCmd::Aplicar { .. } => "biblioteca.aplicar",
            BibliotecaCmd::Fijar { .. } => fijar::CMD,
            BibliotecaCmd::Cantidades { .. } => "biblioteca.cantidades",
            BibliotecaCmd::Hornear(_) => hornear::CMD,
            BibliotecaCmd::Resolver(_) => assembly::RESOLVE_CMD,
            BibliotecaCmd::Arbol(_) => assembly::TREE_CMD,
        },
    }
}

/// The system's clock, handed to every project the CLI opens or creates: the core reads none
/// (F15-08b, D61).
pub(crate) fn system_clock() -> api::Clock {
    api::Clock::Source(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs())
    })
}

/// Whether `run` holds the `.redes` it opened, and so may save it.
enum Hold {
    /// Held from before the opening to after the save (D147).
    Taken(api::ProyectoRetenido),
    /// `--dry-run` writes nothing and takes no lock (CA-09).
    DryRun,
    /// The lock could not be taken: a folder it cannot write into, a share without locks, or a
    /// `.redes` that was not there. The command still runs, as it did before the lock, so one that
    /// only reads answers; one that would save fails with this error instead.
    Refused(RedesError),
}

/// The project `run` works on, its path and its [`Hold`]. Another holder still makes it wait, and
/// past 10 s it fails (CA-07): only a lock that cannot be taken at all lets it run without one.
fn open_project(cli: &Cli, dry: bool) -> Result<(Project, PathBuf, Hold), Envelope> {
    let path = cli.project.clone().or_else(|| {
        std::env::current_dir()
            .ok()
            .and_then(|d| redes_core::api::find_upwards(&d))
    });
    let Some(path) = path else {
        return Err(Envelope::fail(
            "proyecto.abrir",
            vec![Diagnostic::new(
                "E_PROJ_NOT_FOUND",
                Severity::Error,
                "No hay proyecto: ni --project, ni $REDES_PROJECT, ni un *.redes en esta carpeta o sus padres.",
            )
            .hint("Cree uno con `redes proyecto demo --salida la-esperanza.redes`.")],
        ));
    };
    // Taking the lock creates its file and folders: a `.redes` that is not there gets none, and
    // the opening says it is missing (FIA-01, C4-R1).
    let held = if dry {
        Hold::DryRun
    } else if !path.is_file() {
        Hold::Refused(redes_err!(
            IoNotFound,
            "{}: no estaba al tomar el cerrojo",
            path.display()
        ))
    } else {
        match api::retener_proyecto(&api::DiskStorage, &path) {
            Ok(hold) => Hold::Taken(hold),
            Err(e) if e.code() == ErrorCode::IoLocked => {
                return Err(io_error("proyecto.abrir", &e));
            }
            Err(e) => Hold::Refused(e),
        }
    };
    match redes_core::api::abrir(&path) {
        Ok(mut p) => {
            p.set_journal_user(journal_identity(|k| std::env::var(k).ok()));
            p.set_clock(system_clock());
            Ok((p, path, held))
        }
        Err(e) => Err(io_error("proyecto.abrir", &e)),
    }
}

/// `biblioteca aplicar` left with `asignar_modelo` (F25-06, D136, D-2 (a)): it fails, with or
/// without a project and whatever it asks, and says how a piece is given to a node now.
fn retired_aplicar() -> Envelope {
    Envelope::fail(
        "biblioteca.aplicar",
        vec![Diagnostic::new(
            ErrorCode::ArgInvalid.as_str(),
            Severity::Error,
            "`redes biblioteca aplicar` ya no existe: una pieza se da a un nodo fijando un elemento de la biblioteca (F25-06, D136); el proyecto no cambia",
        )
        .hint(RETIRED_APLICAR_HINT)],
    )
}

const RETIRED_APLICAR_HINT: &str = "Use `redes biblioteca fijar --elemento <capa/familia/nombre@MAYOR.MENOR> (--codigo C… | --familia F [--subtipo S])`; `redes biblioteca lista --versiones` dice las referencias. Una pieza propia entra antes como elemento de la capa usuario con `redes biblioteca importar --glb <pieza.glb> --familia F --capa usuario --licencia L --autor A`.";

fn esquema(filtro: Option<&str>) -> Envelope {
    let mut fams = Vec::new();
    for f in api::familias::families() {
        if let Some(k) = filtro
            && !f.key.contains(k)
        {
            continue;
        }
        let attrs: Vec<serde_json::Value> = f
            .attrs
            .iter()
            .map(|a| {
                json!({
                    "clave": a.key,
                    "etiqueta": a.label,
                    "unidad": a.unit.key(),
                    "tipo": a.ty.key(),
                    "requerido": a.required,
                    "grupo": a.group.key(),
                    // Lista cerrada: los valores admitidos, para no adivinarlos (F12-15).
                    "valores": match a.ty {
                        api::familias::AttrType::Enum(v) => json!(v),
                        _ => serde_json::Value::Null,
                    },
                })
            })
            .collect();
        let types: Vec<serde_json::Value> = f
            .types
            .iter()
            .map(|t| json!({ "clave": t.key, "etiqueta": t.label, "requeridos": t.required }))
            .collect();
        fams.push(json!({
            "clave": f.key,
            "etiqueta": f.label,
            "categoria": f.category.key(),
            "rol": f.topo.key(),
            "geometria": f.geom.key(),
            "prefijo": f.code_prefix,
            "capacidades": caps::names(f.caps),
            "atributos": attrs,
            "subtipos": types,
        }));
    }

    let root = Cli::command();
    let mut comandos = Vec::new();
    for top in root.get_subcommands() {
        describe_leaves(top, "", &mut comandos);
    }

    Envelope::ok("esquema").with_data(json!({
        "motor": ENGINE_VERSION,
        "sobre": ENVELOPE_SCHEMA,
        "alcance": "visualización 3D y revisión; no calcula hidráulica, hidrología ni tierras",
        "familias": fams,
        "total_familias": api::familias::families().len(),
        "comandos": comandos,
        "opciones_globales": described_arguments(&root),
        "formatos": {
            "entrada": ["redes.plan/1", "redes.comandos/1 (redes aplicar)", "redes.topografia/1", "LAS 1.2–1.4 (ASPRS, clasificada; LAZ descomprimida fuera)", "redes.catalogo/1", "dxf (exportado por Redes, capa REDES_INFO)", "ortofoto: png/jpg + world file, geotiff", "glb (biblioteca importar, con <pieza>.despiece.json)"],
            "salida": [
                "dxf",
                "dxf (planta 2D)",
                "geojson",
                "glb",
                "svg",
                "csv (cantidades)",
                "csv (acta)",
                "html (acta)"
            ]
        },
        "crs": {
            "admitidos": redes_core::api::crs::SUPPORTED,
            "transformaciones": redes_core::api::crs::TRANSFORMATIONS.iter().map(|t| json!({
                "codigo": format!("EPSG:{}", t.code), "nombre": t.name,
                "autoridad": t.authority, "exactitud_m": t.accuracy_m, "area": t.area,
            })).collect::<Vec<_>>(),
        },
        "datums_verticales": redes_core::api::terreno::VerticalDatum::ALL.iter().map(|d| json!({
            "clave": d.key(), "nombre": d.label(),
        })).collect::<Vec<_>>(),
        "comandos_lote": batch_commands(),
        "codigos_error": error_catalogue(),
    }))
}

/// The `op` a `redes.comandos/1` batch accepts, with their fields (F15-14f, D58).
fn batch_commands() -> serde_json::Value {
    let ops: Vec<serde_json::Value> = api::lote::COMMAND_SPECS
        .iter()
        .map(|spec| {
            let fields: Vec<serde_json::Value> = spec
                .fields
                .iter()
                .map(|f| json!({ "nombre": f.name, "requerido": f.required, "tipo": f.kind }))
                .collect();
            json!({ "op": spec.op, "descripcion": spec.description, "campos": fields })
        })
        .collect();
    json!({ "schema": api::lote::BATCH_SCHEMA, "ops": ops })
}

/// Every command that runs (a leaf of the clap tree, at any depth) with its arguments, so an
/// agent never has to guess them (F15-16).
fn describe_leaves(cmd: &clap::Command, parent: &str, out: &mut Vec<serde_json::Value>) {
    let name = if parent.is_empty() {
        cmd.get_name().to_string()
    } else {
        format!("{parent} {}", cmd.get_name())
    };
    // A retired command is still recognised to say what replaced it, but no longer published.
    if cmd.is_hide_set() {
        return;
    }
    if cmd.has_subcommands() {
        for sub in cmd.get_subcommands() {
            describe_leaves(sub, &name, out);
        }
        return;
    }
    out.push(json!({
        "nombre": name,
        "descripcion": about(cmd),
        "argumentos": described_arguments(cmd),
    }));
}

fn described_arguments(cmd: &clap::Command) -> Vec<serde_json::Value> {
    cmd.get_arguments()
        .filter(|a| !matches!(a.get_id().as_str(), "help" | "version"))
        .map(|a| {
            json!({
                "nombre": a.get_long().unwrap_or(a.get_id().as_str()),
                "requerido": a.is_required_set(),
                "ayuda": a.get_help().map(|h| h.to_string()).unwrap_or_default(),
            })
        })
        .collect()
}

fn about(c: &clap::Command) -> String {
    c.get_about().map(|a| a.to_string()).unwrap_or_default()
}

/// Every code `redes esquema` publishes: the errors from the one table the envelope's exit code
/// also reads (`ErrorCode`, F15-06), then the warnings, which never change the exit code.
fn error_catalogue() -> Vec<(&'static str, &'static str, i32)> {
    ErrorCode::ALL
        .iter()
        .map(|c| (c.as_str(), c.description(), c.exit_code()))
        .chain(
            WARNING_CODES
                .iter()
                .chain(hornear::WARNING_CODES)
                .chain(limpiar::WARNING_CODES)
                .chain(superficie::WARNING_CODES)
                .chain(api::terreno::calidad::WARNING_CODES)
                .chain(redes_core::api::importar::WARNING_CODES)
                .chain(redes_core::api::ortofoto::WARNING_CODES)
                .chain(redes_core::api::biblioteca::WARNING_CODES)
                .chain(redes_core::api::biblioteca::LAYER_WARNING_CODES)
                .chain(redes_core::api::biblioteca::PIN_WARNING_CODES)
                .chain(redes_core::api::ifc::WARNING_CODES)
                .copied(),
        )
        .collect()
}

const WARNING_CODES: &[(&str, &str, i32)] = &[
    (
        "W_OBJETO_DESCARTADO",
        "importar: un objeto de la entrega no entró (sin ninguna cota, extremo que no está, línea incompleta…); uno por objeto, con su motivo, y data.descartados los cuenta",
        0,
    ),
    (
        "W_DESPIECE_AUSENTE",
        "biblioteca importar: la pieza propia no trae <pieza>.despiece.json junto al .glb; se dibuja y sale en sin_despiece",
        0,
    ),
    (
        "W_DESPIECE_INVALIDO",
        "biblioteca importar o validar: el despiece de la pieza propia o del elemento (o la ficha del elemento: sin fuente o sin cita) no cumple redes.despiece/1 (esquema, unidades en m, fuente, material o motivo, --escala distinta de 1); no se cuenta",
        0,
    ),
    (
        "W_DESPIECE_NO_DECLARADO",
        "biblioteca importar o validar: un objeto con malla del .glb sin redes_parte o con un componente que el despiece no declara (en un elemento, ni no_se_cuenta ni la parte de un componente); no se cuenta",
        0,
    ),
    (
        "W_DESPIECE_SIN_OBJETO",
        "biblioteca importar o validar: un componente del despiece sin ningún objeto con ese redes_parte en el .glb; no se cuenta",
        0,
    ),
    (
        "W_DESPIECE_CANTIDAD",
        "biblioteca importar o validar: un volumen fuera de tolerancia (máx(0,5 %; 1 cm³)), una malla abierta o un número de piezas distinto del modelo, o la ficha de dibujo de un elemento con se_cuenta (D112 b); no se cuenta",
        0,
    ),
    (
        "W_GLB_PESADO",
        "biblioteca importar: el .glb pasa de 60 000 triángulos; entra, pero el visor sin GPU (--cpu) irá lento",
        0,
    ),
    (
        "W_ESCENA_COTA_LOCAL",
        "exportar blender: la escena está en coordenadas locales, E, N y cota menos el origen que da `origen` (D95); las propiedades redes_* guardan las cotas reales",
        0,
    ),
    (
        "W_SIN_CERROJO",
        "una orden que no escribe nada corrió sin el cerrojo del .redes porque no se pudo tomar (carpeta de solo lectura, ruta de red sin bloqueos); el mensaje trae el motivo. Una orden que guardaría el proyecto o escribiría un archivo (vista, exportar, biblioteca hornear, --csv, --salida) falla con ese error y no escribe nada",
        0,
    ),
    (
        "W_EPOCA_DISTINTA",
        "importar plan, DXF, topografía u ortofoto: la entrega declara otra época de coordenadas (`epoca`, --epoca) que otra entrega del proyecto; entra, pero Redes no traslada coordenadas entre épocas",
        0,
    ),
];

/// What to do when the project cannot be approved yet.
fn approval_hint(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::StateObserved => {
            "Use `redes objeto lista --estado observado` y `objeto observaciones --codigo X`; cierre cada una con `objeto cerrar-observacion` o apruebe con `--cerrar-todas`."
        }
        ErrorCode::StatePending => {
            "Use `redes objeto lista --estado pendiente` y apruébelos uno a uno."
        }
        _ => "Vea el estado con `redes proyecto info`.",
    }
}

fn project_info(p: &Project, path: &Path) -> Envelope {
    let (pnd, ok, obs) = p.revision_counts();
    let bbox = p.bbox();
    let (z0, z1) = p.z_range();
    Envelope::ok("proyecto.info").with_data(json!({
        "nombre": p.name,
        "crs": p.crs,
        "estado": p.estado.key(),
        "revision": p.revision,
        "archivo": path.display().to_string(),
        "objetos": p.count(),
        "nodos": p.nodes.iter().filter(|n| !n.deleted).count(),
        "arcos": p.links.iter().filter(|l| !l.deleted).count(),
        "revision_objetos": { "pendientes": pnd, "aprobados": ok, "observados": obs },
        "terreno": p.terrain.as_ref().map(|t| json!({
            "nombre": t.name, "puntos": t.points.len(), "triangulos": t.tris.len(),
            "datum_vertical": t.vertical_datum.key(),
            "puntos_levantamiento": t.survey.as_ref().map(|s| s.points.len()),
            "quiebres": t.survey.as_ref().map(|s| s.breaklines.len()),
            "contorno": t.boundary.is_some(),
            "huecos": t.holes.len(),
        })),
        "catalogos": p.catalogos.iter().map(|c| json!({
            "red": c.red.key(), "material": c.material().key(),
            "asignacion": c.asignacion, "nivel": c.asignacion.label(),
            "fabricante": c.catalogo.manufacturer, "linea": c.catalogo.line,
            "norma": c.catalogo.standard, "documento": c.catalogo.source.document,
            "tubos": c.catalogo.pipes.len(), "accesorios": c.catalogo.fittings.len(),
            "archivo": c.archivo,
        })).collect::<Vec<_>>(),
        "ortofoto": p.ortofoto.as_ref().map(|o| json!({
            "fuente": o.source, "formato_origen": o.source_format, "crs": o.crs,
            "reproyeccion": o.reprojection, "remuestreo": o.resampling,
            "extension": o.extent, "m_por_px": o.metres_per_px,
            "ancho_px": o.width_px, "alto_px": o.height_px,
            "niveles": o.data.levels, "teselas": o.data.tiles, "archivo": o.data.file,
            "nota": o.note, "problema": o.problem,
        })),
        "copias_danadas": redes_core::api::biblioteca::damaged_copies(p),
        "zonas": p.zonas.iter().map(|z| json!({
            "nombre": z.name, "codigos": z.codes.len(), "poligono": !z.polygon.is_empty(),
        })).collect::<Vec<_>>(),
        "datum_vertical_red": p.vertical_datum.key(),
        "bbox": bbox.to_array(),
        "cota_min": round(z0, 3),
        "cota_max": round(z1, 3),
        "crs_nombre": redes_core::api::crs::Crs::parse(&p.crs).ok().map(|c| c.name),
        "fuentes": p.fuentes.iter().map(|f| json!({
            "app": f.app, "archivo": f.archivo, "formato": f.formato, "importado_en": f.importado_en,
            "crs": f.crs, "reproyeccion": f.reprojection,
        })).collect::<Vec<_>>(),
    }))
}

/// One `W_OBJETO_DESCARTADO` per object an import left out, with its reason (RD-B1): a partial
/// import is never a silent `ok:true`; `data.descartados` keeps the count.
pub(crate) fn discarded_warnings(discarded: &[String]) -> Vec<Diagnostic> {
    discarded
        .iter()
        .map(|why| {
            Diagnostic::new("W_OBJETO_DESCARTADO", Severity::Warning, why.clone()).hint(
                "El objeto no entró: corrija la entrega (o reexporte el DXF con esta versión) y vuelva a importar.",
            )
        })
        .collect()
}

/// The file a command line names, as the import command carries it.
pub fn imported_file(path: &Path) -> api::ImportedFile {
    api::ImportedFile::at(path.to_string_lossy())
}

/// An import through the change channel, reading the delivery from the disk (F15-14d).
pub fn apply_import(p: &mut Project, comando: api::Comando) -> Result<api::Efecto, RedesError> {
    api::aplicar_con(p, comando, &api::FuentesDisco)
}

/// An import that applied but did not report what its command reads: a bug, not the user's.
pub fn unexpected_report(command: &str) -> Envelope {
    Envelope::from_error(
        command,
        &redes_err!(Internal, "la importación no trajo su informe"),
        "Repórtelo con la salida completa.",
    )
}

/// With `--dry-run` the import is real but `p` is the copy `run` does not save (F12-15, F15-14b):
/// the report (additions, discards with their reason, warnings, errors) is the same.
fn importar(p: &mut Project, path: &Path, cmd: ImportarCmd, dry: bool) -> Envelope {
    let mut layers = None;
    let (command, comando) = match cmd {
        ImportarCmd::Plan {
            archivo,
            crs,
            sin_terrazas,
            sin_oficial,
        } => {
            layers = Some(crate::layers::roots(sin_oficial));
            let comando = api::Comando::ImportarPlan {
                archivo: imported_file(&archivo),
                crs: crs.source(),
                sin_terrazas,
            };
            ("importar.plan", comando)
        }
        ImportarCmd::Dxf { archivo, crs } => (
            "importar.dxf",
            api::Comando::ImportarDxf {
                archivo: imported_file(&archivo),
                crs: crs.source(),
            },
        ),
        ImportarCmd::Topografia {
            archivo,
            crs,
            calidad,
            nube,
            superficie,
            agregar,
            sin_terrazas,
        } => {
            return import_survey(
                p,
                &archivo,
                &crs.source(),
                &calidad,
                &nube,
                SurveyTarget {
                    superficie,
                    agregar,
                    sin_terrazas,
                },
                dry,
            );
        }
        ImportarCmd::Catalogo {
            archivo,
            red,
            zona,
            tramos,
        } => {
            let comando = api::Comando::ImportarCatalogo {
                archivo: imported_file(&archivo),
                red: red.clone(),
                zona,
                tramos,
            };
            return import_catalogue(p, comando, &red, dry);
        }
        ImportarCmd::Reimportar(a) => return reimportar::ejecutar(p, &a, dry),
        ImportarCmd::Ortofoto {
            archivo,
            world,
            crs,
        } => {
            let comando = api::Comando::ImportarOrtofoto {
                archivo: imported_file(&archivo),
                world: world.map(|w| w.to_string_lossy().into_owned()),
                crs: crs.source(),
                nota: None,
            };
            return import_orthophoto(p, path, comando, dry);
        }
    };
    let applied = match &layers {
        Some(roots) => api::aplicar_con_bibliotecas(p, comando, &api::FuentesDisco, roots),
        None => apply_import(p, comando),
    };
    match applied.map(|e| e.informe) {
        Ok(Some(api::InformeImportacion::Plan(rep) | api::InformeImportacion::Dxf(rep))) => {
            Envelope::ok(command)
                .with_diagnostics(
                    discarded_warnings(&rep.descartados)
                        .into_iter()
                        .chain(epoch_warnings(&rep.epoch_warnings))
                        .chain(element_warnings(&rep.element_warnings))
                        .collect(),
                )
                .with_data(json!({
                    "formato": rep.formato,
                    "nodos": rep.nodos,
                    "arcos": rep.arcos,
                    "puntos_terreno": rep.puntos_terreno,
                    "catalogos": rep.catalogos,
                    "crs": p.crs,
                    "reproyeccion": rep.reproyeccion,
                    "sin_terrazas": rep.sin_terrazas,
                    "elementos_fijados": rep.elementos_fijados,
                    "elementos_no_encontrados": rep.elementos_no_encontrados,
                    "descartados": rep.descartados.len(),
                    "detalle_descartes": rep.descartados,
                    "avisos": rep.avisos.len(),
                    "detalle_avisos": rep.avisos,
                    "objetos_totales": p.count(),
                    "dry_run": dry,
                    "guardado": !dry,
                    "siguiente": if dry {
                        "sin --dry-run para importar"
                    } else {
                        "redes vista --salida vista.svg"
                    }
                }))
        }
        Ok(_) => unexpected_report(command),
        Err(e) => {
            let code = e.code();
            let pista = match code {
                ErrorCode::FormatNotRedes | ErrorCode::FormatParse if command == "importar.dxf" => {
                    "`importar dxf` solo lee DXF exportados por Redes (capa REDES_INFO). Un DXF de otra aplicación se adapta con la skill `skills/redes-ingesta`, que escribe un `redes.plan/1`; luego `redes importar plan --archivo plan.json`."
                }
                ErrorCode::FormatVersion => {
                    "La app solo importa `redes.plan/1`: reescriba el plan con la skill `skills/redes-ingesta` (references/plan.md)."
                }
                ErrorCode::FormatField => {
                    "Use solo los campos del contrato (skills/redes-ingesta/references/plan.md §2); el mensaje sugiere el nombre válido más parecido. Cada `dato` trae `valor`, `unidad` y `fuente` no vacías (§2, `datos`; un adimensional lleva `\"unidad\": \"-\"`): complete los que nombra el mensaje con lo que dice la entrega, sin suponer. La implantación de una estructura va en m y en H/V, sin convertir (§2.6)."
                }
                ErrorCode::Crs => CRS_HINT,
                ErrorCode::CrsOutOfArea => AREA_HINT,
                ErrorCode::Datum => DATUM_HINT,
                _ => {
                    "Revise el archivo. Los formatos ajenos se adaptan con la skill `skills/redes-ingesta` y entran como `redes.plan/1`."
                }
            };
            Envelope::fail(command, vec![Diagnostic::from(&e).hint(pista)])
        }
    }
}

pub const CRS_HINT: &str = "Declare el CRS de la entrega (en el plan `proyecto.crs`, en la topografía `crs`, o con --crs): un código EPSG de la tabla (`redes esquema`, docs/04), una cadena PROJ o un WKT; Redes reproyecta al CRS del proyecto. Desde o hacia PSAD56 diga también la transformación publicada (`transformacion` o --transformacion, p. ej. EPSG:3990 del IGM Ecuador). Si la entrega no dice su CRS o su datum, pregunte a quien la hizo: nunca se supone.";
const EPOCH_HINT: &str = "Redes no traslada coordenadas entre épocas (D38): si la diferencia importa a la escala del proyecto, lleve las entregas a la misma época en origen (p. ej. con el modelo de velocidades de SIRGAS) y vuelva a importarlas; si no, el aviso queda como constancia.";

/// What looking for the plan's library elements warned about (F25-05): an element not found,
/// a shadowed layer, a stale index.
pub(crate) fn element_warnings(warnings: &[(&'static str, String)]) -> Vec<Diagnostic> {
    warnings
        .iter()
        .map(|(code, message)| {
            Diagnostic::new(code, Severity::Warning, message.clone()).hint(ELEMENT_HINT)
        })
        .collect()
}

const ELEMENT_HINT: &str = "El nodo se dibuja con su pieza de respaldo hasta que su elemento esté en una capa encendida: `redes biblioteca lista --versiones` dice qué hay; no se inventa otro (docs/28 §8.4).";

pub(crate) fn epoch_warnings(warnings: &[String]) -> Vec<Diagnostic> {
    warnings
        .iter()
        .map(|w| {
            Diagnostic::new(api::importar::EPOCH_MIX, Severity::Warning, w.clone()).hint(EPOCH_HINT)
        })
        .collect()
}

const DATUM_MIX_HINT: &str = "Cada superficie se dibuja con sus cotas, pero Redes no convierte entre datums verticales (D29): no compare cotas de superficies en datums distintos. Declare el datum de cada levantamiento (`datum_vertical`) o conviértalo en origen.";
const AREA_HINT: &str = "Las coordenadas no caen en la zona del CRS declarado: compruebe la zona y el hemisferio (17S y 17N no son intercambiables) o si la entrega está en otro sistema (TMQ, un origen MAGNA-SIRGAS…). Pregunte a quien la hizo; nunca se supone (references/crs.md).";
const DATUM_HINT: &str = "Declare el mismo datum vertical (`datum_vertical`: egm2008, egm96, elipsoidal, nivelacion_igm o no_declarado) en el plan y en la topografía. Redes no convierte cotas entre datums: conviértalas en origen (p. ej. con el modelo de geoide) y vuelva a escribir el archivo.";

const CLOUD_HINT: &str = "--clases, --paso y --datum-vertical son solo para nubes LAS: clases ASPRS de 0 a 255 separadas por comas, --paso en metros mayor que 0 sobre una nube en un CRS proyectado (docs/04).";

/// The surface `importar topografia` writes and how.
struct SurveyTarget {
    superficie: Option<String>,
    agregar: bool,
    sin_terrazas: bool,
}

fn import_survey(
    p: &mut Project,
    archivo: &Path,
    given: &api::importar::SourceCrs,
    calidad: &QualityArgs,
    nube: &CloudArgs,
    target: SurveyTarget,
    dry: bool,
) -> Envelope {
    const COMMAND: &str = "importar.topografia";
    let options = match calidad.options() {
        Ok(o) => o,
        Err(e) => {
            return Envelope::fail(
                COMMAND,
                vec![Diagnostic::from(&e)
                    .hint("Umbrales en metros, mayores que 0; omítalos para usar los de revisión (docs/04).")],
            );
        }
    };
    let cloud = match nube.options() {
        Ok(o) => o,
        Err(e) => {
            return Envelope::fail(
                COMMAND,
                vec![Diagnostic::new("E_ARG_INVALID", Severity::Error, e).hint(CLOUD_HINT)],
            );
        }
    };
    let adding = target.agregar;
    let comando = api::Comando::ImportarTopografia {
        archivo: imported_file(archivo),
        superficie: target.superficie,
        agregar: target.agregar,
        sin_terrazas: target.sin_terrazas,
        crs: given.clone(),
        nube: cloud,
        calidad: options,
    };
    match apply_import(p, comando).map(|e| e.informe) {
        Ok(Some(api::InformeImportacion::Topografia(rep))) => Envelope::ok(COMMAND)
            .with_data(json!({
                "topografia": rep,
                "calidad": rep.calidad,
                "superficies": p.surface_summaries(),
                "dry_run": dry,
                "guardado": !dry,
                "siguiente": if dry {
                    "sin --dry-run para importar"
                } else {
                    "redes vista --salida vista.svg"
                }
            }))
            .with_diagnostics(
                rep.calidad
                    .warnings()
                    .into_iter()
                    .chain(rep.coded_warnings.iter().map(|(code, msg)| {
                        let hint = if *code == api::importar::EPOCH_MIX {
                            EPOCH_HINT
                        } else {
                            DATUM_MIX_HINT
                        };
                        Diagnostic::new(code, Severity::Warning, msg.clone()).hint(hint)
                    }))
                    .collect(),
            ),
        Ok(_) => unexpected_report(COMMAND),
        Err(e) => {
            let code = e.code();
            let pista = match code {
                ErrorCode::Crs => CRS_HINT,
                ErrorCode::CrsOutOfArea => AREA_HINT,
                ErrorCode::Datum => DATUM_HINT,
                ErrorCode::TopoElevation => {
                    "Una cota así no es terreno: si la malla usa un valor «sin dato» (−9999, −32768…), declárelo en `malla.sin_dato`; si los puntos vienen en otra unidad, conviértalos a metros en la traducción (references/topografia.md). Redes no recorta ni descarta cotas."
                }
                ErrorCode::SurfaceMissing
                | ErrorCode::SurfaceAmbiguous
                | ErrorCode::SurfaceName => {
                    "Vea las superficies con `redes superficie listar`; --superficie crea una nueva si no se pide --agregar."
                }
                ErrorCode::SurfaceMerge => {
                    "Importe la superficie entera de nuevo (sin --agregar) con todos sus puntos, o junte los dos levantamientos en un solo redes.topografia/1 con la skill (references/topografia.md)."
                }
                ErrorCode::TopoPoint if adding => {
                    "Con --agregar, los números de punto del archivo no pueden repetir los de la superficie: renumere la ampliación en la traducción (references/topografia.md)."
                }
                ErrorCode::LasCompressed => {
                    "Descomprima la nube fuera de Redes (`pdal translate nube.laz nube.las` o `laszip -i nube.laz -o nube.las`) e importe el .las (references/topografia.md §LAS)."
                }
                ErrorCode::LasFormat => {
                    "Redes lee LAS 1.2, 1.3 y 1.4 del estándar ASPRS (formatos de punto 0 a 10). Convierta la nube con PDAL o LAStools a una de esas versiones (references/topografia.md §LAS)."
                }
                ErrorCode::LasNoClasses => {
                    "Redes no clasifica la nube: pida la clasificación a quien la entregó o hágala fuera (PDAL, LAStools), o diga qué clases son suelo con --clases (references/topografia.md §LAS)."
                }
                ErrorCode::ArgInvalid => CLOUD_HINT,
                _ => {
                    "La topografía entra solo como `redes.topografia/1`. Tradúzcala con la skill `skills/redes-ingesta` (references/topografia.md): el mensaje dice qué punto, línea o polígono no cuadra; corríjalo en la traducción o pregunte al usuario, nunca lo adivine."
                }
            };
            Envelope::fail(COMMAND, vec![Diagnostic::from(&e).hint(pista)])
        }
    }
}

/// `redes importar ortofoto`: the image goes in through `importar_ortofoto`, and the save at the
/// end of `run` writes its tiles beside the project; with `--dry-run` nothing is written and the
/// report is the same.
fn import_orthophoto(p: &mut Project, path: &Path, comando: api::Comando, dry: bool) -> Envelope {
    const COMMAND: &str = "importar.ortofoto";
    match apply_import(p, comando).map(|e| e.informe) {
        Ok(Some(api::InformeImportacion::Ortofoto(mut rep))) => {
            rep.file = p
                .ortofoto
                .as_ref()
                .filter(|_| !dry)
                .map(|o| api::ortofoto::file_name(path, &o.data.blake3));
            let warnings = rep
                .warnings
                .iter()
                .map(|(code, msg)| {
                    let d = Diagnostic::new(code, Severity::Warning, msg.clone());
                    if *code == api::importar::EPOCH_MIX {
                        d.hint(EPOCH_HINT)
                    } else {
                        d
                    }
                })
                .collect();
            Envelope::ok(COMMAND)
                .with_data(json!({
                    "ortofoto": rep,
                    "dry_run": dry,
                    "guardado": !dry,
                    "siguiente": if dry {
                        "sin --dry-run para importar"
                    } else {
                        "abra el proyecto en la app: Terreno → Ortofoto"
                    }
                }))
                .with_diagnostics(warnings)
        }
        Ok(_) => unexpected_report(COMMAND),
        Err(e) => {
            let code = e.code();
            let hint = match code {
                ErrorCode::Crs => CRS_HINT,
                ErrorCode::CrsOutOfArea => AREA_HINT,
                ErrorCode::OrthophotoGeoref => {
                    "La ortofoto necesita su georreferencia: el world file que entregó quien la hizo (.pgw, .jgw, .tfw o .wld junto a la imagen, o --world) o un GeoTIFF con sus etiquetas. Si no la trae, pídala (o gdal_translate -of GTiff desde el original georreferenciado); Redes no la supone ni la ajusta a ojo."
                }
                ErrorCode::OrthophotoTooLarge => {
                    "Pártala en hojas (gdal_retile) o bájele la resolución (gdal_translate -outsize o -tr) fuera de la app e importe la que cubre la obra."
                }
                _ => {
                    "Entregue PNG, JPEG o GeoTIFF RGB(A) de 8 bits; otro formato (ECW, JP2, MrSID, TIFF de 16 bits) se convierte fuera de la app (gdal_translate -ot Byte -of PNG) con su world file (-co WORLDFILE=YES). Ver skills/redes-ingesta/references/ortofoto.md."
                }
            };
            Envelope::fail(COMMAND, vec![Diagnostic::from(&e).hint(hint)])
        }
    }
}

/// `p` is already the in-memory copy when `dry` (see `run`).
fn import_catalogue(p: &mut Project, comando: api::Comando, red: &str, dry: bool) -> Envelope {
    const COMMAND: &str = "importar.catalogo";
    if redes_core::api::catalogo::Network::parse(red).is_none() {
        return Envelope::fail(
            COMMAND,
            vec![
                Diagnostic::new(
                    "E_ARG_INVALID",
                    Severity::Error,
                    format!("--red `{red}`: se espera `agua` o `saneamiento`"),
                )
                .hint("El ingeniero dice qué red usa el catálogo; no se adivina por el material."),
            ],
        );
    }
    match apply_import(p, comando).map(|e| e.informe) {
        Ok(Some(api::InformeImportacion::Catalogo(rep))) => {
            Envelope::ok(COMMAND).with_data(json!({
                "catalogo": rep,
                "dry_run": dry,
                "guardado": !dry,
                "siguiente": if dry {
                    "sin --dry-run para importar"
                } else {
                    "redes proyecto info"
                }
            }))
        }
        Ok(_) => unexpected_report(COMMAND),
        Err(e) => {
            let code = e.code();
            let hint = if code == ErrorCode::CatalogueAssignment {
                "La asignación la dice la entrega: `--zona` nombra una zona de `zonas` del plan (impórtelo antes) y `--tramos` códigos de tramos o accesorios de esa red que declaran el material del catálogo. Si no casan, pregunte al ingeniero; no se ajusta."
            } else {
                "El catálogo entra solo como `redes.catalogo/1`. Tradúzcalo con la skill `skills/redes-catalogo` desde la ficha técnica del fabricante: el mensaje dice qué campo y qué DN no cuadran. Lo que la ficha no publica se declara `no_publicado`; si falta, pregunte al ingeniero, nunca lo invente."
            };
            Envelope::fail(COMMAND, vec![Diagnostic::from(&e).hint(hint)])
        }
    }
}

fn objeto(p: &mut Project, path: &Path, cmd: ObjetoCmd, dry: bool) -> Envelope {
    match cmd {
        ObjetoCmd::Lista { familia, estado } => {
            let filtro_estado = estado.as_deref().map(|e| e.to_ascii_lowercase());
            let mut items = Vec::new();
            for n in p.nodes.iter().filter(|n| !n.deleted) {
                if let Some(f) = &familia
                    && !n.family.contains(f.as_str())
                {
                    continue;
                }
                if let Some(e) = &filtro_estado
                    && n.estado.key() != e
                {
                    continue;
                }
                items.push(json!({
                    "codigo": n.code, "familia": n.family, "subtipo": n.ty,
                    "estado": n.estado.key(), "e": round(n.pos.x, 3), "n": round(n.pos.y, 3),
                    "cota_solera": n.cota_solera().map(|z| round(z, 3)), "nota": n.nota_vigente()
                }));
            }
            for l in p.links.iter().filter(|l| !l.deleted) {
                if let Some(f) = &familia
                    && !l.family.contains(f.as_str())
                {
                    continue;
                }
                if let Some(e) = &filtro_estado
                    && l.estado.key() != e
                {
                    continue;
                }
                let (medida, longitud) = api::cantidades::LengthMeasure::of(l);
                items.push(json!({
                    "codigo": l.code, "familia": l.family, "subtipo": l.ty,
                    "estado": l.estado.key(), "diametro_mm": l.dn(), "nota": l.nota_vigente(),
                    "longitud_m": round(longitud, 2), "longitud_medida": medida.label(),
                    "longitud_planta_m": round(l.length_2d(), 2),
                    "referencia_z": l.height_reference().map(|r| r.key()),
                    "dibujo_como_linea": l.line_reason()
                }));
            }
            Envelope::ok("objeto.lista").with_data(json!({ "total": items.len(), "items": items }))
        }
        ObjetoCmd::Ver { codigo, fichas } => {
            objeto_ver::ejecutar(p, path, &codigo, fichas.as_deref())
        }
        ObjetoCmd::Revision(c) => observaciones::ejecutar(p, c, dry),
    }
}

fn slug(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

fn round(v: f64, d: i32) -> f64 {
    let f = 10f64.powi(d);
    (v * f).round() / f
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D147: a save refused because the `.redes` moved on, and a lock that never came, each say
    /// what to do: run the command again.
    #[test]
    fn a_changed_or_held_redes_asks_to_run_the_command_again() {
        for code in [ErrorCode::ProjectChangedOnDisk, ErrorCode::IoLocked] {
            let hint = io_hint(code);
            assert!(
                hint.to_lowercase().contains("vuelva a correr"),
                "{code:?}: {hint}"
            );
        }
        assert!(io_hint(ErrorCode::ProjectChangedOnDisk).contains("revisión vigente"));
    }

    #[test]
    fn the_catalogue_is_the_table_the_envelope_reads() {
        for (code, _, exit) in error_catalogue() {
            let d = Diagnostic::new(code, Severity::Error, "x");
            if code.starts_with("E_") {
                assert_eq!(redes_core::api::exit_for(&d), exit, "{code}");
                assert_ne!(exit, 0, "{code}");
            } else {
                assert_eq!(exit, 0, "{code}");
            }
        }
        let published: Vec<&str> = error_catalogue().iter().map(|c| c.0).collect();
        for code in ErrorCode::ALL {
            assert!(published.contains(&code.as_str()), "{code}");
        }
    }

    #[test]
    fn every_code_the_cli_writes_is_in_the_table() {
        let sources = [
            include_str!("main.rs"),
            include_str!("acta.rs"),
            include_str!("diff.rs"),
            include_str!("ficha.rs"),
            include_str!("hornear.rs"),
            include_str!("observaciones.rs"),
            include_str!("perfil.rs"),
            include_str!("reimportar.rs"),
            include_str!("superficie.rs"),
            include_str!("validar.rs"),
        ];
        for text in sources {
            for (i, _) in text.match_indices("\"E_") {
                let code: String = text[i + 1..]
                    .chars()
                    .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
                    .collect();
                let bare_prefix = code == "E_";
                assert!(
                    bare_prefix || ErrorCode::from_code(&code).is_some(),
                    "{code}"
                );
            }
        }
    }

    #[test]
    fn the_hint_follows_the_typed_code_not_the_message() {
        let schema = RedesError::new(ErrorCode::ProjectSchema, "E_IO_NOT_FOUND: texto engañoso");
        let env = io_error("proyecto.abrir", &schema);
        let d = &env.diagnostics[0];
        assert_eq!(d.code, "E_PROJ_SCHEMA");
        assert_eq!(env.exit_code(), redes_core::api::exit::NOT_FOUND);
        assert!(d.hint.as_deref().is_some_and(|h| h.contains("Regenere")));

        let denied = RedesError::io_at(
            Path::new("x.redes"),
            &std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        );
        let env = io_error("proyecto.abrir", &denied);
        assert_eq!(env.diagnostics[0].code, "E_IO_PERMISSION");
        assert_eq!(env.exit_code(), redes_core::api::exit::IO);
        assert!(
            env.diagnostics[0]
                .hint
                .as_deref()
                .is_some_and(|h| h.contains("ruta"))
        );
    }
}
