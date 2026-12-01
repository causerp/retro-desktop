//! Settings window: dispatcher and view.

pub(crate) mod binding_list;
pub(crate) mod common;
pub(crate) mod info;
pub(crate) mod nav;
pub(crate) mod tabs;

use crate::settings::info::OptionMeta;
use crate::widgets::{button, label, TextEdit};
use crate::AppUi;
use egui::Ui;
use retro_frontend::types::SettingsTab;

const CONTENT_RIGHT_PAD: i8 = 12;
const CONTENT_BOTTOM_PAD: i8 = 4;

impl AppUi {
    pub(crate) fn render_settings_content(&mut self, ui: &mut Ui) {
        let t_search_hint = self.translations.get_ui("settings_search_hint").to_string();
        let t_clear = self.translations.get_ui("settings_clear").to_string();

        egui::Panel::top("settings_search_bar").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                label(ui, "🔍");
                ui.add(
                    TextEdit::singleline(&mut self.settings_search)
                        .hint_text(t_search_hint.as_str())
                        .desired_width(320.0),
                );
                if !self.settings_search.is_empty() && button(ui, t_clear.as_str()).clicked() {
                    self.settings_search.clear();
                }
            });
            ui.add_space(4.0);
        });

        egui::Panel::bottom("settings_info")
            .exact_size(112.0)
            .show(ui, |ui| {
                self.render_info_panel(ui);
            });

        egui::Panel::left("settings_nav")
            .resizable(false)
            .exact_size(150.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.render_settings_nav(ui);
                    });
            });

        let current_tab = self.current_tab;
        egui::CentralPanel::default()
            .frame(crate::theme::panel_frame_no_right(ui.ctx()))
            .show(ui, |ui| {
                let search = self.settings_search.clone();
                let search = search.as_str();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Frame::default()
                        .inner_margin(egui::Margin {
                            left: 0,
                            right: CONTENT_RIGHT_PAD,
                            top: 0,
                            bottom: CONTENT_BOTTOM_PAD,
                        })
                        .show(ui, |ui| {
                            let mut new_hover: Option<OptionMeta> = None;
                            match current_tab {
                                SettingsTab::Interface => {
                                    self.render_settings_tab_interface(ui, search, &mut new_hover);
                                }
                                SettingsTab::Emulation => {
                                    self.render_settings_tab_emulation(ui, search, &mut new_hover);
                                }
                                SettingsTab::Input => {
                                    self.render_settings_tab_input(ui, search, &mut new_hover);
                                }
                                SettingsTab::Video => {
                                    self.render_settings_tab_video(ui, search, &mut new_hover);
                                }
                                SettingsTab::Audio => {
                                    self.render_settings_tab_audio(ui, search, &mut new_hover);
                                }
                                SettingsTab::Shortcuts => {
                                    self.render_settings_tab_shortcuts(ui, search, &mut new_hover);
                                }
                                SettingsTab::Library => {
                                    self.render_settings_tab_library(ui, search, &mut new_hover);
                                }
                                SettingsTab::Bios => {
                                    self.render_settings_tab_bios(ui, search, &mut new_hover);
                                }
                                SettingsTab::CoreOptions => {
                                    self.render_settings_tab_core_options(
                                        ui,
                                        search,
                                        &mut new_hover,
                                    );
                                }
                                SettingsTab::CoreManagement => {
                                    self.render_settings_tab_core_management(
                                        ui,
                                        search,
                                        &mut new_hover,
                                    );
                                }
                            }
                            self.settings_hover_info = new_hover;
                        });
                });
            });
    }
}
