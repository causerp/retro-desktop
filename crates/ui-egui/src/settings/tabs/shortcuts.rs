//! Shortcuts tab: editable bindings for the rebindable shortcut gates.

use crate::settings::binding_list::{
    render_binding_list, BindingChange, BindingKind, BindingRow, ROW_LABEL_X, ROW_SPACING,
};
use crate::settings::common::{settings_checkbox_row, settings_heading, settings_heading_padded};
use crate::settings::info::OptionMeta;
use crate::AppUi;
use app_config::KeyCombo;
use egui::Ui;
use retro_frontend::input::conflicts;
use retro_frontend::input::shortcuts::{ShortcutGate, SHORTCUTS};

impl AppUi {
    fn current_shortcut_keys(&self, label_key: &str) -> Vec<KeyCombo> {
        if let Some(v) = self.config.shortcuts.bindings.get(label_key) {
            return v.clone();
        }
        SHORTCUTS
            .iter()
            .find(|s| s.label_key == label_key)
            .and_then(|s| s.default_binding.clone())
            .map(|b| vec![b])
            .unwrap_or_default()
    }

    fn build_shortcut_rows(&self, gate: ShortcutGate) -> Vec<BindingRow> {
        SHORTCUTS
            .iter()
            .filter(|s| {
                s.gate == gate
                    && (s.default_binding.is_some() || s.label_key == "shortcut_save_screenshot")
            })
            .map(|s| BindingRow {
                id: s.label_key.to_string(),
                label: self.translations.get_ui(s.label_key).to_string(),
                keys: self.current_shortcut_keys(s.label_key),
                buttons: vec![],
                default_keys: s.default_binding.iter().cloned().collect(),
                default_buttons: vec![],
                conflict: None,
            })
            .collect()
    }

    fn apply_shortcut_changes(&mut self, rows: &[BindingRow], changes: Vec<BindingChange>) {
        for change in changes {
            match change {
                BindingChange::Changed { index, keys, .. } => {
                    if let Some(k) = keys {
                        if let Some(row) = rows.get(index) {
                            self.config.shortcuts.bindings.insert(row.id.clone(), k);
                        }
                    }
                }
                BindingChange::Reset { index } => {
                    if let Some(row) = rows.get(index) {
                        self.config.shortcuts.bindings.remove(&row.id);
                    }
                }
            }
        }
    }

    pub(crate) fn render_settings_tab_shortcuts(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let t_heading = self.translations.get_ui("shortcuts").to_string();
        let t_app = self.translations.get_settings("app_shortcuts").to_string();
        let t_zoom = self.translations.get_settings("egui_zoom").to_string();
        let t_quit = self.translations.get_settings("egui_quit").to_string();
        let t_osd = self.translations.get_settings("osd_enabled").to_string();
        let t_always = self
            .translations
            .get_ui("shortcuts_always_active")
            .to_string();

        let meta_app = OptionMeta {
            label: t_app.clone(),
            description: self.translations.get_info("app_shortcuts_desc").to_string(),
            default: "Unchecked".to_string(),
        };
        let meta_zoom = OptionMeta {
            label: t_zoom.clone(),
            description: self.translations.get_info("egui_zoom_desc").to_string(),
            default: "Checked".to_string(),
        };
        let meta_quit = OptionMeta {
            label: t_quit.clone(),
            description: self.translations.get_info("egui_quit_desc").to_string(),
            default: "Unchecked".to_string(),
        };
        let meta_osd = OptionMeta {
            label: t_osd.clone(),
            description: self.translations.get_info("osd_enabled_desc").to_string(),
            default: "Checked".to_string(),
        };

        settings_heading(ui, t_heading.as_str(), search);

        // Checkbox group: `settings_checkbox_row` per row (whole-row
        // clickable, §5.6.1). Plain `&mut bool` writes — no setter
        // routing needed (unlike Interface's menu_bar / tab_bar,
        // which route through `set_*_enabled`).
        ui.group(|ui| {
            settings_checkbox_row(
                ui,
                &meta_app,
                search,
                new_hover,
                true,
                &mut self.config.shortcuts.enabled,
            );
            settings_checkbox_row(
                ui,
                &meta_zoom,
                search,
                new_hover,
                true,
                &mut self.config.shortcuts.egui_zoom_enabled,
            );
            settings_checkbox_row(
                ui,
                &meta_quit,
                search,
                new_hover,
                true,
                &mut self.config.shortcuts.egui_quit_enabled,
            );
            settings_checkbox_row(
                ui,
                &meta_osd,
                search,
                new_hover,
                true,
                &mut self.config.ui.osd_enabled,
            );
        });
        ui.add_space(8.0);

        let session = self.active_session();
        let runtime_console = self.resolve_runtime_console(session.as_ref());
        let report = conflicts::detect(&self.config, runtime_console, &self.translations);

        let mut always_rows = self.build_shortcut_rows(ShortcutGate::Always);
        conflicts::apply_shortcut_conflicts(&mut always_rows, &report);

        let mut app_rows = self.build_shortcut_rows(ShortcutGate::App);
        conflicts::apply_shortcut_conflicts(&mut app_rows, &report);

        let shared_label_w = {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let mut widest: f32 = 0.0;
            for row in always_rows.iter().chain(app_rows.iter()) {
                let galley = ui.painter().layout_no_wrap(
                    row.label.clone(),
                    font.clone(),
                    egui::Color32::WHITE,
                );
                widest = widest.max(galley.size().x);
            }
            (widest + 12.0).max(120.0)
        };

        // ROW_LABEL_X indent so headers line up with binding-row
        // labels below.
        settings_heading_padded(ui, t_always.as_str(), search, ROW_LABEL_X, ROW_SPACING);
        let changes = render_binding_list(
            ui,
            BindingKind::Shortcut,
            1,
            &always_rows,
            search,
            Some(shared_label_w),
            &self.translations,
            new_hover,
        );
        self.apply_shortcut_changes(&always_rows, changes);

        ui.add_space(8.0);

        settings_heading_padded(ui, t_app.as_str(), search, ROW_LABEL_X, ROW_SPACING);
        let changes = render_binding_list(
            ui,
            BindingKind::Shortcut,
            2,
            &app_rows,
            search,
            Some(shared_label_w),
            &self.translations,
            new_hover,
        );
        self.apply_shortcut_changes(&app_rows, changes);
    }
}
