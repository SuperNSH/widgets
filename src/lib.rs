use std::sync::Mutex;

use nsh_core::prelude::*;
use serde_json::Value;

mod platform;
pub mod store;

pub use store::Store;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WidgetError {
    #[error("\"{0}\" is not a widget kind (a letter, then letters, digits, _ or -)")]
    InvalidKind(String),
    #[error("\"{0}\" is not a widget action (inc:key, dec:key or toggle:key)")]
    InvalidAction(String),
    #[error("{0}")]
    InvalidJson(String),
    #[error("the app cannot open the App Group \"{0}\": is it in the app's entitlements? Run nsh-widgets build")]
    NoAppGroup(String),
    #[error("no App Group set: run nsh-widgets build, or call configure(group)")]
    NoGroupConfigured,
    #[error("{0}")]
    Io(String),
    #[error("widgets are not available on this platform")]
    Unsupported,
    #[error("Live Activities are turned off for this app in Settings")]
    ActivitiesDisabled,
    #[error("no Live Activity of kind \"{0}\" is running")]
    NoActivity(String),
    #[error(
        "ActivityKit refused to start the Live Activity: is the kind listed under \"activities\" in widgets.json, and was nsh-widgets build run?"
    )]
    ActivityRefused,
    #[error("no widget window helper (nsh-widgets-host.exe): run nsh-widgets build on Windows before nsh package")]
    NoWidgetHost,
}

impl WidgetError {
    pub fn code(&self) -> &'static str {
        match self {
            WidgetError::InvalidKind(_) => "invalid_kind",
            WidgetError::InvalidAction(_) => "invalid_action",
            WidgetError::InvalidJson(_) => "invalid_json",
            WidgetError::NoAppGroup(_) => "no_app_group",
            WidgetError::NoGroupConfigured => "no_group_configured",
            WidgetError::Io(_) => "io",
            WidgetError::Unsupported => "unsupported",
            WidgetError::ActivitiesDisabled => "activities_disabled",
            WidgetError::NoActivity(_) => "no_activity",
            WidgetError::ActivityRefused => "activity_refused",
            WidgetError::NoWidgetHost => "no_widget_host",
        }
    }
}

static GROUP: Mutex<Option<String>> = Mutex::new(None);

pub fn configure(group: impl Into<String>) {
    *GROUP.lock().unwrap_or_else(|e| e.into_inner()) = Some(group.into());
}

fn group() -> Option<String> {
    GROUP.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn store() -> Result<Store, WidgetError> {
    platform::root(group()).map(Store::new)
}

pub fn set_ui(kind: &str, snapshot: &Value) -> Result<(), WidgetError> {
    store()?.set_ui(kind, snapshot)?;
    platform::reload(kind)
}

pub fn set_data(kind: &str, data: &Value) -> Result<(), WidgetError> {
    store()?.set_data(kind, data)?;
    platform::reload(kind)
}

pub fn update_data(kind: &str, patch: &Value) -> Result<Value, WidgetError> {
    let data = store()?.update_data(kind, patch)?;
    platform::reload(kind)?;
    Ok(data)
}

pub fn data(kind: &str) -> Result<Value, WidgetError> {
    store()?.data(kind)
}

pub fn take_actions() -> Result<Vec<Value>, WidgetError> {
    store()?.take_actions()
}

pub fn reload(kind: &str) -> Result<(), WidgetError> {
    store::check_kind(kind)?;
    platform::reload(kind)
}

pub fn start_activity(kind: &str, data: &Value) -> Result<(), WidgetError> {
    store::check_kind(kind)?;
    if !data.is_object() {
        return Err(WidgetError::InvalidJson("activity data must be a JSON object".into()));
    }
    platform::activity_start(kind, &data.to_string())
}

pub fn update_activity(kind: &str, data: &Value) -> Result<(), WidgetError> {
    store::check_kind(kind)?;
    if !data.is_object() {
        return Err(WidgetError::InvalidJson("activity data must be a JSON object".into()));
    }
    platform::activity_update(kind, &data.to_string())
}

pub fn end_activity(kind: &str) -> Result<(), WidgetError> {
    store::check_kind(kind)?;
    platform::activity_end(kind)
}

pub fn open_window(kind: &str) -> Result<(), WidgetError> {
    store::check_kind(kind)?;
    platform::window(kind, group(), false)
}

pub fn close_window(kind: &str) -> Result<(), WidgetError> {
    store::check_kind(kind)?;
    platform::window(kind, group(), true)
}

pub async fn next_change(kind: &str) -> Result<Value, WidgetError> {
    let store = store()?;
    store::check_kind(kind)?;
    platform::observe(group());
    let seen = (store.change_token(kind), platform::change_count());
    loop {
        timer(std::time::Duration::from_millis(250)).await;
        if (store.change_token(kind), platform::change_count()) != seen {
            return store.data(kind);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn off_thread(f: impl FnOnce() -> Result<(), WidgetError> + Send + 'static) -> Result<(), WidgetError> {
    blocking(f).await.map_err(|e| WidgetError::Io(e.to_string()))?
}

#[cfg(target_arch = "wasm32")]
async fn off_thread(f: impl FnOnce() -> Result<(), WidgetError>) -> Result<(), WidgetError> {
    f()
}

fn js(result: Result<impl ToString, WidgetError>) -> Result<String, String> {
    result.map(|v| v.to_string()).map_err(|e| format!("{}: {e}", e.code()))
}

fn parse(json: &str) -> Result<Value, WidgetError> {
    serde_json::from_str(json).map_err(|e| WidgetError::InvalidJson(e.to_string()))
}

#[module]
pub struct NativeWidgets;

#[module]
impl NativeWidgets {
    pub fn configure(group: String) {
        configure(group);
    }

    pub fn set_ui(kind: String, json: String) -> Result<String, String> {
        js(parse(&json).and_then(|v| set_ui(&kind, &v)).map(|()| "null"))
    }

    pub fn set_data(kind: String, json: String) -> Result<String, String> {
        js(parse(&json).and_then(|v| set_data(&kind, &v)).map(|()| "null"))
    }

    pub fn update_data(kind: String, json: String) -> Result<String, String> {
        js(parse(&json).and_then(|v| update_data(&kind, &v)))
    }

    pub fn data(kind: String) -> Result<String, String> {
        js(data(&kind))
    }

    pub fn take_actions() -> Result<String, String> {
        js(take_actions().map(Value::from))
    }

    pub fn reload(kind: String) -> Result<String, String> {
        js(reload(&kind).map(|()| "null"))
    }

    pub fn start_activity(kind: String, json: String) -> Result<String, String> {
        js(parse(&json).and_then(|v| start_activity(&kind, &v)).map(|()| "null"))
    }

    pub fn update_activity(kind: String, json: String) -> Result<String, String> {
        js(parse(&json).and_then(|v| update_activity(&kind, &v)).map(|()| "null"))
    }

    pub fn end_activity(kind: String) -> Result<String, String> {
        js(end_activity(&kind).map(|()| "null"))
    }

    pub async fn next_change(kind: String) -> Result<String, String> {
        js(next_change(&kind).await)
    }

    pub async fn open_window(kind: String) -> Result<String, String> {
        js(off_thread(move || open_window(&kind)).await.map(|()| "null"))
    }

    pub async fn close_window(kind: String) -> Result<String, String> {
        js(off_thread(move || close_window(&kind)).await.map(|()| "null"))
    }
}

#[native_module("nsh-widgets/native")]
fn native(registry: &mut Registry) {
    registry.module::<NativeWidgets>();
}
