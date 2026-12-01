//! Theme model shared by the main window and the in-game OSD.

mod contrast;
mod palettes;

pub use contrast::contrast_ratio;
use contrast::{composite, MIN_CONTRAST};
use egui::{Color32, Stroke, Visuals};
use palettes::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Fusion,
    Native,
    SolarizedDark,
    SolarizedLight,
    Dracula,
    Nord,
    OneDark,
    CatppuccinMocha,
    GitHubDark,
    TokyoNight,
    OneLight,
    GitHubLight,
    CatppuccinLatte,
    GruvboxLight,
    RosePineDawn,
    GruvboxDark,
    EverforestDark,
    RosePine,
    KanagawaWave,
}

/// Six Qt `QPalette` roles plus `dark` and a hover shade.
#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub dark: bool,
    pub bg: Color32,
    /// Base table-row shade, chosen per theme.
    pub row_bg: Color32,
    /// Alternating table-row shade, chosen per theme.
    pub stripe: Color32,
    pub panel: Color32,
    pub text: Color32,
    pub separator: Color32,
    pub button: Color32,
    pub button_hover: Color32,
    /// Accent used for focus rings, links, and active controls.
    pub selection: Color32,
    /// Background for text selection and selected rows.
    pub selection_bg: Color32,
}

/// Return a bold `FontId` at `size`, using the "Bold" font family
/// registered by `font::setup_fonts`.
///
/// egui's `RichText::strong()` is a *color* change, not a weight change.
/// Combined with `override_text_color = palette.text` in `apply`, that
/// made `.strong()` a visual no-op. This helper is the correct way to
/// render bold text: the returned `FontId` points at the Inter-Bold
/// family registered at startup.
pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("Bold".into()))
}

/// Pick a warning-marker color legible against both the Window and Base
/// backgrounds of the current palette.
pub fn warning_color(bg: Color32, panel: Color32) -> Color32 {
    let amber = Color32::from_rgb(0xFF, 0xC1, 0x07);
    let amber_min = contrast_ratio(amber, bg).min(contrast_ratio(amber, panel));
    if amber_min >= 2.5 {
        return amber;
    }
    let dark_amber = Color32::from_rgb(0xB8, 0x86, 0x0B);
    let light_amber = Color32::from_rgb(0xFF, 0xD5, 0x4F);
    let dark_min = contrast_ratio(dark_amber, bg).min(contrast_ratio(dark_amber, panel));
    let light_min = contrast_ratio(light_amber, bg).min(contrast_ratio(light_amber, panel));
    if dark_min >= light_min {
        dark_amber
    } else {
        light_amber
    }
}

/// Build a `CentralPanel` frame that fills its parent rect exactly and
/// leaves room on the right for a `ScrollArea`'s scrollbar to sit flush.
pub fn panel_frame_no_right(ctx: &egui::Context) -> egui::Frame {
    let theme = match ctx.options(|o| o.theme_preference) {
        egui::ThemePreference::Dark => egui::Theme::Dark,
        egui::ThemePreference::Light => egui::Theme::Light,
        egui::ThemePreference::System => ctx
            .input(|i| i.raw.system_theme)
            .unwrap_or(egui::Theme::Light),
    };
    let style = ctx.style_of(theme);
    let mut frame = egui::Frame::central_panel(style.as_ref());
    frame.inner_margin.right = 0;
    frame.outer_margin = egui::Margin::ZERO;
    frame
}

