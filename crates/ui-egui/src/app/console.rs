//! Thin wrappers around `retro_frontend::app::console`. All the
//! decision logic and the sidecar writes live in the frontend; these
//! methods exist so the dozens of internal call sites keep using
//! `self.method(...)` with the same signatures.

use crate::AppUi;
use app_config::Console;
use retro_frontend::session::SessionView;
use std::sync::Arc;

impl AppUi {
    pub(crate) fn console_has_enabled_core(&self, console_key: &str) -> bool {
        retro_frontend::app::console::console_has_enabled_core(
            &self.config,
            &self.available_cores,
            console_key,
        )
    }

    pub(crate) fn enabled_consoles_sorted(&self) -> Vec<&'static Console> {
        retro_frontend::app::console::enabled_consoles_sorted(&self.config, &self.available_cores)
    }

    pub(crate) fn resolve_tab_console(&self) -> Option<&'static Console> {
        let session = self.active_session();
        retro_frontend::app::console::resolve_tab_console(
            &self.tab_view_state.input_tab_console,
            session.as_ref(),
        )
    }

    pub(crate) fn resolve_runtime_console(
        &self,
        session: Option<&Arc<SessionView>>,
    ) -> Option<&'static Console> {
        retro_frontend::app::console::resolve_runtime_console(session)
    }
}
