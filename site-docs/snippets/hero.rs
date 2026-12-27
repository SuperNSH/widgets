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
