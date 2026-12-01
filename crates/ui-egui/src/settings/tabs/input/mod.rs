//! Input tab: picker group, binding list, profile dialog.

mod bindings;
mod pickers;
mod render_dialog;

pub(crate) use retro_frontend::settings::profile_dialog::ProfileDialog;

use crate::settings::common::settings_heading;
use crate::settings::info::OptionMeta;
use crate::AppUi;
use egui::Ui;
use retro_frontend::input::helpers;
use retro_frontend::settings::profile_dialog::DialogAction;

impl AppUi {
    pub(crate) fn render_settings_tab_input(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let t_heading = self.translations.get_ui("input").to_string();
        settings_heading(ui, t_heading.as_str(), search);

        let Some(console) = self.resolve_tab_console() else {
            let msg = self.translations.get_ui("no_console_available").to_string();
            ui.label(msg);
            return;
        };

        let session = self.active_session();
        let session_id = session.as_ref().map(|s| s.id).unwrap_or(0);
        let console_changed = self.render_pickers(ui, console, session_id, search, new_hover);
        if console_changed {
            return;
        }

        ui.add_space(8.0);

        self.render_bindings(ui, console, session_id, search, new_hover);

        let current_player = self
            .tab_view_state
            .input_tab_player
            .get(&session_id)
            .copied()
            .unwrap_or(0)
            .min(console.players.saturating_sub(1));
        let is_p1 = current_player == 0;
        let effective_key = helpers::effective_pad_key_for_game(
            console,
            self.config.input.consoles.get(console.key),
        );

        let mut dialog_action: Option<DialogAction> = None;
        if is_p1 {
            if let Some(dialog) = self.profile_dialog.as_mut() {
                let ctx = ui.ctx().clone();
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    dialog_action = Some(DialogAction::Cancel);
                } else {
                    let modal_id = ui.scope_id().with("profile_dialog");
                    let translations = &self.translations;
                    let palette = self.theme_palette;
                    let modal_resp = egui::Modal::new(modal_id).show(&ctx, |ui| {
                        render_dialog::render_profile_dialog(ui, dialog, palette, translations)
                    });
                    dialog_action = modal_resp.inner;
                }
            }
        }

        retro_frontend::settings::input_apply::apply_dialog_action(
            &mut self.profile_dialog,
            &mut self.config,
            &self.config_path,
            console,
            &effective_key,
            dialog_action,
        );
    }
}
