//! Profile dialog body rendering.

use crate::theme::ThemePalette;
use crate::widgets::{label, right_aligned_button_row, text_edit_enter_committed, TextEdit};
use app_config::Translations;
use egui::Ui;
use retro_frontend::settings::profile_dialog::{DialogAction, ProfileDialog, ProfileDialogKind};

const DIALOG_WIDTH: f32 = 380.0;

pub(super) fn render_profile_dialog(
    ui: &mut Ui,
    dialog: &mut ProfileDialog,
    palette: ThemePalette,
    t: &Translations,
) -> Option<DialogAction> {
    ui.set_width(DIALOG_WIDTH);

    let mut action: Option<DialogAction> = None;

    label(
        ui,
        egui::RichText::new(t.get_settings(dialog.title_key()))
            .font(crate::theme::bold(14.0))
            .color(palette.text),
    );

    let is_delete = matches!(dialog.kind, ProfileDialogKind::Delete { .. });
    if is_delete {
        if let ProfileDialogKind::Delete { target } = &dialog.kind {
            label(
                ui,
                t.format_settings("profile_delete_confirm", &[("name", target.as_str())]),
            );
        }
    } else {
        ui.horizontal(|ui| {
            label(ui, t.get_settings("profile_name_label"));
            let avail = ui.available_width();
            let row_h = ui.spacing().interact_size.y;
            let resp = ui.add_sized(
                [avail, row_h],
                TextEdit::singleline(&mut dialog.name).desired_width(f32::INFINITY),
            );
            if ui.ctx().memory(|m| m.focused().is_none()) {
                resp.request_focus();
            }
            if text_edit_enter_committed(ui, &resp) {
                action = Some(DialogAction::Ok);
            }
        });
    }

    if let Some(err) = &dialog.error {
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

    let ok_text = if is_delete {
        t.get_ui("delete")
    } else {
        t.get_ui("ok")
    };
    let cancel_text = t.get_ui("cancel");
    if let Some(idx) = right_aligned_button_row(ui, &[ok_text, cancel_text]) {
        action = Some(match idx {
            0 => DialogAction::Ok,
            _ => DialogAction::Cancel,
        });
    }

    action
}
