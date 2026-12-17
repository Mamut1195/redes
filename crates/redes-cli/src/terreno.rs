//! `redes terreno aspecto`: the terrain's look (`vista_terreno`) as the chips of the app's
//! «Terreno» tab show it, and the change of some of its settings (Paridad CLI–app). Without
//! options it reads: the whole look in force, the defaults included, and what the «Densidad»
//! layer's legend says. With options it builds the whole look changing only what was asked, refuses
//! a number outside the ranges the core sanitises a `.redes` with, and, if the look differs, applies
//! one `aspecto_terreno` through the channel; `run` saves it. Not a new `op`.

use clap::{Args, Subcommand, ValueEnum};
use redes_core::api::terreno::calidad::long_triangle_count;
use redes_core::api::terreno::rangos::{INDEX_EVERY_RANGE, LookOutOfRange};
use redes_core::api::terreno::{Ramp, TerrainLook};
use redes_core::api::{self, Comando, Envelope, Project, RedesError, redes_err};
use serde_json::{Value as Json, json};

pub const ASPECT_COMMAND: &str = "terreno.aspecto";

#[derive(Subcommand)]
pub enum TerrenoCmd {
    /// El aspecto del terreno (`vista_terreno`): sin opciones lo lee entero, también lo que está
    /// por omisión, con lo que dice la leyenda de la capa Densidad; con opciones cambia solo lo
    /// pedido, como los chips de la pestaña Terreno de la app, con el `op` `aspecto_terreno`. Si
    /// nada cambia, no guarda. Un valor fuera de rango se rechaza (E_ARG_INVALID).
    Aspecto(AspectoArgs),
}

pub fn id(c: &TerrenoCmd) -> &'static str {
    match c {
        TerrenoCmd::Aspecto(_) => ASPECT_COMMAND,
    }
}

/// `si` or `no`, as the app's chips.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiNo {
    Si,
    No,
}

impl SiNo {
    fn on(self) -> bool {
        self == SiNo::Si
    }
}

#[derive(Args)]
pub struct AspectoArgs {
    /// Sombreado del relieve, si o no (`sombreado`).
    #[arg(long, value_enum)]
    pub sombreado: Option<SiNo>,
    /// De dónde viene la luz, en grados desde el norte en sentido horario, de 0 a menos de 360
    /// (`luz_azimut_grados`).
    #[arg(long, allow_negative_numbers = true)]
    pub luz_azimut: Option<f64>,
    /// Altura de la luz sobre el horizonte, en grados, de 5 a 90 (`luz_altura_grados`).
    #[arg(long, allow_negative_numbers = true)]
    pub luz_altura: Option<f64>,
    /// Rampa de color por cota: sin, hipsometrica, verde-ocre o grises (`rampa`).
    #[arg(long)]
    pub rampa: Option<String>,
    /// Cota del primer color de la rampa, en m, o `auto` para la más baja del terreno
    /// (`rampa_cota_min`).
    #[arg(long, allow_negative_numbers = true)]
    pub rampa_min: Option<String>,
    /// Cota del último color de la rampa, en m, o `auto` para la más alta del terreno
    /// (`rampa_cota_max`).
    #[arg(long, allow_negative_numbers = true)]
    pub rampa_max: Option<String>,
    /// Cuánto se ve la rampa sobre el color único, de 0 a 1 (`rampa_opacidad`).
    #[arg(long, allow_negative_numbers = true)]
    pub rampa_opacidad: Option<f64>,
    /// Curvas de nivel, si o no (`curvas.visibles`).
    #[arg(long, value_enum)]
    pub curvas: Option<SiNo>,
    /// Intervalo de las curvas, en m, 0.1 o más (`curvas.intervalo_m`).
    #[arg(long, allow_negative_numbers = true)]
    pub curvas_intervalo: Option<f64>,
    /// Cada cuántas curvas una maestra, de 1 a 100 (`curvas.maestra_cada`).
    #[arg(long, allow_negative_numbers = true)]
    pub curvas_maestra_cada: Option<i64>,
    /// Rótulos de cota en las maestras, si o no (`curvas.rotulos`).
    #[arg(long, value_enum)]
    pub curvas_rotulos: Option<SiNo>,
    /// Capa Densidad, si o no: marca los triángulos con un lado mayor que el umbral
    /// (`densidad.visible`).
    #[arg(long, value_enum)]
    pub densidad: Option<SiNo>,
    /// Umbral de la capa Densidad: lado máximo de un triángulo, en m, mayor que 0
    /// (`densidad.lado_max_m`).
    #[arg(long, allow_negative_numbers = true)]
    pub densidad_lado_max: Option<f64>,
    /// Ortofoto sobre el terreno, si o no (`ortofoto.mostrar`).
    #[arg(long, value_enum)]
    pub ortofoto: Option<SiNo>,
    /// Cuánto cubre la ortofoto el color del terreno, de 0 a 1 (`ortofoto.opacidad`).
    #[arg(long, allow_negative_numbers = true)]
    pub ortofoto_opacidad: Option<f64>,
    /// Sombreado del relieve sobre la ortofoto, si o no (`ortofoto.sombreado`).
    #[arg(long, value_enum)]
    pub ortofoto_sombreado: Option<SiNo>,
    /// Vista suavizada de un levantamiento ralo, solo en la vista, si o no (`suavizado`).
    #[arg(long, value_enum)]
    pub suavizado: Option<SiNo>,
}

