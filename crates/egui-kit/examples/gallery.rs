//! Standalone gallery for the egui design system.
//!
//! Run with:
//!
//! ```sh
//! cargo run -p retro-egui-kit --example gallery
//! ```
//!
//! This example deliberately depends on no other project crate. Use it
//! to iterate on widget look and keyboard behaviour without the emulator
//! backend.

use retro_egui_kit::theme::{self, Theme};
use retro_egui_kit::widgets::selectable_table::{
    ColumnKind, ColumnSpec, SelectableTable, TableAction, DEFAULT_CELL_PAD_LEFT,
    DEFAULT_HEADER_HEIGHT, DEFAULT_ROW_HEIGHT,
};
use retro_egui_kit::widgets::{
    button, checkbox, editable_combo, label, labeled_row, radio_value, render_chip, select_combo,
    selectable_label, separator, small_button, spinner, text_edit_enter_committed, CheckboxRow,
    ComboBox, ComboItem, DragValue, LabeledRow, Slider, TextEdit,
};

const COMBO_WIDTH: f32 = 240.0;

struct Row {
    name: String,
    kind: String,
    value: String,
}

struct Gallery {
    theme_index: usize,
    font: String,
    edit_text: String,
    numeric: u32,
    slider: f32,
    checked: bool,
    row_checked: bool,
    radio: u8,
    selected: Option<usize>,
    rows: Vec<Row>,
    sort: Option<(usize, bool)>,
    events: Vec<String>,
}

impl Default for Gallery {
    fn default() -> Self {
        let rows = (0..50)
            .map(|i| Row {
                name: format!("Entry {:02}", i),
                kind: if i % 2 == 0 {
                    "Alpha".to_string()
                } else {
                    "Beta".to_string()
                },
                value: format!("{}", i * 17),
            })
            .collect();
        Self {
            theme_index: 0,
            font: "embedded".to_string(),
            edit_text: "type here".to_string(),
            numeric: 42,
            slider: 0.5,
            checked: true,
            row_checked: false,
            radio: 0,
            selected: None,
            rows,
            sort: None,
            events: Vec::new(),
        }
    }
}

fn all_themes() -> Vec<(Theme, &'static str)> {
    let mut out = Vec::new();
    for group in [Theme::SYSTEM, Theme::DARK, Theme::LIGHT] {
        for t in group {
            out.push((*t, t.label()));
        }
    }
    out
}

impl Gallery {
    fn note(&mut self, text: impl Into<String>) {
        self.events.push(text.into());
        if self.events.len() > 200 {
            self.events.remove(0);
        }
    }

    fn heading(&self, ui: &mut egui::Ui, text: &str) {
        ui.add_space(8.0);
        label(ui, egui::RichText::new(text).font(theme::bold(15.0)));
        ui.add_space(2.0);
    }

    fn theme_combo(&mut self, ui: &mut egui::Ui) {
        let themes = all_themes();
        let current = themes
            .get(self.theme_index)
            .map(|(_, label)| *label)
            .unwrap_or("Fusion");
        let items: Vec<ComboItem> = themes
            .iter()
            .map(|(theme, label)| ComboItem::item(theme.config_value(), *label))
            .collect();
        if let Some(v) = select_combo(
            ui,
            "gallery-theme",
            current,
            &items,
            COMBO_WIDTH,
            COMBO_WIDTH,
            true,
        ) {
            if let Some(i) = themes.iter().position(|(t, _)| t.config_value() == v) {
                self.theme_index = i;
            }
        }
    }

