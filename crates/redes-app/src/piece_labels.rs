//! The «Pieza horneada» lines of the inspector in Spanish (D13, F20-00e): each catalogue value of
//! a baked piece with its label, its value in mm, m or degrees, and where it came from. The
//! recipe parameters keep their internal English names; only what is shown is translated. The
//! «Despiece» lines read the breakdown of the piece the same way (D24).

use redes_core::api::SIN_DATO;
use redes_core::api::biblioteca::{
    EXTRAS_PREFIX, Entrada, origin_is_sourced, piece_origins, piece_source,
};
use redes_core::api::cantidades::{Component, quantity_text};
use redes_core::api::catalogo::NO_MANUFACTURER_SPEC;
use serde_json::Value as Json;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    Millimetres,
    Metres,
    Degrees,
    Text,
}

/// The grammatical gender of a label, so that «no publicado» agrees with it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gender {
    Masculine,
    Feminine,
}

/// The Spanish label, its gender and the display unit of each catalogue parameter of the recipes.
fn label_of(param: &str) -> Option<(&'static str, Gender, Shown)> {
    use Gender::{Feminine, Masculine};
    Some(match param {
        "outside_diameter_m" => ("diámetro exterior", Masculine, Shown::Millimetres),
        "inner_diameter_m" => ("diámetro interior", Masculine, Shown::Millimetres),
        "wall_thickness_m" => ("espesor de pared", Masculine, Shown::Millimetres),
        "segment_length_m" => ("longitud de tubo", Feminine, Shown::Metres),
        "joint_type" => ("tipo de junta", Masculine, Shown::Text),
        "angle_deg" => ("ángulo", Masculine, Shown::Degrees),
        "insertion_m" => ("profundidad de inserción", Feminine, Shown::Millimetres),
        _ => return None,
    })
}

/// One catalogue value of the piece as the inspector shows it; `generic` when it is not the
/// manufacturer's (shown in amber).
#[derive(Clone, Debug, PartialEq)]
pub struct PieceLine {
    pub text: String,
    pub generic: bool,
}

/// The source line of the piece and one line per catalogue value, or `None` for a piece whose
/// recipe reads no catalogue.
pub fn piece_lines(piece: &Entrada) -> Option<(String, Vec<PieceLine>)> {
    let (line, sources) = piece_source(piece)?;
    let lines = sources
        .iter()
        .map(|(param, source)| {
            let raw = piece.extras.get(&format!("{EXTRAS_PREFIX}{param}"));
            let generic = source.contains(NO_MANUFACTURER_SPEC) || source.contains(GAP_SEPARATOR);
            let text = match label_of(param) {
                Some((label, gender, shown)) => {
                    let value = value_text(raw.map(String::as_str), shown);
                    format!("{label}: {}", value_with_source(&value, source, gender))
                }
                // A parameter without a label shows its name: the test of every recipe catches it.
                None => format!("{param}: {}", source_text(source, "")),
            };
            PieceLine { text, generic }
        })
        .collect();
    Some((source_text(&line, ""), lines))
}

