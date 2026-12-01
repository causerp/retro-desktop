//! Color palettes for every built-in theme. Each sets the six Qt
//! `QPalette` roles. Contrast rules in §5.1.9. The only place a
//! theme's colors are defined.

use super::ThemePalette;
use egui::Color32;

fn c(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

// ---------------------------------------------------------------------------
// Fusion: the app's default. Fixed light palette, independent of the
// OS, so the default look is stable on Wine, headless CI, and
// unsupported platforms. Users who want OS-following colors pick
// Native ("OS Default").
// ---------------------------------------------------------------------------

pub(super) fn fusion_palette() -> ThemePalette {
    fusion_fallback(false)
}

// ---------------------------------------------------------------------------
// Native ("OS Default"): maps `egui_native_look`'s platform `Palette`
// onto the six Qt `QPalette` roles. Falls back to Fusion's hardcoded
// palette (light or dark per `system_dark`) when the probe is
// unavailable: Wine, or a zeroed palette from an unsupported backend.
//
// `Schemes::system` reads the OS accent and scheme; on GNOME it spawns
// a process. The per-frame call is cheap (one mutex lock and one
// `Instant::elapsed`), but the underlying probe is not, so the result
// is cached for `CACHE_TTL` keyed on `system_dark`. A short TTL is
// used rather than a pure `(config, system_dark)` key so that a live
// OS light/dark flip on "Native" still takes effect within one
// frame group without needing a config change.
// ---------------------------------------------------------------------------

pub(super) fn native_palette(system_dark: bool) -> ThemePalette {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    const CACHE_TTL: Duration = Duration::from_millis(500);
    static CACHE: OnceLock<Mutex<Option<(Instant, bool, ThemePalette)>>> = OnceLock::new();

    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().unwrap();

    if let Some((when, cached_dark, palette)) = guard.as_ref() {
        if *cached_dark == system_dark && when.elapsed() < CACHE_TTL {
            return *palette;
        }
    }

    let palette = try_native_palette(system_dark).unwrap_or_else(|| {
        log::debug!(
            "native_palette: egui_native_look unavailable; using hardcoded {} fallback",
            if system_dark { "dark" } else { "light" }
        );
        fusion_fallback(system_dark)
    });
    *guard = Some((Instant::now(), system_dark, palette));
    palette
}

fn try_native_palette(system_dark: bool) -> Option<ThemePalette> {
    if is_wine() {
        return None;
    }

    let look = egui_native_look::Look::system();
    let dark = egui_native_look::system_scheme()
        .map(|t| t == egui::Theme::Dark)
        .unwrap_or(system_dark);

    let schemes = egui_native_look::Schemes::for_look(look);
    let p = if dark { schemes.dark } else { schemes.light };

    // Zero alpha means the platform didn't supply a real value.
    if p.bg.a() == 0 || p.fg.a() == 0 || p.accent.a() == 0 {
        return None;
    }

    Some(ThemePalette {
        dark,
        bg: p.bg,
        stripe: p.bg,
        row_bg: p.entry,
        panel: p.entry,
        text: p.fg,
        separator: p.border,
        button: p.button,
        button_hover: p.button_hover,
        selection: p.accent,
        selection_bg: p.accent,
    })
}

// Wine's Windows-accent shim is incomplete; Fusion's hardcoded palette
// is closer to what Wine users expect.
fn is_wine() -> bool {
    cfg!(windows)
        && (std::env::var_os("WINEPREFIX").is_some() || std::env::var_os("WINELOADER").is_some())
}

fn fusion_fallback(system_dark: bool) -> ThemePalette {
    if system_dark {
        ThemePalette {
            dark: true,
            bg: c(0x202020),
            stripe: c(0x202020),

            panel: c(0x2B2B2B),

            row_bg: c(0x2B2B2B),

            text: c(0xE0E0E0),
            separator: c(0x505050),
            button: c(0x3C3C3C),
            button_hover: c(0x4A4A4A),
            selection: c(0x4A9EFF),
            selection_bg: c(0x4A9EFF),
        }
    } else {
        ThemePalette {
            dark: false,
            bg: c(0xF0F0F0),     // Win32 window chrome
            stripe: c(0xF7F7F7), // text-entry / alternate-row surface
            panel: c(0xFFFFFF),  // content
            row_bg: c(0xFFFFFF), // base list row
            text: c(0x000000),
            separator: c(0xACACAC), // classic Win32 border
            button: c(0xE1E1E1),
            button_hover: c(0xC9E0F2), // deeper Win10 hover tint
            selection: c(0x0078D7),    // Win10 accent
            selection_bg: c(0x8CC6EB), // Win10 blue selection highlight
        }
    }
}

// ---------------------------------------------------------------------------
// Dark themes.
// ---------------------------------------------------------------------------

pub(super) fn solarized_dark() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x002B36),     // base03
        stripe: c(0x002B36), // base03

        panel: c(0x073642), // base02 (Base, lighter than Window)

        row_bg: c(0x073642), // base02 (Base, lighter than Window)

        text: c(0x93A1A1),      // base1 (readable against both)
        separator: c(0x586E75), // base01
        button: c(0x586E75),    // base01

        button_hover: c(0x5B7078), // darkened base00 for readable hover text
        selection: c(0x268BD2),    // blue
        selection_bg: c(0x268BD2), // blue
    }
}

