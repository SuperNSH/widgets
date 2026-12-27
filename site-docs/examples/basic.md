---
title: Counter Widget
summary: A counter the app and the widget can both change.
---

## The screen

The widget has a +1 button. The app has its own button. Both write to the same data.

```tsx
import { mount, signal, Text, View } from "nsh";
import { platform } from "os";
import { Widgets } from "nsh-widgets";
import { ActionButton, ButtonRow, Card, Header, Stat } from "nsh-widgets/kit";

if (platform() === "linux") Widgets.configure("dev.example.app");

Widgets.setUi("Counter", Card(Header("COUNTER"), Stat("{count}", "taps"), ButtonRow([ActionButton("+1", "inc:count")])));
if (Widgets.data("Counter").count === undefined) Widgets.update("Counter", { count: 0 });

function App() {
  const count = signal(Number(Widgets.data("Counter").count));
  Widgets.onChange("Counter", (data) => count.set(Number(data.count)));

  const bump = () => count.set(Number(Widgets.update("Counter", { count: count() + 1 }).count));

  return (
    <View class="flex-1 gap-3 p-4">
      <Text class="text-foreground">{count()}</Text>
      <View role="button" accessibilityLabel="Add one" onPress={bump}>
        <Text class="text-foreground">Add one</Text>
      </View>
    </View>
  );
}

mount(App);
```
```rust
use nsh_widgets::{WidgetError, data, set_data, set_ui, update_data};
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
    if data("Counter")?["count"].is_null() {
        set_data("Counter", &json!({ "count": 0 }))?;
    }
    Ok(())
}

pub fn bump() -> Result<i64, WidgetError> {
    let count = data("Counter")?["count"].as_i64().unwrap_or(0) + 1;
    update_data("Counter", &json!({ "count": count }))?;
    Ok(count)
}
```

The Rust version shows the widget calls only. On Linux and Windows, call `nsh_widgets::configure` first.

A full Rust app is in [examples/rust-app](https://github.com/SuperNSH/widgets/blob/master/examples/rust-app/src/lib.rs), and the demo with eight kinds is in [examples/demo](https://github.com/SuperNSH/widgets/blob/master/examples/demo/App.tsx).