/// The Spanish label of each measure adaptable to the site (D20, F20-02) and of each shape of the
/// recipe that no source gives (council of 30/11).
const ADAPTABLE_LABELS: &[(&str, &str)] = &[
    ("construction_system", "sistema constructivo"),
    ("cone_type", "tipo de cono"),
    ("cover_diameter_mm", "diámetro de tapa (paso libre)"),
    ("cover_class", "clase de tapa"),
    ("step_material", "material de los escalones"),
    ("precast_base_height_m", "altura de la base prefabricada"),
    ("channel_depth_ratio", "altura de la cañuela / DN de salida"),
    ("bench_slope", "pendiente de la banqueta"),
    (
        "top_slab_projection_m",
        "vuelo de la losa superior sobre el cuerpo",
    ),
    ("frame_height_m", "altura del marco"),
    ("frame_width_m", "ancho del marco"),
    ("frame_seat_m", "asiento de la tapa en el marco"),
    ("cover_thickness_m", "espesor de la tapa"),
    ("partition_thickness_m", "espesor del tabique"),
    (
        "first_compartment_share",
        "fracción del largo del primer compartimento",
    ),
    ("vent_gap_m", "luz de ventilación bajo la losa"),
    (
        "partition_window_width_m",
        "ancho de la ventana del tabique",
    ),
    (
        "partition_window_height_m",
        "alto de la ventana del tabique",
    ),
    (
        "partition_window_rise_m",
        "altura de la ventana sobre el fondo",
    ),
    ("tee_offset_m", "distancia del tee a la pared"),
    ("tee_submergence_m", "inmersión del tee"),
    ("tee_rise_m", "tee sobre la tubería"),
    ("inlet_above_outlet_m", "entrada sobre la salida"),
    ("inspection_port_dn_mm", "diámetro del registro"),
    ("inspection_port_rise_m", "registro sobre la losa"),
    ("cover_clearance_m", "holgura de la tapa"),
    (
        "step_top_clearance_m",
        "último escalón bajo el cono o el techo",
    ),
    ("step_first_height_m", "altura del primer escalón"),
    ("step_spacing_m", "separación entre escalones"),
    ("opening_size_mm", "lado de la boca de acceso"),
    ("opening_margin_m", "separación de la boca al muro"),
    ("weir_wall_thickness_m", "espesor del muro vertedero"),
    ("slab_thickness_m", "espesor de la losa de fondo"),
    ("purge_stub_m", "tramo de purga fuera del muro"),
    ("crest_width_m", "ancho de la cresta del barraje"),
    (
        "downstream_slope_h_per_v",
        "talud aguas abajo del barraje (H:V)",
    ),
    ("foundation_depth_m", "cimiento bajo el cauce"),
    ("apron_length_m", "largo del colchón"),
    ("apron_thickness_m", "espesor del colchón"),
    ("wall_freeboard_m", "muros sobre la cresta"),
    ("wall_upstream_m", "muros aguas arriba de la ventana"),
    ("window_offset_m", "ventana desde el paramento"),
    ("intake_box_length_m", "largo de la caja de toma"),
    ("step_width_m", "ancho del escalón"),
    ("step_projection_m", "vuelo del escalón"),
    ("step_embed_m", "empotramiento del escalón"),
    ("step_bar_m", "grosor de la barra del escalón"),
    ("connection_seal", "junta tubo–pozo"),
    ("segment_length_m", "longitud de tubo"),
    (
        "socket_depth_ratio",
        "profundidad de la campana / diámetro exterior",
    ),
    ("socket_depth_min_m", "profundidad mínima de la campana"),
    ("socket_clearance_m", "holgura de la campana"),
    ("bell_wall_ratio", "pared de la campana / pared del tubo"),
    ("bell_taper_ratio", "largo de la transición de la campana"),
    ("spigot_chamfer_ratio", "chaflán del espigo"),
    ("gasket_span", "tramo del anillo en la campana"),
    ("bead_width_ratio", "ancho del cordón / pared"),
    ("bead_height_ratio", "alto del cordón / pared"),
    (
        "coupler_length_ratio",
        "largo del manguito / diámetro exterior",
    ),
    ("coupler_wall_ratio", "pared del manguito / pared del tubo"),
    (
        "flange_diameter_ratio",
        "diámetro de la brida / diámetro exterior",
    ),
    (
        "flange_thickness_ratio",
        "espesor de la brida / pared del tubo",
    ),
    ("valve_box", "caja de la válvula"),
    ("box_depth_m", "profundidad de la caja"),
    ("box_barrel_height_m", "altura del cubre válvulas"),
    ("box_barrel_od_m", "diámetro exterior del cubre válvulas"),
    ("box_barrel_id_m", "diámetro interior del cubre válvulas"),
    ("box_lid_thickness_m", "espesor de la tapa de la caja"),
    ("guide_pipe_od_m", "diámetro nominal del tubo guía"),
    ("guide_pipe_material", "material del tubo guía"),
    ("operating_nut_m", "dado de operación"),
    ("box_lid_clearance_m", "holgura de la tapa de la caja"),
    ("guide_pipe_wall_m", "pared del tubo guía"),
    ("flange_od_dn", "diámetro de la brida / DN"),
    ("flange_od_extra_m", "sobremedida del diámetro de la brida"),
    ("flange_thickness_m", "espesor de la brida"),
    ("gate", "proporciones de la válvula de compuerta"),
    ("butterfly", "proporciones de la válvula de mariposa"),
    ("check", "proporciones de la válvula de retención"),
    ("saddle_od_main", "diámetro del collarín / DN de la tubería"),
    ("saddle_length_dn", "largo del collarín / DN"),
    ("riser_m", "altura del niple bajo la ventosa"),
    ("body_od_dn", "diámetro del cuerpo / DN"),
    ("body_height_dn", "altura del cuerpo / DN"),
    ("body_length_dn", "largo del cuerpo / DN"),
    ("branch_azimuth_deg", "dirección del ramal de purga (°)"),
    ("tee_od_main", "diámetro de la te / DN de la tubería"),
    ("tee_length_dn", "largo de la te / DN"),
    ("branch_m", "largo del ramal"),
    ("bonnet_height_dn", "altura del bonete / DN"),
    ("stem_height_m", "altura del vástago"),
    ("stem_diameter_m", "diámetro del vástago"),
    ("pumper_outlet_dn_mm", "diámetro de la boca de bomba"),
    ("inlet_length_dn", "largo de la entrada / DN"),
    ("shoe_radius_dn", "radio del codo de pie / DN"),
    ("pipe_od_dn", "diámetro del tubo enterrado / DN"),
    ("column_od_dn", "diámetro de la columna / DN"),
    ("outlet_length_m", "largo de las bocas"),
    (
        "outlet_height_ratio",
        "altura de las bocas / altura de la columna",
    ),
    (
        "fittings_material",
        "material de bocas, tapas y cuadradillo",
    ),
    ("socket_od_dn", "diámetro de la embocadura / DN"),
    ("socket_length_dn", "largo de la embocadura / DN"),
    ("flange_thickness_mm", "espesor de la brida"),
    ("gland_od_dn", "diámetro del anillo prensaestopas / DN"),
    ("gland_length_dn", "largo del anillo prensaestopas / DN"),
    ("spigot_od_dn", "diámetro de la espiga / DN"),
    ("spigot_share", "largo de la espiga / largo cara a cara"),
    ("wall_thickness_m", "espesor de pared"),
    ("headwall_width_m", "ancho del cabezal"),
    ("headwall_height_m", "altura del cabezal"),
    ("headwall_thickness_m", "espesor del cabezal"),
    ("headwall_material", "material del cabezal"),
    ("bend_radius_dn", "radio de curvatura / DN"),
    ("max_arm_dn", "brazo máximo del codo / DN"),
    ("cone_length_per_step", "largo del cono por escalón de DN"),
    ("floor_thickness_m", "espesor de la losa de fondo"),
    ("drop_run_m", "avance de la rampa de caída"),
    ("baffle_thickness_m", "espesor de las pantallas"),
    ("baffle_gap_m", "paso libre en el extremo de la pantalla"),
    (
        "diffuser_offset_m",
        "pantalla difusora desde la pared de entrada",
    ),
    ("hopper_length_m", "largo de la tolva de lodos"),
    ("hopper_depth_m", "profundidad de la tolva de lodos"),
    ("hopper_bottom_m", "fondo de la tolva de lodos"),
    (
        "hopper_wall_angle_deg",
        "inclinación de la tolva sobre la horizontal (°)",
    ),
    (
        "settler_side_angle_deg",
        "inclinación del fondo del sedimentador (°)",
    ),
    ("slot_m", "abertura de la ranura del sedimentador"),
    ("overlap_m", "traslape de la ranura del sedimentador"),
    ("scum_gap_m", "ancho de la zona de espumas"),
    (
        "settler_wall_thickness_m",
        "espesor de las paredes del sedimentador",
    ),
    (
        "settler_wall_depth_m",
        "paredes verticales del sedimentador bajo el agua",
    ),
    ("sludge_intake_rise_m", "toma de lodos sobre el fondo"),
    ("sludge_pipe_rise_m", "tubería de lodos sobre los muros"),
    ("filter_wall_thickness_m", "espesor del muro del filtro"),
    ("media_share", "fracción de la altura del filtro con medio"),
    ("feed_offset_m", "bajante del filtro desde el muro"),
    ("diffuser_rise_m", "difusor sobre el fondo del filtro"),
    ("diffuser_thickness_m", "espesor de la pantalla difusora"),
    (
        "diffuser_slat_m",
        "ancho de las tablillas de la pantalla difusora",
    ),
    (
        "diffuser_slot_m",
        "abertura entre tablillas de la pantalla difusora",
    ),
    ("diffuser_bottom_gap_m", "luz bajo la pantalla difusora"),
    ("launder_count", "número de canaletas de salida"),
    ("launder_spacing_m", "separación de las canaletas de salida"),
    ("launder_width_m", "ancho de las canaletas de salida"),
    ("launder_depth_m", "alto de las canaletas de salida"),
    ("launder_plate_m", "espesor de las canaletas de salida"),
    ("plenum_height_m", "altura de la cámara bajo el falso fondo"),
    ("false_floor_thickness_m", "espesor del falso fondo"),
    ("gravel_depth_m", "espesor de la grava de soporte"),
    ("gravel_material", "material del lecho de soporte"),
    ("troughs_per_cell", "canaletas de lavado por celda"),
    ("trough_width_m", "ancho de las canaletas de lavado"),
    ("trough_depth_m", "alto de las canaletas de lavado"),
    (
        "trough_crest_above_bed_m",
        "borde de las canaletas sobre el lecho",
    ),
    ("trough_plate_m", "espesor de las canaletas de lavado"),
    ("pump_length_m", "largo de la bomba dosificadora (genérica)"),
    ("pump_width_m", "ancho de la bomba dosificadora (genérica)"),
    ("pump_height_m", "alto de la bomba dosificadora (genérica)"),
    ("clearance_m", "separación entre tanque y bombas"),
    ("ladder_material", "material de la escalera exterior"),
    ("hatch_side_mm", "lado libre de la tapa de acceso"),
    ("vent_dn_mm", "DN de la ventilación"),
    ("overflow_dn_mm", "DN del rebose"),
    ("drain_dn_mm", "DN del desagüe"),
    ("level_indicator", "indicador de nivel"),
    (
        "accessory_azimuth_deg",
        "orientación de escalera, tapa y rebose",
    ),
    ("drain_offset_deg", "giro del desagüe respecto al rebose"),
    ("ladder_width_m", "ancho de la escalera"),
    ("ladder_standoff_m", "separación de la escalera al muro"),
    ("ladder_rail_m", "sección de los largueros de la escalera"),
    ("rung_spacing_m", "separación de los peldaños"),
    ("rung_bar_m", "diámetro de los peldaños"),
    ("ladder_above_roof_m", "escalera sobre la cubierta"),
    ("hatch_curb_height_m", "brocal de la tapa sobre la cubierta"),
    ("hatch_curb_wall_m", "espesor del brocal de la tapa"),
    ("hatch_cover_m", "espesor de la tapa de acceso"),
    ("hatch_margin_m", "separación de la tapa al muro"),
    (
        "vent_above_roof_m",
        "boca de la ventilación sobre la cubierta",
    ),
    ("vent_reach_m", "vuelo del codo de la ventilación"),
    ("joint_type", "tipo de junta"),
    ("base_thickness_m", "espesor de la losa de base"),
    ("base_projection_m", "vuelo de la losa de base"),
    ("cone_min_depth_m", "profundidad mínima con cono"),
    ("cast_cone_height_m", "altura del cono vaciado en sitio"),
    ("precast_cone_height_m", "altura del cono prefabricado"),
    ("precast_ring_height_m", "altura del anillo prefabricado"),
    ("adjusting_ring_height_m", "altura del anillo de ajuste"),
    ("top_slab_thickness_m", "espesor de la losa superior"),
    ("cover_material", "material de la tapa"),
    ("outlet_dn_mm", "diámetro de las bocas"),
    ("buried_material", "material del cuerpo enterrado"),
    ("paint_material", "color de la pintura"),
    ("saddle_material", "material del collarín"),
    ("tee_material", "material de la te"),
    ("nut_m", "dado de operación"),
    ("operator_material", "material del vástago"),
    ("bar_depth_m", "ancho de la barra en el sentido del flujo"),
    ("channel_length_m", "largo del canal de la reja"),
    ("housing_depth_m", "fondo de la carcasa del rastrillo"),
    ("housing_height_m", "alto de la carcasa del rastrillo"),
    ("platform_depth_m", "ancho de la plataforma de escurrido"),
    (
        "platform_thickness_m",
        "espesor de la plataforma de escurrido",
    ),
    ("bench_rise_m", "altura de la banqueta lateral"),
    ("gutter_width_m", "ancho de la canaleta de arenas"),
    ("weir_offset_m", "vertedero desde el extremo"),
    ("weir_thickness_m", "espesor del vertedero"),
    ("gate_offset_m", "compuerta desde el extremo"),
    ("gate_plate_m", "espesor de la hoja de la compuerta"),
    ("floor_rise_m", "pendiente del fondo hacia el pozo central"),
    ("sump_diameter_m", "diámetro del pozo de lodos"),
    (
        "feed_well_diameter_m",
        "diámetro de la campana de alimentación",
    ),
    ("feed_well_depth_m", "fondo de la campana de alimentación"),
    ("feed_well_plate_m", "espesor de la campana de alimentación"),
    ("column_diameter_m", "diámetro de la columna central"),
    ("bridge_width_m", "ancho del puente"),
    ("bridge_depth_m", "canto del puente"),
    ("hoods_per_chamber", "campanas de gas por cámara"),
    ("hood_width_m", "ancho de la campana de gas"),
    ("hood_height_m", "alto de la campana de gas"),
    ("hood_plate_m", "espesor de la campana de gas"),
    (
        "hood_top_below_water_m",
        "cumbrera de la campana bajo el agua",
    ),
    ("inlet_dn_mm", "diámetro de los tubos de alimentación"),
    (
        "inlet_clearance_m",
        "salida de la alimentación sobre el fondo",
    ),
    ("inlet_wall_offset_m", "tubos de alimentación desde el muro"),
    ("sand_material", "material de la capa de arena"),
    ("underdrain_height_m", "altura del falso fondo"),
    ("arm_count", "número de brazos del distribuidor"),
    (
        "hand_placed_depth_m",
        "medio colocado a mano sobre los desagües",
    ),
    (
        "arm_clearance_m",
        "espacio libre entre el medio y los brazos",
    ),
    ("channel_width_m", "ancho del canal central de drenaje"),
    ("block_width_m", "ancho de los bloques de drenaje"),
    ("slot_width_m", "ranura entre bloques de drenaje"),
    ("column_dn_mm", "diámetro de la columna del distribuidor"),
    ("column_rise_m", "columna sobre los brazos"),
    ("arm_dn_mm", "diámetro de los brazos del distribuidor"),
    ("arm_tip_gap_m", "punta de los brazos al muro"),
    ("vent_well_count", "número de pozos de ventilación"),
    (
        "vent_well_size_m",
        "lado interior de los pozos de ventilación",
    ),
    ("vent_well_wall_m", "pared de los pozos de ventilación"),
];

