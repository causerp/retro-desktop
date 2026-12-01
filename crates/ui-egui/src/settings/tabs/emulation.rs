//! Emulation behavior tab.

use crate::settings::common::{
    settings_checkbox_row, settings_heading, settings_row_meta, COMBO_WIDTH,
};
use crate::settings::info::OptionMeta;
use crate::widgets::{editable_combo, select_combo, ComboItem, EDITABLE_COMBO_WIDTH};
use crate::AppUi;
use egui::Ui;
use std::sync::atomic::Ordering;

const SPEED_PRESETS: &[f32] = &[0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
const FF_RATIO_PRESETS: &[f32] = &[1.5, 2.0, 3.0, 4.0, 5.0];
const REWIND_FRAMES_PRESETS: &[u32] = &[60, 120, 180, 240, 300, 450, 600];
const REWIND_GRANULARITY_PRESETS: &[u32] = &[1, 2, 3, 4, 6, 8];
const SAVE_LIMIT_PRESETS: &[u32] = &[0, 10, 25, 50, 75, 100];
const RESUME_AUTOSAVE_PRESETS: &[u32] = &[60, 120, 300, 600, 0];

fn fmt_speed(v: f32) -> String {
    format!("{:.2}x", v)
}

fn fmt_ff(v: f32) -> String {
    format!("{:.1}x", v)
}

fn parse_multiplier(s: &str) -> Option<f32> {
    s.trim_end_matches('x').trim().parse::<f32>().ok()
}

impl AppUi {
    pub(crate) fn render_settings_tab_emulation(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let t_heading = self.translations.get_ui("menu_emulation").to_string();

        let t_auto_pause = self
            .translations
            .get_settings("emulation_auto_pause")
            .to_string();
        let t_auto_resume = self
            .translations
            .get_settings("emulation_auto_resume_tab")
            .to_string();
        let t_mute = self
            .translations
            .get_settings("emulation_mute_audio_effects")
            .to_string();
        let t_resume_autosave = self
            .translations
            .get_settings("emulation_resume_autosave")
            .to_string();
        let t_resume_autosave_off = self
            .translations
            .get_settings("emulation_resume_autosave_off")
            .to_string();
        let t_speed = self
            .translations
            .get_settings("emulation_speed")
            .to_string();
        let t_ff_speed = self
            .translations
            .get_settings("emulation_fast_forward_speed")
            .to_string();
        let t_rewind_frames = self
            .translations
            .get_settings("save_states_rewind_frames")
            .to_string();
        let t_rewind_granularity = self
            .translations
            .get_settings("save_states_rewind_granularity")
            .to_string();
        let t_save_limit = self
            .translations
            .get_settings("save_states_limit")
            .to_string();
        let meta_auto_pause = OptionMeta {
            label: t_auto_pause.clone(),
            description: self
                .translations
                .get_info("emulation_auto_pause_desc")
                .to_string(),
            default: "Unchecked".to_string(),
        };
        let meta_auto_resume = OptionMeta {
            label: t_auto_resume.clone(),
            description: self
                .translations
                .get_info("emulation_auto_resume_tab_desc")
                .to_string(),
            default: "Unchecked".to_string(),
        };
        let meta_mute = OptionMeta {
            label: t_mute.clone(),
            description: self
                .translations
                .get_info("emulation_mute_audio_effects_desc")
                .to_string(),
            default: "Unchecked".to_string(),
        };
        let meta_resume_autosave = OptionMeta {
            label: t_resume_autosave.clone(),
            description: self
                .translations
                .get_info("emulation_resume_autosave_desc")
                .to_string(),
            default: "Off".to_string(),
        };
        let meta_speed = OptionMeta {
            label: t_speed.clone(),
            description: self
                .translations
                .get_info("emulation_speed_desc")
                .to_string(),
            default: "1.00x".to_string(),
        };
        let meta_ff = OptionMeta {
            label: t_ff_speed.clone(),
            description: self
                .translations
                .get_info("emulation_fast_forward_speed_desc")
                .to_string(),
            default: "2.0x".to_string(),
        };
        let meta_frames = OptionMeta {
            label: t_rewind_frames.clone(),
            description: self
                .translations
                .get_info("save_states_rewind_frames_desc")
                .to_string(),
            default: "300".to_string(),
        };
        let meta_gran = OptionMeta {
            label: t_rewind_granularity.clone(),
            description: self
                .translations
                .get_info("save_states_rewind_granularity_desc")
                .to_string(),
            default: "1".to_string(),
        };
        let meta_limit = OptionMeta {
            label: t_save_limit.clone(),
            description: self
                .translations
                .get_info("save_states_limit_desc")
                .to_string(),
            default: "25".to_string(),
        };

        let active_id = self.active.load(Ordering::Relaxed);

        settings_heading(ui, t_heading.as_str(), search);
        ui.group(|ui| {
            settings_checkbox_row(
                ui,
                &meta_auto_pause,
                search,
                new_hover,
                true,
                &mut self.config.emulation.pause_on_focus_loss,
            );
            settings_checkbox_row(
                ui,
                &meta_auto_resume,
                search,
                new_hover,
                true,
                &mut self.config.emulation.auto_resume_on_tab_switch,
            );
            let muted_before = self.config.emulation.audio_effects_muted;
            settings_checkbox_row(
                ui,
                &meta_mute,
                search,
                new_hover,
                true,
                &mut self.config.emulation.audio_effects_muted,
            );
            if self.config.emulation.audio_effects_muted != muted_before {
                self.action_set_audio_effects_muted(
                    active_id,
                    self.config.emulation.audio_effects_muted,
                );
            }

            settings_row_meta(ui, &meta_resume_autosave, search, new_hover, |ui| {
                let is_off = self.config.emulation.resume_autosave_secs == 0;
                let current = if is_off {
                    t_resume_autosave_off.clone()
                } else {
                    format!("{}s", self.config.emulation.resume_autosave_secs)
                };
                let items: Vec<ComboItem> = RESUME_AUTOSAVE_PRESETS
                    .iter()
                    .map(|secs| {
                        let label = if *secs == 0 {
                            t_resume_autosave_off.clone()
                        } else {
                            format!("{secs}s")
                        };
                        ComboItem::item(label.clone(), label)
                    })
                    .collect();
                if let Some(v) = select_combo(
                    ui,
                    "emulation_resume_autosave",
                    &current,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    false,
                ) {
                    let secs = if v == t_resume_autosave_off {
                        0
                    } else {
                        v.trim_end_matches('s').parse::<u32>().unwrap_or(60)
                    };
                    self.config.emulation.resume_autosave_secs = secs;
                }
            });

            settings_row_meta(ui, &meta_speed, search, new_hover, |ui| {
                let before = self.config.emulation.speed;
                let current = fmt_speed(before);
                let items: Vec<ComboItem> = SPEED_PRESETS
                    .iter()
                    .map(|v| ComboItem::item(fmt_speed(*v), fmt_speed(*v)))
                    .collect();
                if let Some(v) = select_combo(
                    ui,
                    "emulation_speed",
                    &current,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    false,
                ) {
                    if let Some(f) = parse_multiplier(&v) {
                        self.config.emulation.speed = f;
                    }
                }
                if (self.config.emulation.speed - before).abs() > 0.001 {
                    self.action_set_speed(active_id, self.config.emulation.speed);
                }
            });

            settings_row_meta(ui, &meta_ff, search, new_hover, |ui| {
                let before = self.config.emulation.fast_forward_ratio;
                let current = fmt_ff(before);
                let items: Vec<ComboItem> = FF_RATIO_PRESETS
                    .iter()
                    .map(|v| ComboItem::item(fmt_ff(*v), fmt_ff(*v)))
                    .collect();
                if let Some(v) = select_combo(
                    ui,
                    "emulation_ff_ratio",
                    &current,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    false,
                ) {
                    if let Some(f) = parse_multiplier(&v) {
                        self.config.emulation.fast_forward_ratio = f;
                    }
                }
                if (self.config.emulation.fast_forward_ratio - before).abs() > 0.001 {
                    self.action_set_fast_forward_ratio(
                        active_id,
                        self.config.emulation.fast_forward_ratio,
                    );
                }
            });

            settings_row_meta(ui, &meta_frames, search, new_hover, |ui| {
                let mut value = self.config.save_states.rewind_frames;
                editable_combo(
                    ui,
                    "emulation_rewind_frames",
                    &mut value,
                    REWIND_FRAMES_PRESETS,
                    "",
                    EDITABLE_COMBO_WIDTH,
                    EDITABLE_COMBO_WIDTH,
                    |v: &u32| v.to_string(),
                    |s: &str| s.trim().parse::<u32>().ok(),
                    |v: u32| v.clamp(30, 900),
                    false,
                );
                if value != self.config.save_states.rewind_frames {
                    self.config.save_states.rewind_frames = value;
                    self.action_set_rewind_frames(active_id, value);
                }
            });

            settings_row_meta(ui, &meta_gran, search, new_hover, |ui| {
                let mut value = self.config.save_states.rewind_granularity;
                editable_combo(
                    ui,
                    "emulation_rewind_granularity",
                    &mut value,
                    REWIND_GRANULARITY_PRESETS,
                    "",
                    EDITABLE_COMBO_WIDTH,
                    EDITABLE_COMBO_WIDTH,
                    |v: &u32| v.to_string(),
                    |s: &str| s.trim().parse::<u32>().ok(),
                    |v: u32| v.clamp(1, 16),
                    false,
                );
                if value != self.config.save_states.rewind_granularity {
                    self.config.save_states.rewind_granularity = value;
                    self.action_set_rewind_granularity(active_id, value);
                }
            });

            settings_row_meta(ui, &meta_limit, search, new_hover, |ui| {
                let mut value = self.config.save_states.limit;
                editable_combo(
                    ui,
                    "emulation_save_limit",
                    &mut value,
                    SAVE_LIMIT_PRESETS,
                    "",
                    EDITABLE_COMBO_WIDTH,
                    EDITABLE_COMBO_WIDTH,
                    |v: &u32| v.to_string(),
                    |s: &str| s.trim().parse::<u32>().ok(),
                    |v: u32| v.min(100),
                    false,
                );
                if value != self.config.save_states.limit {
                    self.config.save_states.limit = value;
                    self.action_set_save_limit(active_id, value);
                }
            });
        });
    }
}
