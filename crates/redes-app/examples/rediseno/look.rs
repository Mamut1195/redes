//! The prototype's look: colours for both themes, type with tabular figures, the marks the
//! lighting compositor reads, and the icons.

use redes_core::model::EstadoObjeto;
use rune::{Color, Family, Icon, TextStyle, oklch, oklcha};

/// What the lighting compositor does with an element's instances (`El::mark`, inherited by the
/// subtree until a child sets its own).
pub mod mark {
    /// Receives light, casts nothing.
    pub const FLAT: u32 = 1;
    /// A floating panel: stands off the page and casts a soft shadow.
    pub const PANEL: u32 = 2;
    /// A card resting on the sidebar.
    pub const CARD: u32 = 3;
    /// A raised key with a bevel that catches the light.
    pub const KEY: u32 = 4;
    /// The lit key: raised and glowing.
    pub const KEY_LIT: u32 = 5;
    /// Text that belongs to the 3D view: drawn with the surface so the glass above blurs it.
    pub const SCENE: u32 = 6;
}

#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool,
    pub page: Color,
    pub panel: Color,
    pub panel_edge: Color,
    pub stage_top: Color,
    pub stage_bottom: Color,
    pub card: Color,
    pub card_edge: Color,
    pub ink: Color,
    pub muted: Color,
    pub faint: Color,
    pub rule: Color,
    pub glass: Color,
    pub glass_edge: Color,
    pub key_top: Color,
    pub key_bottom: Color,
    pub key_edge: Color,
    pub key_ink: Color,
    pub accent: Color,
    pub accent_deep: Color,
    pub accent_ink: Color,
    pub sewer: Color,
    pub water: Color,
    pub shared: Color,
    pub approved: Color,
    pub pending: Color,
    pub observed: Color,
}

impl Look {
    pub fn new(dark: bool) -> Look {
        let accent = oklch(0.76, 0.155, 62.0);
        if dark {
            Look {
                dark,
                page: oklch(0.155, 0.006, 265.0),
                panel: oklch(0.195, 0.007, 265.0),
                panel_edge: oklcha(1.0, 0.0, 0.0, 0.075),
                stage_top: oklch(0.205, 0.012, 250.0),
                stage_bottom: oklch(0.165, 0.008, 255.0),
                card: oklch(0.205, 0.007, 265.0),
                card_edge: oklcha(1.0, 0.0, 0.0, 0.07),
                ink: oklch(0.95, 0.004, 265.0),
                muted: oklch(0.72, 0.012, 265.0),
                faint: oklch(0.56, 0.012, 265.0),
                rule: oklcha(1.0, 0.0, 0.0, 0.07),
                glass: oklcha(0.24, 0.01, 265.0, 0.55),
                glass_edge: oklcha(1.0, 0.0, 0.0, 0.12),
                key_top: oklch(0.29, 0.008, 265.0),
                key_bottom: oklch(0.215, 0.008, 265.0),
                key_edge: oklcha(1.0, 0.0, 0.0, 0.09),
                key_ink: oklch(0.86, 0.008, 265.0),
                accent,
                accent_deep: oklch(0.62, 0.17, 48.0),
                accent_ink: oklch(0.2, 0.03, 50.0),
                sewer: oklch(0.74, 0.13, 60.0),
                water: oklch(0.70, 0.13, 245.0),
                shared: oklch(0.72, 0.06, 170.0),
                approved: oklch(0.76, 0.15, 152.0),
                pending: oklch(0.82, 0.135, 82.0),
                observed: oklch(0.68, 0.19, 25.0),
            }
        } else {
            Look {
                dark,
                page: oklch(0.955, 0.004, 265.0),
                panel: oklch(0.99, 0.002, 265.0),
                panel_edge: oklcha(0.2, 0.01, 265.0, 0.10),
                stage_top: oklch(0.235, 0.014, 250.0),
                stage_bottom: oklch(0.185, 0.01, 255.0),
                card: oklch(1.0, 0.0, 0.0),
                card_edge: oklcha(0.2, 0.01, 265.0, 0.09),
                ink: oklch(0.22, 0.01, 265.0),
                muted: oklch(0.46, 0.012, 265.0),
                faint: oklch(0.60, 0.012, 265.0),
                rule: oklcha(0.2, 0.01, 265.0, 0.08),
                glass: oklcha(0.98, 0.003, 265.0, 0.62),
                glass_edge: oklcha(1.0, 0.0, 0.0, 0.55),
                key_top: oklch(1.0, 0.0, 0.0),
                key_bottom: oklch(0.93, 0.004, 265.0),
                key_edge: oklcha(0.2, 0.01, 265.0, 0.14),
                key_ink: oklch(0.32, 0.01, 265.0),
                accent,
                accent_deep: oklch(0.64, 0.17, 48.0),
                accent_ink: oklch(0.22, 0.04, 50.0),
                sewer: oklch(0.62, 0.15, 55.0),
                water: oklch(0.56, 0.15, 250.0),
                shared: oklch(0.55, 0.08, 170.0),
                approved: oklch(0.58, 0.15, 152.0),
                pending: oklch(0.66, 0.15, 75.0),
                observed: oklch(0.58, 0.20, 25.0),
            }
        }
    }

    pub fn state(&self, s: EstadoObjeto) -> Color {
        match s {
            EstadoObjeto::Aprobado => self.approved,
            EstadoObjeto::Pendiente => self.pending,
            EstadoObjeto::Observado => self.observed,
        }
    }
}