fn adaptable_label(param: &str) -> Option<&'static str> {
    ADAPTABLE_LABELS
        .iter()
        .find(|(key, _)| *key == param)
        .map(|(_, label)| *label)
}

/// One line per measure adaptable to the site: its value and whether the design gave it or the
/// recipe drew its own shape (amber), as D20 asks the inspector to say.
pub fn adaptable_lines(piece: &Entrada) -> Vec<PieceLine> {
    piece_origins(piece)
        .into_iter()
        .map(|(param, origin)| {
            let label = adaptable_label(&param).unwrap_or(param.as_str());
            let raw = piece.extras.get(&format!("{EXTRAS_PREFIX}{param}"));
            let shown = if param.ends_with("_mm") {
                Shown::Millimetres
            } else if param.ends_with("_m") {
                Shown::Metres
            } else {
                Shown::Text
            };
            // The manifest keeps a value in mm as it is: scale it to the metres `number` expects.
            let value = match (raw.map(String::as_str), shown) {
                (Some(text), Shown::Millimetres) => text
                    .parse::<f64>()
                    .map_or(SIN_DATO.to_string(), |mm| number(mm / 1000.0, shown)),
                (raw, shown) => value_text(raw, shown),
            };
            let text = if value == SIN_DATO {
                format!("{label}: {origin}")
            } else {
                format!("{label}: {value} · {origin}")
            };
            PieceLine {
                text,
                generic: !origin_is_sourced(&origin),
            }
        })
        .collect()
}