/// Each field of `vista_terreno` with a number and the option that sets it, for the hints.
const OPTION_OF_FIELD: [(&str, &str); 9] = [
    ("luz_azimut_grados", "--luz-azimut"),
    ("luz_altura_grados", "--luz-altura"),
    ("rampa_cota_min", "--rampa-min"),
    ("rampa_cota_max", "--rampa-max"),
    ("rampa_opacidad", "--rampa-opacidad"),
    ("curvas.intervalo_m", "--curvas-intervalo"),
    ("curvas.maestra_cada", "--curvas-maestra-cada"),
    ("densidad.lado_max_m", "--densidad-lado-max"),
    ("ortofoto.opacidad", "--ortofoto-opacidad"),
];

const RAMP_HINT: &str = "Las rampas son sin, hipsometrica, verde-ocre y grises (--rampa grises).";
const RAMP_END_HINT: &str = "Dé la cota en metros (--rampa-min 2400) o `auto` para la del terreno.";
const APPLY_HINT: &str = "Nada se cambió. Lea el aspecto vigente con `redes terreno aspecto` sin opciones y pida de nuevo solo lo que quiere cambiar.";

pub fn ejecutar(p: &mut Project, cmd: &TerrenoCmd, dry: bool) -> Envelope {
    match cmd {
        TerrenoCmd::Aspecto(args) => aspect(p, args, dry),
    }
}

fn aspect(p: &mut Project, args: &AspectoArgs, dry: bool) -> Envelope {
    let in_force = p.effective_terrain_look();
    // A reading answers with what was read: only what an order asks is held to the ranges.
    let asked = if asks_nothing(args) {
        in_force
    } else {
        match asked_look(in_force, args) {
            Ok(look) => look,
            Err((e, hint)) => return Envelope::from_error(ASPECT_COMMAND, &e, &hint),
        }
    };
    let changed = asked != in_force;
    if changed {
        // With --dry-run `p` is the copy `run` does not save (F15-14b).
        if let Err(e) = api::aplicar(p, Comando::AspectoTerreno { aspecto: asked }) {
            return refused_change(&e);
        }
    }
    let look = p.effective_terrain_look();
    Envelope::ok(ASPECT_COMMAND).with_data(json!({
        "aspecto": look_json(&look),
        "densidad": density_legend(p, &look),
        "cambiado": changed,
        "dry_run": dry,
        "guardado": changed && !dry,
    }))
}

/// Whether `a` changes nothing: the order only reads the look.
fn asks_nothing(a: &AspectoArgs) -> bool {
    let switches = [
        a.sombreado,
        a.curvas,
        a.curvas_rotulos,
        a.densidad,
        a.ortofoto,
        a.ortofoto_sombreado,
        a.suavizado,
    ];
    let numbers = [
        a.luz_azimut,
        a.luz_altura,
        a.rampa_opacidad,
        a.curvas_intervalo,
        a.densidad_lado_max,
        a.ortofoto_opacidad,
    ];
    switches.iter().all(Option::is_none)
        && numbers.iter().all(Option::is_none)
        && [&a.rampa, &a.rampa_min, &a.rampa_max]
            .iter()
            .all(|v| v.is_none())
        && a.curvas_maestra_cada.is_none()
}

/// The channel refused the look: nothing changed, and the hint says where to start again.
fn refused_change(e: &RedesError) -> Envelope {
    Envelope::from_error(ASPECT_COMMAND, e, APPLY_HINT)
}