/// Apply a palette and the custom widget metrics to the whole context.
///
/// Both the app and the gallery use this, so the gallery's look matches
/// the real UI. Returns the resolved palette for callers that cache it.
pub fn apply(ctx: &egui::Context, theme: Theme, system_dark: bool) -> ThemePalette {
    let palette = theme.palette(system_dark);

    let mut visuals = if palette.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    palette.apply(&mut visuals);

    let radius = egui::CornerRadius::same(2);
    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.open.corner_radius = radius;

    ctx.set_visuals_of(egui::Theme::Light, visuals.clone());
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.all_styles_mut(|style| {
        use egui::{FontFamily, FontId, TextStyle};

        style.text_styles = [
            (TextStyle::Heading, bold(18.0)),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (
                TextStyle::Monospace,
                FontId::new(14.0, FontFamily::Monospace),
            ),
            (
                TextStyle::Button,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
        ]
        .into();

        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.spacing.interact_size.y = 26.0;
        style.spacing.scroll.handle_min_length = 36.0;
        style.spacing.scroll.bar_width = 12.0;
        style.spacing.scroll.fade.strength = 0.0;
    });

    palette
}

impl Theme {
    pub const SYSTEM: &'static [Theme] = &[Theme::Fusion, Theme::Native];

    pub const DARK: &'static [Theme] = &[
        Theme::CatppuccinMocha,
        Theme::Dracula,
        Theme::EverforestDark,
        Theme::GitHubDark,
        Theme::GruvboxDark,
        Theme::KanagawaWave,
        Theme::Nord,
        Theme::OneDark,
        Theme::RosePine,
        Theme::SolarizedDark,
        Theme::TokyoNight,
    ];

    pub const LIGHT: &'static [Theme] = &[
        Theme::CatppuccinLatte,
        Theme::GitHubLight,
        Theme::GruvboxLight,
        Theme::OneLight,
        Theme::RosePineDawn,
        Theme::SolarizedLight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Theme::Fusion => "Fusion",
            Theme::Native => "OS Default",
            Theme::SolarizedDark => "Solarized Dark",
            Theme::SolarizedLight => "Solarized Light",
            Theme::Dracula => "Dracula",
            Theme::Nord => "Nord",
            Theme::OneDark => "One Dark",
            Theme::CatppuccinMocha => "Catppuccin Mocha",
            Theme::GitHubDark => "GitHub Dark",
            Theme::TokyoNight => "Tokyo Night",
            Theme::OneLight => "One Light",
            Theme::GitHubLight => "GitHub Light",
            Theme::CatppuccinLatte => "Catppuccin Latte",
            Theme::GruvboxLight => "Gruvbox Light",
            Theme::RosePineDawn => "Rosé Pine Dawn",
            Theme::GruvboxDark => "Gruvbox Dark",
            Theme::EverforestDark => "Everforest Dark",
            Theme::RosePine => "Rosé Pine",
            Theme::KanagawaWave => "Kanagawa Wave",
        }
    }

    pub fn config_value(self) -> &'static str {
        match self {
            Theme::Fusion => "fusion",
            Theme::Native => "native",
            Theme::SolarizedDark => "solarized-dark",
            Theme::SolarizedLight => "solarized-light",
            Theme::Dracula => "dracula",
            Theme::Nord => "nord",
            Theme::OneDark => "one-dark",
            Theme::CatppuccinMocha => "catppuccin-mocha",
            Theme::GitHubDark => "github-dark",
            Theme::TokyoNight => "tokyo-night",
            Theme::OneLight => "one-light",
            Theme::GitHubLight => "github-light",
            Theme::CatppuccinLatte => "catppuccin-latte",
            Theme::GruvboxLight => "gruvbox-light",
            Theme::RosePineDawn => "rose-pine-dawn",
            Theme::GruvboxDark => "gruvbox-dark",
            Theme::EverforestDark => "everforest-dark",
            Theme::RosePine => "rose-pine",
            Theme::KanagawaWave => "kanagawa-wave",
        }
    }

    pub fn from_config(value: &str) -> Option<Theme> {
        match value {
            "fusion" => Some(Theme::Fusion),
            "native" => Some(Theme::Native),
            "solarized-dark" => Some(Theme::SolarizedDark),
            "solarized-light" => Some(Theme::SolarizedLight),
            "dracula" => Some(Theme::Dracula),
            "nord" => Some(Theme::Nord),
            "one-dark" => Some(Theme::OneDark),
            "catppuccin-mocha" => Some(Theme::CatppuccinMocha),
            "github-dark" => Some(Theme::GitHubDark),
            "tokyo-night" => Some(Theme::TokyoNight),
            "one-light" => Some(Theme::OneLight),
            "github-light" => Some(Theme::GitHubLight),
            "catppuccin-latte" => Some(Theme::CatppuccinLatte),
            "gruvbox-light" => Some(Theme::GruvboxLight),
            "rose-pine-dawn" => Some(Theme::RosePineDawn),
            "gruvbox-dark" => Some(Theme::GruvboxDark),
            "everforest-dark" => Some(Theme::EverforestDark),
            "rose-pine" => Some(Theme::RosePine),
            "kanagawa-wave" => Some(Theme::KanagawaWave),
            _ => None,
        }
    }

    pub fn palette(self, system_dark: bool) -> ThemePalette {
        match self {
            Theme::Fusion => fusion_palette(),
            Theme::Native => native_palette(system_dark),
            Theme::SolarizedDark => solarized_dark(),
            Theme::SolarizedLight => solarized_light(),
            Theme::Dracula => dracula(),
            Theme::Nord => nord(),
            Theme::OneDark => one_dark(),
            Theme::CatppuccinMocha => catppuccin_mocha(),
            Theme::GitHubDark => github_dark(),
            Theme::TokyoNight => tokyo_night(),
            Theme::OneLight => one_light(),
            Theme::GitHubLight => github_light(),
            Theme::CatppuccinLatte => catppuccin_latte(),
            Theme::GruvboxLight => gruvbox_light(),
            Theme::RosePineDawn => rose_pine_dawn(),
            Theme::GruvboxDark => gruvbox_dark(),
            Theme::EverforestDark => everforest_dark(),
            Theme::RosePine => rose_pine(),
            Theme::KanagawaWave => kanagawa_wave(),
        }
    }
}

