//! CLI de **Redes**: visor 3D de redes ya diseñadas.
//!
//! No calcula ingeniería. Importa lo que producen otras aplicaciones, lo deja revisar y aprobar,
//! y lo devuelve al CAD. Toda salida es un sobre JSON `redes.envelope/1`.

// F15-10: a malformed input or a poisoned lock never panics outside the tests.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod acta;
mod diff;
mod ficha;
mod hornear;
mod observaciones;
mod perfil;
mod reimportar;
mod superficie;
mod svg;
mod validar;

use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{Args, CommandFactory, Parser, Subcommand};
use redes_core::catalogue::Assignment;
use redes_core::envelope::{Diagnostic, ENGINE_VERSION, ENVELOPE_SCHEMA, Envelope, Severity};
use redes_core::export;
use redes_core::families::{self, caps};
use redes_core::ingest;
use redes_core::model::{EstadoProyecto, Project};
use redes_core::terrain_contours;
use redes_core::terrain_quality;
use redes_core::view::{self, Camera, Layers};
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
        cmd: ExportarCmd,
    },
    /// Biblioteca de modelos 3D (piezas hechas en Blender).
    Biblioteca {
        #[command(subcommand)]
        cmd: BibliotecaCmd,
    },
    /// Listado de cantidades: objetos, longitudes, volúmenes y pesos, con su procedencia.
    ///
    /// No valora: emite cantidades. La hoja de precios es de otra aplicación.
    Cantidades {
        /// `familia`, `longitud`, `volumen`, `area`, `peso`, `todo` o `despiece` (lista de
        /// materiales: los componentes de las piezas horneadas sumados, D24).
        #[arg(long, default_value = "todo")]
        grupo: String,
        /// Escribe el listado en CSV (Excel lo abre con acentos).
        #[arg(long)]
        csv: Option<PathBuf>,
        /// Umbral de discrepancia declarado/medido, en porcentaje.
        #[arg(long, default_value_t = 10.0)]
        tolerancia: f64,
    },
    /// Perfil longitudinal de un colector (SVG y JSON): rasante, solera, clave, pozos, DN y pendiente.
    Perfil(perfil::PerfilArgs),
    /// Acta de revisión: estados y observaciones en CSV (Excel) o HTML imprimible (F13-04).
    Acta(acta::ActaArgs),
    /// Vista 3D del modelo en SVG (sin GPU, apta para agentes).
    Vista {
        #[arg(long)]
        salida: PathBuf,
        #[arg(long, default_value_t = -55.0)]
        azimut: f32,
        #[arg(long, default_value_t = 32.0)]
        elevacion: f32,
        /// Distancia de la cámara (0 = encuadrar automáticamente).
        #[arg(long, default_value_t = 0.0)]
        distancia: f64,
        #[arg(long, default_value_t = 1200.0)]
        ancho: f32,
        #[arg(long, default_value_t = 760.0)]
        alto: f32,
    },
    /// Validación geométrica de la red importada: informe de hallazgos (no es hidráulica ni norma).
    Validar(validar::ValidarArgs),
    /// Superficies del proyecto (F21-07): terreno existente, proyectado, ampliaciones. Una es la
    /// de referencia (cotas, validar, rasante del perfil, sombreado); las demás solo se dibujan
    /// y se perfilan. Se importan con `importar topografia --superficie <nombre>`.
    Superficie {
        #[command(subcommand)]
        cmd: superficie::SuperficieCmd,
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
    /// Cierra la revisión: exige que no queden objetos pendientes.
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
    pub fn source(&self) -> ingest::SourceCrs {
        ingest::SourceCrs {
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
    #[arg(long, default_value_t = terrain_quality::DEFAULT_MAX_EDGE_M)]
    pub lado_max: f64,
    /// Salto (m) sobre o bajo todos los vecinos que marca un vértice como posible espiga.
    #[arg(long, default_value_t = terrain_quality::DEFAULT_SPIKE_M)]
    pub espiga: f64,
    /// Distancia en planta (m) por debajo de la cual dos vértices con distinta cota son el mismo sitio.
    #[arg(long, default_value_t = terrain_quality::DEFAULT_SAME_PLACE_M)]
    pub tolerancia_planta: f64,
    /// Lado (m) de las celdas donde se cuenta la densidad de puntos.
    #[arg(long, default_value_t = terrain_quality::DEFAULT_DENSITY_CELL_M)]
    pub celda_densidad: f64,
}

impl QualityArgs {
    pub fn options(&self) -> Result<terrain_quality::QualityOptions, String> {
        terrain_quality::QualityOptions {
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
    pub fn options(&self) -> Result<redes_core::las::LasOptions, String> {
        let vertical_datum = match self.datum_vertical.as_deref() {
            None => None,
            Some(key) => Some(serde_json::from_value(json!(key)).map_err(|_| {
                format!(
                    "--datum-vertical «{key}»: se espera {}",
                    redes_core::terrain::VerticalDatum::keys_listed()
                )
            })?),
        };
        Ok(redes_core::las::LasOptions {
            classes: (!self.clases.is_empty()).then(|| self.clases.clone()),
            step_m: self.paso,
            thinning_rule: if self.paso_mas_bajo {
                redes_core::las::ThinningRule::Lowest
            } else {
                redes_core::las::ThinningRule::NearestCentre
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
    /// empareja por código, conserva estados y observaciones e informa altas, bajas y cambios.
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
    /// Importa un .glb: lo normaliza (base en 0, centrado, escala) y lo anota en el manifiesto.
    Importar {
        #[arg(long)]
        glb: PathBuf,
        /// Familia a la que pertenece la pieza (`agua.valvula`, `saneamiento.pozo`…).
        #[arg(long)]
        familia: String,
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
    /// Lista las piezas de la biblioteca del proyecto, o de la compartida entre proyectos.
    Lista {
        #[arg(long)]
        carpeta: Option<PathBuf>,
        /// La biblioteca compartida (F20-13): la que indica `$REDES_BIBLIOTECA` (no hay carpeta
        /// por defecto).
        #[arg(long, conflicts_with = "carpeta")]
        compartida: bool,
    },
    /// Asigna un modelo de la biblioteca a los objetos de una familia y les pasa sus medidas.
    ///
    /// Escribe `modelo` en cada objeto y, en `datos`, el volumen y el área que mide el `.glb`, con
    /// la fuente `modelo:<id>`; lo que el `.glb` no mide no se escribe, y no escribe peso: el
    /// modelo no trae densidad (D26). No pisa un dato que venga de otra fuente: lo avisa.
    Aplicar {
        /// Identificador de la pieza en `biblioteca.json`.
        #[arg(long)]
        modelo: String,
        /// Familia a la que se aplica (`agua.valvula`, `saneamiento.pozo`…).
        #[arg(long)]
        familia: String,
        /// Restringe a un subtipo.
        #[arg(long)]
        subtipo: Option<String>,
        /// Carpeta del proyecto (donde vive `biblioteca.json`).
        #[arg(long)]
        carpeta: Option<PathBuf>,
    },
}

/// The CRS an export is written in, when it is not the project's (F21-10).
#[derive(clap::Args, Clone, Default)]
struct TargetCrsArgs {
    /// CRS de la salida: código EPSG, cadena PROJ o WKT; por defecto, el del proyecto.
    #[arg(long)]
    crs: Option<String>,
    /// Transformación de datum publicada (EPSG:3990…), obligatoria hacia o desde PSAD56.
    #[arg(long, requires = "crs")]
    transformacion: Option<String>,
}

#[derive(Subcommand)]
enum ExportarCmd {
    /// DXF con una capa por familia (para el detallado en CAD). Con --crs, en otro CRS proyectado.
    Dxf {
        #[arg(long)]
        salida: PathBuf,
        /// Entrega solo los objetos aprobados.
        #[arg(long)]
        solo_aprobados: bool,
        #[command(flatten)]
        crs: TargetCrsArgs,
        /// Añade las curvas de nivel del terreno a este intervalo en metros (capas
        /// CURVAS_MAESTRAS y CURVAS_INTERMEDIAS, polilíneas 3D a su cota). Solo presentación (D21).
        #[arg(long)]
        curvas: Option<f64>,
        /// Cada cuántas curvas va una maestra (con --curvas).
        #[arg(long, default_value_t = 5)]
        curvas_maestra: u32,
    },
    /// GeoJSON con los datos importados como propiedades. Admite un CRS geográfico (--crs
    /// EPSG:4326: longitud y latitud en grados); las longitudes siguen en metros del proyecto.
    Geojson {
        #[arg(long)]
        salida: PathBuf,
        #[command(flatten)]
        crs: TargetCrsArgs,
    },
    /// glTF binario (.glb) para verlo en Blender, three.js o cualquier visor estándar.
    Gltf {
        #[arg(long)]
        salida: PathBuf,
        /// No incluir el terreno.
        #[arg(long)]
        sin_terreno: bool,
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
    let cmd_name = command_id(&cli.cmd).to_string();

    // `biblioteca` no necesita proyecto: revisa un .glb suelto.
    if let Cmd::Biblioteca {
        cmd: BibliotecaCmd::Hornear(args),
    } = &cli.cmd
    {
        let without_project = match (&args.catalogo, &args.parametros) {
            (Some(catalogue), _) => Some(hornear::from_catalogue(args, catalogue, dry)),
            (None, Some(params)) => Some(hornear::from_given_params(args, params, dry)),
            (None, None) => None,
        };
        if let Some(env) = without_project {
            return emit(env.within(elapsed(t0)), pretty, quiet);
        }
    }
    if let Cmd::Biblioteca { cmd } = &cli.cmd
        && !matches!(
            cmd,
            BibliotecaCmd::Aplicar { .. } | BibliotecaCmd::Hornear(_)
        )
    {
        return emit(biblioteca(cmd).within(elapsed(t0)), pretty, quiet);
    }

    match &cli.cmd {
        Cmd::Esquema { familia } => {
            return emit(
                esquema(familia.as_deref()).within(elapsed(t0)),
                pretty,
                quiet,
            );
        }
        Cmd::Capacidades => return emit(esquema(None).within(elapsed(t0)), pretty, quiet),
        Cmd::Ficha {
            familia,
            subtipo,
            fichas,
        } => {
            let env = ficha::ejecutar(familia, subtipo.as_deref(), fichas.as_deref());
            return emit(env.within(elapsed(t0)), pretty, quiet);
        }
        Cmd::Proyecto { cmd } => match cmd {
            ProyectoCmd::Diff {
                a,
                b,
                tolerancia_pos,
                solo,
                salida,
            } => {
                let env = diff::ejecutar(
                    a,
                    b,
                    *tolerancia_pos,
                    solo.as_deref(),
                    salida.as_deref(),
                    dry,
                );
                return emit(env.within(elapsed(t0)), pretty, quiet);
            }
            ProyectoCmd::Nuevo {
                nombre,
                crs,
                salida,
            } => {
                let crs = match declared_project_crs(crs.as_deref()) {
                    Ok(c) => c,
                    Err(e) => {
                        let env = new_project_crs_failure(e);
                        return emit(env.within(elapsed(t0)), pretty, quiet);
                    }
                };
                let mut p = Project::new(nombre, &crs);
                p.commit("proyecto.nuevo");
                let path = salida
                    .clone()
                    .unwrap_or_else(|| PathBuf::from(format!("{}.redes", slug(nombre))));
                if !dry && let Err(e) = redes_core::project_io::save(&p, &path) {
                    return emit(io_error("proyecto.nuevo", &e), pretty, quiet);
                }
                let env = Envelope::ok("proyecto.nuevo")
                    .with_project(&p, &path.display().to_string())
                    .with_data(json!({ "nombre": p.name, "crs": p.crs, "archivo": path.display().to_string() }))
                    .with_artifact("proyecto", &path.display().to_string())
                    .within(elapsed(t0));
                return emit(env, pretty, quiet);
            }
            ProyectoCmd::Demo { salida }
            | ProyectoCmd::Plantilla { salida }
            | ProyectoCmd::Ciudad { salida }
            | ProyectoCmd::Cadena { salida, .. }
            | ProyectoCmd::CatalogoTotal { salida }
            | ProyectoCmd::Catalogo { salida } => {
                let nombre = match &cmd {
                    ProyectoCmd::Plantilla { .. } => "proyecto.plantilla",
                    ProyectoCmd::Cadena { .. } => "proyecto.cadena",
                    ProyectoCmd::Ciudad { .. } => "proyecto.ciudad",
                    ProyectoCmd::CatalogoTotal { .. } => "proyecto.catalogo_total",
                    ProyectoCmd::Catalogo { .. } => "proyecto.catalogo",
                    _ => "proyecto.demo",
                };
                let es_ciudad = matches!(cmd, ProyectoCmd::Ciudad { .. });
                let es_catalogo = matches!(
                    cmd,
                    ProyectoCmd::Catalogo { .. } | ProyectoCmd::CatalogoTotal { .. }
                );
                let es_plantilla = matches!(cmd, ProyectoCmd::Plantilla { .. });
                let es_cadena = matches!(cmd, ProyectoCmd::Cadena { .. });
                let total = matches!(cmd, ProyectoCmd::CatalogoTotal { .. });
                let p = if es_plantilla {
                    redes_core::demo::plantilla()
                } else if es_cadena {
                    redes_core::demo_cadena::cadena()
                } else if es_ciudad {
                    redes_core::demo_city::ciudad()
                } else if total {
                    redes_core::demo_catalog::catalogo_completo()
                } else if es_catalogo {
                    redes_core::demo_catalog::catalogo()
                } else {
                    redes_core::demo::project()
                };
                let por_defecto = if es_plantilla {
                    "proyecto-nuevo.redes"
                } else if es_cadena {
                    "cadena-completa.redes"
                } else if es_ciudad {
                    "ciudad-san-bartolo.redes"
                } else if total {
                    "catalogo-total.redes"
                } else if es_catalogo {
                    "catalogo.redes"
                } else {
                    "la-esperanza.redes"
                };
                let path = salida.clone().unwrap_or_else(|| PathBuf::from(por_defecto));
                let mut p = p;
                if let ProyectoCmd::Cadena {
                    superficie_proyectada_sintetica: true,
                    ..
                } = &cmd
                {
                    redes_core::demo_surface::add_proposed_surface(&mut p);
                }
                if let ProyectoCmd::Cadena {
                    ortofoto_sintetica: Some(m_px),
                    ..
                } = &cmd
                    && !dry
                    && let Err(e) = add_synthetic_orthophoto(&mut p, &path, *m_px)
                {
                    return emit(io_error(nombre, &e), pretty, quiet);
                }
                if !dry && let Err(e) = redes_core::project_io::save(&p, &path) {
                    return emit(io_error(nombre, &e), pretty, quiet);
                }
                let (pnd, ok, obs) = p.revision_counts();
                let env = Envelope::ok(nombre)
                    .with_project(&p, &path.display().to_string())
                    .with_data(json!({
                        "nombre": p.name,
                        "objetos": p.count(),
                        "revision": { "pendientes": pnd, "aprobados": ok, "observados": obs },
                        "archivo": path.display().to_string()
                    }))
                    .with_artifact("proyecto", &path.display().to_string())
                    .within(elapsed(t0));
                return emit(env, pretty, quiet);
            }
            _ => {}
        },
        _ => {}
    }

    let (mut p, path) = match open_project(&cli) {
        Ok(v) => v,
        Err(env) => return emit(env.within(elapsed(t0)), pretty, quiet),
    };

    let destructive = false;
    let mut env = match cli.cmd {
        Cmd::Cantidades { grupo, csv, .. } if grupo == "despiece" => {
            let bib = project_library(&p, &path);
            let mut env = bill_envelope(&p, &path, bib.as_ref()).within(elapsed(t0));
            if let Some(destino) = csv {
                let bill = redes_core::breakdown::project_bill(&p, bib.as_ref());
                let texto = redes_core::breakdown::bill_csv(&bill);
                if !dry && let Err(e) = std::fs::write(&destino, texto) {
                    return emit(io_error("cantidades", &e.to_string()), pretty, quiet);
                }
                env = env.with_artifact("csv", &destino.display().to_string());
            }
            env
        }
        Cmd::Cantidades {
            grupo,
            csv,
            tolerancia,
        } => {
            let mut filas = Vec::new();
            let todo = grupo == "todo" || grupo.is_empty();
            if todo || grupo == "familia" {
                filas.extend(redes_core::cantidades::por_familia(&p));
            }
            if todo || grupo == "longitud" || grupo == "longitudes" {
                filas.extend(redes_core::cantidades::longitudes(&p));
            }
            if todo || grupo == "volumen" || grupo == "area" {
                filas.extend(redes_core::cantidades::de_modelos(&p));
            }
            if todo || grupo == "peso" {
                filas.extend(redes_core::cantidades::pesos(&p));
            }
            // La biblioteca del proyecto permite comparar lo declarado con lo medido.
            let bib = project_library(&p, &path);
            let discrepancias = redes_core::cantidades::discrepancias(&p, bib.as_ref(), tolerancia);
            let totales: Vec<_> = redes_core::cantidades::totales(&filas)
                .into_iter()
                .map(|t| {
                    json!({
                        "grupo": t.grupo,
                        "unidad": t.unidad,
                        "medida": t.medida,
                        "cantidad": round(t.cantidad, 3),
                        "cantidad_planta": t.cantidad_planta.map(|v| round(v, 3)),
                    })
                })
                .collect();
            let without_weight: Vec<_> = if todo || grupo == "peso" {
                redes_core::cantidades::sin_peso(&p)
                    .into_iter()
                    .map(|(code, why)| json!({ "objeto": code, "peso": "—", "motivo": why }))
                    .collect()
            } else {
                Vec::new()
            };
            let mut env = Envelope::ok("cantidades")
                .with_project(&p, &path.display().to_string())
                .with_data(json!({
                    "filas": filas.iter().map(|f| json!({
                        "grupo": f.grupo,
                        "clave": f.clave,
                        "unidad": f.unidad,
                        "cantidad": round(f.cantidad, 3),
                        "fuente": f.fuente,
                        "medida": f.medida.map(|m| m.label()),
                        "cantidad_planta": f.cantidad_planta.map(|v| round(v, 3)),
                    })).collect::<Vec<_>>(),
                    "totales": totales,
                    "sin_peso": without_weight,
                    "nota_longitudes": "longitud principal 3D cuando las cotas del tramo son dato, en planta si no (dicho en `medida`); medida en la cuadrícula del CRS del proyecto, sin factor de escala ni de elevación (D30)",
                    "discrepancias": discrepancias.iter().map(|d| json!({
                        "objeto": d.codigo,
                        "familia": d.familia,
                        "declarado": round(d.declarado, 4),
                        "medido": round(d.medido, 4),
                        "desvio_pct": round(d.desvio_pct, 2),
                    })).collect::<Vec<_>>(),
                    "precios": "fuera de alcance: la app emite cantidades, no valoraciones",
                }))
                .within(elapsed(t0));
            if let Some(destino) = csv {
                let texto = redes_core::cantidades::a_csv(&filas);
                if !dry && let Err(e) = std::fs::write(&destino, texto) {
                    return emit(io_error("cantidades", &e.to_string()), pretty, quiet);
                }
                env = env.with_artifact("csv", &destino.display().to_string());
            }
            env
        }
        Cmd::Biblioteca {
            cmd:
                BibliotecaCmd::Aplicar {
                    modelo,
                    familia,
                    subtipo,
                    carpeta,
                },
        } => {
            let dir = carpeta.unwrap_or_else(|| {
                path.parent()
                    .map(|d| d.to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("."))
            });
            let ruta = dir.join("biblioteca.json");
            let bib = match redes_core::biblioteca::Biblioteca::cargar(&ruta) {
                Ok(b) => b,
                Err(e) => return emit(io_error("biblioteca.aplicar", &e), pretty, quiet),
            };
            match redes_core::biblioteca::aplicar(
                &mut p,
                &bib,
                &modelo,
                &familia,
                subtipo.as_deref(),
            ) {
                Ok(a) => {
                    // El proyecto recuerda dónde está su biblioteca para que el visor sepa qué
                    // .glb cargar; se guarda relativa a la carpeta del proyecto.
                    p.biblioteca = Some(
                        ruta.strip_prefix(dir_parent(&path))
                            .unwrap_or(&ruta)
                            .to_string_lossy()
                            .to_string(),
                    );
                    // Si el modelo declara anclas, los arcos entran por el puerto y no por el
                    // centro del pozo (F6-08).
                    let mut anchored = 0usize;
                    if let Some(pieza) = bib.piezas.iter().find(|x| x.id == modelo) {
                        let codigos: Vec<String> = p
                            .nodes
                            .iter()
                            .filter(|n| !n.deleted && n.family == familia)
                            .filter(|n| subtipo.as_deref().is_none_or(|s| n.ty == s))
                            .map(|n| n.code.clone())
                            .collect();
                        for code in codigos {
                            anchored += redes_core::biblioteca::anclar_conexiones(
                                &mut p,
                                &code,
                                &pieza.anclas,
                            );
                        }
                    }
                    if !dry && let Err(e) = redes_core::project_io::save(&p, &path) {
                        return emit(io_error("biblioteca.aplicar", &e), pretty, quiet);
                    }
                    Envelope::ok("biblioteca.aplicar")
                        .with_project(&p, &path.display().to_string())
                        .with_data(json!({
                            "modelo": modelo,
                            "familia": familia,
                            "subtipo": subtipo,
                            "aplicados": a.aplicados,
                            "conservados_por_otra_fuente": a.conservados,
                            "volumen_m3": a.volumen_m3.map(|v| round(v, 4)),
                            "area_m2": a.area_m2.map(|v| round(v, 3)),
                            "conexiones_ancladas": anchored,
                            "guardado": !dry,
                        }))
                        .with_artifact("proyecto", &path.display().to_string())
                        .within(elapsed(t0))
                }
                Err(e) => io_error("biblioteca.aplicar", &e),
            }
        }
        Cmd::Biblioteca {
            cmd: BibliotecaCmd::Hornear(args),
        } => hornear::from_project(&mut p, &path, &args, dry),
        Cmd::Proyecto {
            cmd: ProyectoCmd::Info,
        } => project_info(&p, &path),
        Cmd::Proyecto {
            cmd: ProyectoCmd::Aprobar,
        } => {
            let (pnd, _, obs) = p.revision_counts();
            if pnd == 0 && obs > 0 {
                Envelope::fail(
                    "proyecto.aprobar",
                    vec![
                        Diagnostic::new(
                            "E_STATE_OBSERVED",
                            Severity::Error,
                            format!(
                                "Quedan {obs} objetos observados sin resolver ({} observaciones abiertas).",
                                p.observaciones_abiertas()
                            ),
                        )
                        .hint(
                            "Use `redes objeto lista --estado observado` y `objeto observaciones --codigo X`; cierre cada una con `objeto cerrar-observacion` o apruebe con `--cerrar-todas`.",
                        ),
                    ],
                )
            } else if pnd > 0 {
                Envelope::fail(
                    "proyecto.aprobar",
                    vec![
                        Diagnostic::new(
                            "E_STATE_PENDING",
                            Severity::Error,
                            format!("Quedan {pnd} objetos sin revisar."),
                        )
                        .hint(
                            "Use `redes objeto lista --estado pendiente` y apruébelos uno a uno.",
                        ),
                    ],
                )
            } else if dry {
                Envelope::ok("proyecto.aprobar").with_data(json!({ "dry_run": true }))
            } else {
                p.estado = EstadoProyecto::Aprobado;
                p.commit("proyecto.aprobar");
                Envelope::ok("proyecto.aprobar").with_data(json!({ "estado": p.estado.key() }))
            }
        }
        Cmd::Importar {
            cmd: ImportarCmd::Reimportar(a),
        } => reimportar::ejecutar(&mut p, &a, dry),
        Cmd::Importar {
            cmd:
                ImportarCmd::Ortofoto {
                    archivo,
                    world,
                    crs,
                },
        } => import_orthophoto(&mut p, &path, archivo, world, &crs, dry),
        Cmd::Importar { cmd } => importar(&mut p, cmd, dry),
        Cmd::Objeto { cmd } => objeto(&mut p, cmd, dry),
        Cmd::Exportar { cmd } => exportar(&p, cmd, dry),
        Cmd::Biblioteca { cmd } => biblioteca(&cmd),
        Cmd::Perfil(a) => perfil::ejecutar(&p, &a, dry),
        Cmd::Acta(a) => acta::ejecutar(&p, &a, dry),
        Cmd::Validar(args) => validar::ejecutar(&mut p, &path, &args, dry),
        Cmd::Superficie { cmd } => superficie::ejecutar(&mut p, &cmd, dry),
        Cmd::Vista {
            salida,
            azimut,
            elevacion,
            distancia,
            ancho,
            alto,
        } => {
            if dry {
                let env = Envelope::ok("vista").with_data(json!({
                    "dry_run": true,
                    "salida": salida.display().to_string(),
                }));
                return emit(env, pretty, quiet);
            }
            let mut cam = Camera::default();
            cam.viewport = [ancho, alto];
            cam.fit(&p);
            cam.azimuth = azimut;
            cam.elevation = elevacion;
            if distancia > 0.0 {
                cam.distance = distancia;
            }
            let scene = view::build(&p, &cam, Layers::default(), None);
            let text = svg::render(&scene, cam.viewport);
            if let Some(dir) = salida.parent()
                && !dir.as_os_str().is_empty()
            {
                let _ = std::fs::create_dir_all(dir);
            }
            match std::fs::write(&salida, text) {
                Ok(()) => Envelope::ok("vista")
                    .with_data(json!({
                        "salida": salida.display().to_string(),
                        "primitivas": scene.prims.len(),
                        "triangulos": scene.tri_count,
                        "lineas": scene.line_count,
                        "camara": { "azimut": cam.azimuth, "elevacion": cam.elevation, "distancia": cam.distance }
                    }))
                    .with_artifact("vista", &salida.display().to_string()),
                Err(e) => io_error("vista", &format!("E_IO_PERMISSION: {e}")),
            }
        }
        _ => unreachable!(),
    };
    let writes = mutates(&cmd_name);
    env.command = cmd_name;
    env = env.with_project(&p, &path.display().to_string());

    if !dry
        && env.ok
        && writes
        && !destructive
        && let Err(e) = redes_core::project_io::save(&p, &path)
    {
        return emit(io_error(&env.command.clone(), &e), pretty, quiet);
    }
    emit(env.within(elapsed(t0)), pretty, quiet)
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
        Err(e) => return io_error("biblioteca.importar", &e.to_string()),
    };
    let color = redes_core::biblioteca::color_sugerido(familia);
    let (norm, info) = match redes_core::biblioteca::normalizar_glb(&bytes, escala, color) {
        Ok(v) => v,
        Err(e) => return io_error("biblioteca.importar", &format!("E_GLB_INVALIDO: {e}")),
    };
    let user_breakdown = check_user_breakdown(glb, &bytes, escala);

    let dir = carpeta
        .map(|c| c.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let id = nombre.map(slug).unwrap_or_else(|| {
        let base = glb.file_stem().and_then(|s| s.to_str()).unwrap_or("pieza");
        slug(base)
    });
    let destino_dir = dir.join("biblioteca");
    if let Err(e) = std::fs::create_dir_all(&destino_dir) {
        return io_error("biblioteca.importar", &e.to_string());
    }
    let archivo = destino_dir.join(format!("{id}.glb"));
    if let Err(e) = std::fs::write(&archivo, &norm) {
        return io_error("biblioteca.importar", &e.to_string());
    }

    let ruta_manifiesto = dir.join("biblioteca.json");
    let mut bib = match redes_core::biblioteca::Biblioteca::cargar(&ruta_manifiesto) {
        Ok(b) => b,
        Err(e) => return io_error("biblioteca.importar", &e),
    };
    let dims = info.bbox.dimensiones();
    let medidas = redes_core::biblioteca::cantidades_glb(&norm).ok();
    // From the source: the normalised `.glb` is one mesh and keeps neither extras nor empties.
    let extras = redes_core::biblioteca::leer_glb(&bytes)
        .map(|m| m.extras)
        .unwrap_or_default();
    let anclas = redes_core::biblioteca::anclas_normalizadas(
        redes_core::biblioteca::anclas_de_glb(&bytes).unwrap_or_default(),
        &info,
    );
    let entrada = redes_core::biblioteca::Entrada {
        id: id.clone(),
        familia: familia.to_string(),
        subtipo: subtipo.map(|s| s.to_string()),
        dn_mm: dn,
        archivo: format!("biblioteca/{id}.glb"),
        escala: info.escala,
        triangulos: info.triangulos,
        dimensiones_m: [round(dims[0], 3), round(dims[1], 3), round(dims[2], 3)],
        bytes: norm.len(),
        volumen_m3: medidas.as_ref().map(|c| round(c.volumen_m3.abs(), 4)),
        area_m2: medidas.as_ref().map(|c| round(c.area_m2, 3)),
        cerrada: medidas.as_ref().map(|c| c.cerrada()),
        extras,
        anclas,
        despiece: user_breakdown.rows.clone(),
        sin_despiece: user_breakdown.reason.clone(),
        licencia: licencia.map(|s| s.to_string()),
        autor: autor.map(|s| s.to_string()),
    };
    bib.insertar(entrada.clone());
    if let Err(e) = bib.guardar(&ruta_manifiesto) {
        return io_error("biblioteca.importar", &e);
    }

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
    rows: Vec<redes_core::breakdown::Component>,
    file: PathBuf,
    reason: Option<String>,
    warnings: Vec<Diagnostic>,
}

/// Checks `<piece>.despiece.json` next to the `.glb` against the objects of the `.glb` as modelled.
fn check_user_breakdown(glb: &Path, bytes: &[u8], scale: f64) -> UserBreakdownCheck {
    use redes_core::user_piece::{self, Problem};
    let stem = glb.file_stem().and_then(|s| s.to_str()).unwrap_or("pieza");
    let file_name = format!("{stem}{}", redes_core::breakdown::BREAKDOWN_SUFFIX);
    let file = glb.with_file_name(&file_name);
    let warning = |code: &str, text: String| {
        Diagnostic::new(code, Severity::Warning, text)
            .hint("Vea skills/redes-modelado/references/despiece.md: la pieza se dibuja, pero no se cuenta.")
    };
    let Ok(text) = std::fs::read(&file) else {
        let reason = user_piece::missing_breakdown_reason(&file_name);
        return UserBreakdownCheck {
            state: "ausente",
            rows: Vec::new(),
            file,
            warnings: vec![warning("W_DESPIECE_AUSENTE", reason.clone())],
            reason: Some(reason),
        };
    };
    let checked = redes_core::biblioteca::mesh_objects(bytes)
        .map_err(|e| vec![Problem::Invalid(format!("el .glb no se puede medir: {e}"))])
        .and_then(|objects| user_piece::check_user_breakdown(&text, &objects, scale));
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
            reason: Some(user_piece::invalid_breakdown_reason(&problems)),
            warnings: problems
                .iter()
                .map(|p| warning(p.code(), p.text().to_string()))
                .collect(),
        },
    }
}

/// The project's library manifest, if it declares one that can be read.
fn project_library(
    p: &redes_core::model::Project,
    path: &Path,
) -> Option<redes_core::biblioteca::Biblioteca> {
    let ruta = p.biblioteca.as_ref()?;
    let base = path
        .parent()
        .map(|d| d.join(ruta))
        .unwrap_or_else(|| PathBuf::from(ruta));
    redes_core::biblioteca::Biblioteca::cargar(&base).ok()
}

/// Decimals of a bill quantity: a user's piece writes its volumes to 6 (1 cm³), so a small part is
/// not rounded to zero (council of 01/12 on F20-15).
const BILL_DECIMALS: i32 = 6;

/// `cantidades --grupo despiece`: the bill of materials of the baked pieces (D24, F20-11), the
/// rows of each object so the sums can be checked, and the objects left out with why. No prices.
fn bill_envelope(
    p: &redes_core::model::Project,
    path: &Path,
    bib: Option<&redes_core::biblioteca::Biblioteca>,
) -> Envelope {
    let bill = redes_core::breakdown::project_bill(p, bib);
    let row = |c: &redes_core::breakdown::Component| {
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
            })).collect::<Vec<_>>(),
            "objetos": bill.objects.iter().map(|(code, rows)| json!({
                "codigo": code,
                "filas": rows.iter().map(row).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "sin_despiece": bill.without_breakdown.iter().map(|(code, why)| json!({
                "codigo": code,
                "motivo": why,
            })).collect::<Vec<_>>(),
            "precios": "fuera de alcance: la app emite cantidades, no valoraciones",
        }))
}

fn biblioteca(cmd: &BibliotecaCmd) -> Envelope {
    match cmd {
        BibliotecaCmd::Importar {
            glb,
            familia,
            subtipo,
            dn,
            escala,
            carpeta,
            nombre,
            licencia,
            autor,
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
        // `aplicar` necesita el proyecto abierto: se resuelve en el flujo principal.
        BibliotecaCmd::Hornear(_) => unreachable!("resolved before opening the project"),
        BibliotecaCmd::Aplicar { .. } => Envelope::fail(
            "biblioteca.aplicar",
            vec![Diagnostic::new(
                "E_ARG_MISSING",
                Severity::Error,
                "biblioteca aplicar necesita un proyecto: use -p <archivo.redes>",
            )],
        ),
        BibliotecaCmd::Lista {
            carpeta,
            compartida,
        } => {
            let shared = redes_core::shared_library::library_root_from_env();
            let dir = match (compartida, shared) {
                (true, Some(dir)) => dir,
                (true, None) => {
                    return io_error(
                        "biblioteca.lista",
                        "E_IO_NOT_FOUND: no se indicó ninguna biblioteca compartida (no hay carpeta por defecto); indíquela con $REDES_BIBLIOTECA",
                    );
                }
                (false, _) => carpeta.clone().unwrap_or_else(|| PathBuf::from(".")),
            };
            let ruta = dir.join("biblioteca.json");
            let listed = redes_core::biblioteca::Biblioteca::cargar(&ruta).and_then(|b| {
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
        BibliotecaCmd::Revisar { glb, familia } => biblioteca_revisar(glb, familia.as_deref()),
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

/// A manifest entry as `lista` gives it, with the same origin line the inspector shows (F20-13):
/// which library and whether it was drawn from a catalogue row.
fn listed_piece(piece: &redes_core::biblioteca::Entrada) -> Result<serde_json::Value, String> {
    let mut value =
        serde_json::to_value(piece).map_err(|e| format!("E_FMT_PARSE: pieza {}: {e}", piece.id))?;
    if let Some(line) = redes_core::bake::piece_library_line(piece) {
        value["origen"] = json!(line);
    }
    Ok(value)
}

/// Mide un `.glb`: cantidades y datos maestros declarados.
fn biblioteca_cantidades(glb: &PathBuf, density: Option<(f64, String)>) -> Envelope {
    let bytes = match std::fs::read(glb) {
        Ok(b) => b,
        Err(e) => return io_error("biblioteca.cantidades", &e.to_string()),
    };
    let modelo = match redes_core::biblioteca::leer_glb(&bytes) {
        Ok(m) => m,
        Err(e) => return io_error("biblioteca.cantidades", &format!("E_GLB_INVALIDO: {e}")),
    };
    let c = match redes_core::biblioteca::cantidades_glb(&bytes) {
        Ok(c) => c,
        Err(e) => return io_error("biblioteca.cantidades", &format!("E_GLB_INVALIDO: {e}")),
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
        None => json!({ "peso_t": null, "motivo": redes_core::cantidades::NO_DECLARED_DENSITY }),
    }
}

/// Revisa un `.glb` sin integrarlo.
fn biblioteca_revisar(glb: &PathBuf, familia: Option<&str>) -> Envelope {
    let bytes = match std::fs::read(glb) {
        Ok(b) => b,
        Err(e) => return io_error("biblioteca.revisar", &e.to_string()),
    };
    match redes_core::biblioteca::leer_glb(&bytes) {
        Ok(modelo) => {
            let esperado = match familia {
                Some(f) if f.contains("planta") => redes_core::biblioteca::Expectativa::planta(),
                _ => redes_core::biblioteca::Expectativa::pieza(),
            };
            let avisos = redes_core::biblioteca::revisar(&modelo, esperado);
            let errores = avisos
                .iter()
                .filter(|a| a.gravedad == redes_core::biblioteca::Gravedad::Error)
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
                "anclas": redes_core::biblioteca::anclas_de_glb(&bytes).unwrap_or_default(),
                "errores": errores,
                "avisos": avisos.iter().map(|a| json!({
                    "gravedad": match a.gravedad {
                        redes_core::biblioteca::Gravedad::Error => "error",
                        redes_core::biblioteca::Gravedad::Aviso => "aviso",
                        redes_core::biblioteca::Gravedad::Info => "info",
                    },
                    "texto": a.texto,
                })).collect::<Vec<_>>(),
            }));
            if errores > 0 {
                env = env.with_diagnostics(
                    avisos
                        .iter()
                        .filter(|a| a.gravedad == redes_core::biblioteca::Gravedad::Error)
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
        Err(e) => io_error("biblioteca.revisar", &format!("E_GLB_INVALIDO: {e}")),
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

fn mutates(id: &str) -> bool {
    matches!(
        id,
        "importar.plan"
            | "importar.dxf"
            | "importar.topografia"
            | "importar.catalogo"
            | "importar.ortofoto"
            | "importar.reimportar"
            | "proyecto.aprobar"
    ) || observaciones::muta(id)
        || superficie::mutates(id)
}

fn io_error(command: &str, msg: &str) -> Envelope {
    let code = msg.split(':').next().unwrap_or("E_IO_NOT_FOUND");
    Envelope::fail(
        command,
        vec![Diagnostic::new(code, Severity::Error, msg.to_string()).hint(pista_io(code))],
    )
}

/// Pista de un fallo al abrir o guardar un `.redes`.
fn pista_io(code: &str) -> &'static str {
    match code {
        // D10: antes de v1 no hay migraciones; se regenera desde la entrega.
        "E_PROJ_SCHEMA" => {
            "Regenere el proyecto: `redes proyecto nuevo --nombre X --crs EPSG:327NN --salida x.redes` y `redes -p x.redes importar plan --archivo plan.json` (o `importar dxf`)."
        }
        _ => "Verifique la ruta; use --dry-run para inspeccionar sin escribir.",
    }
}

fn command_id(c: &Cmd) -> &'static str {
    match c {
        Cmd::Esquema { .. } => "esquema",
        Cmd::Capacidades => "capacidades",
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
            ObjetoCmd::Revision(c) => c.id(),
        },
        Cmd::Exportar { cmd } => match cmd {
            ExportarCmd::Dxf { .. } => "exportar.dxf",
            ExportarCmd::Geojson { .. } => "exportar.geojson",
            ExportarCmd::Gltf { .. } => "exportar.gltf",
        },
        Cmd::Cantidades { .. } => "cantidades",
        Cmd::Perfil(_) => "perfil",
        Cmd::Acta(_) => "acta",
        Cmd::Vista { .. } => "vista",
        Cmd::Validar(_) => "validar",
        Cmd::Superficie { cmd } => superficie::id(cmd),
        Cmd::Biblioteca { cmd } => match cmd {
            BibliotecaCmd::Revisar { .. } => "biblioteca.revisar",
            BibliotecaCmd::Importar { .. } => "biblioteca.importar",
            BibliotecaCmd::Lista { .. } => "biblioteca.lista",
            BibliotecaCmd::Aplicar { .. } => "biblioteca.aplicar",
            BibliotecaCmd::Cantidades { .. } => "biblioteca.cantidades",
            BibliotecaCmd::Hornear(_) => hornear::CMD,
        },
    }
}

fn open_project(cli: &Cli) -> Result<(Project, PathBuf), Envelope> {
    let path = cli.project.clone().or_else(|| {
        std::env::current_dir()
            .ok()
            .and_then(|d| redes_core::project_io::find_upwards(&d))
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
    match redes_core::project_io::load(&path) {
        Ok(p) => Ok((p, path)),
        Err(e) => Err(io_error("proyecto.abrir", &e)),
    }
}

fn esquema(filtro: Option<&str>) -> Envelope {
    let mut fams = Vec::new();
    for f in families::families() {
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
                        families::AttrType::Enum(v) => json!(v),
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
    for sc in root.get_subcommands() {
        let leaves: Vec<_> = sc.get_subcommands().collect();
        if leaves.is_empty() {
            comandos.push(json!({ "nombre": sc.get_name(), "descripcion": about(sc) }));
        }
        for leaf in leaves {
            comandos.push(json!({
                "nombre": format!("{} {}", sc.get_name(), leaf.get_name()),
                "descripcion": about(leaf),
                "argumentos": leaf.get_arguments().filter(|a| a.get_id() != "help").map(|a| json!({
                    "nombre": a.get_long().unwrap_or(a.get_id().as_str()),
                    "requerido": a.is_required_set(),
                    "ayuda": a.get_help().map(|h| h.to_string()).unwrap_or_default(),
                })).collect::<Vec<_>>()
            }));
        }
    }

    Envelope::ok("esquema").with_data(json!({
        "motor": ENGINE_VERSION,
        "sobre": ENVELOPE_SCHEMA,
        "alcance": "visualización 3D y revisión; no calcula hidráulica, hidrología ni tierras",
        "familias": fams,
        "total_familias": families::families().len(),
        "comandos": comandos,
        "formatos": {
            "entrada": ["redes.plan/1", "redes.topografia/1", "LAS 1.2–1.4 (ASPRS, clasificada; LAZ descomprimida fuera)", "redes.catalogo/1", "dxf (exportado por Redes, capa REDES_INFO)", "csv(E,N,Z)", "ortofoto: png/jpg + world file, geotiff"],
            "salida": [
                "dxf",
                "geojson",
                "glb",
                "svg",
                "csv (cantidades)",
                "csv (acta)",
                "html (acta)"
            ]
        },
        "crs": {
            "admitidos": redes_core::crs::SUPPORTED,
            "transformaciones": redes_core::crs::TRANSFORMATIONS.iter().map(|t| json!({
                "codigo": format!("EPSG:{}", t.code), "nombre": t.name,
                "autoridad": t.authority, "exactitud_m": t.accuracy_m, "area": t.area,
            })).collect::<Vec<_>>(),
        },
        "datums_verticales": redes_core::terrain::VerticalDatum::ALL.iter().map(|d| json!({
            "clave": d.key(), "nombre": d.label(),
        })).collect::<Vec<_>>(),
        "codigos_error": CODIGOS
            .iter()
            .chain(observaciones::CODIGOS)
            .chain(reimportar::CODIGOS)
            .chain(hornear::CODIGOS)
            .chain(superficie::CODIGOS)
            .chain(terrain_quality::WARNING_CODES)
            .chain(redes_core::survey::WARNING_CODES)
            .chain(redes_core::orthophoto::WARNING_CODES)
            .collect::<Vec<_>>()
    }))
}

fn about(c: &clap::Command) -> String {
    c.get_about().map(|a| a.to_string()).unwrap_or_default()
}

const CODIGOS: &[(&str, &str, i32)] = &[
    ("E_ARG_MISSING", "falta un argumento requerido", 2),
    ("E_ARG_INVALID", "valor de argumento no admitido", 2),
    (
        "E_STATE_CRS_DISTINTO",
        "las dos entregas usan CRS distinto: no se comparan",
        3,
    ),
    ("E_PROJ_NOT_FOUND", "no hay proyecto resoluble", 4),
    (
        "E_PROJ_SCHEMA",
        "el .redes no es de la versión vigente (redes.project/8): antes de v1 no se convierte; se regenera reimportando la entrega",
        4,
    ),
    ("E_STATE_NOT_FOUND", "el objeto no existe", 4),
    ("E_STATE_DUPLICATE_NAME", "código duplicado", 3),
    ("E_STATE_PENDING", "quedan objetos sin revisar", 3),
    (
        "E_STATE_OBSERVED",
        "quedan objetos observados sin resolver",
        3,
    ),
    (
        "E_STATE_REFERENCED",
        "borrar dejaría referencias colgando",
        3,
    ),
    ("E_TOPO_ORPHAN_LINK", "arco con extremo inexistente", 3),
    (
        "E_TOPO_SELF_LOOP",
        "arco con el mismo nodo en ambos extremos",
        3,
    ),
    (
        "E_TOPO_NO_CONSECUTIVO",
        "perfil: los tramos no se siguen en el sentido declarado",
        3,
    ),
    (
        "E_TOPO_SIN_RUTA",
        "perfil: no hay recorrido entre los pozos siguiendo el sentido declarado",
        3,
    ),
    ("E_FMT_PARSE", "archivo ilegible", 7),
    ("E_FMT_UNSUPPORTED", "formato no soportado", 7),
    (
        "E_FMT_VERSION",
        "el plan no es redes.plan/1 (otra versión, anterior o futura): no se importa",
        7,
    ),
    (
        "E_FMT_CAMPO",
        "el plan usa un campo que no es del contrato redes.plan/1 (se perdería); el mensaje sugiere el válido",
        7,
    ),
    (
        "E_FMT_NOT_REDES",
        "DXF que no exportó Redes (sin capa REDES_INFO): adáptelo con la skill de ingesta",
        7,
    ),
    ("E_IO_NOT_FOUND", "archivo inexistente", 7),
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
        "biblioteca importar: el despiece de la pieza propia no cumple redes.despiece/1 (esquema, unidades en m, fuente, material o motivo, --escala distinta de 1); no se cuenta",
        0,
    ),
    (
        "W_DESPIECE_NO_DECLARADO",
        "biblioteca importar: un objeto con malla del .glb sin redes_parte o con un componente que el despiece no declara; no se cuenta",
        0,
    ),
    (
        "W_DESPIECE_SIN_OBJETO",
        "biblioteca importar: un componente del despiece sin ningún objeto con ese redes_parte en el .glb; no se cuenta",
        0,
    ),
    (
        "W_DESPIECE_CANTIDAD",
        "biblioteca importar: un volumen fuera de tolerancia (máx(0,5 %; 1 cm³)), una malla abierta o un número de piezas distinto del modelo; no se cuenta",
        0,
    ),
    (
        "E_IO_TOO_LARGE",
        "el .glb pasaría de 4 GB, el máximo del formato: exporte sin terreno o por partes",
        7,
    ),
    (
        "E_CRS",
        "CRS ausente, ilegible o fuera de la tabla (EPSG de WGS 84/UTM, SIRGAS 2000 y 1995, MAGNA-SIRGAS y 2018, PSAD56; o cadena PROJ o WKT 1 con datum que llegue a WGS 84), proyecto o DXF en grados, coordenadas que no casan con el CRS declarado, PSAD56 sin la transformación publicada (`transformacion`, --transformacion), una transformación que no hace falta o no está en la tabla, o declarado distinto en el archivo y en --crs",
        1,
    ),
    (
        "W_EPOCA_DISTINTA",
        "importar plan, DXF, topografía u ortofoto: la entrega declara otra época de coordenadas (`epoca`, --epoca) que otra entrega del proyecto; entra, pero Redes no traslada coordenadas entre épocas",
        0,
    ),
    (
        "E_CRS_FUERA_DE_AREA",
        "importar plan, topografía u ortofoto: coordenadas fuera del área de uso de EPSG de la zona UTM declarada, con una zona vecina (6°) de margen al oeste, al este y al otro lado del ecuador: números de otra zona, de otro hemisferio u otro sistema",
        1,
    ),
    (
        "E_DATUM",
        "el datum vertical declarado no es el de la red o el terreno del proyecto: Redes no convierte cotas entre datums",
        1,
    ),
    (
        "E_TOPO_COTA",
        "topografía o nube LAS: una cota de más de 100 000 m en valor absoluto (un «sin dato» no declarado o cotas en otra unidad); no se recorta",
        3,
    ),
    (
        "E_TOPO_PUNTO",
        "topografía: punto sin número o número repetido",
        7,
    ),
    (
        "E_TOPO_COINCIDENTES",
        "topografía: dos puntos del TIN en la misma planta con distinta cota",
        7,
    ),
    (
        "E_TOPO_REFERENCIA",
        "topografía: una línea de quiebre, el contorno o un hueco cita un punto que no existe o de una clase que no vale ahí",
        7,
    ),
    (
        "E_TOPO_GEOMETRIA",
        "topografía: línea o polígono corto, que se corta a sí mismo, hueco fuera del contorno o líneas de quiebre que se cruzan",
        7,
    ),
    (
        "E_TOPO_MALLA",
        "topografía: malla de elevación incoherente (filas × columnas ≠ valores, celda no positiva) o demasiado grande",
        7,
    ),
    (
        "E_LAS_FORMATO",
        "nube LAS ilegible o fuera del estándar ASPRS que lee Redes (versiones 1.2–1.4, formatos de punto 0–10), cabecera incoherente o archivo cortado",
        7,
    ),
    (
        "E_LAS_LAZ",
        "nube LAZ (comprimida): se descomprime fuera de Redes (PDAL, laszip) y se importa el .las",
        7,
    ),
    (
        "E_LAS_SIN_CLASES",
        "nube LAS sin ningún punto de las clases pedidas (2, suelo, por omisión): Redes no clasifica la nube",
        7,
    ),
    (
        "E_TOPO_GRANDE",
        "topografía: más puntos de los que entran al TIN (50 millones); se parte por zonas o se aligera en origen",
        7,
    ),
    (
        "E_TOPO_VACIA",
        "topografía: menos de 3 puntos entran al TIN, o no queda ningún triángulo",
        7,
    ),
    (
        "E_CATALOGO_FALTA",
        "catálogo: falta un dato del contrato redes.catalogo/1, o un tubo no publica ni espesor ni diámetro interior; el mensaje dice cuál y en qué DN (lo que el fabricante no publica se declara no_publicado)",
        1,
    ),
    (
        "E_CATALOGO_VALOR",
        "catálogo: valor fuera de la lista del contrato o incoherente (no positivo, interior mayor que el exterior, bocas que no son las del accesorio)",
        1,
    ),
    (
        "E_CATALOGO_DUPLICADO",
        "catálogo: dos filas de tubo con el mismo DN y clase",
        1,
    ),
    (
        "E_CATALOGO_RED",
        "catálogo: declara \"red\" y --red pide otra (importar catalogo, biblioteca hornear --catalogo; --red es agua por defecto en hornear)",
        1,
    ),
    (
        "E_CATALOGO_ASIGNACION",
        "catálogo: la zona no está declarada en el plan, o un tramo o accesorio de --tramos (o que nombra su catálogo en el plan) no existe, es de otra red o declara otro material",
        1,
    ),
    (
        "E_ORTOFOTO",
        "importar ortofoto: la imagen no se lee (no es PNG, JPEG ni TIFF de 8 bits por canal, o está dañada); conviértala fuera de la app (gdal_translate)",
        7,
    ),
    (
        "E_ORTOFOTO_GEORREF",
        "importar ortofoto: sin georreferencia (ni world file junto a la imagen o en --world, ni etiquetas GeoTIFF) o con una ilegible o degenerada; no se supone",
        7,
    ),
    (
        "E_ORTOFOTO_GRANDE",
        "importar ortofoto: la imagen (o su remuestreo al CRS del proyecto) pasa de 600 millones de píxeles; pártala en hojas o bájele la resolución en origen",
        7,
    ),
    (
        "E_ORTOFOTO_INVALIDA",
        "el archivo de la ortofoto junto al .redes (redes.ortofoto/1) falta, está dañado o es de otra; el proyecto abre sin ella y se vuelve a importar",
        7,
    ),
    (
        "E_ZONA",
        "plan: zona sin nombre, repetida, sin códigos ni polígono, con los dos o con un polígono de menos de 3 vértices",
        1,
    ),
];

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
        "zonas": p.zonas.iter().map(|z| json!({
            "nombre": z.name, "codigos": z.codes.len(), "poligono": !z.polygon.is_empty(),
        })).collect::<Vec<_>>(),
        "datum_vertical_red": p.vertical_datum.key(),
        "bbox": bbox.to_array(),
        "cota_min": round(z0, 3),
        "cota_max": round(z1, 3),
        "crs_nombre": redes_core::crs::Crs::parse(&p.crs).ok().map(|c| c.name),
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

fn importar(p: &mut Project, cmd: ImportarCmd, dry: bool) -> Envelope {
    // Con `--dry-run` se importa de verdad, pero en una copia en memoria (F12-15): el informe
    // (altas, descartes con motivo, avisos, errores) es el mismo y el proyecto no se escribe.
    let mut copia;
    let p: &mut Project = if dry {
        copia = p.clone();
        &mut copia
    } else {
        p
    };
    let (command, result) = match cmd {
        ImportarCmd::Plan { archivo, crs } => (
            "importar.plan",
            ingest::import_plan_from(p, &archivo, &crs.source()),
        ),
        ImportarCmd::Dxf { archivo, crs } => (
            "importar.dxf",
            ingest::import_dxf_from(p, &archivo, &crs.source()),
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
            let asked = redes_core::surfaces::SurfaceImport {
                name: superficie,
                add: agregar,
                flip_terraces: sin_terrazas,
            };
            return import_survey(p, &archivo, &crs.source(), &calidad, &nube, &asked, dry);
        }
        ImportarCmd::Catalogo {
            archivo,
            red,
            zona,
            tramos,
        } => {
            let assignment = match (zona, tramos.is_empty()) {
                (Some(zona), _) => Assignment::Zona { zona },
                (None, false) => Assignment::Tramos { codigos: tramos },
                (None, true) => Assignment::Red,
            };
            return import_catalogue(p, &archivo, &red, assignment, dry);
        }
        ImportarCmd::Reimportar(_) | ImportarCmd::Ortofoto { .. } => {
            unreachable!("se despacha en `run`")
        }
    };
    match result {
        Ok(rep) => Envelope::ok(command)
            .with_diagnostics(
                discarded_warnings(&rep.descartados)
                    .into_iter()
                    .chain(epoch_warnings(&rep.epoch_warnings))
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
            })),
        Err(e) => {
            let code = e.split(':').next().unwrap_or("E_FMT_PARSE").to_string();
            let pista = match code.as_str() {
                "E_FMT_NOT_REDES" | "E_FMT_PARSE" if command == "importar.dxf" => {
                    "`importar dxf` solo lee DXF exportados por Redes (capa REDES_INFO). Un DXF de otra aplicación se adapta con la skill `skills/redes-ingesta`, que escribe un `redes.plan/1`; luego `redes importar plan --archivo plan.json`."
                }
                "E_FMT_VERSION" => {
                    "La app solo importa `redes.plan/1`: reescriba el plan con la skill `skills/redes-ingesta` (references/plan.md)."
                }
                "E_FMT_CAMPO" => {
                    "Use solo los campos del contrato (skills/redes-ingesta/references/plan.md §2); el mensaje sugiere el nombre válido más parecido."
                }
                "E_CRS" => CRS_HINT,
                "E_CRS_FUERA_DE_AREA" => AREA_HINT,
                "E_DATUM" => DATUM_HINT,
                _ => {
                    "Revise el archivo. Los formatos ajenos se adaptan con la skill `skills/redes-ingesta` y entran como `redes.plan/1`."
                }
            };
            Envelope::fail(
                command,
                vec![Diagnostic::new(&code, Severity::Error, e).hint(pista)],
            )
        }
    }
}

pub const CRS_HINT: &str = "Declare el CRS de la entrega (en el plan `proyecto.crs`, en la topografía `crs`, o con --crs): un código EPSG de la tabla (`redes esquema`, docs/04), una cadena PROJ o un WKT; Redes reproyecta al CRS del proyecto. Desde o hacia PSAD56 diga también la transformación publicada (`transformacion` o --transformacion, p. ej. EPSG:3990 del IGM Ecuador). Si la entrega no dice su CRS o su datum, pregunte a quien la hizo: nunca se supone.";
const EPOCH_HINT: &str = "Redes no traslada coordenadas entre épocas (D38): si la diferencia importa a la escala del proyecto, lleve las entregas a la misma época en origen (p. ej. con el modelo de velocidades de SIRGAS) y vuelva a importarlas; si no, el aviso queda como constancia.";

fn epoch_warnings(warnings: &[String]) -> Vec<Diagnostic> {
    warnings
        .iter()
        .map(|w| Diagnostic::new(ingest::EPOCH_MIX, Severity::Warning, w.clone()).hint(EPOCH_HINT))
        .collect()
}

const DATUM_MIX_HINT: &str = "Cada superficie se dibuja con sus cotas, pero Redes no convierte entre datums verticales (D29): no compare cotas de superficies en datums distintos. Declare el datum de cada levantamiento (`datum_vertical`) o conviértalo en origen.";
const AREA_HINT: &str = "Las coordenadas no caen en la zona del CRS declarado: compruebe la zona y el hemisferio (17S y 17N no son intercambiables) o si la entrega está en otro sistema (TMQ, un origen MAGNA-SIRGAS…). Pregunte a quien la hizo; nunca se supone (references/crs.md).";
const DATUM_HINT: &str = "Declare el mismo datum vertical (`datum_vertical`: egm2008, egm96, elipsoidal, nivelacion_igm o no_declarado) en el plan y en la topografía. Redes no convierte cotas entre datums: conviértalas en origen (p. ej. con el modelo de geoide) y vuelva a escribir el archivo.";

const CLOUD_HINT: &str = "--clases, --paso y --datum-vertical son solo para nubes LAS: clases ASPRS de 0 a 255 separadas por comas, --paso en metros mayor que 0 sobre una nube en un CRS proyectado (docs/04).";

fn import_survey(
    p: &mut Project,
    archivo: &Path,
    given: &ingest::SourceCrs,
    calidad: &QualityArgs,
    nube: &CloudArgs,
    asked: &redes_core::surfaces::SurfaceImport,
    dry: bool,
) -> Envelope {
    const COMMAND: &str = "importar.topografia";
    let options = match calidad.options() {
        Ok(o) => o,
        Err(e) => {
            return Envelope::fail(
                COMMAND,
                vec![Diagnostic::new("E_ARG_INVALID", Severity::Error, e)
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
    let mut copia;
    let p: &mut Project = if dry {
        copia = p.clone();
        &mut copia
    } else {
        p
    };
    match redes_core::survey::import_terrain(p, archivo, given, &options, asked, &cloud) {
        Ok(rep) => Envelope::ok(COMMAND)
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
                        let hint = if *code == ingest::EPOCH_MIX {
                            EPOCH_HINT
                        } else {
                            DATUM_MIX_HINT
                        };
                        Diagnostic::new(code, Severity::Warning, msg.clone()).hint(hint)
                    }))
                    .collect(),
            ),
        Err(e) => {
            let code = e.split(':').next().unwrap_or("E_FMT_PARSE").to_string();
            let pista = match code.as_str() {
                "E_CRS" => CRS_HINT,
                "E_CRS_FUERA_DE_AREA" => AREA_HINT,
                "E_DATUM" => DATUM_HINT,
                "E_TOPO_COTA" => {
                    "Una cota así no es terreno: si la malla usa un valor «sin dato» (−9999, −32768…), declárelo en `malla.sin_dato`; si los puntos vienen en otra unidad, conviértalos a metros en la traducción (references/topografia.md). Redes no recorta ni descarta cotas."
                }
                "E_SUPERFICIE_NO_EXISTE" | "E_SUPERFICIE_AMBIGUA" | "E_SUPERFICIE_NOMBRE" => {
                    "Vea las superficies con `redes superficie listar`; --superficie crea una nueva si no se pide --agregar."
                }
                "E_SUPERFICIE_AGREGAR" => {
                    "Importe la superficie entera de nuevo (sin --agregar) con todos sus puntos, o junte los dos levantamientos en un solo redes.topografia/1 con la skill (references/topografia.md)."
                }
                "E_TOPO_PUNTO" if asked.add => {
                    "Con --agregar, los números de punto del archivo no pueden repetir los de la superficie: renumere la ampliación en la traducción (references/topografia.md)."
                }
                "E_LAS_LAZ" => {
                    "Descomprima la nube fuera de Redes (`pdal translate nube.laz nube.las` o `laszip -i nube.laz -o nube.las`) e importe el .las (references/topografia.md §LAS)."
                }
                "E_LAS_FORMATO" => {
                    "Redes lee LAS 1.2, 1.3 y 1.4 del estándar ASPRS (formatos de punto 0 a 10). Convierta la nube con PDAL o LAStools a una de esas versiones (references/topografia.md §LAS)."
                }
                "E_LAS_SIN_CLASES" => {
                    "Redes no clasifica la nube: pida la clasificación a quien la entregó o hágala fuera (PDAL, LAStools), o diga qué clases son suelo con --clases (references/topografia.md §LAS)."
                }
                "E_ARG_INVALID" => CLOUD_HINT,
                _ => {
                    "La topografía entra solo como `redes.topografia/1`. Tradúzcala con la skill `skills/redes-ingesta` (references/topografia.md): el mensaje dice qué punto, línea o polígono no cuadra; corríjalo en la traducción o pregunte al usuario, nunca lo adivine."
                }
            };
            Envelope::fail(
                COMMAND,
                vec![Diagnostic::new(&code, Severity::Error, e).hint(pista)],
            )
        }
    }
}

/// `redes importar ortofoto`: the image goes in through `redes_core::orthophoto`; with
/// `--dry-run` nothing is written and the report is the same.
fn import_orthophoto(
    p: &mut Project,
    path: &Path,
    archivo: PathBuf,
    world: Option<PathBuf>,
    crs: &SourceCrsArgs,
    dry: bool,
) -> Envelope {
    const COMMAND: &str = "importar.ortofoto";
    let req = redes_core::orthophoto::OrthoRequest {
        image: archivo,
        world,
        crs: crs.source(),
        note: None,
    };
    match redes_core::orthophoto::import_orthophoto(p, path, &req, dry) {
        Ok(rep) => {
            let warnings = rep
                .warnings
                .iter()
                .map(|(code, msg)| {
                    let d = Diagnostic::new(code, Severity::Warning, msg.clone());
                    if *code == ingest::EPOCH_MIX {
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
        Err(e) => {
            let code = e.split(':').next().unwrap_or("E_ORTOFOTO").to_string();
            let hint = match code.as_str() {
                "E_CRS" => CRS_HINT,
                "E_CRS_FUERA_DE_AREA" => AREA_HINT,
                "E_ORTOFOTO_GEORREF" => {
                    "La ortofoto necesita su georreferencia: el world file que entregó quien la hizo (.pgw, .jgw, .tfw o .wld junto a la imagen, o --world) o un GeoTIFF con sus etiquetas. Si no la trae, pídala (o gdal_translate -of GTiff desde el original georreferenciado); Redes no la supone ni la ajusta a ojo."
                }
                "E_ORTOFOTO_GRANDE" => {
                    "Pártala en hojas (gdal_retile) o bájele la resolución (gdal_translate -outsize o -tr) fuera de la app e importe la que cubre la obra."
                }
                _ => {
                    "Entregue PNG, JPEG o GeoTIFF RGB(A) de 8 bits; otro formato (ECW, JP2, MrSID, TIFF de 16 bits) se convierte fuera de la app (gdal_translate -ot Byte -of PNG) con su world file (-co WORLDFILE=YES). Ver skills/redes-ingesta/references/ortofoto.md."
                }
            };
            Envelope::fail(
                COMMAND,
                vec![Diagnostic::new(&code, Severity::Error, e).hint(hint)],
            )
        }
    }
}

/// `proyecto cadena --ortofoto-sintetica`: paints the demo's synthetic orthophoto beside the
/// project and imports it like any delivery, saying it is synthetic.
fn add_synthetic_orthophoto(p: &mut Project, project: &Path, m_px: f64) -> Result<(), String> {
    if !(m_px.is_finite() && m_px > 0.0) {
        return Err(format!(
            "E_ARG_INVALID: --ortofoto-sintetica {m_px}: se esperan metros por píxel mayores que 0"
        ));
    }
    let stem = project
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "proyecto".into());
    let png = project.with_file_name(format!("{stem}.ortofoto-sintetica.png"));
    redes_core::demo_orthophoto::write_synthetic(p, &png, m_px)?;
    let req = redes_core::orthophoto::OrthoRequest {
        image: png,
        world: None,
        crs: ingest::SourceCrs {
            crs: Some(p.crs.clone()),
            ..Default::default()
        },
        note: Some(redes_core::demo_orthophoto::SYNTHETIC_NOTE.into()),
    };
    redes_core::orthophoto::import_orthophoto(p, project, &req, false).map(|_| ())
}

/// `p` is already the in-memory copy when `dry` (see `importar`).
fn import_catalogue(
    p: &mut Project,
    archivo: &Path,
    red: &str,
    assignment: Assignment,
    dry: bool,
) -> Envelope {
    const COMMAND: &str = "importar.catalogo";
    let Some(network) = redes_core::catalogue::Network::parse(red) else {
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
    };
    match redes_core::catalogue::import_catalogue(p, archivo, network, assignment) {
        Ok(rep) => Envelope::ok(COMMAND).with_data(json!({
            "catalogo": rep,
            "dry_run": dry,
            "guardado": !dry,
            "siguiente": if dry {
                "sin --dry-run para importar"
            } else {
                "redes proyecto info"
            }
        })),
        Err(e) => {
            let code = e.split(':').next().unwrap_or("E_FMT_PARSE").to_string();
            let hint = if code == "E_CATALOGO_ASIGNACION" {
                "La asignación la dice la entrega: `--zona` nombra una zona de `zonas` del plan (impórtelo antes) y `--tramos` códigos de tramos o accesorios de esa red que declaran el material del catálogo. Si no casan, pregunte al ingeniero; no se ajusta."
            } else {
                "El catálogo entra solo como `redes.catalogo/1`. Tradúzcalo con la skill `skills/redes-catalogo` desde la ficha técnica del fabricante: el mensaje dice qué campo y qué DN no cuadran. Lo que la ficha no publica se declara `no_publicado`; si falta, pregunte al ingeniero, nunca lo invente."
            };
            Envelope::fail(
                COMMAND,
                vec![Diagnostic::new(&code, Severity::Error, e).hint(hint)],
            )
        }
    }
}

fn objeto(p: &mut Project, cmd: ObjetoCmd, dry: bool) -> Envelope {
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
                items.push(json!({
                    "codigo": l.code, "familia": l.family, "subtipo": l.ty,
                    "estado": l.estado.key(), "diametro_mm": l.dn(), "nota": l.nota_vigente(),
                    "longitud_m": round(l.length_2d(), 2),
                    "referencia_z": l.height_reference().map(|r| r.key()),
                    "dibujo_como_linea": l.line_reason()
                }));
            }
            Envelope::ok("objeto.lista").with_data(json!({ "total": items.len(), "items": items }))
        }
        ObjetoCmd::Revision(c) => observaciones::ejecutar(p, c, dry),
    }
}

/// The reprojection an export asks for with `--crs`; `None` keeps the project's CRS.
fn export_target(
    p: &Project,
    args: &TargetCrsArgs,
    projected_only: bool,
) -> Result<Option<redes_core::crs::Reprojection>, String> {
    let Some(asked) = &args.crs else {
        return Ok(None);
    };
    redes_core::crs::export_reprojection(
        &p.crs,
        asked,
        args.transformacion.as_deref(),
        projected_only,
    )
    .map(Some)
}

const NEW_PROJECT_CRS_HINT: &str = "Diga el CRS del proyecto con --crs: un código EPSG de la tabla (p. ej. EPSG:32717 para WGS 84 / UTM 17S, EPSG:31977 para SIRGAS 2000 / UTM 17S, EPSG:24877 para PSAD56 / UTM 17S), una cadena PROJ o un WKT. Si no lo sabe, pregunte a quien hizo el diseño. SIRGAS-ECU no tiene código EPSG: confirme con quien lo entregó antes de usar EPSG:31977. TMQ (Quito) solo entra como cadena PROJ o WKT completa que dé el usuario. Lista completa: `redes esquema` (crs.admitidos).";

/// The project's CRS is never assumed (D25): without `--crs` there is no project.
fn declared_project_crs(flag: Option<&str>) -> Result<String, String> {
    let Some(flag) = flag.filter(|f| !f.trim().is_empty()) else {
        return Err(
            "E_CRS: proyecto nuevo necesita --crs: Redes no supone el sistema de coordenadas del proyecto".into(),
        );
    };
    redes_core::crs::Crs::parse_projected(flag).map(|c| c.id)
}

fn new_project_crs_failure(message: String) -> Envelope {
    Envelope::fail(
        "proyecto.nuevo",
        vec![Diagnostic::new("E_CRS", Severity::Error, message).hint(NEW_PROJECT_CRS_HINT)],
    )
}

fn crs_failure(command: &str, message: String) -> Envelope {
    Envelope::fail(
        command,
        vec![Diagnostic::new("E_CRS", Severity::Error, message).hint(CRS_HINT)],
    )
}

fn exportar(p: &Project, cmd: ExportarCmd, dry: bool) -> Envelope {
    match cmd {
        ExportarCmd::Dxf {
            salida,
            solo_aprobados,
            crs,
            curvas,
            curvas_maestra,
        } => {
            let to = match export_target(p, &crs, true) {
                Ok(to) => to,
                Err(e) => return crs_failure("exportar.dxf", e),
            };
            let out_crs = to.as_ref().map_or(p.crs.clone(), |r| r.target.id.clone());
            let reprojection = to
                .as_ref()
                .and_then(|r| (!r.is_identity()).then(|| r.description.clone()));
            let contours = match curvas {
                Some(m) if !(m.is_finite() && m >= terrain_contours::MIN_INTERVAL_M) => {
                    return Envelope::fail(
                        "exportar.dxf",
                        vec![Diagnostic::new(
                            "E_ARG_INVALID",
                            Severity::Error,
                            format!(
                                "--curvas {m}: el intervalo va en metros, desde {}",
                                terrain_contours::MIN_INTERVAL_M
                            ),
                        )],
                    );
                }
                Some(_) if p.terrain.is_none() => {
                    return Envelope::fail(
                        "exportar.dxf",
                        vec![
                            Diagnostic::new(
                                "E_ARG_INVALID",
                                Severity::Error,
                                "--curvas: el proyecto no tiene terreno".to_string(),
                            )
                            .hint("Importe la topografía con `redes importar topografia`."),
                        ],
                    );
                }
                Some(m) => Some(terrain_contours::ContourSettings {
                    shown: true,
                    interval_m: m,
                    index_every: curvas_maestra,
                    labels: false,
                }),
                None => None,
            };
            if dry {
                return Envelope::ok("exportar.dxf").with_data(json!({
                    "dry_run": true,
                    "salida": salida.display().to_string(),
                    "solo_aprobados": solo_aprobados,
                    "crs": out_crs,
                    "reproyeccion": reprojection,
                    "curvas_intervalo_m": curvas,
                }));
            }
            let written = match &contours {
                Some(c) => {
                    export::export_dxf_with_contours(p, &salida, solo_aprobados, to.as_ref(), c)
                        .map(|(n, lines)| (n, Some(lines)))
                }
                None => export::export_dxf_in(p, &salida, solo_aprobados, to.as_ref())
                    .map(|n| (n, None)),
            };
            match written {
                Ok((n, lines)) => Envelope::ok("exportar.dxf")
                    .with_data(json!({
                        "salida": salida.display().to_string(),
                        "entidades": n,
                        "curvas": lines.map(|l| json!({
                            "lineas": l,
                            "intervalo_m": curvas,
                            "maestra_cada": curvas_maestra,
                            "capas": [export::CONTOUR_INDEX_LAYER, export::CONTOUR_INTERMEDIATE_LAYER],
                        })),
                        "capas": "una por familia",
                        "crs": out_crs,
                        "reproyeccion": reprojection,
                        "solo_aprobados": solo_aprobados,
                        "omitidos": if solo_aprobados {
                            let (pend, _, obs) = redes_core::export::revision_summary(p);
                            serde_json::json!(pend + obs)
                        } else {
                            serde_json::json!(0)
                        }
                    }))
                    .with_artifact("dxf", &salida.display().to_string()),
                Err(e) => io_error("exportar.dxf", &e),
            }
        }
        ExportarCmd::Gltf {
            salida,
            sin_terreno,
        } => {
            let opts = redes_core::gltf::OpcionesGltf {
                con_terreno: !sin_terreno,
            };
            let bytes = match redes_core::gltf::exportar_glb(p, opts) {
                Ok(bytes) => bytes,
                Err(e) => return io_error("exportar.gltf", &format!("E_IO_TOO_LARGE: {e}")),
            };
            if dry {
                return Envelope::ok("exportar.gltf").with_data(json!({
                    "dry_run": true,
                    "salida": salida.display().to_string(),
                    "bytes": bytes.len(),
                    "primitivas": redes_core::gltf::contar_primitivas(p, !sin_terreno),
                }));
            }
            match std::fs::write(&salida, &bytes) {
                Ok(()) => Envelope::ok("exportar.gltf")
                    .with_data(json!({
                        "salida": salida.display().to_string(),
                        "bytes": bytes.len(),
                        "primitivas": redes_core::gltf::contar_primitivas(p, !sin_terreno),
                    }))
                    .with_artifact("glb", &salida.display().to_string()),
                Err(e) => io_error("exportar.gltf", &e.to_string()),
            }
        }
        ExportarCmd::Geojson { salida, crs } => {
            let to = match export_target(p, &crs, false) {
                Ok(to) => to,
                Err(e) => return crs_failure("exportar.geojson", e),
            };
            let out_crs = to.as_ref().map_or(p.crs.clone(), |r| r.target.id.clone());
            let reprojection = to
                .as_ref()
                .and_then(|r| (!r.is_identity()).then(|| r.description.clone()));
            if dry {
                return Envelope::ok("exportar.geojson").with_data(json!({
                    "dry_run": true,
                    "salida": salida.display().to_string(),
                    "crs": out_crs,
                    "reproyeccion": reprojection,
                }));
            }
            match export::export_geojson_in(p, &salida, to.as_ref()) {
                Ok(n) => Envelope::ok("exportar.geojson")
                    .with_data(json!({
                        "salida": salida.display().to_string(),
                        "features": n,
                        "crs": out_crs,
                        "reproyeccion": reprojection,
                    }))
                    .with_artifact("geojson", &salida.display().to_string()),
                Err(e) => io_error("exportar.geojson", &e),
            }
        }
    }
}

/// Carpeta del proyecto (o el directorio actual si no tiene).
fn dir_parent(path: &std::path::Path) -> std::path::PathBuf {
    path.parent()
        .map(|d| d.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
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
