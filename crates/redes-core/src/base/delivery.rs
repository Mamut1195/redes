//! What an import command asks of a delivery (F15-14d): the declared CRS, what to keep of a LAS
//! cloud, the quality thresholds and the format of a new delivery. They live in the bottom layer
//! because the journal stores them inside the [`super::Comando`] (D47, D49).

use std::path::Path;

use serde::{Deserialize, Serialize};

/// What the command line says about a delivery's CRS, for a file that does not declare it
/// (`--crs`, `--transformacion`, `--epoca`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceCrs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crs: Option<String>,
    #[serde(rename = "transformacion", skip_serializing_if = "Option::is_none")]
    pub transformation: Option<String>,
    /// `--epoca`: the coordinate epoch, in decimal years, when the file does not say it (RD-T10).
    #[serde(rename = "epoca", skip_serializing_if = "Option::is_none")]
    pub epoch: Option<f64>,
    /// The delivery goes into a scratch project standing for one that has content (a reimport):
    /// it is reprojected to that project's CRS, never adopted. Not part of the request.
    #[serde(skip)]
    pub keep_project_crs: bool,
}

impl SourceCrs {
    /// Nothing declared on the command line.
    pub fn is_empty(&self) -> bool {
        *self == SourceCrs::default()
    }
}

/// Reference surface of the heights (F17-12). Redes never converts between them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerticalDatum {
    #[serde(rename = "egm2008")]
    Egm2008,
    #[serde(rename = "egm96")]
    Egm96,
    #[serde(rename = "elipsoidal")]
    Ellipsoidal,
    /// Ecuador's national levelling network (IGM, La Libertad tide gauge), D29.
    #[serde(rename = "nivelacion_igm")]
    IgmLevelling,
    #[default]
    #[serde(rename = "no_declarado")]
    Undeclared,
}

impl VerticalDatum {
    /// Every datum, in the order the schema and the skill list them.
    pub const ALL: [VerticalDatum; 5] = [
        VerticalDatum::Egm2008,
        VerticalDatum::Egm96,
        VerticalDatum::Ellipsoidal,
        VerticalDatum::IgmLevelling,
        VerticalDatum::Undeclared,
    ];

    pub fn key(self) -> &'static str {
        match self {
            VerticalDatum::Egm2008 => "egm2008",
            VerticalDatum::Egm96 => "egm96",
            VerticalDatum::Ellipsoidal => "elipsoidal",
            VerticalDatum::IgmLevelling => "nivelacion_igm",
            VerticalDatum::Undeclared => "no_declarado",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            VerticalDatum::Egm2008 => "ortométrico EGM2008",
            VerticalDatum::Egm96 => "ortométrico EGM96",
            VerticalDatum::Ellipsoidal => "elipsoidal WGS 84",
            VerticalDatum::IgmLevelling => "nivelación IGM (La Libertad)",
            VerticalDatum::Undeclared => "no declarado",
        }
    }
    pub fn is_declared(self) -> bool {
        self != VerticalDatum::Undeclared
    }

    /// The keys as messages list them: `egm2008, …, nivelacion_igm o no_declarado`.
    pub fn keys_listed() -> String {
        let keys: Vec<&str> = Self::ALL.iter().map(|d| d.key()).collect();
        match keys.split_last() {
            Some((last, rest)) => format!("{} o {last}", rest.join(", ")),
            None => String::new(),
        }
    }
}

