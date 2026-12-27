---
title: Add a Widget
summary: Configure widget kinds, publish a tree, react to presses, then build and package.
---

## 1. List your kinds

```bash
nsh-widgets init --group group.com.example.app
```

`init` writes a starter `widgets.json` with one kind, `Counter`. Its name starts with your app's name, here `My App`. Without `--group` the App Group is `group.` followed by the app id from `nsh.json`.

```json
{
  "appGroup": "group.com.example.app",
  "widgets": [
    {
      "kind": "Counter",
      "name": "My App counter",
      "description": "A number the app sets and the widget's buttons change.",
      "families": ["small", "medium"]
    }
  ]
}
```

You can list up to 16 kinds. Families are `small`, `medium`, `large`, `extraLarge`, and the iOS lock screen families `circular`, `rectangular` and `inline`. Unknown fields are an error. The full set of fields is in [config.rs](https://github.com/SuperNSH/widgets/blob/master/crates/nsh-widgets-cli/src/config.rs).

## 2. Publish the tree and data

Publishing writes a snapshot of the tree. Text such as `{count}` is filled from the kind's data when the widget draws.

```tsx
import { Widgets } from "nsh-widgets";
import { Col, Text } from "nsh-widgets/base";
import { ActionButton, ButtonRow, Card, Header, Stat } from "nsh-widgets/kit";

const tree = Card(
  Header("COUNTER"),
  Stat("{count}", "{label}"),
  ButtonRow([ActionButton("+1", "inc:count"), ActionButton("-1", "dec:count", { variant: "secondary" })]),
);

Widgets.setUi("Counter", tree, {
  accessory: Col("items-center", Text("text-sm font-semibold", "{count}")),
});
Widgets.setData("Counter", { count: 0, label: "taps" });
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
                { "t": "text", "text": "{label}" },
                { "t": "button", "action": "inc:count", "text": "+1" },
                { "t": "button", "action": "dec:count", "text": "-1" }
            ] },
            "accessory": { "t": "col", "children": [ { "t": "text", "text": "{count}" } ] }
        }),
    )?;
    set_data("Counter", &json!({ "count": 0, "label": "taps" }))
}
```

`accessory` is the smaller tree used for the iOS lock screen and for panel and top bar forms on Linux.

The TSX helpers take a subset of Tailwind class names. Classes they do not know are collected in `unknownClasses`. The tree format is described in [ir.md](https://github.com/SuperNSH/widgets/blob/master/docs/ir.md).

## 3. Handle presses

A button action is `inc:key`, `dec:key` or `toggle:key`. It runs without the app, changes the data and queues an event. Each event is returned once.

```tsx
import { Widgets } from "nsh-widgets";

const stop = Widgets.onChange("Counter", (data) => {
  console.log(data.count);
});

for (const press of Widgets.takeActions()) {
  console.log(press.kind, press.action);
}
```
```rust
use nsh_widgets::{WidgetError, next_change, take_actions};

pub async fn listen() -> Result<(), WidgetError> {
    for press in take_actions()? {
        println!("{press}");
    }
    loop {
        let data = next_change("Counter").await?;
        println!("{}", data["count"]);
    }
}
```

Call the returned `stop` function to end the TSX listener. To open the app from a widget, use `Link` or `LinkButton` with a URL.

## 4. Build and package

```bash
nsh-widgets build
nsh-widgets check
nsh package --target ios-simulator
```

`build` compiles the Apple extensions (on macOS only), writes the app's Android widget library under `.nsh-widgets/`, and updates `nsh.json`. Run it again after you edit `widgets.json`. Changing a tree or its data needs no rebuild. Keep `.nsh-widgets/` out of version control.

`nsh package` also accepts `ios`, `android`, `macos` and `windows` as targets.

## Windows

A Windows app opens a desktop widget window itself: call `Widgets.openWindow("Counter")` (Rust `open_window`) after `configure` with the `appGroup` of `widgets.json`. For the Windows 11 Widgets Board, package as MSIX and run `nsh-widgets msix`. See [getting started](https://github.com/SuperNSH/widgets/blob/master/docs/getting-started.md#windows).

## Check a layout without a device

```bash
nsh-widgets preview --simulator
nsh-widgets show Counter --simulator
```

`preview` writes `.nsh-widgets/preview.html` from what the app published. The native renderers can look different.

## macOS notes

A Mac app needs a real signing identity and a team-prefixed App Group, set as `macosAppGroup`. Run it from a place LaunchServices indexes, such as `~/Applications`.
