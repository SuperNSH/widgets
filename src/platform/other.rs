use std::path::PathBuf;

use crate::WidgetError;

pub(crate) fn root(group: Option<String>) -> Result<String, WidgetError> {
    if let Ok(dir) = std::env::var("NSH_WIDGETS_DIR") {
        return Ok(dir);
    }
    #[cfg(windows)]
    let group = group.or_else(super::windows::bundled_group);
    let group = group.ok_or(WidgetError::NoGroupConfigured)?;
    let base = data_home().ok_or(WidgetError::Unsupported)?;
    Ok(base.join("nsh-widgets").join(group).to_string_lossy().into_owned())
}

fn data_home() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        var("LOCALAPPDATA")
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
    }
}

#[cfg(windows)]
pub(crate) fn window(kind: &str, group: Option<String>, close: bool) -> Result<(), WidgetError> {
    super::windows::window(&root(group)?, kind, close)
}

#[cfg(not(windows))]
pub(crate) fn window(_kind: &str, _group: Option<String>, _close: bool) -> Result<(), WidgetError> {
    Err(WidgetError::Unsupported)
}

pub(crate) fn reload(_kind: &str) -> Result<(), WidgetError> {
    Ok(())
}

pub(crate) fn observe(_group: Option<String>) {}

pub(crate) fn change_count() -> i64 {
    0
}

pub(crate) fn activity_start(_kind: &str, _data: &str) -> Result<(), WidgetError> {
    Err(WidgetError::Unsupported)
}

pub(crate) fn activity_update(_kind: &str, _data: &str) -> Result<(), WidgetError> {
    Err(WidgetError::Unsupported)
}

pub(crate) fn activity_end(_kind: &str) -> Result<(), WidgetError> {
    Err(WidgetError::Unsupported)
}