/// What the command line asks of a LAS cloud; every field `None` is the default reading.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LasOptions {
    /// `--clases`: the ASPRS classes kept (2 when not given).
    #[serde(rename = "clases", skip_serializing_if = "Option::is_none")]
    pub classes: Option<Vec<u8>>,
    /// `--paso`: keep one point of each cell of this side, in metres.
    #[serde(rename = "paso_m", skip_serializing_if = "Option::is_none")]
    pub step_m: Option<f64>,
    /// Which point of a cell `--paso` keeps (`--paso-mas-bajo` for the lowest).
    #[serde(
        rename = "punto_de_celda",
        skip_serializing_if = "ThinningRule::is_default"
    )]
    pub thinning_rule: ThinningRule,
    /// `--sin-solape`: leave out the points flagged «overlap» (LAS 1.4, formats 6 to 10).
    #[serde(rename = "sin_solape", skip_serializing_if = "std::ops::Not::not")]
    pub exclude_overlap: bool,
    /// `--datum-vertical`: when the file does not say it.
    #[serde(rename = "datum_vertical", skip_serializing_if = "Option::is_none")]
    pub vertical_datum: Option<VerticalDatum>,
}

impl LasOptions {
    pub fn is_default(&self) -> bool {
        *self == LasOptions::default()
    }
}

/// The point of each `--paso` cell that stays (RD-T5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThinningRule {
    /// The point nearest the cell's centre: it keeps the ground as surveyed, without a bias.
    #[default]
    #[serde(rename = "centro")]
    NearestCentre,
    /// The lowest point (the `lasthin` rule for ground): only when asked, since it pulls the
    /// surface down wherever the ground class still holds low noise.
    #[serde(rename = "mas_bajo")]
    Lowest,
}

impl ThinningRule {
    fn is_default(&self) -> bool {
        *self == ThinningRule::default()
    }

    /// The words `fuentes[].aligerado` and the envelope use.
    pub fn describe(self) -> &'static str {
        match self {
            ThinningRule::NearestCentre => {
                "el punto más cercano al centro de cada celda; empate, el primero del archivo"
            }
            ThinningRule::Lowest => {
                "el punto más bajo de cada celda (--paso-mas-bajo); empate, el primero del archivo"
            }
        }
    }
}

/// A vertex above or below every neighbour by more than this is a possible spike (a rod height or
/// a typed elevation gone wrong).
pub const DEFAULT_SPIKE_M: f64 = 2.0;
/// Two TIN vertices closer than this in plan, with different heights, are the same place shot
/// twice (or a near-vertical face the survey should state with a breakline).
pub const DEFAULT_SAME_PLACE_M: f64 = 0.05;
/// Side of the density grid's cells: one hectare.
pub const DEFAULT_DENSITY_CELL_M: f64 = 100.0;

/// The thresholds of the survey's quality checks (F21-04), as the user gave them or the defaults.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QualityOptions {
    #[serde(rename = "lado_max_m")]
    pub max_edge_m: f64,
    #[serde(rename = "espiga_m")]
    pub spike_m: f64,
    #[serde(rename = "tolerancia_planta_m")]
    pub same_place_m: f64,
    #[serde(rename = "celda_densidad_m")]
    pub density_cell_m: f64,
}

impl Default for QualityOptions {
    fn default() -> Self {
        QualityOptions {
            max_edge_m: super::DEFAULT_MAX_EDGE_M,
            spike_m: DEFAULT_SPIKE_M,
            same_place_m: DEFAULT_SAME_PLACE_M,
            density_cell_m: DEFAULT_DENSITY_CELL_M,
        }
    }
}

impl QualityOptions {
    pub fn is_default(&self) -> bool {
        *self == QualityOptions::default()
    }
}

/// What a new delivery of the same network is (D9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryFormat {
    /// `redes.plan/1`.
    Plan,
    /// DXF exportado por Redes (capa `REDES_INFO`).
    Dxf,
}

impl DeliveryFormat {
    pub fn key(self) -> &'static str {
        match self {
            DeliveryFormat::Plan => "plan",
            DeliveryFormat::Dxf => "dxf",
        }
    }

    /// Por la extensión del archivo: `.dxf` es DXF; lo demás, plan.
    pub fn por_extension(archivo: &Path) -> DeliveryFormat {
        match archivo.extension().and_then(|e| e.to_str()) {
            Some(e) if e.eq_ignore_ascii_case("dxf") => DeliveryFormat::Dxf,
            _ => DeliveryFormat::Plan,
        }
    }
}
