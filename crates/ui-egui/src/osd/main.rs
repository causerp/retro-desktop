//! `OsdPage::Main` - the top-level pause menu.

use super::common::{render_button_grid, OsdLayout};
use super::{PageAction, PageRenderResult};
use crate::theme::ThemePalette;
use app_config::Translations;
use egui_lucide::Lucide;
use retro_frontend::types::OsdPage;

const ITEM_KEYS: &[(&str, bool)] = &[
    ("osd_main_resume", false),
    ("osd_main_load_state", false),
    ("osd_main_save_state", false),
    ("osd_main_close_game", false),
];

pub(super) fn items() -> &'static [(&'static str, bool)] {
    ITEM_KEYS
}

pub(super) fn page_title_key() -> &'static str {
    "osd_main_title"
}

pub(super) fn handle_esc() -> PageAction {
    PageAction::CloseOsd
}

pub(super) fn activate(index: usize) -> PageAction {
    match index {
        0 => PageAction::CloseOsd,
        1 => PageAction::NavigateTo(OsdPage::LoadState),
        2 => PageAction::NavigateTo(OsdPage::SaveState),
        3 => PageAction::NavigateTo(OsdPage::CloseGame),
        _ => PageAction::None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_body(
    ui: &egui::Ui,
    layout: &OsdLayout,
    palette: &ThemePalette,
    translations: &Translations,
    focus: usize,
    hover_pos: Option<egui::Pos2>,
    any_click: bool,
) -> PageRenderResult {
    render_button_grid(
        ui,
        layout,
        palette,
        translations,
        ITEM_KEYS,
        &[
            Some(Lucide::Play),
            Some(Lucide::Upload),
            Some(Lucide::Save),
            Some(Lucide::X),
        ],
        focus,
        hover_pos,
        any_click,
    )
}
