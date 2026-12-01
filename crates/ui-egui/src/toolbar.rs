//! Squared-button toolbar rendering (icon-only or icon+text labels).

use crate::icons;
use crate::widgets::button::{activate_focused_on_keyboard, focus_on_pointer_down, lock_arrows};
use crate::widgets::{separator, Button};
use crate::AppUi;
use egui_lucide::Lucide;
use retro_frontend::types::AppState;
use std::sync::atomic::Ordering;

const ICON_PX: f32 = 18.0;
const UNLABELED_BTN_SIZE: [f32; 2] = [26.0, 26.0];

const LABELED_BTN_W: f32 = 70.0;
const LABELED_BTN_H: f32 = 48.0;

const UNLABELED_SPACING: f32 = 2.0;
const LABELED_SPACING: f32 = 4.0;
const LABEL_FONT_SIZE: f32 = 11.0;

enum ToolbarAction {
    OpenRom,
    CloseGame,
    Reset,
    TogglePause { paused: bool },
    ToggleFullscreen,
    OpenSettings,
}

impl AppUi {
    pub(crate) fn render_toolbar(&mut self, ui: &mut egui::Ui) {
        let mut action: Option<ToolbarAction> = None;

        let open_game_label = self.translations.get_ui("toolbar_open_rom").to_string();
        let close_game_label = self.translations.get_ui("close_game").to_string();
        let reset_label = self.translations.get_ui("toolbar_reset").to_string();
        let pause_label = self.translations.get_ui("toolbar_pause").to_string();
        let resume_label = self.translations.get_ui("toolbar_resume").to_string();
        let fullscreen_label = self.translations.get_ui("toolbar_fullscreen").to_string();
        let settings_label = self.translations.get_ui("toolbar_settings").to_string();
        let save_label = self.translations.get_ui("emulation_save_state").to_string();
        let load_label = self.translations.get_ui("emulation_load_state").to_string();
        let cheats_label = self.translations.get_ui("cheats").to_string();
        let mut cheats_clicked = false;

        let active_id = self.active.load(Ordering::Relaxed);
        let active_view = self.active_session();
        let is_running = active_view
            .as_ref()
            .map(|s| matches!(*s.app_state.lock().unwrap(), AppState::RunningGame))
            .unwrap_or(false);
        let is_paused = active_view
            .as_ref()
            .map(|s| s.shared_state.paused.load(Ordering::Relaxed))
            .unwrap_or(false);
        let can_open_rom = !self.is_rom_modal_active();
        let labeled = self.config.ui.toolbar_labels;

        let mut frame = egui::Frame::side_top_panel(ui.style());
        frame.inner_margin.left = 6;
        frame.inner_margin.right = 6;
        let panel = egui::Panel::top("toolbar").frame(frame).show(ui, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = if labeled {
                    LABELED_SPACING
                } else {
                    UNLABELED_SPACING
                };

                let btn_w = LABELED_BTN_W;

                let (game_glyph, game_label, game_enabled) = if is_running {
                    (Lucide::X, close_game_label.as_str(), can_open_rom)
                } else {
                    (Lucide::FolderOpen, open_game_label.as_str(), can_open_rom)
                };
                if toolbar_button(ui, game_glyph, game_label, game_enabled, labeled, btn_w)
                    .clicked()
                {
                    action = Some(if is_running {
                        ToolbarAction::CloseGame
                    } else {
                        ToolbarAction::OpenRom
                    });
                }

                separator(ui);

                if toolbar_button(
                    ui,
                    Lucide::RefreshCw,
                    reset_label.as_str(),
                    is_running,
                    labeled,
                    btn_w,
                )
                .clicked()
                {
                    action = Some(ToolbarAction::Reset);
                }

                let pause_glyph = if is_paused {
                    Lucide::Play
                } else {
                    Lucide::Pause
                };
                let pause_label_text = if is_paused {
                    resume_label.as_str()
                } else {
                    pause_label.as_str()
                };
                if toolbar_button(
                    ui,
                    pause_glyph,
                    pause_label_text,
                    is_running,
                    labeled,
                    btn_w,
                )
                .clicked()
                {
                    action = Some(ToolbarAction::TogglePause { paused: !is_paused });
                }

                if toolbar_button(
                    ui,
                    Lucide::Save,
                    save_label.as_str(),
                    is_running,
                    labeled,
                    btn_w,
                )
                .clicked()
                    && active_id != 0
                {
                    self.api.save_state(active_id);
                }

                if toolbar_button(
                    ui,
                    Lucide::Upload,
                    load_label.as_str(),
                    is_running,
                    labeled,
                    btn_w,
                )
                .clicked()
                    && active_id != 0
                {
                    self.api.load_state(active_id);
                }

                if toolbar_button(
                    ui,
                    Lucide::Bug,
                    cheats_label.as_str(),
                    is_running,
                    labeled,
                    btn_w,
                )
                .clicked()
                {
                    cheats_clicked = true;
                }

                separator(ui);

                if toolbar_button(
                    ui,
                    Lucide::Maximize,
                    fullscreen_label.as_str(),
                    true,
                    labeled,
                    btn_w,
                )
                .clicked()
                {
                    action = Some(ToolbarAction::ToggleFullscreen);
                }

                separator(ui);

                if toolbar_button(
                    ui,
                    Lucide::Settings,
                    settings_label.as_str(),
                    true,
                    labeled,
                    btn_w,
                )
                .clicked()
                {
                    action = Some(ToolbarAction::OpenSettings);
                }
            });
            ui.add_space(-2.0);
        });

        self.render_context_menu(panel.response);

        if cheats_clicked {
            self.open_cheats();
        }
        if let Some(act) = action {
            match act {
                ToolbarAction::OpenRom => {
                    if active_id != 0 {
                        let ctx = ui.ctx().clone();
                        self.action_open_rom(&ctx, active_id);
                    }
                }
                ToolbarAction::CloseGame => {
                    if active_id != 0 {
                        self.action_close_rom(active_id);
                    }
                }
                ToolbarAction::Reset => {
                    if let Some(s) = &active_view {
                        self.action_reset(s);
                    }
                }
                ToolbarAction::TogglePause { paused } => {
                    if active_id != 0 {
                        self.action_set_paused(active_id, paused);
                    }
                }
                ToolbarAction::ToggleFullscreen => {
                    self.action_toggle_fullscreen(ui.ctx());
                }
                ToolbarAction::OpenSettings => {
                    self.action_open_settings();
                }
            }
        }
    }
}