pub(super) fn dracula() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x282A36),
        stripe: c(0x282A36),

        panel: c(0x44475A), // classic Dracula "current line"

        row_bg: c(0x44475A), // classic Dracula "current line"

        text: c(0xF8F8F2),
        separator: c(0x6272A4),
        button: c(0x3A3D4E), // between Window and Base

        button_hover: c(0x4E5266),
        selection: c(0xBD93F9),    // purple accent
        selection_bg: c(0xBD93F9), // purple accent
    }
}

pub(super) fn nord() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x2E3440),     // nord0
        stripe: c(0x2E3440), // nord0

        panel: c(0x3B4252), // nord1

        row_bg: c(0x3B4252), // nord1

        text: c(0xD8DEE9),      // nord4
        separator: c(0x434C5E), // nord2
        button: c(0x434C5E),    // nord2

        button_hover: c(0x4C566A), // nord3
        selection: c(0x88C0D0),    // nord8 frost
        selection_bg: c(0x88C0D0), // nord8 frost
    }
}

pub(super) fn one_dark() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x282C34),
        stripe: c(0x282C34),

        panel: c(0x3E4451), // visibly lighter than Window

        row_bg: c(0x3E4451), // visibly lighter than Window

        text: c(0xABB2BF),
        separator: c(0x3E4451),
        button: c(0x353B45), // between Window and Base

        button_hover: c(0x4A5260),
        selection: c(0x61AFEF),
        selection_bg: c(0x61AFEF),
    }
}

pub(super) fn catppuccin_mocha() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x1E1E2E),     // base
        stripe: c(0x1E1E2E), // base

        panel: c(0x313244), // surface0

        row_bg: c(0x313244), // surface0

        text: c(0xCDD6F4),
        separator: c(0x45475A), // surface1
        button: c(0x45475A),    // surface1

        button_hover: c(0x585B70), // surface2
        selection: c(0x89B4FA),    // blue
        selection_bg: c(0x89B4FA), // blue
    }
}

pub(super) fn github_dark() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x0D1117),
        stripe: c(0x0D1117),

        panel: c(0x161B22), // canvas-subtle

        row_bg: c(0x161B22), // canvas-subtle

        text: c(0xE6EDF3),
        separator: c(0x30363D),
        button: c(0x21262D),
        button_hover: c(0x30363D),
        selection: c(0x58A6FF),
        selection_bg: c(0x58A6FF),
    }
}

pub(super) fn tokyo_night() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x1A1B26),
        stripe: c(0x1A1B26),

        panel: c(0x24283B), // between bg_dark and highlight

        row_bg: c(0x24283B), // between bg_dark and highlight

        text: c(0xC0CAF5),
        separator: c(0x292E42),
        button: c(0x24283B),
        button_hover: c(0x2F3549),
        selection: c(0x7AA2F7),
        selection_bg: c(0x7AA2F7),
    }
}

pub(super) fn gruvbox_dark() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x282828),     // bg0
        stripe: c(0x282828), // bg0

        panel: c(0x3C3836), // bg1

        row_bg: c(0x3C3836), // bg1

        text: c(0xEBDBB2),      // fg
        separator: c(0x504945), // bg2
        button: c(0x3C3836),    // bg1

        button_hover: c(0x504945), // bg2
        selection: c(0x83A598),    // bright-blue
        selection_bg: c(0x83A598), // bright-blue
    }
}

pub(super) fn everforest_dark() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x2D353B),     // bg0
        stripe: c(0x2D353B), // bg0

        panel: c(0x343F44), // bg1

        row_bg: c(0x343F44), // bg1

        text: c(0xD3C6AA),      // fg
        separator: c(0x3D484D), // bg2
        button: c(0x3D484D),    // bg2

        button_hover: c(0x475258), // bg3
        selection: c(0xA7C080),    // green
        selection_bg: c(0xA7C080), // green
    }
}

