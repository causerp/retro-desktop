//! eframe entry point. Composition lives in `retro_frontend::runtime`;
//! this module owns only the egui/eframe window setup.

use crate::AppUi;
use retro_frontend::bootstrap;
use std::sync::{Arc, Mutex};

struct AppShell {
    inner: Arc<Mutex<AppUi>>,
}

impl eframe::App for AppShell {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let mut app = self.inner.lock().unwrap();
        app.settings_self = Some(Arc::downgrade(&self.inner));
        eframe::App::ui(&mut *app, ui, frame);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.inner.lock().unwrap().clear_color(visuals)
    }
}

pub fn run() -> eframe::Result<()> {
    let runtime = retro_frontend::runtime::start();

    const DEFAULT_WINDOW_WIDTH: f32 = 640.0;
    const DEFAULT_WINDOW_HEIGHT: f32 = 602.0;

    let mut viewport_builder = egui::ViewportBuilder::default()
        .with_inner_size([DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT])
        .with_min_inner_size([400.0, 300.0])
        .with_icon(crate::app_icon())
        .with_app_id(app_config::APP_ID);

    if let Some(size) = runtime.config.ui.main_window.size {
        viewport_builder = viewport_builder.with_inner_size(size);
    }
    if let Some(pos) = runtime.config.ui.main_window.position {
        viewport_builder = viewport_builder.with_position(pos);
    }

    #[allow(unused_mut)]
    let mut native_options = eframe::NativeOptions {
        viewport: viewport_builder,
        renderer: if bootstrap::is_running_under_wine() {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        ..Default::default()
    };

    #[cfg(target_os = "linux")]
    {
        if !bootstrap::is_running_under_wine() {
            native_options.wgpu_options = crate::wgpu::linux_wgpu_configuration();
        }
    }

    let font = runtime.config.ui.ui_font.clone();
    eframe::run_native(
        app_config::APP_NAME,
        native_options,
        Box::new(move |cc| {
            crate::install_image_loaders(&cc.egui_ctx);
            crate::setup_fonts(&cc.egui_ctx, &font);
            let inner = Arc::new(Mutex::new(AppUi::new(runtime)));
            Ok(Box::new(AppShell { inner }))
        }),
    )
}
