---
title: Rust, TSX & CLI API
summary: The public exports of nsh-widgets and the commands of nsh-widgets-cli.
---

## Rust: `nsh_widgets`

- **Store setup**: `configure`, `store`, `Store`.
- **Publishing and data**: `set_ui`, `set_data`, `update_data`, `data`, `reload`.
- **Events**: `take_actions`, `next_change` (async).
- **Live Activities**: `start_activity`, `update_activity`, `end_activity`.
- **Windows window**: `open_window`, `close_window`.
- **Errors**: `WidgetError` and its `code()`.
- **Native module**: `NativeWidgets`, which backs the TSX API.

```rust
pub fn set_ui(kind: &str, snapshot: &serde_json::Value) -> Result<(), WidgetError>
pub fn update_data(kind: &str, patch: &serde_json::Value) -> Result<serde_json::Value, WidgetError>
pub fn take_actions() -> Result<Vec<serde_json::Value>, WidgetError>
```

The `store` module also exports `Store`, `check_kind`, `parse_action`, `check_snapshot`, `NODE_TYPES`, `DATA_SCHEMA` and `IR_VERSION`. `Store` has `new`, `base`, `set_ui`, `set_data`, `update_data`, `data`, `snapshot`, `take_actions`, `apply` and `change_token`. A `Store` writes files only and does not redraw widgets.

## Error codes

`invalid_kind`, `invalid_action`, `invalid_json`, `no_app_group`, `no_group_configured`, `io`, `unsupported`, `activities_disabled`, `no_activity`, `activity_refused`, `no_widget_host`.

## TSX: `nsh-widgets`

`Widgets` has `configure`, `setUi`, `setData`, `update`, `data`, `takeActions`, `startActivity`, `updateActivity`, `endActivity`, `openWindow`, `closeWindow`, `reload` and `onChange`. The module also exports `WidgetError` (with `code`), the types `WidgetData` and `WidgetAction`, and everything from `nsh-widgets/base`.

## TSX: `nsh-widgets/base`

- **Nodes**: `Col`, `Row`, `Text`, `Spacer`, `Button`, `Link`, `Toggle`, `Progress`, `Bars`, `Icon`, `Timer`, `Clock`, `Rotate`, `List`.
- **Styling**: `tw`, `setTheme`, `setFont`, `defaultTheme`, `unknownClasses`.
- **Snapshots**: `snapshot`.
- **Icons**: `ICONS`, a list of 21 names.
- **Types**: `Node`, `Child`, `Style`, `Pair`, `Theme`, `IconName`, `Snapshot`, `SnapshotOptions`.

## TSX: `nsh-widgets/kit`

`Card`, `Header`, `Stat`, `ActionButton`, `LinkButton`, `ButtonRow`, `Gap`, `kitFont`, `kitTheme`, and the types `Variant` and `Size`.

## CLI: `nsh-widgets`

| Command | Does |
|---|---|
| `init` | Writes a starter `widgets.json`. |
| `build` | Builds the extensions, the Android library and the Windows widget files. `--only ios`, `macos`, `android` or `windows` limits it. |
| `msix` | Adds Widgets Board support to a Windows MSIX package. |
| `check` | Checks `widgets.json` and that `nsh.json` is up to date. |
| `doctor` | Checks the tools needed to build. |
| `preview` | Writes an HTML preview. |
| `show` | Prints one widget as text, Waybar JSON or raw JSON. |
| `apply` | Runs one action on a store. |
| `plasmoid`, `gnome`, `cinnamon`, `window` | Generate Linux hosts. On Windows, `window` opens the widget window. |

Source: [lib.rs](https://github.com/SuperNSH/widgets/blob/master/src/lib.rs), [store.rs](https://github.com/SuperNSH/widgets/blob/master/src/store.rs), [index.ts](https://github.com/SuperNSH/widgets/blob/master/tsx/index.ts), [base.ts](https://github.com/SuperNSH/widgets/blob/master/tsx/base.ts), [kit.ts](https://github.com/SuperNSH/widgets/blob/master/tsx/kit.ts).