fn blend_rgb(a: Color32, b: Color32, t: f32) -> Color32 {
    let [ar, ag, ab, _] = a.to_array();
    let [br, bg, bb, _] = b.to_array();
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (ar as f32 + (br as f32 - ar as f32) * t) as u8,
        (ag as f32 + (bg as f32 - ag as f32) * t) as u8,
        (ab as f32 + (bb as f32 - ab as f32) * t) as u8,
    )
}

impl ThemePalette {
    /// Disabled-control surface: halfway between chrome and a control.
    pub fn disabled_bg(&self) -> Color32 {
        blend_rgb(self.bg, self.button, 0.45)
    }

    pub fn warning_color(&self) -> Color32 {
        warning_color(self.bg, self.panel)
    }

    pub fn apply(&self, visuals: &mut Visuals) {
        visuals.dark_mode = self.dark;

        visuals.panel_fill = self.bg;
        visuals.window_fill = self.bg;
        // Alternating table rows use the control shade so one row is not
        // a hard white in light themes.
        visuals.faint_bg_color = self.stripe;

        // Inputs and code fields follow the control surface rather than
        // the (often pure-white) content panel in light themes.
        visuals.extreme_bg_color = self.stripe;
        visuals.code_bg_color = self.stripe;

        // Inputs now sit on the control shade, so use the readable text
        // choice for that surface as the global fallback. Explicit widget
        // states override this with their own readable colors.
        visuals.override_text_color = Some(self.readable_text(self.stripe));
        visuals.weak_text_alpha = 0.75;
        visuals.hyperlink_color = self.selection;

        visuals.selection.bg_fill = self.selection_bg;
        visuals.selection.stroke.color = self.readable_text(self.selection_bg);

        let border = Stroke::new(1.0, self.separator);
        visuals.window_stroke = border;

        visuals.widgets.noninteractive.bg_fill = self.disabled_bg();
        visuals.widgets.noninteractive.weak_bg_fill = self.disabled_bg();
        visuals.widgets.noninteractive.bg_stroke = border;
        visuals.widgets.noninteractive.fg_stroke.color = self.readable_text(self.disabled_bg());

        let on_button = self.readable_text(self.button);
        let on_hover = self.readable_text(self.button_hover);
        visuals.widgets.inactive.bg_fill = self.button;
        // Input-like controls (comboboxes, fields) share the textbox
        // surface so Fusion does not show white fields next to gray
        // comboboxes.
        visuals.widgets.inactive.weak_bg_fill = self.stripe;
        visuals.widgets.inactive.bg_stroke = border;
        visuals.widgets.inactive.fg_stroke.color = on_button;

        visuals.widgets.hovered.bg_fill = self.button_hover;
        visuals.widgets.hovered.weak_bg_fill = self.button_hover;
        visuals.widgets.hovered.bg_stroke = border;
        visuals.widgets.hovered.fg_stroke.color = on_hover;

        let on_selection = self.readable_text(self.selection);
        visuals.widgets.active.bg_fill = self.selection;
        visuals.widgets.active.weak_bg_fill = self.selection;
        visuals.widgets.active.bg_stroke = border;
        visuals.widgets.active.fg_stroke.color = on_selection;

        visuals.widgets.open.bg_fill = self.bg;
        visuals.widgets.open.weak_bg_fill = self.bg;
        visuals.widgets.open.bg_stroke = border;
        visuals.widgets.open.fg_stroke.color = self.text;
    }

    pub fn readable_text(&self, bg: Color32) -> Color32 {
        if contrast_ratio(bg, self.text) >= MIN_CONTRAST {
            return self.text;
        }
        let light = Color32::from_gray(250);
        let dark = Color32::from_gray(10);
        if contrast_ratio(bg, light) >= contrast_ratio(bg, dark) {
            light
        } else {
            dark
        }
    }

