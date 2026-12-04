# 16. Widget wrappers: Win32-aligned controls

Every interactive egui control the app uses comes from the external
`egui-kit` dependency (its `src/widgets/`). Same public API as egui for the default
path, so the call-site change is a namespace swap. Win32 behavior fixes
live inside the wrapper; call sites do not change when a control's
behavior changes.

The kit depends on no other project crate. Run the gallery from the
egui-kit checkout:

```sh
cargo run --example gallery
```

## 16.1 Contract

- Public API matches egui 1:1 for the default path.
- Namespace swap is the only call-site change:
  `egui::Foo` -> `widgets::Foo`, `ui.foo(...)` -> `widgets::foo(ui, ...)`.
- Custom behavior (Win32 fixes) lives in the wrapper. Never at a call site.
- No new required parameters. New options are builder methods or
  opts-struct fields with a `Default`.
- A control's `Widget` implementation respects `ui.is_enabled()` so
  `Ui::add_enabled` / `Ui::add_sized` compose without wrapping.

## 16.2 Patterns

Each leaf control:

- A struct implementing `egui::Widget` if egui exposes the same control
  as a struct (`Label`, `Button`, `Checkbox`, `TextEdit`, `DragValue`,
  `Slider`, `ComboBox`).
- A free function for the `ui.method(...)` form.
- If egui has no struct for the control (`Spinner`, `Separator`,
  `SelectableLabel`, `RadioButton`), ship only the free function.

```rust
ui.add_enabled(can_reset, widgets::Button::new("Reset"));
widgets::button(ui, "Reset");
```

## 16.3 ComboBox exception

egui's `ComboBox::show_ui(ui, |ui| { ... })` gives the closure a raw
`&mut Ui`. The caller renders rows. The widget cannot know the
highlight, suppress hover while arrows fire, auto-commit, or refocus.

Two APIs on `widgets::ComboBox`:

- `.show_ui(ui, |ui| { ... })` - 1:1 with egui, thin forward.
- `.items(&items).show(ui) -> Option<String>` - enhanced. Widget owns
  rows; all Win32 fixes apply.

## 16.4 Inventory

Leaf controls:

| Control | Struct | Free function |
|---|---|---|
| Label | `Label` | `label(ui, text)` |
| Button | `Button` | `button(ui, text)`, `small_button(ui, text)` |
| Checkbox | `Checkbox` | `checkbox(ui, &mut bool, text)` |
| Separator | - | `separator(ui)` |
| Spinner | - | `spinner(ui)` |
| SelectableLabel | - | `selectable_label(ui, bool, text)` |
| SelectableValue | - | `selectable_value(ui, &mut T, T, text)` |
| RadioButton | - | `radio_value(ui, &mut T, T, text)` |
| TextEdit Enter-commit | - | `text_edit_enter_committed(ui, resp)` |

Composite controls:

| Control | Struct |
|---|---|
| ComboBox | `ComboBox` (dual API, §16.3) |
| TextEdit | `TextEdit` |
| DragValue | `DragValue` |
| Slider | `Slider` |
| SelectableTable | `SelectableTable` |

Custom controls without an egui counterpart:

| Control | File |
|---|---|
| SelectCombo / editable combo | `widgets/combo/` |
| EditableNumeric<T> | `widgets/combo/editable.rs` |
| StringCombo | `widgets/combo/editable.rs` |
| CheckboxRow | `widgets/checkbox_row.rs` |
| LabeledRow | `widgets/labeled_row.rs` |
| Chip | `widgets/chip.rs` |

`CheckboxRow` / `LabeledRow` take a plain `&str` label. The app-side
`settings_row_meta` wrapper in `ui-egui/src/settings/common.rs` maps
hover to `OptionMeta`; the kit has no settings dependency.

## 16.5 Directory

```
egui-kit/src/widgets/          # external repository
├── mod.rs
├── common.rs              highlight_job
├── label.rs
├── button.rs
├── checkbox.rs
├── checkbox_row.rs
├── labeled_row.rs
├── selectable.rs
├── radio.rs
├── text_edit.rs
├── drag_value.rs
├── slider.rs
├── spinner.rs
├── separator.rs
├── chip.rs
├── combo/
└── selectable_table/
```

One file per control. Shared helpers live in `common.rs`.

## 16.6 Not wrapped

Layout containers: `Panel`, `CentralPanel`, `Window`, `Modal`, `Area`,
`Grid`, `MenuBar`, `Popup`, `ScrollArea`. Wrap on demand if a Win32 fix
applies.

`Ui` drawing / layout helpers stay on `Ui`.

## 16.7 Behavior status

- **Done.** Checkbox: click-focus, row-wide focus ring.
- **Done.** TextEdit: Enter-commit helper.
- **Verify-only.** ComboBox: closed-popup refocus paths.
- **Deferred.** DragValue arrow-key semantics.
- **Deferred.** RadioButton arrow-key switching in a group.
- **Deferred.** TabBar look/keyboard (app chrome, not a leaf control).

## 16.8 Forbidden

- Do not call `egui::Foo` or `ui.foo(...)` from surface code. Callers go
  through `widgets::Foo` / `widgets::foo(ui, ...)`.
- Do not add Win32 behavior at a call site. It goes in the wrapper.
- Do not fork an existing wrapper for a one-off. Extend it.
- Do not change a wrapper's public API without checking §16.1.
- Do not add a project-crate dependency to `egui-kit`.
