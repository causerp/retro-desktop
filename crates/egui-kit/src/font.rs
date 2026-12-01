//! Replaces egui's default Ubuntu-Light with a bundled Inter font or OS native font.
//!
//! Also registers `Inter-Bold.ttf` under the named family `"Bold"`. Any
//! `RichText` that needs genuine bold uses `crate::theme::bold(size)`,
//! which produces a `FontId` pointing at that family. `.strong()` in
//! egui is a color shift, not a weight — see `theme::bold`'s doc.

use std::sync::Arc;

pub fn setup_fonts(ctx: &egui::Context, choice: &str) {
    let mut fonts = egui::FontDefinitions::default();

    match choice {
        "system" => {
            if let Some((name, data)) = load_system_font() {
                fonts.font_data.insert(name.clone(), Arc::new(data));
                fonts
                    .families
                    .get_mut(&egui::FontFamily::Proportional)
                    .unwrap()
                    .insert(0, name);
            } else {
                log::warn!("System font not found, falling back to embedded.");
                load_embedded(&mut fonts);
            }
        }
        "embedded" => {
            load_embedded(&mut fonts);
        }
        _ => {
            // "default" -> use egui's built-in Ubuntu-Light.
        }
    }

    // Bold registered unconditionally, regardless of which body font
    // the user chose, so `theme::bold(size)` works in every mode.
    load_bold(&mut fonts);

    ctx.set_fonts(fonts);
}

fn load_embedded(fonts: &mut egui::FontDefinitions) {
    fonts.font_data.insert(
        "embedded".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/Inter.ttf"
        ))),
    );
    fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap()
        .insert(0, "embedded".to_owned());
}

fn load_bold(fonts: &mut egui::FontDefinitions) {
    fonts.font_data.insert(
        "inter-bold".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/Inter-Bold.ttf"
        ))),
    );
    fonts.families.insert(
        egui::FontFamily::Name("Bold".into()),
        vec!["inter-bold".to_owned()],
    );
}

fn load_system_font() -> Option<(String, egui::FontData)> {
    let paths = if cfg!(target_os = "windows") {
        vec!["C:\\Windows\\Fonts\\segoeui.ttf"]
    } else if cfg!(target_os = "macos") {
        vec![
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ]
    } else {
        vec![
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ]
    };

    for path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(("system_font".to_owned(), egui::FontData::from_owned(bytes)));
        }
    }
    None
}