    pub fn readable_text_over(&self, fill: Color32) -> Color32 {
        let over_black = composite(fill, Color32::BLACK);
        let over_white = composite(fill, Color32::WHITE);
        let candidates = [self.text, Color32::from_gray(250), Color32::from_gray(10)];
        candidates
            .into_iter()
            .max_by(|a, b| {
                let sa = contrast_ratio(over_black, *a).min(contrast_ratio(over_white, *a));
                let sb = contrast_ratio(over_black, *b).min(contrast_ratio(over_white, *b));
                sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::contrast::relative_luminance;
    use super::*;

    #[test]
    fn readable_text_picks_dark_for_light_bg() {
        let p = fusion_palette();
        let chosen = p.readable_text(Color32::WHITE);
        assert!(relative_luminance(chosen) < 0.5);
    }

    #[test]
    fn readable_text_picks_light_for_dark_bg() {
        let p = fusion_palette();
        let chosen = p.readable_text(Color32::BLACK);
        assert!(relative_luminance(chosen) > 0.5);
    }

    #[test]
    fn readable_text_preserves_theme_text_when_readable() {
        let p = fusion_palette();
        assert_eq!(p.readable_text(p.bg), p.text);
    }

    fn audit_palettes() -> Vec<(&'static str, ThemePalette)> {
        let mut out: Vec<(&'static str, ThemePalette)> = Theme::DARK
            .iter()
            .map(|theme| (theme.label(), theme.palette(false)))
            .collect();
        out.extend(
            Theme::LIGHT
                .iter()
                .map(|theme| (theme.label(), theme.palette(false))),
        );
        out.push(("Fusion dark", Theme::Fusion.palette(true)));
        out.push(("Fusion light", Theme::Fusion.palette(false)));
        out
    }

    #[test]
    fn every_theme_keeps_text_legible_on_surfaces() {
        for (name, p) in audit_palettes() {
            for bg in [
                p.bg,
                p.panel,
                p.button,
                p.button_hover,
                p.selection,
                p.selection_bg,
                p.stripe,
                p.row_bg,
            ] {
                let fg = p.readable_text(bg);
                assert!(
                    contrast_ratio(bg, fg) >= 4.5 - 0.01,
                    "{name}: contrast {:.2} on {bg:?}",
                    contrast_ratio(bg, fg)
                );
            }
        }
    }

    #[test]
    fn every_theme_has_distinct_rows_and_selection() {
        fn distance(a: Color32, b: Color32) -> f32 {
            let [ar, ag, ab, _] = a.to_array();
            let [br, bg, bb, _] = b.to_array();
            (((ar as f32 - br as f32).powi(2))
                + ((ag as f32 - bg as f32).powi(2))
                + ((ab as f32 - bb as f32).powi(2)))
            .sqrt()
        }
        for (name, p) in audit_palettes() {
            assert_ne!(p.row_bg, p.stripe, "{name}: row colors are identical");
            assert_ne!(p.selection_bg, p.row_bg, "{name}: selection matches row");
            assert_ne!(p.selection_bg, p.stripe, "{name}: selection matches stripe");
            assert!(
                distance(p.selection_bg, p.row_bg) >= 40.0
                    && distance(p.selection_bg, p.stripe) >= 40.0,
                "{name}: selection is too close to a row color"
            );
        }
    }

    #[test]
    fn readable_text_over_handles_translucent_fill() {
        let p = fusion_palette();
        let fill = Color32::from_rgba_unmultiplied(0, 0, 0, 128);
        let chosen = p.readable_text_over(fill);
        let over_black = composite(fill, Color32::BLACK);
        let over_white = composite(fill, Color32::WHITE);
        assert!(
            contrast_ratio(over_black, chosen) >= 4.5 || contrast_ratio(over_white, chosen) >= 4.5
        );
    }

    #[test]
    fn fusion_ignores_system_dark() {
        let light = Theme::Fusion.palette(false);
        let dark = Theme::Fusion.palette(true);
        assert!(!light.dark);
        assert!(!dark.dark);
        assert_eq!(light.bg, dark.bg);
        assert_eq!(light.text, dark.text);
        assert_eq!(light.selection, dark.selection);
    }

    #[test]
    fn system_group_order() {
        assert_eq!(Theme::SYSTEM, &[Theme::Fusion, Theme::Native]);
    }
}
