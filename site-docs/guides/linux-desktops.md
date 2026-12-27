---
title: Linux Desktops
summary: Show the same widgets on KDE Plasma, GNOME Shell, Cinnamon, X11, Wayland and Waybar.
---

## Name the store

The app must name its store on Linux. Use the same name with the command line tool.

```tsx
import { platform } from "os";
import { Widgets } from "nsh-widgets";

if (platform() === "linux") Widgets.configure("dev.example.app");
```
```rust
use nsh_widgets::configure;

pub fn name_store() {
    configure("dev.example.app");
}
```

The store is in `$XDG_DATA_HOME/nsh-widgets/<name>`, or `~/.local/share/nsh-widgets/<name>`. `NSH_WIDGETS_DIR` overrides it. Every host needs the `nsh-widgets` binary on the same machine.

## Generate a host

```bash
nsh-widgets plasmoid Counter --group dev.example.app
nsh-widgets gnome Counter --group dev.example.app --out counter-gnome
nsh-widgets cinnamon Counter --group dev.example.app --out counter-cinnamon
nsh-widgets window Counter --group dev.example.app --anchor top-right --margin 24,24 --out counter-window
```

- `plasmoid` targets Plasma 6, or Plasma 5 with `--plasma 5`. Install the output with `kpackagetool6` or `kpackagetool5`.
- `gnome` and `cinnamon` print the steps to copy and enable the output. GNOME has no desktop widgets, so the widget becomes a top bar button with a popup.
- `window` writes a GJS script. Run it with `gjs counter-window/window.js`. On Wayland it needs gtk-layer-shell, and it exits on a compositor without layer-shell.

## Terminals and Waybar

```bash
nsh-widgets show Counter --group dev.example.app --follow
nsh-widgets show Counter --group dev.example.app --follow --format waybar
```

`nsh-widgets apply Counter inc:count --group dev.example.app` runs an action the way a widget button does.

For a kind with `options`, pass `--option VALUE` when you generate a host. Clicking a widget outside its buttons opens its `url`.

Tested desktop versions are listed in [status](https://github.com/SuperNSH/widgets/blob/master/docs/status.md).
