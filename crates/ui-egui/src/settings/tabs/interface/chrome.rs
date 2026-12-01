//! Menu Bar / Tab Bar / Toolbar / Toolbar labels checkboxes.
//! Group 2 of the Interface tab. See §5.6.1 for `settings_checkbox_row`
//! (whole-row click) and §8.7 for the toggle routing.

use crate::settings::common::settings_checkbox_row;
use crate::settings::info::OptionMeta;
use crate::AppUi;
use egui::Ui;

impl AppUi {
    pub(super) fn render_interface_chrome(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let t_menu_bar = self
            .translations
            .get_settings("menu_bar_enabled")
            .to_string();
        let t_enable_tab = self.translations.get_settings("enable_tab_bar").to_string();
        let t_toolbar_enabled = self
            .translations
            .get_settings("toolbar_enabled")
            .to_string();
        let t_toolbar_labels = self.translations.get_settings("toolbar_labels").to_string();

        let meta_menu_bar = OptionMeta {
            label: t_menu_bar.clone(),
            description: self
                .translations
                .get_info("menu_bar_enabled_desc")
                .to_string(),
            default: "Checked".to_string(),
        };
        let meta_enable_tab = OptionMeta {
            label: t_enable_tab.clone(),
            description: self
                .translations
                .get_info("enable_tab_bar_desc")
                .to_string(),
            default: "Unchecked".to_string(),
        };
        let meta_toolbar_enabled = OptionMeta {
            label: t_toolbar_enabled.clone(),
            description: self
                .translations
                .get_info("toolbar_enabled_desc")
                .to_string(),
            default: "Checked".to_string(),
        };
        let meta_toolbar_labels = OptionMeta {
            label: t_toolbar_labels.clone(),
            description: self
                .translations
                .get_info("toolbar_labels_desc")
                .to_string(),
            default: "Unchecked".to_string(),
        };

        ui.group(|ui| {
            // Menu Bar: independent of the tab bar.
            let mut mb_checked = self.config.menu_bar.enabled;
            let mb_row =
                settings_checkbox_row(ui, &meta_menu_bar, search, new_hover, true, &mut mb_checked);
            let _ = mb_row;
            if mb_checked != self.config.menu_bar.enabled {
                self.set_menu_bar_enabled(mb_checked);
            }

            // Tab Bar: enables multi-game. Always interactive.
            let mut tb_checked = self.config.tab_bar.enabled;
            let tb_row = settings_checkbox_row(
                ui,
                &meta_enable_tab,
                search,
                new_hover,
                true,
                &mut tb_checked,
            );
            tb_row.on_hover_text(
                self.translations
                    .get_info("tab_bar_enables_multi_game")
                    .to_string(),
            );
            if tb_checked != self.config.tab_bar.enabled {
                self.set_tab_bar_enabled(tb_checked);
            }

            // Toolbar: always toggleable.
            settings_checkbox_row(
                ui,
                &meta_toolbar_enabled,
                search,
                new_hover,
                true,
                &mut self.config.ui.toolbar_enabled,
            );

            // Toolbar labels: only toggleable when toolbar is enabled.
            let toolbar_enabled = self.config.ui.toolbar_enabled;
            settings_checkbox_row(
                ui,
                &meta_toolbar_labels,
                search,
                new_hover,
                toolbar_enabled,
                &mut self.config.ui.toolbar_labels,
            );
        });
    }
}