/// The look in force, brought into its ranges, with what `args` asks changed; refused if a value
/// asked is not admitted. What was read is never the reason of a refusal.
fn asked_look(in_force: TerrainLook, a: &AspectoArgs) -> Result<TerrainLook, (RedesError, String)> {
    let mut l = in_force.sanitised();
    let set = |flag: &mut bool, v: Option<SiNo>| {
        if let Some(v) = v {
            *flag = v.on();
        }
    };
    set(&mut l.shading, a.sombreado);
    set(&mut l.contours.shown, a.curvas);
    set(&mut l.contours.labels, a.curvas_rotulos);
    set(&mut l.density.shown, a.densidad);
    set(&mut l.photo.shown, a.ortofoto);
    set(&mut l.photo.shading, a.ortofoto_sombreado);
    set(&mut l.smoothing, a.suavizado);
    let number = |slot: &mut f64, v: Option<f64>| {
        if let Some(v) = v {
            *slot = v;
        }
    };
    number(&mut l.light_azimuth_deg, a.luz_azimut);
    number(&mut l.light_altitude_deg, a.luz_altura);
    number(&mut l.ramp_opacity, a.rampa_opacidad);
    number(&mut l.contours.interval_m, a.curvas_intervalo);
    number(&mut l.density.max_edge_m, a.densidad_lado_max);
    number(&mut l.photo.opacity, a.ortofoto_opacidad);
    if let Some(name) = &a.rampa {
        l.ramp = Ramp::from_name(name).ok_or_else(|| {
            (
                redes_err!(ArgInvalid, "--rampa {name:?} no es una rampa"),
                RAMP_HINT.to_string(),
            )
        })?;
    }
    if let Some(v) = &a.rampa_min {
        l.ramp_min = ramp_end("--rampa-min", v)?;
    }
    if let Some(v) = &a.rampa_max {
        l.ramp_max = ramp_end("--rampa-max", v)?;
    }
    if let Some(every) = a.curvas_maestra_cada {
        // Below 0 or past u32 it is out of the range the table admits, which the hint says.
        l.contours.index_every = u32::try_from(every).ok().ok_or_else(|| {
            out_of_range(&LookOutOfRange {
                field: INDEX_EVERY_RANGE.field,
                value: every as f64,
                admitted: INDEX_EVERY_RANGE.admitted(),
            })
        })?;
    }
    l.validated().map_err(|e| out_of_range(&e))
}

/// A ramp's end: a number of metres, or `auto` for the terrain's own.
fn ramp_end(option: &str, v: &str) -> Result<Option<f64>, (RedesError, String)> {
    if v == "auto" {
        return Ok(None);
    }
    v.parse::<f64>().map(Some).map_err(|e| {
        (
            redes_err!(ArgInvalid, "{option} {v:?} no es una cota ni `auto` ({e})"),
            RAMP_END_HINT.to_string(),
        )
    })
}

/// The refusal of a number outside its range: the option, the value and what it admits.
fn out_of_range(e: &LookOutOfRange) -> (RedesError, String) {
    let option = OPTION_OF_FIELD
        .iter()
        .find(|(field, _)| *field == e.field)
        .map_or(e.field, |(_, option)| option);
    (
        redes_err!(ArgInvalid, "{option} {}: fuera de rango", e.value),
        format!(
            "{option} ({}) admite {}; nada se cambió.",
            e.field, e.admitted
        ),
    )
}

/// The whole look with the names of `vista_terreno`, also what the `.redes` leaves out when it is
/// the default; a ramp's end that follows the terrain is `auto`.
fn look_json(l: &TerrainLook) -> Json {
    let end = |v: Option<f64>| v.map_or(json!("auto"), |v| json!(v));
    json!({
        "sombreado": l.shading,
        "luz_azimut_grados": l.light_azimuth_deg,
        "luz_altura_grados": l.light_altitude_deg,
        "rampa": l.ramp.name(),
        "rampa_cota_min": end(l.ramp_min),
        "rampa_cota_max": end(l.ramp_max),
        "rampa_opacidad": l.ramp_opacity,
        "curvas": l.contours,
        "densidad": l.density,
        "ortofoto": l.photo,
        "suavizado": l.smoothing,
    })
}

