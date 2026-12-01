//! Column specs, sort mappings, and per-cell rendering.

use crate::theme::ThemePalette;
use crate::widgets::selectable_table::{
    ellipsize, render_meta_cell, ColumnKind, ColumnSpec, EllipsizeStyle, DEFAULT_CELL_PAD_LEFT,
};
use app_config::ScanEntry;
use egui::{pos2, Align2, FontId, Sense, Ui};
use retro_frontend::library::{LibraryColumn, SortColumn};

const LIBRARY_MARKER_W: f32 = 14.0;
const MIN_NAME_W: f32 = 200.0;
const SYS_COL_W: f32 = 100.0;
const YEAR_COL_W: f32 = 60.0;
const PUB_COL_W: f32 = 180.0;
const DEV_COL_W: f32 = 140.0;
const REGION_COL_W: f32 = 100.0;
const GENRE_COL_W: f32 = 120.0;
const SERIAL_COL_W: f32 = 100.0;
const SIZE_COL_W: f32 = 80.0;
const CRC32_COL_W: f32 = 90.0;
const PATH_MIN_W: f32 = 200.0;

pub(super) fn column_spec(col: LibraryColumn, label: String) -> ColumnSpec {
    let kind = match col {
        LibraryColumn::Name => ColumnKind::Flexible {
            min_width: MIN_NAME_W,
        },
        LibraryColumn::System => ColumnKind::Fixed(SYS_COL_W),
        LibraryColumn::Year => ColumnKind::Fixed(YEAR_COL_W),
        LibraryColumn::Publisher => ColumnKind::Fixed(PUB_COL_W),
        LibraryColumn::Developer => ColumnKind::Fixed(DEV_COL_W),
        LibraryColumn::Region => ColumnKind::Fixed(REGION_COL_W),
        LibraryColumn::Genre => ColumnKind::Fixed(GENRE_COL_W),
        LibraryColumn::Serial => ColumnKind::Fixed(SERIAL_COL_W),
        LibraryColumn::Size => ColumnKind::Fixed(SIZE_COL_W),
        LibraryColumn::Crc32 => ColumnKind::Fixed(CRC32_COL_W),
        LibraryColumn::Path => ColumnKind::Flexible {
            min_width: PATH_MIN_W,
        },
    };
    ColumnSpec { label, kind }
}

pub(super) fn sort_to_visible_index(
    sort_col: SortColumn,
    visible: &[LibraryColumn],
) -> Option<usize> {
    visible
        .iter()
        .position(|c| matches_sort_column(*c, sort_col))
}

fn matches_sort_column(col: LibraryColumn, sort_col: SortColumn) -> bool {
    matches!(
        (col, sort_col),
        (LibraryColumn::Name, SortColumn::Name)
            | (LibraryColumn::System, SortColumn::System)
            | (LibraryColumn::Year, SortColumn::Year)
            | (LibraryColumn::Publisher, SortColumn::Publisher)
    )
}

pub(super) fn visible_index_to_sort_column(
    idx: usize,
    visible: &[LibraryColumn],
) -> Option<SortColumn> {
    match visible.get(idx)? {
        LibraryColumn::Name => Some(SortColumn::Name),
        LibraryColumn::System => Some(SortColumn::System),
        LibraryColumn::Year => Some(SortColumn::Year),
        LibraryColumn::Publisher => Some(SortColumn::Publisher),
        _ => None,
    }
}

fn system_display(entry: &ScanEntry) -> String {
    if entry.standalone {
        return entry.name.clone();
    }
    app_config::ConsoleDb::lookup(&entry.console)
        .map(|c| c.display_name.to_string())
        .unwrap_or_else(|| entry.console.clone())
}

fn metadata_text<F: FnOnce(&app_config::GameEntry) -> Option<String>>(
    entry: &ScanEntry,
    f: F,
) -> String {
    entry
        .metadata
        .as_ref()
        .and_then(f)
        .unwrap_or_else(|| "-".to_string())
}

fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

pub(super) fn render_column_cell(
    ui: &mut Ui,
    col: LibraryColumn,
    entry: &ScanEntry,
    palette: ThemePalette,
    cell_text: egui::Color32,
    search: &str,
    selected: bool,
) {
    let cell_text = if selected {
        palette.readable_text(palette.selection_bg)
    } else {
        cell_text
    };
    match col {
        LibraryColumn::Name => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_space(DEFAULT_CELL_PAD_LEFT);
                let (marker_rect, _marker_resp) =
                    ui.allocate_exact_size(egui::vec2(LIBRARY_MARKER_W, 16.0), Sense::hover());
                let marker: Option<&str> = if entry.standalone {
                    Some("\u{25b6}")
                } else if entry.matched() {
                    Some("\u{2713}")
                } else {
                    None
                };
                if let Some(glyph) = marker {
                    ui.painter().text(
                        marker_rect.center(),
                        Align2::CENTER_CENTER,
                        glyph,
                        FontId::proportional(12.0),
                        cell_text,
                    );
                }
                let avail = ui.available_width().max(1.0);
                let font = FontId::proportional(14.0);
                let display = ellipsize(
                    ui.painter(),
                    &entry.name,
                    avail,
                    &font,
                    EllipsizeStyle::Middle,
                );
                let truncated = display != entry.name;
                let (name_rect, name_resp) =
                    ui.allocate_exact_size(egui::vec2(avail, 16.0), Sense::hover());
                let mut job = crate::widgets::common::highlight_job(
                    &display,
                    search,
                    cell_text,
                    ui.visuals().selection.bg_fill,
                    ui.visuals().selection.stroke.color,
                );
                for section in &mut job.sections {
                    section.format.font_id = font.clone();
                }
                let galley = ui.painter().layout_job(job);
                ui.painter().galley(
                    pos2(
                        name_rect.left(),
                        name_rect.center().y - galley.size().y * 0.5,
                    ),
                    galley,
                    cell_text,
                );
                if truncated {
                    name_resp.on_hover_text(&entry.name);
                }
            });
        }
        LibraryColumn::System => {
            let text = system_display(entry);
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Year => {
            let text = metadata_text(entry, |m| m.year.map(|y| y.to_string()));
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Publisher => {
            let text = metadata_text(entry, |m| m.publisher.clone());
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Developer => {
            let text = metadata_text(entry, |m| m.developer.clone());
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Region => {
            let text = metadata_text(entry, |m| m.region.clone());
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Genre => {
            let text = metadata_text(entry, |m| m.genre.clone());
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Serial => {
            let text = metadata_text(entry, |m| m.serial.clone());
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Size => {
            let text = format_size(entry.size);
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Crc32 => {
            let text = if entry.crc32 == 0 {
                "-".to_string()
            } else {
                format!("{:08X}", entry.crc32)
            };
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
        LibraryColumn::Path => {
            let text = entry.path.display().to_string();
            render_meta_cell(ui, &text, palette.panel, cell_text, search);
        }
    }
}