fn toolbar_button(
    ui: &mut egui::Ui,
    icon: Lucide,
    label: &str,
    enabled: bool,
    labeled: bool,
    btn_w: f32,
) -> egui::Response {
    if labeled {
        labeled_toolbar_button(ui, icon, label, enabled, btn_w)
    } else {
        ui.add_enabled_ui(enabled, |ui| {
            ui.add_sized(
                UNLABELED_BTN_SIZE,
                Button::image(icons::button_icon(icon, ICON_PX)),
            )
        })
        .inner
        .on_hover_text(label)
    }
}

fn labeled_toolbar_button(
    ui: &mut egui::Ui,
    icon: Lucide,
    label: &str,
    enabled: bool,
    btn_w: f32,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(btn_w, LABELED_BTN_H), sense);

    if enabled {
        // Win32-style focus: focus follows pointer-down, not successful
        // click release. Releasing outside still leaves focus here.
        focus_on_pointer_down(ui, &response);

        lock_arrows(ui, response.id);

        // Custom-painted widget: provide Enter/Space activation and make
        // it visible through `response.clicked()`.
        activate_focused_on_keyboard(ui, &response);
    }

    let widgets = ui.style().visuals.widgets.clone();
    let visuals = if !enabled {
        widgets.noninteractive
    } else if response.is_pointer_button_down_on() {
        widgets.active
    } else if response.hovered() {
        widgets.hovered
    } else {
        widgets.inactive
    };

    ui.painter().rect(
        rect,
        egui::CornerRadius::same(2),
        visuals.weak_bg_fill,
        visuals.bg_stroke,
        egui::StrokeKind::Inside,
    );

    if enabled && response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            egui::CornerRadius::same(3),
            egui::Stroke::new(1.0, ui.visuals().selection.bg_fill),
            egui::StrokeKind::Inside,
        );
    }

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + 4.0 + ICON_PX / 2.0),
        egui::vec2(ICON_PX, ICON_PX),
    );

    icon.size(ICON_PX)
        .color(visuals.fg_stroke.color)
        .stroke_width(icons::STROKE)
        .image()
        .paint_at(ui, icon_rect);

    let text_top = rect.top() + 4.0 + ICON_PX + 2.0;
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, text_top),
        egui::pos2(rect.right() - 2.0, rect.bottom() - 4.0),
    );
    let mut job = egui::text::LayoutJob::default();
    job.append(
        label,
        0.0,
        egui::text::TextFormat {
            font_id: egui::FontId::proportional(LABEL_FONT_SIZE),
            color: visuals.fg_stroke.color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: text_rect.width(),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        text_rect.center() - galley.size() * 0.5,
        galley,
        visuals.fg_stroke.color,
    );

    response
}