/// One line of the «Despiece» section: «tubo de longitud comercial: 17 u · PVC · DN 200 · fuente»,
/// or the description with `—` and why (D24).
pub fn breakdown_line(row: &Component) -> String {
    let Some(q) = row.quantity else {
        let why = row.reason.as_deref().unwrap_or(SIN_DATO);
        return format!("{}: {SIN_DATO} {} ({why})", row.description, row.unit);
    };
    let mut parts = vec![format!(
        "{}: {} {}",
        row.description,
        quantity_text(Some(q)),
        row.unit.replace("m3", "m³")
    )];
    // A drawn part whose material the design does not give (D22) says so, not nothing.
    parts.push(match &row.material {
        Some(m) => m.replace('_', " "),
        None => format!("material {SIN_DATO}"),
    });
    parts.extend(row.dn_mm.map(|d| format!("DN {d}")));
    parts.extend(row.class.clone());
    parts.extend(row.source.clone());
    parts.join(" · ")
}

/// Decimals of a component's weight: those of `redes cantidades --grupo despiece`, so the
/// inspector and the CLI read the same number (F15-11d).
const WEIGHT_DECIMALS: usize = 6;

/// The weight line under a volume component of the «Despiece» section (D26, D51): «peso: 0.084 t
/// · 1400 kg/m3 · source of the density», or «peso: — (why)». `None` for a row that is not
/// weighed: counted in units, or a volume no datum gives.
pub fn breakdown_weight_line(row: &Component) -> Option<WeightLine> {
    Some(match row.weight()? {
        Ok(w) => {
            // As declared, like the bill's `densidades`: «1400 kg/m3», not converted.
            let density = row.density.as_ref().map_or_else(
                || format!("{} t/m3", w.density_t_m3),
                |d| format!("{} {}", d.valor, d.unidad),
            );
            WeightLine {
                text: format!(
                    "peso: {} t · {density} · {}",
                    trimmed(w.tonnes, WEIGHT_DECIMALS),
                    w.density_source
                ),
                missing: false,
            }
        }
        Err(why) => WeightLine {
            text: format!("peso: {SIN_DATO} ({why})"),
            missing: true,
        },
    })
}

