//! Modal dialog for adding a folder to the library.

use crate::app::PendingAddFolder;
use crate::theme::ThemePalette;
use crate::widgets::{
    label, right_aligned_button_row, select_combo, text_edit_enter_committed, Button, ComboItem,
    TextEdit,
};
use crate::AppUi;
use app_config::Translations;
use egui::Ui;
use std::path::PathBuf;
use std::sync::mpsc;

const DIALOG_WIDTH: f32 = 540.0;

pub(super) enum AddFolderAction {
    Add,
    Cancel,
}

impl AppUi {
    #[allow(deprecated)]
    pub(super) fn render_add_folder_modal(&mut self, ctx: &egui::Context) {
        let Some(mut row) = self.pending_add_folder.take() else {
            return;
        };

        let enabled_consoles = self.enabled_consoles_sorted();

        if enabled_consoles.is_empty() {
            return;
        }

        if !enabled_consoles.iter().any(|c| c.key == row.console_key) {
            row.console_key = enabled_consoles[0].key.to_string();
        }

        if let Some(rx) = row.browse_rx.as_ref() {
            match rx.try_recv() {
                Ok(Some(path)) => {
                    row.path_text = path.display().to_string();
                    row.browse_rx = None;
                    row.error = None;
                }
                Ok(None) => {
                    row.browse_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    row.browse_rx = None;
                    row.error = Some("File picker thread exited without a result".to_string());
                }
            }
        }

        let palette = self.theme_palette;
        let mut browse = false;

        let action: Option<AddFolderAction> = if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            Some(AddFolderAction::Cancel)
        } else {
            let modal_id = egui::Id::new("add_folder_modal");
            let translations = &self.translations;
            let modal_resp = egui::Modal::new(modal_id).show(ctx, |ui| {
                render_add_folder_body(
                    ui,
                    &mut row,
                    &enabled_consoles,
                    translations,
                    palette,
                    &mut browse,
                )
            });
            modal_resp.inner
        };

        if browse && row.browse_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            let wake = ctx.clone();
            let start = if !row.path_text.trim().is_empty() {
                Some(PathBuf::from(row.path_text.trim()))
            } else {
                None
            };
            std::thread::spawn(move || {
                let mut dialog = rfd::FileDialog::new();
                if let Some(dir) = start.filter(|p| p.is_dir()) {
                    dialog = dialog.set_directory(dir);
                }
                let result = if row.browse_archive {
                    dialog.add_filter("Archives", &["zip", "7z"]).pick_file()
                } else {
                    dialog.pick_folder()
                };
                let _ = tx.send(result);
                wake.request_repaint();
            });
            row.browse_rx = Some(rx);
        }

        match action {
            Some(AddFolderAction::Cancel) => {}
            Some(AddFolderAction::Add) => {
                if !try_submit_folder(self, &mut row) {
                    self.pending_add_folder = Some(row);
                }
            }
            None => {
                self.pending_add_folder = Some(row);
            }
        }
    }
}

fn render_add_folder_body(
    ui: &mut Ui,
    row: &mut PendingAddFolder,
    enabled_consoles: &[&'static app_config::Console],
    t: &Translations,
    palette: ThemePalette,
    browse: &mut bool,
) -> Option<AddFolderAction> {
    ui.set_width(DIALOG_WIDTH);

    let mut action: Option<AddFolderAction> = None;

    label(
        ui,
        egui::RichText::new(t.get_ui("library_add_folder"))
            .font(crate::theme::bold(14.0))
            .color(palette.text),
    );
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        label(ui, t.get_ui("library_console_label"));
        let avail = ui.available_width();
        let items: Vec<ComboItem> = enabled_consoles
            .iter()
            .map(|c| ComboItem::item(c.key, c.display_name))
            .collect();
        if let Some(v) = select_combo(
            ui,
            "add_folder_console",
            &row.console_key,
            &items,
            avail,
            avail,
            false,
        ) {
            row.console_key = v;
        }
    });

    ui.add_space(4.0);

    ui.horizontal(|ui| {
        label(ui, t.get_ui("library_path_label"));
        let browse_in_progress = row.browse_rx.is_some();
        let browse_text = if row.browse_archive {
            t.get_ui("library_browse_archive")
        } else {
            t.get_ui("library_browse_folder")
        };
        let browse_w = crate::widgets::button_min_width(ui, browse_text);
        let spacing = ui.spacing().item_spacing.x;
        let path_w = (ui.available_width() - browse_w - spacing).max(80.0);
        let path_resp = ui.add_enabled(
            !browse_in_progress,
            TextEdit::singleline(&mut row.path_text).desired_width(path_w),
        );
        if text_edit_enter_committed(ui, &path_resp) {
            action = Some(AddFolderAction::Add);
        }
        if ui
            .add_enabled(!browse_in_progress, Button::new(browse_text))
            .clicked()
        {
            *browse = true;
        }
    });

    if let Some(err) = &row.error {
        ui.add_space(4.0);
        let warning = palette.warning_color();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            label(
                ui,
                egui::RichText::new("\u{26a0} ").color(warning).size(18.0),
            );
            label(ui, egui::RichText::new(err.as_str()).color(palette.text));
        });
    }

    ui.add_space(12.0);
    let add_text = t.get_ui("library_add");
    let cancel_text = t.get_ui("library_cancel");
    if let Some(idx) = right_aligned_button_row(ui, &[add_text, cancel_text]) {
        action = Some(match idx {
            0 => AddFolderAction::Add,
            _ => AddFolderAction::Cancel,
        });
    }

    action
}

fn try_submit_folder(app: &mut AppUi, row: &mut PendingAddFolder) -> bool {
    let path_trimmed = row.path_text.trim().to_string();
    row.error = None;

    if row.console_key.is_empty() {
        row.error = Some("No console with an enabled core is available".to_string());
        return false;
    }

    if path_trimmed.is_empty() {
        row.error = Some("Enter a folder path or click Browse".to_string());
        return false;
    }

    let path = PathBuf::from(&path_trimmed);
    let is_archive = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "zip" | "7z"));
    if !path.is_dir() && !is_archive {
        row.error = Some(format!("Not a folder or archive: {}", path.display()));
        return false;
    }

    let canon = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    if let Some(existing) = app.config.library.folders_for(&row.console_key) {
        for other in existing {
            let other_canon = std::fs::canonicalize(other).unwrap_or_else(|_| other.clone());
            if canon == other_canon {
                row.error = Some(format!("Already added: {}", path.display()));
                return false;
            }
            if canon.starts_with(&other_canon) || other_canon.starts_with(&canon) {
                row.error = Some(format!("Already covered by source: {}", other.display()));
                return false;
            }
        }
    }
    if !app
        .config
        .library
        .add_folder(&row.console_key, path.clone())
    {
        row.error = Some(format!("Folder already added: {}", path.display()));
        return false;
    }

    app.save_config();
    let console_key = row.console_key.clone();
    app.rescan_source(&console_key, &path);
    true
}
