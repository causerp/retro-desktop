# 17. Multi-frontend contract

Code is reusable across UIs when it lives in `retro-frontend`. UI crates
render, capture events, and issue viewport commands. No UI crate holds
logic another UI would need.

## 17.1 Layering

- `retro-core` - backend: libretro ABI, IPC, worker host.
- `retro-frontend` - app logic, `SessionApi`, `Runtime::start()`.
- `retro-egui-kit` - egui design system (widgets, theme, fonts).
- `retro-ui-egui` - egui screens, frame loop, `run()`.
- `apps/desktop-egui` - `main.rs`, worker/introspect dispatch.

## 17.2 Dependency rules

| Crate | May depend on | Must not depend on |
|---|---|---|
| `config` | nothing project-local | core / frontend / UI |
| `core` | config | egui / frontend / UI |
| `frontend` | config, core | egui / eframe |
| `egui-kit` | nothing project-local | config / core / frontend |
| `ui-egui` | config, frontend, egui-kit | core / ipc / worker |
| app | core, ui-egui | - |

- Guardrail: `scripts/check-crate-boundaries.sh` in CI.
- UI crates never import `retro_core::` or `retro_core::ipc::`; use the
  re-exports from `retro-frontend`.
- A second UI has its own widget kit. `retro-egui-kit` is egui-only; it
  is not a cross-framework layer.

## 17.3 Where logic lives

| Kind | Location | Rule |
|---|---|---|
| Config write + IPC | `frontend::actions::<domain>` | No-op guard first; save inside |
| Sidecar write | `frontend::settings::*_apply` | Game override, profile lifecycle |
| Pure decision | `frontend::app::<domain>` | Console resolution, library scan, core enable |
| Shared state | `frontend::session` | `SessionView`, `OverrideStore`, `TabViewState` |
| UI -> worker command | `frontend::session::SessionApi` | Typed method; `control()` for a new command |
| Composition | `frontend::runtime::start()` | Registry, initial worker, scanner, dispatcher |
| Widget/theme | `egui-kit` | No app/config/core dependency |

## 17.4 What stays in the UI crate

- Widget tree, theme selection (values come from `egui-kit`).
- Event capture (keyboard, mouse).
- Viewport / window commands (`ViewportCommand`, `Window::set_fullscreen`, ...).
- Menu structure. Menus are per-UI; the actions they fire are shared.
- The framework entry point (`run()`), which calls
  `retro_frontend::runtime::start()`.

## 17.5 `SessionApi`

`SessionApi` is the only UI -> worker command surface.

- Cloneable sender. Lifecycle methods (`new_tab`, `close`, `load_rom`,
  `restart`, ...) and typed controls (`save_state`, `set_speed`, ...).
- `control(id, ControlMsg)` is the escape hatch for a new backend
  command before a typed wrapper exists.
- `id == 0` = no active session. Persistent controls still update the
  spawn defaults in `WorkerConfig`; transient ones no-op.
- `SessionCmd` and the dispatcher are crate-private. A UI never names
  them.

## 17.6 Worker mode

- `--worker` / `--introspect-core` dispatch lives in
  `apps/desktop-*/src/main.rs`.
- The last line calls the UI crate's `run()`.
- `SessionRegistry::spawn_worker_process` uses `current_exe()`. Any
  binary that owns a registry must handle `--worker`.
- Worker settings travel as `WorkerConfig` -> environment -> worker
  `WorkerConfig`. The parent mirror uses `SharedState::new`.

## 17.7 Adding a UI

1. New `crates/ui-<name>` library.
2. If it is egui-based, depend on `retro-egui-kit`; otherwise add the
   framework's own widget layer.
3. Expose `pub fn run() -> <framework result>`. Inside:
   `let rt = retro_frontend::runtime::start();`.
4. Render from `rt.views` / `rt.active`; issue commands through `rt.api`.
5. New `apps/desktop-<name>/src/main.rs` copy of `desktop-egui`, last
   line `retro_ui_<name>::run()`.
6. No new business logic. If it is missing from `frontend`, extract it
   there first.
7. Do not import `retro-core` directly; use the `retro-frontend`
   re-exports.

## 17.8 Keyboard routing

- Regular cores: held keys -> joypad mask -> `SharedState.joypad_ports`.
  Both UIs build the mask; the worker only sees the mask.
- `keyboard_passthrough: true` cores: `KeyboardEvent` ->
  `SessionView.pending_keyboard` -> forwarder ->
  `SharedState::fire_keyboard_event`.
- Never send raw keyboard events to a non-passthrough core.

## 17.9 Command flow

```
UI -> SessionApi -> SessionCmd (private) -> dispatcher
   -> WorkerConfig::apply_control -> registry -> ParentMsg -> worker
```

- One dispatcher: `bootstrap::run_session_dispatcher`. One `Control`
  arm serves every worker mutation.
- New variant = wire type + worker handler (+ `WorkerConfig` if it is a
  persistent spawn setting) + `SessionApi` wrapper.

## 17.10 Tests

- `frontend` tests every shared action and `SessionApi` command.
- UI crate tests only what frontend cannot: event -> mask, key
  normalization.
- `egui-kit` tests theme math; widget behavior is exercised by the
  gallery.
- Do not duplicate a frontend test in a UI crate.
