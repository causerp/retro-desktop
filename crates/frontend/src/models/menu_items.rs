//! Menu item catalogue — one source of truth for both the classic menu
//! bar and the hamburger popup. `New Tab` / `Close Tab` are
//! deliberately absent (covered by the tab strip and Ctrl+T/W). Zoom
//! rows are flattened into View; there is no Zoom submenu. Every row
//! is rendered by `AppUi::render_menu_item` in `menu/render_item.rs`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    OpenRom,
    CloseRom,
    Settings,
    Quit,

    Pause,
    Reset,
    ChangeDisk,
    Cheats,
    SaveScreenshot,
    SaveState,
    LoadState,

    Fullscreen,
    Toolbar,
    MenuBar,
    TabBar,
    StatusBar,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Logs,

    KeyboardShortcuts,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuGroup {
    File,
    Emulation,
    View,
    Help,
}

impl MenuGroup {
    pub fn label_key(self) -> &'static str {
        match self {
            MenuGroup::File => "menu_file",
            MenuGroup::Emulation => "menu_emulation",
            MenuGroup::View => "menu_view",
            MenuGroup::Help => "menu_help",
        }
    }

    pub fn items(self) -> &'static [MenuItem] {
        match self {
            MenuGroup::File => &[
                MenuItem::OpenRom,
                MenuItem::CloseRom,
                MenuItem::Settings,
                MenuItem::Quit,
            ],
            MenuGroup::Emulation => &[
                MenuItem::Pause,
                MenuItem::Reset,
                MenuItem::ChangeDisk,
                MenuItem::Cheats,
                MenuItem::SaveScreenshot,
                MenuItem::SaveState,
                MenuItem::LoadState,
            ],
            MenuGroup::View => &[
                MenuItem::Fullscreen,
                MenuItem::Toolbar,
                MenuItem::MenuBar,
                MenuItem::TabBar,
                MenuItem::StatusBar,
                MenuItem::ZoomIn,
                MenuItem::ZoomOut,
                MenuItem::ZoomReset,
                MenuItem::Logs,
            ],
            MenuGroup::Help => &[MenuItem::KeyboardShortcuts, MenuItem::About],
        }
    }
}

pub const ALL_GROUPS: &[MenuGroup] = &[
    MenuGroup::File,
    MenuGroup::Emulation,
    MenuGroup::View,
    MenuGroup::Help,
];
