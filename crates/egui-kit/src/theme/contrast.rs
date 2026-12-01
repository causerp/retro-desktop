//! WCAG 2.1 contrast ratio helpers.

use egui::Color32;

fn linearize(channel: u8) -> f32 {
    let f = channel as f32 / 255.0;
    if f <= 0.04045 {
        f / 12.92
    } else {
        ((f + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn relative_luminance(c: Color32) -> f32 {
    let [r, g, b, _] = c.to_array();
    0.2126 * linearize(r) + 0.7152 * linearize(g) + 0.0722 * linearize(b)
}

pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (lighter, darker) = if la > lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

pub(super) const MIN_CONTRAST: f32 = 4.5;

pub(super) fn composite(fg: Color32, bg: Color32) -> Color32 {
    let [r, g, b, a] = fg.to_array();
    let [br, bgg, bb, _] = bg.to_array();
    let af = a as f32 / 255.0;
    Color32::from_rgb(
        (r as f32 * af + br as f32 * (1.0 - af)) as u8,
        (g as f32 * af + bgg as f32 * (1.0 - af)) as u8,
        (b as f32 * af + bb as f32 * (1.0 - af)) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_black_on_white_is_max() {
        let r = contrast_ratio(Color32::BLACK, Color32::WHITE);
        assert!((r - 21.0).abs() < 0.1);
    }

    #[test]
    fn contrast_identical_is_one() {
        let r = contrast_ratio(Color32::from_gray(128), Color32::from_gray(128));
        assert!((r - 1.0).abs() < 0.01);
    }
}