pub fn state_label(s: EstadoObjeto) -> &'static str {
    match s {
        EstadoObjeto::Aprobado => "Aprobado",
        EstadoObjeto::Pendiente => "Pendiente",
        EstadoObjeto::Observado => "Observado",
    }
}

const TNUM: &str = "'tnum' 1";

pub fn sans(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

/// Figures at one width, so columns of numbers line up.
pub fn figures(size: f32, weight: f32) -> TextStyle {
    TextStyle {
        features: TNUM,
        ..TextStyle::new(size, weight)
    }
}

pub fn mono(size: f32, weight: f32) -> TextStyle {
    TextStyle {
        family: Family::Mono,
        ..TextStyle::new(size, weight)
    }
}

/// Small caps-like section headings: letter-spaced, faint.
pub fn eyebrow() -> TextStyle {
    TextStyle {
        tracking: 0.6,
        ..TextStyle::new(10.5, 600.0)
    }
}

macro_rules! icon {
    ($name:ident, $id:literal, $body:literal) => {
        pub static $name: Icon = Icon {
            name: $id,
            view: 16.0,
            body: $body,
        };
    };
}

icon!(
    SEARCH,
    "rd-search",
    r#"<circle cx="7" cy="7" r="4" stroke="currentColor" stroke-width="1.4" fill="none"/><path d="M10.2 10.2L13.2 13.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#
);
icon!(
    PLAN,
    "rd-plan",
    r#"<rect x="2.5" y="2.5" width="11" height="11" rx="1.5" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M2.5 8H13.5M8 2.5V13.5" stroke="currentColor" stroke-width="1.1"/>"#
);
icon!(
    ISO,
    "rd-iso",
    r#"<path d="M8 1.8L13.6 5V11L8 14.2L2.4 11V5Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M2.4 5L8 8.2L13.6 5M8 8.2V14.2" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" fill="none"/>"#
);
icon!(
    PROFILE,
    "rd-profile",
    r#"<path d="M1.5 6.5L5 4.5L9 6L14.5 3.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M1.5 11.5L14.5 9" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><path d="M5 4.5V10.8M9 6V10" stroke="currentColor" stroke-width="1.1" stroke-dasharray="1.5 1.5"/>"#
);
icon!(
    FOCUS,
    "rd-focus",
    r#"<path d="M2 5.5V2.5H5M11 2.5H14V5.5M14 10.5V13.5H11M5 13.5H2V10.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="8" cy="8" r="2" fill="currentColor"/>"#
);
icon!(
    CUT,
    "rd-cut",
    r#"<path d="M8 1.5V14.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-dasharray="2 1.6"/><path d="M3 4H6.2V12H3Z" fill="currentColor" opacity="0.85"/><path d="M9.8 4H13V12H9.8Z" stroke="currentColor" stroke-width="1.2" fill="none"/>"#
);
icon!(
    XRAY,
    "rd-xray",
    r#"<path d="M1.5 8C3.2 4.8 5.5 3.5 8 3.5S12.8 4.8 14.5 8C12.8 11.2 10.5 12.5 8 12.5S3.2 11.2 1.5 8Z" stroke="currentColor" stroke-width="1.3" fill="none"/><circle cx="8" cy="8" r="2.2" stroke="currentColor" stroke-width="1.3" fill="none"/>"#
);
icon!(
    EXPLODE,
    "rd-explode",
    r#"<rect x="5.5" y="5.5" width="5" height="5" rx="1" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M2 2L4.2 4.2M14 2L11.8 4.2M2 14L4.2 11.8M14 14L11.8 11.8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#
);
icon!(
    NODE,
    "rd-node",
    r#"<circle cx="8" cy="8" r="4.2" stroke="currentColor" stroke-width="1.4" fill="none"/><circle cx="8" cy="8" r="1.4" fill="currentColor"/>"#
);
icon!(
    LINK,
    "rd-link",
    r#"<path d="M2.5 11.5L13.5 4.5" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>"#
);
icon!(
    LAYERS,
    "rd-layers",
    r#"<path d="M8 2.2L14 5.4L8 8.6L2 5.4Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M2 8.2L8 11.4L14 8.2M2 10.9L8 14.1L14 10.9" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/>"#
);
icon!(
    CHECK,
    "rd-check",
    r#"<path d="M3.2 8.4L6.4 11.4L12.8 4.8" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#
);
icon!(
    FLAG,
    "rd-flag",
    r#"<path d="M3.5 14V2.5M3.5 3H12L10.2 6L12 9H3.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#
);
icon!(
    WARN,
    "rd-warn",
    r#"<path d="M8 2L14.5 13.5H1.5Z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" fill="none"/><path d="M8 6.5V9.6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/><circle cx="8" cy="11.6" r="0.9" fill="currentColor"/>"#
);
icon!(
    EYE,
    "rd-eye",
    r#"<path d="M1.5 8C3.2 4.8 5.5 3.5 8 3.5S12.8 4.8 14.5 8C12.8 11.2 10.5 12.5 8 12.5S3.2 11.2 1.5 8Z" stroke="currentColor" stroke-width="1.3" fill="none"/><circle cx="8" cy="8" r="1.8" fill="currentColor"/>"#
);
icon!(
    EXPORT,
    "rd-export",
    r#"<path d="M8 10V2.5M5 5.2L8 2.3L11 5.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M3 9.5V13.5H13V9.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#
);
icon!(
    SHIELD,
    "rd-shield",
    r#"<path d="M8 1.8L13.2 3.8V7.6C13.2 10.6 11 13 8 14.2C5 13 2.8 10.6 2.8 7.6V3.8Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M5.6 8L7.3 9.7L10.5 6.3" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#
);
