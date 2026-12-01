//! `OsdPage::CloseGame` - the "Close Game..." submenu.

use super::common::{render_button_grid, OsdLayout};
use super::{PageAction, PageRenderResult};
use crate::theme::ThemePalette;
use app_config::Translations;
use egui_lucide::Lucide;
use retro_frontend::types::OsdPage;

const ITEM_KEYS: &[(&str, bool)] = &[
    ("osd_close_game_back", false),
    ("osd_close_game_reset", false),
    ("osd_close_game_close_without", false),
];

pub(super) fn items() -> &'static [(&'static str, bool)] {
    ITEM_KEYS
}

pub(super) fn page_title_key() -> &'static str {
    "osd_close_game_title"
}

pub(super) fn handle_esc() -> PageAction {
    PageAction::NavigateTo(OsdPage::Main)
}

pub(super) fn activate(index: usize) -> PageAction {
    match index {
        0 => PageAction::NavigateTo(OsdPage::Main),
        1 => PageAction::ResetAndClose,
        2 => PageAction::CloseRomAndClose,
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
            Some(Lucide::ArrowLeft),
            Some(Lucide::RotateCcw),
            Some(Lucide::X),
        ],
        focus,
        hover_pos,
        any_click,
    )
}
