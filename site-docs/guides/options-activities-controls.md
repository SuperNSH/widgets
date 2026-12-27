---
title: Options, Live Activities & Controls
summary: Let users configure a widget, show an iOS Live Activity, and add controls and tiles.
---

## Options

A kind with `options` lets the user pick one value for each placed widget, on iOS, macOS and Android.

```json
{
  "kind": "Weather",
  "name": "Weather",
  "families": ["small", "medium"],
  "options": { "title": "City", "values": ["Karachi", "London", "Tokyo"] }
}
```

The data holds one object per value. The chosen object is laid over the data and `{option}` holds the value.

```tsx
import { Widgets } from "nsh-widgets";

Widgets.update("Weather", {
  Karachi: { temp: 31 },
  London: { temp: 9 },
  Tokyo: { temp: 16 },
});
```
```rust
use nsh_widgets::{WidgetError, update_data};
use serde_json::json;

pub fn feed() -> Result<(), WidgetError> {
    update_data(
        "Weather",
        &json!({ "Karachi": { "temp": 31 }, "London": { "temp": 9 }, "Tokyo": { "temp": 16 } }),
    )?;
    Ok(())
}
```

## Live Activities

iOS only, 16.2 and later. List the kind under `activities` in `widgets.json`, run `nsh-widgets build`, and publish a tree for it.

```json
"activities": ["Order"]
```

```tsx
import { Widgets } from "nsh-widgets";

Widgets.startActivity("Order", { status: "Confirmed", progress: 0.25 });
Widgets.updateActivity("Order", { status: "On the way", progress: 0.75 });
Widgets.endActivity("Order");
```
```rust
use nsh_widgets::{WidgetError, end_activity, start_activity, update_activity};
use serde_json::json;

pub fn order() -> Result<(), WidgetError> {
    start_activity("Order", &json!({ "status": "Confirmed", "progress": 0.25 }))?;
    update_activity("Order", &json!({ "status": "On the way", "progress": 0.75 }))?;
    end_activity("Order")
}
```

The lock screen banner and expanded Dynamic Island draw the root tree. The compact and minimal forms draw the `accessory` tree. There is one activity per kind, and a new start replaces the running one. Errors are `activities_disabled`, `no_activity` and `activity_refused`.

## Controls and tiles

`controls` adds iOS 18 Control Center controls and Android Quick Settings tiles, up to eight. Each reads and changes one kind's data. A `toggle` takes a boolean `key`. A `button` takes an `action`.

```json
"controls": [
  { "kind": "FocusToggle", "name": "Ship it", "type": "toggle", "data": "Tasks", "key": "t1", "icon": "check" },
  { "kind": "CountUp", "name": "Count +1", "type": "button", "data": "Counter", "action": "inc:count", "icon": "plus" }
]
```

## Lists

`List` draws one item tree for each object in an array in the data.

```tsx
import { List, Row, Text } from "nsh-widgets/base";

const agenda = List("gap-2 grow", "events", Row("gap-2", Text("text-xs", "{item.time}"), Text("text-sm", "{item.title}")), 12);
```

Android 12 and later scroll every item. iOS and macOS draw the first `max` items, which is 8 by default. Buttons inside an item are not supported.