/// What the «Densidad» layer's legend says: its threshold and how many triangles of the
/// reference surface go over it (`null` without a terrain).
fn density_legend(p: &Project, l: &TerrainLook) -> Json {
    let max_edge = l.density.max_edge_m;
    json!({
        "lado_max_m": max_edge,
        "triangulos_largos": p.terrain.as_ref().map(|t| long_triangle_count(t, max_edge)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The look's JSON names every field as the project saves a look that is not the default.
    #[test]
    fn the_look_is_named_as_vista_terreno() {
        let look = TerrainLook {
            ramp_min: Some(1.0),
            ramp_max: Some(2.0),
            smoothing: true,
            ..TerrainLook::default()
        };
        let mut saved = serde_json::to_value(look).unwrap();
        for (k, v) in [
            ("curvas", serde_json::to_value(look.contours).unwrap()),
            ("densidad", serde_json::to_value(look.density).unwrap()),
            ("ortofoto", serde_json::to_value(look.photo).unwrap()),
        ] {
            saved[k] = v;
        }
        assert_eq!(look_json(&look), saved);
    }

    /// Every number of `vista_terreno` (each one the table of ranges holds) has its option.
    #[test]
    fn every_number_of_the_look_has_its_option() {
        let look = TerrainLook {
            ramp_min: Some(1.0),
            ramp_max: Some(2.0),
            ..TerrainLook::default()
        };
        let json = look_json(&look);
        let mut numbers = Vec::new();
        for (key, value) in json.as_object().unwrap() {
            match value.as_object() {
                Some(group) => numbers.extend(
                    group
                        .iter()
                        .filter(|(_, v)| v.is_number())
                        .map(|(k, _)| format!("{key}.{k}")),
                ),
                None if value.is_number() => numbers.push(key.clone()),
                None => {}
            }
        }
        assert_eq!(numbers.len(), OPTION_OF_FIELD.len(), "{numbers:?}");
        for field in numbers {
            assert!(OPTION_OF_FIELD.iter().any(|(f, _)| *f == field), "{field}");
        }
    }

    fn no_options() -> AspectoArgs {
        AspectoArgs {
            sombreado: None,
            luz_azimut: None,
            luz_altura: None,
            rampa: None,
            rampa_min: None,
            rampa_max: None,
            rampa_opacidad: None,
            curvas: None,
            curvas_intervalo: None,
            curvas_maestra_cada: None,
            curvas_rotulos: None,
            densidad: None,
            densidad_lado_max: None,
            ortofoto: None,
            ortofoto_opacidad: None,
            ortofoto_sombreado: None,
            suavizado: None,
        }
    }

    /// Revisar, ronda 1, B1: without options the order reads; any option asks for a change.
    #[test]
    fn only_an_order_without_options_reads() {
        assert!(asks_nothing(&no_options()));
        let asking: [fn(&mut AspectoArgs); 5] = [
            |a| a.curvas = Some(SiNo::No),
            |a| a.luz_azimut = Some(315.0),
            |a| a.rampa_max = Some("auto".into()),
            |a| a.curvas_maestra_cada = Some(5),
            |a| a.suavizado = Some(SiNo::No),
        ];
        for ask in asking {
            let mut a = no_options();
            ask(&mut a);
            assert!(!asks_nothing(&a));
        }
    }

    /// Revisar, ronda 1, B1: a change is held to the ranges only in what it asks; a look read out
    /// of range is brought into range, never the reason of a refusal.
    #[test]
    fn a_change_is_not_refused_for_what_was_read() {
        let read = TerrainLook {
            light_azimuth_deg: 360.0,
            ..TerrainLook::default()
        };
        let mut contours = no_options();
        contours.curvas = Some(SiNo::Si);
        let asked = asked_look(read, &contours).expect("only the contours were asked");
        assert!(asked.contours.shown);
        assert_eq!(asked.light_azimuth_deg, 0.0);
        let mut azimuth = no_options();
        azimuth.luz_azimut = Some(360.0);
        assert!(asked_look(TerrainLook::default(), &azimuth).is_err());
    }

    /// Revisar, ronda 1, observación 1: a refusal of the channel comes with what to do.
    #[test]
    fn a_change_the_channel_refuses_names_what_to_do() {
        let env = refused_change(&redes_err!(Internal, "rechazado"));
        let json = serde_json::to_value(&env).unwrap();
        let hint = json["error"]["hint"].as_str().unwrap_or_default();
        assert!(hint.contains("terreno aspecto"), "{json}");
        assert!(hint.contains("Nada se cambió"), "{json}");
    }
}
