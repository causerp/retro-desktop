//! Native "Open ROM" file picker (runs on a worker thread) plus the
//! ambiguity modal that disambiguates shared extensions (`.bin`,
//! `.cue`, `.chd`, `.iso`) by asking the user which console they
//! meant.

use crate::app::cheats as cheat_app;
use crate::widgets::{label, right_aligned_button_row, select_combo, ComboItem, Label};
use crate::AppUi;
use app_config::{Archive, Console, ConsoleDb, CoreInfo, Translations};

use retro_frontend::MultiExtract;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

fn is_archive_ext(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("7z")
}

fn ext_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
}

fn with_archive_exts(exts: &[&'static str]) -> Vec<String> {
    let mut out: Vec<String> = exts.iter().map(|e| e.to_ascii_lowercase()).collect();
    for extra in ["zip", "7z"] {
        if !out.iter().any(|e| e.eq_ignore_ascii_case(extra)) {
            out.push(extra.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn format_filter_label(name: &str, exts: &[String]) -> String {
    if exts.is_empty() || exts.iter().any(|e| e == "*") {
        return name.to_string();
    }
    let list = exts
        .iter()
        .map(|e| format!("*.{}", e))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{} ({})", name, list)
}

fn pick_rom_dialog_blocking(
    translations: &Translations,
    enabled_consoles: &[&'static Console],
    start_dir: Option<PathBuf>,
) -> Option<PathBuf> {
    let filter_all_roms = translations.get_ui("rom_picker_filter_roms");
    let filter_all = translations.get_ui("rom_picker_filter_all");

    let mut dialog = rfd::FileDialog::new();

    let mut all_exts: Vec<String> = enabled_consoles
        .iter()
        .flat_map(|c| c.rom_extensions.iter().copied())
        .map(|e| e.to_ascii_lowercase())
        .collect();
    for extra in ["zip", "7z"] {
        if !all_exts.iter().any(|e| e.eq_ignore_ascii_case(extra)) {
            all_exts.push(extra.to_string());
        }
    }
    all_exts.sort();
    all_exts.dedup();
    let all_ext_refs: Vec<&str> = all_exts.iter().map(|s| s.as_str()).collect();
    dialog = dialog.add_filter(filter_all_roms, &all_ext_refs);

    dialog = dialog.add_filter(filter_all, &["*"]);

    let mut sorted_consoles: Vec<&'static Console> = enabled_consoles.to_vec();
    sorted_consoles.sort_by_key(|c| c.display_name.to_lowercase());
    for console in &sorted_consoles {
        let exts = with_archive_exts(console.rom_extensions);
        let exts_refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
        dialog = dialog.add_filter(format_filter_label(console.display_name, &exts), &exts_refs);
    }

    if let Some(dir) = start_dir {
        if dir.exists() {
            dialog = dialog.set_directory(dir);
        }
    }

    let result = dialog.pick_file();
    log::info!("File dialog returned: {:?}", result);

    match result {
        Some(p) if p.as_os_str().is_empty() => {
            log::warn!("File dialog returned an empty path; treating as cancel");
            None
        }
        other => other,
    }
}

pub(crate) struct PendingRomDialog {
    rx: mpsc::Receiver<Option<PathBuf>>,
    session_id: u64,
}

pub(crate) struct PendingAmbiguousRom {
    pub(crate) session_id: u64,
    pub(crate) path: PathBuf,
    pub(crate) candidates: Vec<&'static Console>,
    pub(crate) selected_index: usize,
}

#[derive(Clone, Copy)]
enum AmbiguousAction {
    Open,
    Cancel,
}

pub(crate) fn ambiguous_consoles_for_path(rom_path: &Path) -> Vec<&'static Console> {
    let lossy = rom_path.to_string_lossy();
    let entry: &str = match lossy.split_once('|') {
        Some((_, entry)) => entry,
        None => &lossy,
    };
    let ext = match Path::new(entry).extension().and_then(|e| e.to_str()) {
        Some(e) => e.to_ascii_lowercase(),
        None => return Vec::new(),
    };
    ConsoleDb::iter()
        .filter(|c| {
            c.rom_extensions
                .iter()
                .any(|e| e.eq_ignore_ascii_case(&ext))
        })
        .collect()
}

enum PreparedRom {
    Ready(PathBuf),
    MultiReady {
        archive: PathBuf,
        plan: MultiExtract,
    },
    Refuse(String),
}

impl AppUi {
    fn enabled_core_for_console(&self, console: &Console) -> Option<String> {
        if let Some(pref) = console.preferred_core {
            if self.is_core_enabled(pref)
                && self.available_cores.iter().any(|(stem, _)| stem == pref)
            {
                return Some(pref.to_string());
            }
        }

        let mut alternatives: Vec<&str> = self
            .available_cores
            .iter()
            .filter(|(stem, _)| self.is_core_enabled(stem))
            .filter(|(stem, _)| {
                CoreInfo::lookup(stem)
                    .map(|info| info.systems.contains(&console.key))
                    .unwrap_or(false)
            })
            .map(|(stem, _)| stem.as_str())
            .collect();
        alternatives.sort();
        alternatives.first().map(|s| (*s).to_string())
    }
}

fn preferred_core_forwards(console: &Console, archive_ext: &str) -> bool {
    console
        .preferred_core
        .and_then(CoreInfo::lookup)
        .is_some_and(|info| {
            info.forwards_archives
                .iter()
                .any(|f| f.eq_ignore_ascii_case(archive_ext))
        })
}

fn prepare_rom_for_console(path: &Path, console: &Console) -> PreparedRom {
    let Some(ext) = ext_lower(path) else {
        return PreparedRom::Ready(path.to_path_buf());
    };
    if !is_archive_ext(&ext) {
        return PreparedRom::Ready(path.to_path_buf());
    }

    if preferred_core_forwards(console, &ext) {
        return PreparedRom::Ready(path.to_path_buf());
    }

    let Some(archive) = Archive::open(path) else {
        return PreparedRom::Refuse(format!("not a recognized archive: {}", path.display()));
    };

    let mut matching: Vec<String> = archive
        .list()
        .into_iter()
        .filter(|name| {
            Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| {
                    console
                        .rom_extensions
                        .iter()
                        .any(|ce| ce.eq_ignore_ascii_case(e))
                })
                .unwrap_or(false)
        })
        .collect();
    matching.sort();

    match matching.len() {
        0 => PreparedRom::Refuse(format!(
            "archive contains no files for {}",
            console.display_name
        )),
        1 => {
            let entry = &matching[0];
            let pseudo = format!("{}|{}", path.display(), entry);
            PreparedRom::Ready(PathBuf::from(pseudo))
        }
        n => {
            if !console.multi_file_archives {
                return PreparedRom::Refuse(format!(
                    "archive contains {} files for {}; open it from the Library instead",
                    n, console.display_name
                ));
            }
            let primary = matching
                .iter()
                .find(|name| name.to_ascii_lowercase().ends_with(".cue"))
                .cloned()
                .unwrap_or_else(|| matching[0].clone());
            PreparedRom::MultiReady {
                archive: path.to_path_buf(),
                plan: MultiExtract {
                    primary,
                    members: matching,
                },
            }
        }
    }
}

impl AppUi {
    pub(crate) fn begin_open_rom(&mut self, ctx: &egui::Context, session_id: u64) {
        if self.is_rom_modal_active() {
            return;
        }

        let enabled_consoles: Vec<&'static Console> = ConsoleDb::iter()
            .filter(|c| c.key != "standalone")
            .filter(|c| self.console_has_enabled_core(c.key))
            .collect();

        if enabled_consoles.is_empty() {
            log::warn!("Open ROM: no console has an enabled core; refusing to open picker");
            return;
        }

        let (tx, rx) = mpsc::channel();
        let wake = ctx.clone();
        let translations = self.translations.clone();
        let start_dir = self.config.global.last_rom_dir.as_ref().map(PathBuf::from);

        std::thread::spawn(move || {
            let result = pick_rom_dialog_blocking(&translations, &enabled_consoles, start_dir);
            let _ = tx.send(result);
            wake.request_repaint();
        });
        self.rom_dialog = Some(PendingRomDialog { rx, session_id });
    }

    fn dispatch_load_rom(
        &self,
        session_id: u64,
        raw_path: PathBuf,
        console_key: String,
        primary_entry: Option<&str>,
    ) {
        let Some(console) = ConsoleDb::lookup(&console_key) else {
            log::error!(
                "dispatch_load_rom: console {:?} not in ConsoleDb",
                console_key
            );
            return;
        };

        let session = self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.id == session_id)
            .cloned();
        let Some(session) = session else {
            log::warn!("dispatch_load_rom: session {} no longer exists", session_id);
            return;
        };

        match prepare_rom_for_console(&raw_path, console) {
            PreparedRom::Ready(path) => {
                let core_options = self.resolve_core_options(&session, &path, Some(console.key));
                let cheats = primary_entry
                    .and_then(|entry| {
                        cheat_app::for_library_archive_primary(
                            &self.config_path,
                            &self.library_cache,
                            &raw_path,
                            entry,
                        )
                    })
                    .or_else(|| {
                        cheat_app::for_library_path(&self.config_path, &self.library_cache, &path)
                    })
                    .map(|set| cheat_app::payload(&set))
                    .unwrap_or_default();
                self.mark_game_loading(&session, &path);
                self.api.load_rom(
                    session_id,
                    path,
                    core_options,
                    Some(console_key.clone()),
                    None,
                    cheats,
                );
            }
            PreparedRom::MultiReady { archive, plan } => {
                let core_options = self.resolve_core_options(&session, &archive, Some(console.key));
                let cheats = cheat_app::for_library_archive_primary(
                    &self.config_path,
                    &self.library_cache,
                    &archive,
                    &plan.primary,
                )
                .map(|set| cheat_app::payload(&set))
                .unwrap_or_default();
                self.mark_game_loading(&session, &archive);
                self.api.load_rom(
                    session_id,
                    archive,
                    core_options,
                    Some(console_key.clone()),
                    Some(plan),
                    cheats,
                );
            }
            PreparedRom::Refuse(reason) => {
                log::error!(
                    "Open ROM {} under {:?}: {}",
                    raw_path.display(),
                    console_key,
                    reason
                );
            }
        }
    }

    pub(crate) fn poll_rom_dialog(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.rom_dialog.take() else {
            return;
        };
        match pending.rx.try_recv() {
            Ok(result) => {
                let Some(path) = result else {
                    return;
                };
                if let Some(parent) = path.parent() {
                    if let Some(parent_str) = parent.to_str() {
                        self.config.global.last_rom_dir = Some(parent_str.to_string());
                        self.save_config();
                    }
                }

                let ext = ext_lower(&path);
                let is_archive = ext.as_deref().is_some_and(is_archive_ext);

                let mut candidates: Vec<&'static Console> = if is_archive {
                    ConsoleDb::iter()
                        .filter(|c| c.key != "standalone")
                        .filter(|c| self.console_has_enabled_core(c.key))
                        .collect()
                } else {
                    ambiguous_consoles_for_path(&path)
                        .into_iter()
                        .filter(|c| self.console_has_enabled_core(c.key))
                        .collect()
                };
                candidates.sort_by_key(|c| c.display_name.to_lowercase());

                if candidates.is_empty() {
                    log::error!(
                        "Open ROM {}: no enabled core supports its console; refusing to load",
                        path.display()
                    );
                    return;
                }

                if candidates.len() > 1 {
                    log::info!(
                        "ROM {} matched {} consoles with enabled cores; prompting user",
                        path.display(),
                        candidates.len()
                    );
                    self.pending_ambiguous_rom = Some(PendingAmbiguousRom {
                        session_id: pending.session_id,
                        path,
                        candidates,
                        selected_index: 0,
                    });
                    return;
                }

                let console_key = candidates[0].key.to_string();
                self.dispatch_load_rom(pending.session_id, path, console_key, None);
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                self.rom_dialog = Some(pending);
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                log::warn!("ROM picker thread exited without a result");
            }
        }
    }

    #[allow(deprecated)]
    pub(crate) fn render_ambiguous_rom_modal(&mut self, ctx: &egui::Context) {
        let Some(mut pending) = self.pending_ambiguous_rom.take() else {
            return;
        };

        if pending.candidates.is_empty() {
            return;
        }

        let t_title = self.translations.get_ui("ambiguous_rom_title").to_string();
        let t_desc = self
            .translations
            .get_ui("ambiguous_rom_description")
            .to_string();
        let t_open = self.translations.get_ui("ambiguous_rom_open").to_string();
        let t_cancel = self.translations.get_ui("cancel").to_string();

        let labels: Vec<String> = pending
            .candidates
            .iter()
            .map(|c| match self.enabled_core_for_console(c) {
                Some(stem) => {
                    let core_display = CoreInfo::lookup(&stem)
                        .map(|i| i.display_name.to_string())
                        .unwrap_or(stem);
                    format!("{} ({})", c.display_name, core_display)
                }
                None => format!("{} (no enabled core)", c.display_name),
            })
            .collect();

        let file_name = pending
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("?")
            .to_string();

        let mut selected = pending.selected_index.min(labels.len() - 1);

        const MODAL_MAX_W: f32 = 460.0;
        const MODAL_MIN_W: f32 = 280.0;
        let available = (ctx.content_rect().width() - 48.0).max(MODAL_MIN_W);
        let width = available.min(MODAL_MAX_W);

        let result = egui::Modal::new(egui::Id::new("ambiguous_rom_dialog")).show(
            ctx,
            |ui| -> Option<AmbiguousAction> {
                ui.set_width(width);
                label(
                    ui,
                    egui::RichText::new(&t_title).font(crate::theme::bold(16.0)),
                );
                ui.add_space(6.0);
                ui.add(Label::new(&t_desc).wrap_mode(egui::TextWrapMode::Wrap));
                ui.add_space(4.0);
                ui.add(
                    Label::new(egui::RichText::new(&file_name).monospace().weak())
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
                ui.add_space(8.0);

                let items: Vec<ComboItem> = labels
                    .iter()
                    .enumerate()
                    .map(|(i, item_label)| ComboItem::item(i.to_string(), item_label.as_str()))
                    .collect();
                let combo_w = ui.available_width();
                if let Some(v) = select_combo(
                    ui,
                    "ambiguous_rom_console",
                    &selected.to_string(),
                    &items,
                    combo_w,
                    combo_w,
                    false,
                ) {
                    if let Ok(i) = v.parse::<usize>() {
                        selected = i;
                    }
                }

                ui.add_space(12.0);
                let mut action = None;
                if let Some(idx) =
                    right_aligned_button_row(ui, &[t_open.as_str(), t_cancel.as_str()])
                {
                    action = Some(match idx {
                        0 => AmbiguousAction::Open,
                        _ => AmbiguousAction::Cancel,
                    });
                }
                action
            },
        );

        match result.inner {
            Some(AmbiguousAction::Open) => {
                let console_key = pending.candidates[selected].key.to_string();
                log::info!(
                    "Ambiguous ROM {}: user picked {} ({})",
                    pending.path.display(),
                    console_key,
                    labels[selected]
                );
                self.dispatch_load_rom(pending.session_id, pending.path, console_key, None);
            }
            Some(AmbiguousAction::Cancel) => {
                log::info!("Ambiguous ROM {}: user cancelled", pending.path.display());
            }
            None => {
                if !result.should_close() {
                    pending.selected_index = selected;
                    self.pending_ambiguous_rom = Some(pending);
                }
            }
        }
    }

    #[allow(deprecated)]
    pub(crate) fn render_modal_blocker(&self, ctx: &egui::Context) {
        let screen_rect = ctx.content_rect();
        let t_opening = self.translations.get_ui("rom_picker_opening");

        egui::Area::new(egui::Id::new("rom_dialog_modal_blocker"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen_rect.min)
            .movable(false)
            .interactable(true)
            .show(ctx, |ui| {
                let _ = ui.allocate_exact_size(screen_rect.size(), egui::Sense::click_and_drag());

                ui.painter().rect_filled(
                    screen_rect,
                    egui::CornerRadius::same(0),
                    egui::Color32::from_black_alpha(96),
                );

                crate::osd::render_message(ui.ctx(), screen_rect, t_opening, &self.osd_palette);
                ui.ctx().request_repaint_after(Duration::from_millis(250));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("retro-picker-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            zw.start_file(*name, opts).unwrap();
            use std::io::Write;
            zw.write_all(bytes).unwrap();
        }
        zw.finish().unwrap();
    }

    fn psx() -> &'static Console {
        ConsoleDb::lookup("psx").unwrap()
    }

    fn genesis() -> &'static Console {
        ConsoleDb::lookup("genesis").unwrap()
    }

    fn dreamcast() -> &'static Console {
        ConsoleDb::lookup("dreamcast").unwrap()
    }

    #[test]
    fn ambiguous_for_bin_returns_multiple() {
        let consoles = ambiguous_consoles_for_path(Path::new("/roms/whatever.bin"));
        assert!(
            consoles.len() > 1,
            "expected multiple consoles for .bin, got {:?}",
            consoles.iter().map(|c| c.key).collect::<Vec<_>>()
        );
    }

    #[test]
    fn ambiguous_for_cue_returns_multiple() {
        let consoles = ambiguous_consoles_for_path(Path::new("/roms/game.cue"));
        assert!(consoles.len() > 1);
    }

    #[test]
    fn unambiguous_for_nes_returns_one() {
        let consoles = ambiguous_consoles_for_path(Path::new("/roms/game.nes"));
        assert_eq!(consoles.len(), 1);
        assert_eq!(consoles[0].key, "nes");
    }

    #[test]
    fn archive_entry_extension_used() {
        let consoles = ambiguous_consoles_for_path(Path::new("/roms/collection.zip|SONIC.SMD"));
        assert_eq!(consoles.len(), 1);
        assert_eq!(consoles[0].key, "genesis");
    }

    #[test]
    fn unknown_extension_returns_empty() {
        let consoles = ambiguous_consoles_for_path(Path::new("/roms/file.xyz"));
        assert!(consoles.is_empty());
    }

    #[test]
    fn no_extension_returns_empty() {
        let consoles = ambiguous_consoles_for_path(Path::new("/roms/README"));
        assert!(consoles.is_empty());
    }

    #[test]
    fn prepare_non_archive_passes_through() {
        match prepare_rom_for_console(Path::new("/roms/Sonic.md"), genesis()) {
            PreparedRom::Ready(p) => assert_eq!(p, PathBuf::from("/roms/Sonic.md")),
            _ => panic!("expected Ready"),
        }
    }

    #[test]
    fn prepare_forwarding_console_passes_raw_zip() {
        match prepare_rom_for_console(Path::new("/roms/dc.zip"), dreamcast()) {
            PreparedRom::Ready(p) => assert_eq!(p, PathBuf::from("/roms/dc.zip")),
            _ => panic!("expected Ready"),
        }
    }

    #[test]
    fn prepare_single_entry_uses_pseudo_path() {
        let dir = temp_dir("single-entry");
        let zip_path = dir.join("sonic.zip");
        make_zip(&zip_path, &[("SONIC.MD", b"data")]);

        match prepare_rom_for_console(&zip_path, genesis()) {
            PreparedRom::Ready(p) => {
                let s = p.to_string_lossy();
                assert!(s.ends_with("|SONIC.MD"), "got {:?}", s);
            }
            _ => panic!("expected Ready"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_multi_entry_cart_console_refuses() {
        let dir = temp_dir("multi-cart");
        let zip_path = dir.join("collection.zip");
        make_zip(&zip_path, &[("SONIC1.MD", b"1"), ("SONIC2.MD", b"2")]);

        match prepare_rom_for_console(&zip_path, genesis()) {
            PreparedRom::Refuse(reason) => {
                assert!(reason.contains("2 files"), "reason: {}", reason);
            }
            _ => panic!("expected Refuse"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_multi_entry_disc_console_ready_multi() {
        let dir = temp_dir("multi-disc");
        let zip_path = dir.join("ff7.zip");
        make_zip(
            &zip_path,
            &[("disc.cue", b"cue data"), ("disc.bin", b"bin data")],
        );

        match prepare_rom_for_console(&zip_path, psx()) {
            PreparedRom::MultiReady { archive, plan } => {
                assert_eq!(archive, zip_path);
                assert_eq!(plan.primary, "disc.cue");
                assert_eq!(plan.members.len(), 2);
            }
            _ => panic!("expected MultiReady"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_multi_entry_no_matching_entries_refuses() {
        let dir = temp_dir("no-match");
        let zip_path = dir.join("docs.zip");
        make_zip(&zip_path, &[("README.TXT", b"hi")]);

        match prepare_rom_for_console(&zip_path, genesis()) {
            PreparedRom::Refuse(reason) => {
                assert!(reason.contains("no files"), "reason: {}", reason);
            }
            _ => panic!("expected Refuse"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_primary_prefers_cue() {
        let dir = temp_dir("primary-cue");
        let zip_path = dir.join("game.zip");
        make_zip(&zip_path, &[("aaa.bin", b"b"), ("zzz.cue", b"c")]);

        match prepare_rom_for_console(&zip_path, psx()) {
            PreparedRom::MultiReady { plan, .. } => {
                assert_eq!(plan.primary, "zzz.cue");
            }
            _ => panic!("expected MultiReady"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_primary_falls_back_to_first_when_no_cue() {
        let dir = temp_dir("primary-no-cue");
        let zip_path = dir.join("game.zip");
        make_zip(&zip_path, &[("aaa.bin", b"a"), ("bbb.bin", b"b")]);

        match prepare_rom_for_console(&zip_path, psx()) {
            PreparedRom::MultiReady { plan, .. } => {
                assert_eq!(plan.primary, "aaa.bin");
            }
            _ => panic!("expected MultiReady"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_filter_label_all_files_skips_extensions() {
        let exts = vec!["*".to_string()];
        assert_eq!(format_filter_label("All Files", &exts), "All Files");
    }

    #[test]
    fn format_filter_label_per_console_shows_extensions() {
        let exts = vec!["md".to_string(), "gen".to_string(), "zip".to_string()];
        assert_eq!(
            format_filter_label("Sega Genesis", &exts),
            "Sega Genesis (*.md, *.gen, *.zip)"
        );
    }

    #[test]
    fn format_filter_label_empty_extensions_returns_name() {
        assert_eq!(format_filter_label("ROMs", &[]), "ROMs");
    }
}
