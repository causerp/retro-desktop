//! Option-list rendering: category grouping and per-row layout.

mod widget;

use super::{
    CoreOptionAction, DOT_COL_W, RESET_BTN_W, RESET_TO_WIDGET_GAP, RIGHT_GAP, ROW_HEIGHT,
    WIDGET_COL_W, WIDGET_POPUP_W,
};
use crate::icons;
use crate::settings::common::highlight_job;
use crate::settings::info::OptionMeta;
use crate::theme::bold;
use crate::widgets::{label, separator, Button, Label};
use crate::AppUi;
use egui::Ui;
use egui_lucide::Lucide;
use retro_frontend::{CoreOption, CoreOptions};
use std::collections::HashMap;

use widget::label_for_value;

const RESET_ICON_PX: f32 = 16.0;

enum RowAction {
    Set(String),
    Reset,
}

impl AppUi {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_options_for_category(
        &self,
        ui: &mut Ui,
        options: &CoreOptions,
        core_overrides: &HashMap<String, String>,
        category: Option<&str>,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
        actions: &mut Vec<CoreOptionAction>,
    ) {
        let search_lower = search.to_lowercase();

        let mut categorised: Vec<Vec<&CoreOption>> =
            options.categories.iter().map(|_| Vec::new()).collect();
        let mut cat_index: HashMap<&str, usize> = HashMap::new();
        for (i, cat) in options.categories.iter().enumerate() {
            cat_index.insert(cat.key.as_str(), i);
        }
        let mut uncategorised: Vec<&CoreOption> = Vec::new();
        for opt in &options.options {
            match &opt.category {
                Some(k) => match cat_index.get(k.as_str()) {
                    Some(&i) => categorised[i].push(opt),
                    None => uncategorised.push(opt),
                },
                None => uncategorised.push(opt),
            }
        }

        let want_all = category.is_none();
        let want_general = category == Some("__general__");
        let want_specific = category.filter(|c| *c != "__general__");

        for (i, cat) in options.categories.iter().enumerate() {
            let opts = &categorised[i];
            if opts.is_empty() {
                continue;
            }

            let include = want_all || want_specific.is_some_and(|k| k == cat.key.as_str());
            if !include {
                continue;
            }

            if want_all {
                let cat_matches =
                    search.is_empty() || cat.desc.to_lowercase().contains(&search_lower);
                let any_option_matches = search.is_empty()
                    || opts
                        .iter()
                        .any(|o| o.desc.to_lowercase().contains(&search_lower));
                if !cat_matches && !any_option_matches {
                    continue;
                }
                ui.add_space(6.0);
                label(ui, egui::RichText::new(cat.desc.as_str()).font(bold(14.0)));
                separator(ui);
            }

            for opt in opts {
                if let Some(row_action) =
                    self.render_option_row(ui, opt, core_overrides, search, new_hover)
                {
                    match row_action {
                        RowAction::Set(v) => actions.push(CoreOptionAction::Set {
                            key: opt.key.clone(),
                            value: v,
                        }),
                        RowAction::Reset => actions.push(CoreOptionAction::Reset {
                            key: opt.key.clone(),
                            default: opt.default_value.clone(),
                        }),
                    }
                }
            }
        }

        if !uncategorised.is_empty() {
            let include_general = want_all || want_general;
            if include_general {
                let any_option_matches = search.is_empty()
                    || uncategorised
                        .iter()
                        .any(|o| o.desc.to_lowercase().contains(&search_lower));
                if want_general || any_option_matches {
                    if want_all {
                        let general_label = self
                            .translations
                            .get_settings("core_options_category_general")
                            .to_string();
                        ui.add_space(6.0);
                        label(ui, egui::RichText::new(general_label).font(bold(14.0)));
                        separator(ui);
                    }
                    for opt in &uncategorised {
                        if let Some(row_action) =
                            self.render_option_row(ui, opt, core_overrides, search, new_hover)
                        {
                            match row_action {
                                RowAction::Set(v) => actions.push(CoreOptionAction::Set {
                                    key: opt.key.clone(),
                                    value: v,
                                }),
                                RowAction::Reset => actions.push(CoreOptionAction::Reset {
                                    key: opt.key.clone(),
                                    default: opt.default_value.clone(),
                                }),
                            }
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_option_row(
        &self,
        ui: &mut Ui,
        option: &CoreOption,
        core_overrides: &HashMap<String, String>,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) -> Option<RowAction> {
        let current_value = core_overrides
            .get(&option.key)
            .cloned()
            .unwrap_or_else(|| option.default_value.clone());

        let is_overridden = core_overrides.contains_key(&option.key);

        let matches =
            search.is_empty() || option.desc.to_lowercase().contains(&search.to_lowercase());

        let mut new_value: Option<String> = None;
        let mut do_reset = false;
        let reset_label = self
            .translations
            .get_settings("core_options_reset")
            .to_string();

        ui.scope(|ui| {
            if !matches {
                ui.set_opacity(0.35);
            }
            let text_color = ui.visuals().text_color();
            let selection_fill = ui.visuals().selection.bg_fill;

            let resp = ui
                .horizontal(|ui| {
                    let slot_h = ui.spacing().interact_size.y;

                    let (dot_rect, _) = ui.allocate_exact_size(
                        egui::vec2(DOT_COL_W, ROW_HEIGHT),
                        egui::Sense::hover(),
                    );
                    if is_overridden {
                        ui.painter()
                            .circle_filled(dot_rect.center(), 3.0, selection_fill);
                    }

                    ui.add(
                        Label::new(highlight_job(
                            &option.desc,
                            search,
                            text_color,
                            ui.visuals().selection.bg_fill,
                            ui.visuals().selection.stroke.color,
                        ))
                        .selectable(false),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let _ = ui.allocate_exact_size(
                            egui::vec2(RIGHT_GAP, slot_h),
                            egui::Sense::hover(),
                        );

                        let _ = ui.allocate_ui_with_layout(
                            egui::vec2(WIDGET_COL_W, slot_h),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                if let Some(v) = widget::render(
                                    ui,
                                    option,
                                    &current_value,
                                    WIDGET_COL_W,
                                    WIDGET_POPUP_W,
                                ) {
                                    new_value = Some(v);
                                }
                            },
                        );

                        let _ = ui.allocate_exact_size(
                            egui::vec2(RESET_TO_WIDGET_GAP, slot_h),
                            egui::Sense::hover(),
                        );

                        let _ = ui.allocate_ui_with_layout(
                            egui::vec2(RESET_BTN_W, slot_h),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                let btn_resp = ui
                                    .add_enabled(
                                        is_overridden,
                                        Button::image(icons::button_icon(Lucide::X, RESET_ICON_PX)),
                                    )
                                    .on_hover_text(&reset_label);
                                if btn_resp.clicked() {
                                    do_reset = true;
                                }
                            },
                        );
                    });
                })
                .response;

            if resp.contains_pointer() && !option.info.is_empty() {
                *new_hover = Some(OptionMeta {
                    label: option.desc.clone(),
                    description: option.info.clone(),
                    default: label_for_value(option, &option.default_value),
                });
            }
        });

        if do_reset {
            Some(RowAction::Reset)
        } else {
            new_value.map(RowAction::Set)
        }
    }
}
