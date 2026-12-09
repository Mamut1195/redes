//! The part of the 3D view no panel covers (F18-16b, F18-17): the glass bar lies over its top
//! and the inspector card over its right side, so the review view, the finding's ring and the
//! labels go in what is left, never under them.

/// Where the glass bar starts from the view's top and left edges.
pub(crate) const GLASS_INSET: f32 = 14.0;
pub(crate) const GLASS_PADDING: f32 = 5.0;
pub(crate) const GLASS_KEY_H: f32 = 30.0;
/// The bar's height, its edge included, and the gap kept under it.
pub(crate) const GLASS_BAND: f32 = GLASS_INSET + 2.0 * GLASS_PADDING + GLASS_KEY_H + 2.0 + 8.0;
/// The inspector card's width and the gap around it.
pub(crate) const CARD_W: f32 = 300.0;
pub(crate) const CARD_INSET: f32 = 14.0;
/// What the card leaves on the right of the view: a notice over the view ends there.
pub(crate) const CARD_BAND: f32 = CARD_W + 2.0 * CARD_INSET;
/// Narrower than this the clear part would be a sliver: the panels then cover what they cover.
const MIN_CLEAR_SHARE: f32 = 0.4;

/// The clear part of a view of `viewport` points, as `[x, y, w, h]` in the view's own points.
pub(crate) fn clear_area(viewport: [f32; 2]) -> [f32; 4] {
    let [w, h] = viewport;
    let right = CARD_BAND;
    let clear_w = if w - right >= w * MIN_CLEAR_SHARE {
        w - right
    } else {
        w
    };
    let (top, clear_h) = if h - GLASS_BAND >= h * MIN_CLEAR_SHARE {
        (GLASS_BAND, h - GLASS_BAND)
    } else {
        (0.0, h)
    };
    [0.0, top, clear_w, clear_h]
}

/// Whether the point `at` of the view falls in `clear`.
pub(crate) fn is_clear(at: [f32; 2], clear: [f32; 4]) -> bool {
    (clear[0]..=clear[0] + clear[2]).contains(&at[0])
        && (clear[1]..=clear[1] + clear[3]).contains(&at[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clear_area_leaves_out_the_bar_and_the_card() {
        let [x, y, w, h] = clear_area([1000.0, 500.0]);
        assert_eq!(x, 0.0);
        assert!(y >= GLASS_INSET + GLASS_KEY_H, "under the bar: {y}");
        assert_eq!(w, 1000.0 - CARD_W - 2.0 * CARD_INSET);
        assert_eq!(y + h, 500.0);
        assert_eq!(
            clear_area([300.0, 60.0]),
            [0.0, 0.0, 300.0, 60.0],
            "a sliver is not left"
        );
    }
}
