//! Interface tab: appearance + chrome toggles + status bar format.
//! Each section is its own `ui.group`; the two notes between chrome
//! and status bar are rendered by this orchestrator. See §5.6.1.

mod appearance;
mod chrome;
mod status_bar;

use crate::settings::common::settings_heading;
use crate::settings::info::OptionMeta;
use crate::widgets::label;
use crate::AppUi;
use egui::Ui;

impl AppUi {
    pub(crate) fn render_settings_tab_interface(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let t_heading = self.translations.get_ui("interface").to_string();
        let t_tabs_note = self
            .translations
            .get_info("tabs_mutual_exclusion_note")
            .to_string();
        let t_toolbar_labels_note = self
            .translations
            .get_info("interface_toolbar_labels_note")
            .to_string();

        settings_heading(ui, t_heading.as_str(), search);

        self.render_interface_appearance(ui, search, new_hover);

        ui.add_space(8.0);

        self.render_interface_chrome(ui, search, new_hover);

        label(ui, egui::RichText::new(t_tabs_note.as_str()).weak());
        ui.add_space(4.0);
        label(
            ui,
            egui::RichText::new(t_toolbar_labels_note.as_str()).weak(),
        );

        ui.add_space(8.0);

        self.render_interface_status_bar(ui, search, new_hover);
    }
}
