//! Audio tab.

use crate::settings::common::{
    settings_checkbox_row, settings_heading, settings_row_meta, COMBO_WIDTH,
};
use crate::settings::info::OptionMeta;
use crate::widgets::{select_combo, ComboItem};
use crate::AppUi;
use egui::Ui;
use std::sync::atomic::Ordering;

impl AppUi {
    pub(crate) fn render_settings_tab_audio(
        &mut self,
        ui: &mut Ui,
        search: &str,
        new_hover: &mut Option<OptionMeta>,
    ) {
        let active_id = self.active.load(Ordering::Relaxed);

        let t_heading = self.translations.get_ui("audio").to_string();
        let t_latency = self.translations.get_settings("audio_latency").to_string();
        let t_low = self
            .translations
            .get_settings("audio_latency_low")
            .to_string();
        let t_medium = self
            .translations
            .get_settings("audio_latency_medium")
            .to_string();
        let t_high = self
            .translations
            .get_settings("audio_latency_high")
            .to_string();
        let t_pitch = self
            .translations
            .get_settings("audio_ff_pitch_preserved")
            .to_string();
        let t_hq = self
            .translations
            .get_settings("audio_hq_resampler")
            .to_string();

        let meta_latency = OptionMeta {
            label: t_latency.clone(),
            description: self.translations.get_info("audio_latency_desc").to_string(),
            default: t_medium.clone(),
        };
        let meta_pitch = OptionMeta {
            label: t_pitch.clone(),
            description: self
                .translations
                .get_info("audio_ff_pitch_preserved_desc")
                .to_string(),
            default: "Unchecked".to_string(),
        };
        let meta_hq = OptionMeta {
            label: t_hq.clone(),
            description: self
                .translations
                .get_info("audio_hq_resampler_desc")
                .to_string(),
            default: "Unchecked".to_string(),
        };

        settings_heading(ui, t_heading.as_str(), search);
        ui.group(|ui| {
            settings_row_meta(ui, &meta_latency, search, new_hover, |ui| {
                let items = vec![
                    ComboItem::item("low", t_low.as_str()),
                    ComboItem::item("medium", t_medium.as_str()),
                    ComboItem::item("high", t_high.as_str()),
                ];
                if let Some(v) = select_combo(
                    ui,
                    "latency",
                    &self.config.global.audio_latency,
                    &items,
                    COMBO_WIDTH,
                    COMBO_WIDTH,
                    false,
                ) {
                    self.action_set_audio_latency(&v);
                }
            });

            let mut pitch = self.config.audio.ff_pitch_preserved;
            settings_checkbox_row(ui, &meta_pitch, search, new_hover, true, &mut pitch);
            if pitch != self.config.audio.ff_pitch_preserved {
                self.action_set_ff_pitch_preserved(active_id, pitch);
            }

            let mut hq = self.config.audio.hq_resampler;
            settings_checkbox_row(ui, &meta_hq, search, new_hover, true, &mut hq);
            if hq != self.config.audio.hq_resampler {
                self.action_set_hq_resampler(active_id, hq);
            }
        });
    }
}