/// A weight line of the inspector; a missing weight is shown in amber.
#[derive(Clone, Debug, PartialEq)]
pub struct WeightLine {
    pub text: String,
    pub missing: bool,
}

/// What the inspector says of an object whose library piece has no breakdown, with why (a user's
/// own piece that failed its check, F20-15). Nothing for an object drawn without a library piece.
pub fn missing_breakdown_line(
    p: &redes_core::api::Project,
    code: &str,
    reason: &str,
) -> Option<String> {
    let node_piece = p
        .nodes
        .iter()
        .filter(|n| !n.deleted && n.code == code)
        .map(|n| n.modelo.is_some());
    let link_piece = p
        .links
        .iter()
        .filter(|l| !l.deleted && l.code == code)
        .map(|l| l.modelo.is_some());
    let mut has_piece = node_piece.chain(link_piece);
    has_piece
        .any(|has| has)
        .then(|| format!("sin despiece: {reason}"))
}

/// How the recipe writes a value the catalogue row declares as a gap: «why en el catálogo: fallback».
const GAP_SEPARATOR: &str = " en el catálogo: ";

/// A gap reads as what the manufacturer said, once: «no publicada por el fabricante», without a
/// `—` before it nor «sin especificación de fabricante» after it (F20-00f). A value the recipe
/// drew without the catalogue keeps that label, with the reason.
fn value_with_source(value: &str, source: &str, gender: Gender) -> String {
    let Some((why, _fallback)) = source.split_once(GAP_SEPARATOR) else {
        return format!("{value} · {}", source_text(source, value));
    };
    let reason = match why {
        "no_publicado" if gender == Gender::Feminine => {
            "no publicada por el fabricante".to_string()
        }
        "no_publicado" => "no publicado por el fabricante".to_string(),
        "no_aplica" => "no aplica".to_string(),
        other => format!("{other} en el catálogo"),
    };
    let shows_nothing = value.split(", ").all(|part| part.ends_with(SIN_DATO));
    if shows_nothing {
        reason
    } else {
        format!("{value} · {NO_MANUFACTURER_SPEC} ({reason})")
    }
}

/// The manifest keeps numbers and objects as JSON text and words as bare text.
fn value_text(raw: Option<&str>, shown: Shown) -> String {
    let Some(raw) = raw else {
        return SIN_DATO.to_string();
    };
    match serde_json::from_str::<Json>(raw).unwrap_or_else(|_| Json::from(raw)) {
        Json::Null => SIN_DATO.to_string(),
        Json::Number(n) => n
            .as_f64()
            .map_or(SIN_DATO.to_string(), |v| number(v, shown)),
        Json::Object(per_port) if shown == Shown::Millimetres => per_port
            .iter()
            .map(|(port, v)| match v.as_f64() {
                Some(v) => format!("{port} {}", number(v, shown)),
                None => format!("{port} {SIN_DATO}"),
            })
            .collect::<Vec<_>>()
            .join(", "),
        // The recipe's table by material: its value is a drawing proportion, not a datum.
        Json::Object(_) => "tabla de la receta".into(),
        Json::String(s) => s.replace('_', " "),
        other => other.to_string(),
    }
}

/// Enough decimals that a recipe value is never shown as another (council of 01/12 on F20-05:
/// a 0.005 m clearance read «0.01 m»); the trailing zeros go.
fn number(v: f64, shown: Shown) -> String {
    match shown {
        Shown::Millimetres => format!("{} mm", trimmed(v * 1000.0, 3)),
        Shown::Metres => format!("{} m", trimmed(v, 6)),
        Shown::Degrees => format!("{}°", trimmed(v, 3)),
        Shown::Text => trimmed(v, 6),
    }
}

