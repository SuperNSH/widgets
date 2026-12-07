use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::SystemTime;

use nsh_core::prelude::*;
use nsh_engine::{Clock, EngineConfig, Root};
use nsh_testing::Headless;
use nsh_widgets::Store;

static PATH: OnceLock<PathBuf> = OnceLock::new();

fn store() -> Store {
    Store::new(PATH.get_or_init(|| {
        let path = std::env::temp_dir().join(format!("nsh-widgets-rust-app-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        path
    }))
}

#[component]
pub fn TestApp() -> impl IntoElement {
    rust_app::screen(store())
}

#[test]
fn increment_updates_the_store() -> Result<(), String> {
    let config = EngineConfig {
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<TestApp>())
    };
    let mut app = Headless::start(config).map_err(|e| format!("the engine did not start: {e}"))?;
    app.wait_for("count 0")?;

    app.press("id:increment").map_err(|e| e.to_string())?;
    app.wait_for("count 1")?;
    Ok(())
}