pub(super) fn rose_pine() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x191724),     // base
        stripe: c(0x191724), // base

        panel: c(0x1F1D2E), // surface

        row_bg: c(0x1F1D2E), // surface

        text: c(0xE0DEF4),
        separator: c(0x26233A), // overlay
        button: c(0x26233A),    // overlay

        button_hover: c(0x322F45),
        selection: c(0xC4A7E7),    // iris
        selection_bg: c(0xC4A7E7), // iris
    }
}

pub(super) fn kanagawa_wave() -> ThemePalette {
    ThemePalette {
        dark: true,
        bg: c(0x1F1F28),     // sumiInk3
        stripe: c(0x1F1F28), // sumiInk3

        panel: c(0x2A2A37), // sumiInk4

        row_bg: c(0x2A2A37), // sumiInk4

        text: c(0xDCD7BA), // fujiWhite
        separator: c(0x363646),
        button: c(0x363646),
        button_hover: c(0x40405A),
        selection: c(0x7E9CD8),    // crystalBlue
        selection_bg: c(0x7E9CD8), // crystalBlue
    }
}

// ---------------------------------------------------------------------------
// Light themes.
// ---------------------------------------------------------------------------

pub(super) fn solarized_light() -> ThemePalette {
    ThemePalette {
        dark: false,
        bg: c(0xFDF6E3),     // base3
        stripe: c(0xEEE8D5), // base3

        panel: c(0xFFFFFF), // Base whiter than chrome

        row_bg: c(0xFDF6E3), // Base whiter than chrome

        text: c(0x586E75),      // base01
        separator: c(0x93A1A1), // base1
        button: c(0xEEE8D5),    // base2

        button_hover: c(0xE6DFC8),
        selection: c(0x268BD2),
        selection_bg: c(0xE8D9A8),
    }
}

pub(super) fn one_light() -> ThemePalette {
    ThemePalette {
        dark: false,
        bg: c(0xFAFAFA),
        stripe: c(0xEAEAEB),

        panel: c(0xFFFFFF), // whiter than chrome

        row_bg: c(0xFAFAFA), // whiter than chrome

        text: c(0x383A42),
        separator: c(0xD0D0D0),
        button: c(0xEAEAEB),
        button_hover: c(0xDCDCDC),
        selection: c(0x4078F2),
        selection_bg: c(0xEAD9AE), // light gold
    }
}

pub(super) fn github_light() -> ThemePalette {
    ThemePalette {
        dark: false,
        bg: c(0xF6F8FA),     // canvas-default
        stripe: c(0xEAEEF2), // canvas-default

        panel: c(0xFFFFFF), // canvas-override

        row_bg: c(0xF6F8FA), // canvas-override

        text: c(0x1F2328),
        separator: c(0xD0D7DE),
        button: c(0xEAEEF2),
        button_hover: c(0xDDE3E9),
        selection: c(0x0969DA),
        selection_bg: c(0xF0E3B0),
    }
}

pub(super) fn catppuccin_latte() -> ThemePalette {
    ThemePalette {
        dark: false,
        bg: c(0xEFF1F5),     // base
        stripe: c(0xE6E9EF), // base

        panel: c(0xFFFFFF), // Base whiter than chrome

        row_bg: c(0xEFF1F5), // Base whiter than chrome

        text: c(0x4C4F69),
        separator: c(0xCCD0DA), // surface0
        button: c(0xE6E9EF),    // mantle

        button_hover: c(0xDCE0E8), // crust
        selection: c(0x1E66F5),    // accent
        selection_bg: c(0xF0DEB0), // light yellow
    }
}

pub(super) fn gruvbox_light() -> ThemePalette {
    ThemePalette {
        dark: false,
        bg: c(0xFBF1C7),     // bg0
        stripe: c(0xEBDBB2), // bg0

        panel: c(0xFFFFFF), // whiter than chrome

        row_bg: c(0xFBF1C7), // whiter than chrome

        text: c(0x3C3836),      // fg1
        separator: c(0xD5C4A1), // bg2
        button: c(0xEBDBB2),    // bg1

        button_hover: c(0xD5C4A1), // bg2
        selection: c(0x458588),    // accent
        selection_bg: c(0xE2C98F), // light yellow
    }
}

pub(super) fn rose_pine_dawn() -> ThemePalette {
    ThemePalette {
        dark: false,
        bg: c(0xFAF4ED),     // base
        stripe: c(0xF2E9E1), // base

        panel: c(0xFFFFFF), // whiter than chrome

        row_bg: c(0xFAF4ED), // whiter than chrome

        text: c(0x575279),
        separator: c(0xE4DCD4), // overlay
        button: c(0xF2E9E1),    // surface

        button_hover: c(0xE4DCD4), // overlay
        selection: c(0x286983),    // light gold
        selection_bg: c(0xEDDDB4), // light gold
    }
}