fn trimmed(v: f64, decimals: usize) -> String {
    let text = format!("{v:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// The contract words `no_publicado`/`no_aplica` read as Spanish, and a `—` already shown as the
/// value is not repeated.
fn source_text(source: &str, value: &str) -> String {
    let plain = source
        .replace("no_publicado", "no publicado")
        .replace("no_aplica", "no aplica");
    match plain.strip_prefix(&format!("{SIN_DATO} · ")) {
        Some(rest) if value == SIN_DATO => rest.to_string(),
        _ => plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use redes_core::api::biblioteca::{LoadedRecipe, ParamSource, SPEC_EXTRA};
    use std::path::Path;

    fn recipes() -> Vec<LoadedRecipe> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender");
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.to_string_lossy().ends_with(".receta.json") {
                out.push(LoadedRecipe::load(&path).unwrap());
            }
        }
        out
    }

    fn piece(extras: &[(&str, &str)]) -> Entrada {
        let mut e = Entrada {
            id: "x".into(),
            familia: "agua.tuberia".into(),
            subtipo: None,
            dn_mm: None,
            archivo: String::new(),
            escala: 1.0,
            triangulos: 0,
            dimensiones_m: [0.0; 3],
            bytes: 0,
            volumen_m3: None,
            area_m2: None,
            cerrada: None,
            anclas: Default::default(),
            extras: Default::default(),
            despiece: Vec::new(),
            sin_despiece: None,
            licencia: None,
            autor: None,
        };
        for (k, v) in extras {
            e.extras.insert(k.to_string(), v.to_string());
        }
        e
    }

    /// A user's piece without breakdown says so with its reason; an object without a library
    /// piece says nothing (F20-15).
    #[test]
    fn a_piece_without_breakdown_says_why_and_an_object_without_piece_says_nothing() {
        let mut p = redes_core::api::demos::project().unwrap();
        let with_piece = p.nodes[0].code.clone();
        let without = p.nodes[1].code.clone();
        p.nodes[0].modelo = Some("valvula".into());
        p.nodes[1].modelo = None;
        assert_eq!(
            missing_breakdown_line(&p, &with_piece, "no hay x.despiece.json").as_deref(),
            Some("sin despiece: no hay x.despiece.json")
        );
        assert_eq!(missing_breakdown_line(&p, &without, "sin pieza"), None);
    }

    /// Every catalogue parameter of every recipe, as the manifest keeps it, is shown in Spanish:
    /// no internal name reaches the inspector.
    #[test]
    fn no_english_parameter_name_leaks_into_the_inspector() {
        let mut names = Vec::new();
        for r in recipes() {
            for (name, source) in &r.recipe.params {
                if matches!(source, ParamSource::Catalogue { .. }) {
                    names.push(name.clone());
                }
            }
        }
        names.sort();
        names.dedup();
        assert!(names.contains(&"inner_diameter_m".to_string()), "{names:?}");
        let mut extras = vec![(SPEC_EXTRA.to_string(), "catálogo X".to_string())];
        for name in &names {
            extras.push((format!("{SPEC_EXTRA}.{name}"), "catálogo".into()));
            extras.push((format!("{EXTRAS_PREFIX}{name}"), "0.1".into()));
        }
        let borrowed: Vec<(&str, &str)> = extras
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let (_, lines) = piece_lines(&piece(&borrowed)).unwrap();
        assert_eq!(lines.len(), names.len());
        for line in lines.iter().map(|l| &l.text) {
            for name in &names {
                assert!(!line.contains(name.as_str()), "«{name}» in «{line}»");
            }
            assert!(!line.contains('_'), "an internal key in «{line}»");
        }
    }

    #[test]
    fn values_show_in_mm_m_or_degrees_followed_by_their_source() {
        let (line, lines) = piece_lines(&piece(&[
            (SPEC_EXTRA, "catálogo Plastigama"),
            ("horneado.especificacion.inner_diameter_m", "catálogo"),
            ("horneado.inner_diameter_m", "0.1032"),
            ("horneado.especificacion.segment_length_m", "catálogo"),
            ("horneado.segment_length_m", "6.0"),
            ("horneado.especificacion.angle_deg", "catálogo"),
            ("horneado.angle_deg", "45.0"),
            ("horneado.especificacion.joint_type", "catálogo"),
            ("horneado.joint_type", "campana_espiga"),
            ("horneado.especificacion.insertion_m", "catálogo"),
            ("horneado.insertion_m", "{\"a\":0.063,\"b\":0.063}"),
            (
                "horneado.especificacion.outside_diameter_m",
                "no_publicado en el catálogo: — · sin especificación de fabricante",
            ),
            ("horneado.outside_diameter_m", "null"),
        ]))
        .unwrap();
        assert_eq!(line, "catálogo Plastigama");
        let generic: Vec<&str> = lines
            .iter()
            .filter(|l| l.generic)
            .map(|l| l.text.as_str())
            .collect();
        assert_eq!(
            generic,
            ["diámetro exterior: no publicado por el fabricante"]
        );
        let lines: Vec<String> = lines.into_iter().map(|l| l.text).collect();
        for expected in [
            "diámetro interior: 103.2 mm · catálogo",
            "longitud de tubo: 6 m · catálogo",
            "ángulo: 45° · catálogo",
            "tipo de junta: campana espiga · catálogo",
            "profundidad de inserción: a 63 mm, b 63 mm · catálogo",
            "diámetro exterior: no publicado por el fabricante",
        ] {
            assert!(lines.iter().any(|l| l == expected), "{expected}: {lines:?}");
        }
        let (_, lines) = piece_lines(&piece(&[
            (SPEC_EXTRA, "sin especificación de fabricante"),
            (
                "horneado.especificacion.outside_diameter_m",
                "— · sin especificación de fabricante",
            ),
            ("horneado.outside_diameter_m", "null"),
        ]))
        .unwrap();
        assert_eq!(
            lines,
            [PieceLine {
                text: "diámetro exterior: — · sin especificación de fabricante".into(),
                generic: true
            }]
        );
    }

    /// F20-00f: a gap reads «no publicada por el fabricante» in the gender of its label, without
    /// a `—` nor the generic label stacked on it; a value the recipe drew keeps the label once.
    #[test]
    fn a_value_the_manufacturer_does_not_publish_says_so_once() {
        let (_, lines) = piece_lines(&piece(&[
            (SPEC_EXTRA, "catálogo Plastigama"),
            (
                "horneado.especificacion.insertion_m",
                "no_publicado en el catálogo: — · sin especificación de fabricante",
            ),
            ("horneado.insertion_m", "{\"a\":null,\"b\":null}"),
            (
                "horneado.especificacion.segment_length_m",
                "no_publicado en el catálogo: sin especificación de fabricante",
            ),
            ("horneado.segment_length_m", "6.0"),
            (
                "horneado.especificacion.joint_type",
                "no_aplica en el catálogo: — · sin especificación de fabricante",
            ),
        ]))
        .unwrap();
        let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert!(
            texts.contains(&"profundidad de inserción: no publicada por el fabricante"),
            "{texts:?}"
        );
        assert!(
            texts.contains(
                &"longitud de tubo: 6 m · sin especificación de fabricante (no publicada por el fabricante)"
            ),
            "{texts:?}"
        );
        assert!(texts.contains(&"tipo de junta: no aplica"), "{texts:?}");
        for line in &lines {
            assert!(line.generic, "amber: {}", line.text);
            assert!(line.text.matches(NO_MANUFACTURER_SPEC).count() <= 1);
            assert!(!line.text.contains(SIN_DATO), "{}", line.text);
        }
    }

    /// F20-02 (D20): each adaptable measure says whether the design gave it or the recipe drew
    /// its shape, in Spanish; every optional attribute of every recipe has a label.
    #[test]
    fn adaptable_measures_say_whether_the_design_gave_them() {
        use redes_core::api::biblioteca::{
            ORIGIN_DESIGN, ORIGIN_NONE, ORIGIN_RECIPE, ORIGINS_EXTRA,
        };
        let mut names = Vec::new();
        for r in recipes() {
            for (name, source) in &r.recipe.params {
                if matches!(
                    source,
                    ParamSource::OptionalAttribute { .. }
                        | ParamSource::RimMinusInvertIfDeclared { .. }
                        | ParamSource::Shape {
                            unsourced: true,
                            ..
                        }
                        | ParamSource::Shape { cited: Some(_), .. }
                ) {
                    names.push(name.clone());
                }
            }
        }
        assert!(names.contains(&"construction_system".to_string()));
        assert!(names.contains(&"frame_seat_m".to_string()));
        // F20-04: the valve box and the unsourced shapes of the fittings, valves and hydrant.
        for name in [
            "box_depth_m",
            "valve_box",
            "gate",
            "pumper_outlet_dn_mm",
            "socket_od_dn",
            "guide_pipe_material",
            "box_barrel_height_m",
        ] {
            assert!(names.contains(&name.to_string()), "{name} is not adaptable");
        }
        for name in &names {
            assert!(adaptable_label(name).is_some(), "no label for {name}");
        }
        let origins = serde_json::json!({
            "cone_type": ORIGIN_DESIGN,
            "construction_system": ORIGIN_NONE,
            "cover_diameter_mm": ORIGIN_RECIPE,
        })
        .to_string();
        let lines = adaptable_lines(&piece(&[
            (ORIGINS_EXTRA, origins.as_str()),
            ("horneado.cone_type", "concentrico"),
            ("horneado.construction_system", "null"),
            ("horneado.cover_diameter_mm", "600"),
        ]));
        assert_eq!(
            lines,
            [
                PieceLine {
                    text: "tipo de cono: concentrico · diseño".into(),
                    generic: false
                },
                PieceLine {
                    text: "sistema constructivo: sin dato del diseño".into(),
                    generic: true
                },
                PieceLine {
                    text: "diámetro de tapa (paso libre): 600 mm · forma de la receta".into(),
                    generic: true
                },
            ]
        );
        assert!(adaptable_lines(&piece(&[])).is_empty());
    }

    /// Council of 30/11 on F20-02: a shape of the recipe without a source reads amber, in metres,
    /// and says it has no source.
    #[test]
    fn an_unsourced_shape_reads_amber_in_metres() {
        use redes_core::api::biblioteca::{ORIGIN_RECIPE_UNSOURCED, ORIGINS_EXTRA};
        let origins = serde_json::json!({
            "frame_seat_m": ORIGIN_RECIPE_UNSOURCED,
            "precast_base_height_m": ORIGIN_RECIPE_UNSOURCED,
        })
        .to_string();
        let lines = adaptable_lines(&piece(&[
            (ORIGINS_EXTRA, origins.as_str()),
            ("horneado.frame_seat_m", "0.03"),
            ("horneado.precast_base_height_m", "resto_de_anillos_enteros"),
        ]));
        assert_eq!(
            lines,
            [
                PieceLine {
                    text: "asiento de la tapa en el marco: 0.03 m · forma de la receta, sin fuente"
                        .into(),
                    generic: true
                },
                PieceLine {
                    text: "altura de la base prefabricada: resto de anillos enteros · forma de la \
                           receta, sin fuente"
                        .into(),
                    generic: true
                },
            ]
        );
    }

    /// Council of 01/12 on F20-04: the box depth reads «tapa − solera (dato del diseño)» and the
    /// box shapes cite their document, both plain; the guide pipe wall stays amber.
    #[test]
    fn the_valve_box_depth_and_its_cited_shapes_are_not_amber() {
        use redes_core::api::biblioteca::{
            ORIGIN_RECIPE_CITED, ORIGIN_RECIPE_UNSOURCED, ORIGIN_RIM_MINUS_INVERT, ORIGINS_EXTRA,
        };
        let cited = format!("{ORIGIN_RECIPE_CITED}EMCALI NCO-SE-DA-006 §6.2.1");
        let origins = serde_json::json!({
            "box_depth_m": ORIGIN_RIM_MINUS_INVERT,
            "guide_pipe_material": cited,
            "guide_pipe_wall_m": ORIGIN_RECIPE_UNSOURCED,
        })
        .to_string();
        let lines = adaptable_lines(&piece(&[
            (ORIGINS_EXTRA, origins.as_str()),
            ("horneado.box_depth_m", "1.8"),
            ("horneado.guide_pipe_material", "pvc"),
            ("horneado.guide_pipe_wall_m", "0.03"),
        ]));
        assert_eq!(
            lines,
            [
                PieceLine {
                    text: "profundidad de la caja: 1.8 m · tapa − solera (dato del diseño)".into(),
                    generic: false
                },
                PieceLine {
                    text: format!("material del tubo guía: pvc · {cited}"),
                    generic: false
                },
                PieceLine {
                    text: "pared del tubo guía: 0.03 m · forma de la receta, sin fuente".into(),
                    generic: true
                },
            ]
        );
    }

    fn component(quantity: Option<f64>, reason: Option<&str>) -> Component {
        Component {
            name: "cuerpo".into(),
            description: "tubo de longitud comercial".into(),
            quantity,
            unit: "u".into(),
            material: Some("PVC".into()),
            dn_mm: Some(200),
            class: Some("PN10".into()),
            source: Some("catálogo (Plastigama, tabla 3)".into()),
            reason: reason.map(str::to_string),
            density: None,
        }
    }

    #[test]
    fn a_breakdown_line_reads_quantity_material_dn_class_and_source() {
        assert_eq!(
            breakdown_line(&component(Some(17.0), None)),
            "tubo de longitud comercial: 17 u · PVC · DN 200 · PN10 · catálogo (Plastigama, tabla 3)"
        );
        let missing = breakdown_line(&component(None, Some("sin catálogo")));
        assert_eq!(missing, "tubo de longitud comercial: — u (sin catálogo)");
        let mut slab = component(Some(0.4523), None);
        slab.unit = "m3".into();
        slab.material = Some("acero_inoxidable".into());
        assert!(
            breakdown_line(&slab)
                .starts_with("tubo de longitud comercial: 0.452 m³ · acero inoxidable"),
            "{}",
            breakdown_line(&slab)
        );
    }

    /// Council of 01/12 on F20-05: a part drawn without a material reads «material —», so the
    /// missing datum is seen and not mistaken for a line that has none.
    #[test]
    fn a_breakdown_line_without_material_says_it_has_none() {
        let mut cover = component(Some(1.0), None);
        cover.description = "tapa de acceso".into();
        cover.material = None;
        cover.dn_mm = None;
        cover.class = None;
        cover.source = Some("diseño + receta".into());
        assert_eq!(
            breakdown_line(&cover),
            "tapa de acceso: 1 u · material — · diseño + receta"
        );
    }

    /// Council of 01/12 on F20-15: in the example valve, the bolts (a `sin_dato` row with no
    /// drawn object) read `—` with their reason, and the small stem keeps its digits.
    #[test]
    fn a_user_piece_shows_its_missing_row_with_its_reason_and_small_parts_unrounded() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../redes-cli/tests/fixtures/pieza_propia");
        let glb = std::fs::read(dir.join("valvula_compuerta_ejemplo.glb")).unwrap();
        let file = std::fs::read(dir.join("valvula_compuerta_ejemplo.despiece.json")).unwrap();
        let objects = redes_core::api::biblioteca::mesh_objects(&glb).unwrap();
        assert!(objects.iter().all(|o| o.part.as_deref() != Some("pernos")));
        let rows = redes_core::api::biblioteca::check_user_breakdown(&file, &objects, 1.0).unwrap();
        let lines: Vec<String> = rows.iter().map(breakdown_line).collect();
        assert!(
            lines.contains(
                &"pernos de las bridas: — u (el diseño de ejemplo no da el número de pernos)"
                    .into()
            ),
            "{lines:?}"
        );
        let stem = lines.iter().find(|l| l.starts_with("vástago")).unwrap();
        assert!(stem.starts_with("vástago: 0.000076 m³ · acero"), "{stem}");
    }

    /// Council of 01/12 on F20-05: a recipe value keeps its decimals in the inspector.
    #[test]
    fn small_recipe_values_are_not_rounded_into_others() {
        assert_eq!(number(0.005, Shown::Metres), "0.005 m");
        assert_eq!(number(0.0025, Shown::Metres), "0.0025 m");
        assert_eq!(number(2.44, Shown::Metres), "2.44 m");
        assert_eq!(number(0.00025, Shown::Millimetres), "0.25 mm");
        assert_eq!(number(0.1032, Shown::Millimetres), "103.2 mm");
        assert_eq!(number(22.5, Shown::Degrees), "22.5°");
    }
}