    fn font_combo(&mut self, ui: &mut egui::Ui) {
        let items = vec![
            ComboItem::item("embedded", "Embedded (Inter)"),
            ComboItem::item("system", "System"),
            ComboItem::item("default", "egui default"),
        ];
        if let Some(v) = select_combo(ui, "gallery-font", &self.font, &items, 200.0, 200.0, true) {
            self.font = v;
            retro_egui_kit::setup_fonts(ui.ctx(), &self.font);
        }
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let system_dark = matches!(ctx.input(|i| i.raw.system_theme), Some(egui::Theme::Dark));
        let themes = all_themes();
        let theme = themes
            .get(self.theme_index)
            .map(|(t, _)| *t)
            .unwrap_or(Theme::Fusion);
        let palette = theme::apply(&ctx, theme, system_dark);
        retro_egui_kit::icons::set_icon_color(palette.readable_text(palette.panel));

        egui::CentralPanel::default()
            .frame(theme::panel_frame_no_right(&ctx))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        label(
                            ui,
                            egui::RichText::new("egui kit gallery").font(theme::bold(20.0)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            self.theme_combo(ui);
                            self.font_combo(ui);
                        });
                    });
                    ui.add_space(4.0);

                    self.heading(ui, "Buttons");
                    ui.horizontal(|ui| {
                        if button(ui, "Normal").clicked() {
                            self.note("button: normal");
                        }
                        if small_button(ui, "Small").clicked() {
                            self.note("button: small");
                        }
                        if ui
                            .add_enabled(false, retro_egui_kit::widgets::Button::new("Disabled"))
                            .clicked()
                        {
                            self.note("button: disabled (unexpected)");
                        }
                    });

                    self.heading(ui, "Checkbox, radio, text");
                    ui.horizontal(|ui| {
                        if checkbox(ui, &mut self.checked, "Checkbox").changed() {
                            self.note(format!("checkbox: {}", self.checked));
                        }
                        if checkbox(ui, &mut self.checked, "").changed() {
                            self.note("checkbox: leaf");
                        }
                    });
                    ui.horizontal(|ui| {
                        radio_value(ui, &mut self.radio, 0, "Radio A");
                        radio_value(ui, &mut self.radio, 1, "Radio B");
                        radio_value(ui, &mut self.radio, 2, "Radio C");
                    });

                    let row_label = "Row checkbox (whole row clickable)";
                    if CheckboxRow::new(row_label, &mut self.row_checked)
                        .show(ui)
                        .changed()
                    {
                        self.note(format!("checkbox row: {}", self.row_checked));
                    }

                    let resp = ui.add(
                        TextEdit::singleline(&mut self.edit_text)
                            .desired_width(260.0)
                            .hint_text("type and press Enter"),
                    );
                    if text_edit_enter_committed(ui, &resp) {
                        self.note(format!("text edit committed: {:?}", self.edit_text));
                    }

                    self.heading(ui, "Numeric and combo");
                    ui.horizontal(|ui| {
                        ui.add(DragValue::new(&mut self.numeric).speed(0.5));
                        ui.add(Slider::new(&mut self.slider, 0.0..=1.0).text("slider"));
                        spinner(ui);
                    });

                    labeled_row(ui, "Select combo", |ui| {
                        let items = vec![
                            ComboItem::item("a", "Alpha"),
                            ComboItem::item("b", "Beta"),
                            ComboItem::Separator,
                            ComboItem::item("c", "Gamma"),
                        ];
                        if let Some(v) = select_combo(
                            ui,
                            "gallery-select",
                            "a",
                            &items,
                            COMBO_WIDTH,
                            COMBO_WIDTH,
                            true,
                        ) {
                            self.note(format!("select combo: {v}"));
                        }
                    });

                    labeled_row(ui, "Editable numeric", |ui| {
                        editable_combo(
                            ui,
                            "gallery-numeric",
                            &mut self.numeric,
                            &[10, 20, 30, 60, 120],
                            "",
                            100.0,
                            100.0,
                            |v: &u32| v.to_string(),
                            |s: &str| s.trim().parse::<u32>().ok(),
                            |v: u32| v.min(300),
                            false,
                        );
                    });

                    ui.horizontal(|ui| {
                        let items =
                            vec![ComboItem::item("one", "One"), ComboItem::item("two", "Two")];
                        ComboBox::new("gallery-combo", "Combo:")
                            .items(&items)
                            .current("one")
                            .width(COMBO_WIDTH)
                            .show(ui);
                    });

                    self.heading(ui, "Chips and rows");
                    ui.horizontal(|ui| {
                        if render_chip(ui, "chip-a").clicked() {
                            self.note("chip: chip-a");
                        }
                        if render_chip(ui, "chip-b").clicked() {
                            self.note("chip: chip-b");
                        }
                    });
                    let _ = LabeledRow::new("Labeled row").show(ui, |ui| {
                        label(ui, "right aligned content");
                    });
                    separator(ui);

                    self.heading(ui, "Selectable table");
                    let columns = vec![
                        ColumnSpec {
                            label: "Name".to_string(),
                            kind: ColumnKind::Flexible { min_width: 160.0 },
                        },
                        ColumnSpec {
                            label: "Kind".to_string(),
                            kind: ColumnKind::Fixed(100.0),
                        },
                        ColumnSpec {
                            label: "Value".to_string(),
                            kind: ColumnKind::Fixed(100.0),
                        },
                    ];
                    let action = SelectableTable {
                        columns: &columns,
                        rows: &self.rows,
                        selected_index: self.selected,
                        sort: self.sort,
                        palette,
                        row_height: DEFAULT_ROW_HEIGHT,
                        header_height: DEFAULT_HEADER_HEIGHT,
                        cell_pad_left: DEFAULT_CELL_PAD_LEFT,
                        keyboard_blocked: false,
                        keyboard_skip_home_end: false,
                        activate_on_space: false,
                        tab_focus_target: None,
                        tab_next_target: None,
                        column_menu: None,
                        render_row: |row, item, _selected| {
                            row.col(|ui| {
                                label(ui, &item.name);
                            });
                            row.col(|ui| {
                                label(ui, &item.kind);
                            });
                            row.col(|ui| {
                                label(ui, &item.value);
                            });
                        },
                    }
                    .show(ui);
                    match action {
                        TableAction::Select(i) => {
                            self.selected = Some(i);
                            self.note(format!("table select: {i}"));
                        }
                        TableAction::Activate(i) => {
                            self.note(format!("table activate: {i}"));
                        }
                        TableAction::Sort { column, ascending } => {
                            self.sort = Some((column, ascending));
                            self.note(format!("table sort: {column} {ascending}"));
                        }
                        TableAction::None => {}
                    }

                    self.heading(ui, "Search / highlight");
                    labeled_row(ui, "Searchable row", |ui| {
                        label(ui, "matches are highlighted");
                    });
                    ui.horizontal(|ui| {
                        selectable_label(ui, false, "Selectable label");
                        selectable_label(ui, true, "Selected label");
                    });

                    ui.add_space(8.0);
                    self.heading(ui, "Event log");
                    egui::Frame::default()
                        .fill(palette.panel)
                        .stroke(egui::Stroke::new(1.0, palette.separator))
                        .show(ui, |ui| {
                            for line in self.events.iter().rev().take(8) {
                                label(ui, line);
                            }
                        });
                });
            });
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let system_dark = false;
        Theme::Fusion
            .palette(system_dark)
            .bg
            .to_normalized_gamma_f32()
    }
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let native_options = eframe::NativeOptions::default();
    eframe::run_native(
        "egui-kit gallery",
        native_options,
        Box::new(|cc| {
            retro_egui_kit::install_image_loaders(&cc.egui_ctx);
            retro_egui_kit::setup_fonts(&cc.egui_ctx, "embedded");
            Ok(Box::new(Gallery::default()))
        }),
    )
}
