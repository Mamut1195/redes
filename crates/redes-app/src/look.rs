//! The look of the window (F18-13): the colours of the approved redesign in a dark and a light
//! theme, type with tabular figures, and values set so their decimal points line up.
//!
//! The colours come from the prototype (`examples/rediseno/look.rs`, approved by the user on
//! 09/12 with `out/rediseno/principal.png` and `claro.png`).

use std::cell::Cell;

use redes_core::api::EstadoObjeto;
use rune::{Color, Family, TextStyle, oklch, oklcha};

/// Which colours the window wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    pub fn of_system(dark: bool) -> Theme {
        if dark { Theme::Dark } else { Theme::Light }
    }

    /// `--tema oscuro|claro`, for a capture.
    pub fn from_args(args: &[String]) -> Option<Theme> {
        let at = args.iter().position(|a| a == "--tema")?;
        match args.get(at + 1).map(String::as_str) {
            Some("oscuro") => Some(Theme::Dark),
            Some("claro") => Some(Theme::Light),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::Dark => "Oscuro",
            Theme::Light => "Claro",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub page: Color,
    pub panel: Color,
    pub panel_edge: Color,
    pub card: Color,
    pub card_edge: Color,
    pub ink: Color,
    pub muted: Color,
    pub faint: Color,
    pub rule: Color,
    pub key_top: Color,
    pub key_edge: Color,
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
    pub fn new(theme: Theme) -> Look {
        let accent = oklch(0.76, 0.155, 62.0);
        match theme {
            Theme::Dark => Look {
                theme,
                page: oklch(0.155, 0.006, 265.0),
                panel: oklch(0.195, 0.007, 265.0),
                panel_edge: oklcha(1.0, 0.0, 0.0, 0.075),
                card: oklch(0.205, 0.007, 265.0),
                card_edge: oklcha(1.0, 0.0, 0.0, 0.07),
                ink: oklch(0.95, 0.004, 265.0),
                muted: oklch(0.72, 0.012, 265.0),
                faint: oklch(0.56, 0.012, 265.0),
                rule: oklcha(1.0, 0.0, 0.0, 0.07),
                key_top: oklch(0.29, 0.008, 265.0),
                key_edge: oklcha(1.0, 0.0, 0.0, 0.09),
                accent,
                accent_deep: oklch(0.62, 0.17, 48.0),
                accent_ink: oklch(0.2, 0.03, 50.0),
                sewer: oklch(0.74, 0.13, 60.0),
                water: oklch(0.70, 0.13, 245.0),
                shared: oklch(0.72, 0.06, 170.0),
                approved: oklch(0.76, 0.15, 152.0),
                pending: oklch(0.82, 0.135, 82.0),
                observed: oklch(0.68, 0.19, 25.0),
            },
            Theme::Light => Look {
                theme,
                page: oklch(0.955, 0.004, 265.0),
                panel: oklch(0.99, 0.002, 265.0),
                panel_edge: oklcha(0.2, 0.01, 265.0, 0.10),
                card: oklch(1.0, 0.0, 0.0),
                card_edge: oklcha(0.2, 0.01, 265.0, 0.09),
                ink: oklch(0.22, 0.01, 265.0),
                muted: oklch(0.46, 0.012, 265.0),
                faint: oklch(0.60, 0.012, 265.0),
                rule: oklcha(0.2, 0.01, 265.0, 0.08),
                key_top: oklch(0.93, 0.004, 265.0),
                key_edge: oklcha(0.2, 0.01, 265.0, 0.14),
                accent,
                accent_deep: oklch(0.64, 0.17, 48.0),
                accent_ink: oklch(0.22, 0.04, 50.0),
                sewer: oklch(0.62, 0.15, 55.0),
                water: oklch(0.56, 0.15, 250.0),
                shared: oklch(0.55, 0.08, 170.0),
                approved: oklch(0.58, 0.15, 152.0),
                pending: oklch(0.66, 0.15, 75.0),
                observed: oklch(0.58, 0.20, 25.0),
            },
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

thread_local! {
    /// The look of the tree being built. Rune builds it in one pass on one thread, so `view` sets
    /// it first and the colour reads of every panel follow the theme without threading the look
    /// through each helper.
    static IN_FORCE: Cell<Look> = Cell::new(Look::new(Theme::Dark));
}

pub fn wear(look: Look) {
    IN_FORCE.with(|c| c.set(look));
}

pub fn now() -> Look {
    IN_FORCE.with(Cell::get)
}

/// Builds what is drawn over the 3D view in the dark theme's colours: the view stays dark in
/// both themes, and in the light one the legend and the labels took its dark ink on their dark
/// plates (F18-14c).
pub fn over_the_view<T>(build: impl FnOnce() -> T) -> T {
    let page = now();
    wear(Look::new(Theme::Dark));
    let built = build();
    wear(page);
    built
}

/// The panels' colours by role, in the theme in force.
pub mod pal {
    use super::now;
    use rune::Color;

    pub fn panel() -> Color {
        now().panel
    }
    /// A pressed or raised surface: a chip that is on, a chosen row.
    pub fn raised() -> Color {
        now().key_top
    }
    pub fn edge() -> Color {
        now().card_edge
    }
    pub fn ink() -> Color {
        now().ink
    }
    pub fn muted() -> Color {
        now().muted
    }
    pub fn approved() -> Color {
        now().approved
    }
    pub fn pending() -> Color {
        now().pending
    }
    pub fn observed() -> Color {
        now().observed
    }
    pub fn sewer() -> Color {
        now().sewer
    }
    pub fn water() -> Color {
        now().water
    }
}

const TABULAR: &str = "'tnum' 1";

pub fn sans(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

/// Figures all one width, so a column of numbers lines up.
pub fn figures(size: f32, weight: f32) -> TextStyle {
    TextStyle {
        features: TABULAR,
        ..TextStyle::new(size, weight)
    }
}

pub fn mono(size: f32, weight: f32) -> TextStyle {
    TextStyle {
        family: Family::Mono,
        ..TextStyle::new(size, weight)
    }
}

/// Section headings: small, letter-spaced, in capitals.
pub fn eyebrow() -> TextStyle {
    TextStyle {
        tracking: 0.6,
        ..TextStyle::new(10.5, 600.0)
    }
}

/// The value column of the inspector and the panels.
pub fn value_style() -> TextStyle {
    figures(12.0, 560.0)
}

/// The widest tail a value of the panels carries after its decimal point: three decimals and a
/// unit of two letters (`3029.890 m`, `12.500 m²`).
const WIDEST_TAIL: &str = ".000 m²";

/// The part of `value` from its decimal point on (or from the end of its leading number): the
/// part that must take the same room for the points of a right-aligned column to line up.
fn tail(value: &str) -> &str {
    let number_end = value
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '-' || (c == '.' && i > 0)))
        .map_or(value.len(), |(i, _)| i);
    let number = &value[..number_end];
    match number.find('.') {
        Some(point) => &value[point..],
        None => &value[number_end..],
    }
}

/// How much room to leave right of `value`, right-aligned in `style`, so its decimal point lines
/// up with every other value of the column: the widest tail's advance less its own. A value that
/// is not a number (`—`, `PVC`) keeps none.
pub fn decimal_pad(value: &str, style: TextStyle) -> f32 {
    if !value.starts_with(|c: char| c.is_ascii_digit() || c == '-') || value.starts_with("—") {
        return 0.0;
    }
    let widest = rune::text::advance(WIDEST_TAIL, style);
    let own = rune::text::advance(tail(value), style);
    (widest - own).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_themes_wear_their_own_colours() {
        let (dark, light) = (Look::new(Theme::Dark), Look::new(Theme::Light));
        assert_ne!(dark.page, light.page);
        assert_ne!(dark.ink, light.ink);
        assert!(
            dark.page.r < 0.1 && light.page.r > 0.8,
            "dark page, light page"
        );
        wear(light);
        assert_eq!(pal::panel(), light.panel);
        wear(dark);
        assert_eq!(pal::ink(), dark.ink);
    }

    #[test]
    fn the_figures_are_all_one_width() {
        let style = value_style();
        let ones = rune::text::advance("1111", style);
        let eights = rune::text::advance("8888", style);
        assert!((ones - eights).abs() < 0.01, "{ones} against {eights}");
        let plain = sans(12.0, 560.0);
        assert!(
            (rune::text::advance("1111", plain) - rune::text::advance("8888", plain)).abs() > 0.5,
            "proportional figures differ, so the test measures something"
        );
    }

    /// The elevations of the inspector line up by their decimal point whatever their decimals.
    #[test]
    fn values_line_up_by_their_decimal_point() {
        let style = value_style();
        let point_from_right =
            |v: &str| decimal_pad(v, style) + rune::text::advance(tail(v), style);
        let elevation = point_from_right("3029.890 m");
        for v in ["1.80 m", "756200.000 m", "0.5 m", "12 m", "-3.25 m"] {
            assert!(
                (point_from_right(v) - elevation).abs() < 0.01,
                "{v}: {} against {elevation}",
                point_from_right(v)
            );
        }
        assert_eq!(decimal_pad("—", style), 0.0);
        assert_eq!(decimal_pad("PVC", style), 0.0);
        assert_eq!(tail("12 m"), " m");
        assert_eq!(tail("DN 250"), "DN 250");
    }

    #[test]
    fn a_capture_chooses_its_theme() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            Theme::from_args(&args(&["--tema", "claro"])),
            Some(Theme::Light)
        );
        assert_eq!(
            Theme::from_args(&args(&["--tema", "oscuro"])),
            Some(Theme::Dark)
        );
        assert_eq!(Theme::from_args(&args(&["--tema", "rosa"])), None);
        assert_eq!(Theme::from_args(&[]), None);
    }
}
