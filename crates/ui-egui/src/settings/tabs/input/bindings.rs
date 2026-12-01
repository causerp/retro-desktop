//! Pad binding list + per-console reset-pad button.

use crate::settings::binding_list::{render_binding_list, BindingKind};
use crate::settings::info::OptionMeta;
use crate::widgets::Button;
use crate::AppUi;
use app_config::{Console, ConsoleInput};
use egui::Ui;
use retro_frontend::input::helpers;
use retro_frontend::settings::input_apply;

impl AppUi {
    pub(super) fn render_bindings(
        &mut self,
        ui: &mut Ui,
        console: &Console,
        session_id: u64,

        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let current_player = self
            .tab_view_state
            .input_tab_player
            .get(&session_id)
            .copied()
            .unwrap_or(0)
            .min(console.players.saturating_sub(1));
        let is_p1 = current_player == 0;

        let mut rows = {
            let default_cfg = ConsoleInput::default();
            let cfg_ref = self
                .config
                .input
                .consoles
                .get(console.key)
                .unwrap_or(&default_cfg);
            helpers::effective_rows_for_game_and_player(console, cfg_ref, current_player)
        };
        if is_p1 {
            let report = retro_frontend::input::conflicts::detect(
                &self.config,
                Some(console),
                &self.translations,
            );
            retro_frontend::input::conflicts::apply_pad_conflicts(&mut rows, &report);
        }
        let effective_key = helpers::effective_pad_key_for_game(
            console,
            self.config.input.consoles.get(console.key),
        );

        let changes = render_binding_list(
            ui,
            BindingKind::Pad,
            0,
            &rows,
            search,
            None,
            &self.translations,
            new_hover,
        );

        input_apply::apply_binding_changes(
            &mut self.config,
            console,
            &effective_key,
            current_player,
            &rows,
            changes,
        );

        let console_has_active_pad = self
            .config
            .input
            .consoles
            .get(console.key)
            .and_then(|c| c.active_pad.as_ref())
            .is_some();
        let can_reset_pad = is_p1 && console_has_active_pad;
        let t_reset = self
            .translations
            .get_settings("input_reset_pad_button")
            .to_string();
        let mut reset_pad = false;
        if is_p1 {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let resp = ui.add_enabled(can_reset_pad, Button::new(&t_reset));
                if resp.clicked() {
                    reset_pad = true;
                }
            });
        }

        if reset_pad {
            let base_dir = self.config_path.parent().map(|p| p.to_path_buf());
            if input_apply::apply_reset_pad(&mut self.config, console.key, base_dir.as_deref())
                .is_some()
            {}
        }
    }
}
