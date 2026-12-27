---
title: Windows
summary: A desktop widget window for every Windows app, and the Widgets Board for MSIX packages.
---

## Desktop window

Build on Windows. `nsh-widgets build` copies the widget helper, `nsh-widgets-host.exe`, into your app.

```bash
nsh-widgets build
nsh package --target windows
```

The app opens and closes a window for a kind. Name the store with the `appGroup` of `widgets.json`.

```tsx
import { platform } from "os";
import { Widgets } from "nsh-widgets";

if (platform() === "windows") {
  Widgets.configure("group.com.example.app");
  Widgets.openWindow("Counter");
}
```
```rust
use nsh_widgets::{WidgetError, configure, open_window};

pub fn show() -> Result<(), WidgetError> {
    configure("group.com.example.app");
    open_window("Counter")
}
```

The window stays under other windows and stays open after the app closes. Users drag it, and right-click it to choose an option, start it with Windows, or close it. `closeWindow` closes it from the app.

`no_widget_host` means the helper is not in the app. Under `nsh dev`, put it on `PATH` or set `NSH_WIDGETS_HOST`.

## Widgets Board

The Widgets Board is in Windows 11 and shows widgets of packaged apps only.

```bash
nsh-widgets build
nsh package --target windows --format msix --out dist
nsh-widgets msix --msix dist/MyApp.msix --sign cert.pfx
```

This needs the Windows SDK. The PC needs the Windows App Runtime 2. A Store upload needs no `--sign`.

The Board draws an Adaptive Card, so it looks different from the window: see [capabilities](https://github.com/SuperNSH/widgets/blob/master/docs/capabilities.md#windows).

CI checks both on Windows runners. Neither has been tried on a real PC, and nobody has looked at the Widgets Board.
