---
title: Overview & Installation
summary: Home screen widgets for Native Shell apps, described once as a tree and drawn natively.
---

## What it is

`nsh-widgets` lets a Native Shell app put widgets on the home screen or desktop. You describe each widget as a tree of primitives, publish it, and feed it data. A renderer on each platform draws the tree natively. Widget buttons change the data while the app is closed, and the app reads the presses later or listens for them.

There are three parts:

- the `nsh-widgets` library, for Rust and TSX,
- the `nsh-widgets` command from `nsh-widgets-cli`, which builds the widget extensions,
- a `widgets.json` file beside `nsh.json` that lists your widget kinds.

## Installation

For a TSX app, run in the app directory:

```bash
nsh add nsh-widgets
```

For a Rust app:

```bash
cargo add nsh-widgets
cargo add serde_json
```

Then install the command line tool:

```bash
cargo install nsh-widgets-cli
nsh-widgets doctor
```

Building for Apple platforms needs macOS with Xcode. See the [requirements](https://github.com/SuperNSH/widgets/blob/master/README.md#requirements) for the full list.

## Quick start

Create `widgets.json` with `nsh-widgets init`, publish a tree for the `Counter` kind from the app, then run `nsh-widgets build` and package the app.

```tsx
import { Widgets } from "nsh-widgets";
import { ActionButton, ButtonRow, Card, Stat } from "nsh-widgets/kit";

Widgets.setUi("Counter", Card(Stat("{count}", "taps"), ButtonRow([ActionButton("+1", "inc:count")])));
Widgets.update("Counter", { count: 0 });
```
```rust
use nsh_widgets::{WidgetError, set_data, set_ui};
use serde_json::json;

pub fn publish() -> Result<(), WidgetError> {
    set_ui(
        "Counter",
        &json!({
            "v": 1,
            "root": { "t": "col", "children": [
                { "t": "text", "text": "{count}" },
                { "t": "button", "action": "inc:count", "text": "+1" }
            ] }
        }),
    )?;
    set_data("Counter", &json!({ "count": 0 }))
}
```

On Linux and Windows, name the store first with `configure`. Otherwise these calls fail with `no_group_configured`, unless the `NSH_WIDGETS_DIR` variable is set.

## Platform support

| Platform | What draws the widget |
|---|---|
| iOS | A WidgetKit extension. Live Activities need iOS 16.2, Control Center controls iOS 18. |
| macOS | The same WidgetKit renderer. |
| Android | RemoteViews, API 26 and later. |
| Linux | A generated KDE Plasma plasmoid, GNOME Shell extension, Cinnamon desklet, or a GTK window on X11 and layer-shell Wayland. |
| Windows | A desktop widget window the app opens, and the Widgets Board for MSIX packages. |

The generated Apple extension targets iOS 17 and macOS 14 unless `deploymentTarget` in `widgets.json` says otherwise.

## Limits

- Web has no widget service: a page cannot put a widget on a home screen or desktop. Calls fail.
- Live Activities are iOS only. Other platforms return `unsupported`.
- macOS has no controls.
- Android widgets cannot load app fonts. Switches, scrolling lists and corner radius need API 31.
- On Windows, the Widgets Board needs Windows 11, an MSIX package and the Windows App Runtime.
- The project reports no testing on physical iPhones, Android devices or Windows PCs, has not looked at the Widgets Board, and has not checked options and lists on macOS. See [status](https://github.com/SuperNSH/widgets/blob/master/docs/status.md).
