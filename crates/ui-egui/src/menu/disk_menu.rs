//! Shared disk-swap menu for the Emulation menu.

use crate::widgets::Button;
use crate::AppUi;
use retro_frontend::session::{DiskListState, SessionView};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub(crate) enum DiskMenuAction {
    Select(u32),
}

impl AppUi {
    pub(crate) fn ensure_disk_list(&mut self, session: &Arc<SessionView>) {
        let now = Instant::now();
        if self
            .disk_menu_request_at
            .is_some_and(|at| now.duration_since(at) < Duration::from_millis(500))
        {
            return;
        }
        self.disk_menu_request_at = Some(now);
        let console = session.last_load_console.lock().unwrap().clone();
        let dirs = console
            .as_deref()
            .and_then(|key| self.config.library.folders_for(key))
            .map(|folders| folders.to_vec())
            .unwrap_or_default();
        let is_disc = |p: &std::path::Path| {
            p.extension()
                .and_then(|x| x.to_str())
                .map(|x| {
                    matches!(
                        x.to_ascii_lowercase().as_str(),
                        "cue" | "chd" | "iso" | "cso"
                    )
                })
                .unwrap_or(false)
        };
        let mut files: Vec<PathBuf> = console
            .as_deref()
            .and_then(|key| self.library_cache.per_console.get(key))
            .map(|entries| {
                entries
                    .iter()
                    .map(|e| e.path.clone())
                    .filter(|p| is_disc(p))
                    .collect()
            })
            .unwrap_or_default();
        if files.is_empty() {
            files = self
                .library_cache
                .per_console
                .values()
                .flat_map(|entries| entries.iter().map(|e| e.path.clone()))
                .filter(|p| is_disc(p))
                .collect();
        }
        self.api.list_disks(session.id, dirs, files);
    }

    pub(crate) fn render_disk_picker(&mut self, ctx: &egui::Context, session: &Arc<SessionView>) {
        if !self.disk_menu_open {
            return;
        }
        let title = self
            .translations
            .get_ui("emulation_change_disk")
            .to_string();
        let browse_label = self.translations.get_ui("disk_browse").to_string();
        let mut open = self.disk_menu_open;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                if ui.button(browse_label.as_str()).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Disc images", &["cue", "chd", "iso", "cso"])
                        .pick_file()
                    {
                        self.api.change_disk_path(session.id, path);
                        self.disk_menu_request_at = None;
                    }
                }
                ui.separator();
                if let Some(DiskMenuAction::Select(index)) = self.render_disk_menu(ui, session) {
                    self.api.change_disk(session.id, index);
                    self.disk_menu_open = false;
                }
            });
        self.disk_menu_open = open;
    }

    pub(crate) fn render_disk_menu(
        &mut self,
        ui: &mut egui::Ui,
        session: &Arc<SessionView>,
    ) -> Option<DiskMenuAction> {
        self.ensure_disk_list(session);
        ui.ctx().request_repaint_after(Duration::from_millis(100));

        let loading = self.translations.get_ui("disk_loading").to_string();
        let no_control = self.translations.get_ui("disk_no_control").to_string();
        let no_alternatives = self.translations.get_ui("disk_no_alternatives").to_string();
        let (images, current, error) = {
            let list = session.disk_list.lock().unwrap();
            match &*list {
                DiskListState::Loading => (Vec::new(), 0, Some(loading)),
                DiskListState::Error(e) => (Vec::new(), 0, Some(e.clone())),
                DiskListState::Ready { images, current } => (images.clone(), *current, None),
            }
        };

        let mut action = None;
        if let Some(error) = error {
            ui.add_enabled(false, Button::new(error));
            return None;
        }
        if images.is_empty() {
            ui.add_enabled(false, Button::new(no_control));
            return None;
        }
        if images.len() == 1 {
            let image = &images[0];
            ui.add_enabled(false, Button::new(format!("* {}", image.label)));
            ui.add_enabled(false, Button::new(no_alternatives));
            return None;
        }

        for (index, image) in images.iter().enumerate() {
            let marker = if index as u32 == current { "* " } else { "  " };
            let label = format!("{marker}{}", image.label);
            if ui.button(label).clicked() {
                action = Some(DiskMenuAction::Select(index as u32));
                ui.close();
            }
        }
        action
    }
}
