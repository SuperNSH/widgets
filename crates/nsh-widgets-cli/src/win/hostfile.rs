use std::path::{Path, PathBuf};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::config::{App, Config, LOCK_SCREEN};

pub const FILE: &str = "host.json";
pub const EXE: &str = "nsh-widgets-host.exe";
pub const DIR: &str = ".nsh-widgets/windows";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HostFile {
    pub group: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clsid: Option<String>,
    #[serde(default)]
    pub widgets: Vec<HostWidget>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostWidget {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub families: Vec<String>,
    #[serde(default)]
    pub option_title: String,
    #[serde(default)]
    pub options: Vec<String>,
}

impl HostWidget {
    pub fn sizes(&self) -> Vec<&'static str> {
        let has = |f: &str| self.families.iter().any(|w| w == f);
        let mut sizes = Vec::new();
        if has("small") {
            sizes.push("small");
        }
        if has("medium") {
            sizes.push("medium");
        }
        if has("large") || has("extraLarge") {
            sizes.push("large");
        }
        sizes
    }

    #[cfg(any(windows, test))]
    pub fn family(&self) -> &'static str {
        let sizes = self.sizes();
        match sizes.first() {
            Some(first) if !sizes.contains(&"medium") => first,
            _ => "medium",
        }
    }

    #[cfg(any(windows, test))]
    pub fn option(&self, asked: Option<&str>) -> Option<String> {
        asked
            .filter(|a| self.options.iter().any(|o| o == a))
            .map(str::to_owned)
            .or_else(|| self.options.first().cloned())
    }
}

impl HostFile {
    pub fn from_config(config: &Config, app: &str) -> HostFile {
        let widgets = config
            .widgets
            .iter()
            .filter(|w| w.families.iter().any(|f| !LOCK_SCREEN.contains(&f.as_str())))
            .map(|w| HostWidget {
                kind: w.kind.clone(),
                name: w.name.clone(),
                description: w.description.clone(),
                families: w.families.clone(),
                option_title: w.options.as_ref().map(|o| o.title.clone()).unwrap_or_default(),
                options: w.options.as_ref().map(|o| o.values.clone()).unwrap_or_default(),
            })
            .collect();
        HostFile {
            group: config.app_group.clone(),
            name: app.to_owned(),
            clsid: None,
            widgets,
        }
    }

    pub fn read(path: &Path) -> anyhow::Result<HostFile> {
        let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| path.display().to_string())
    }

    pub fn write(&self, path: &Path) -> anyhow::Result<()> {
        std::fs::write(path, serde_json::to_string_pretty(self)? + "\n")
            .with_context(|| format!("write {}", path.display()))
    }

    #[cfg(windows)]
    pub fn beside_exe() -> Option<HostFile> {
        let exe = std::env::current_exe().ok()?;
        HostFile::read(&exe.with_file_name(FILE)).ok()
    }

    #[cfg(any(windows, test))]
    pub fn widget(&self, kind: &str) -> Option<&HostWidget> {
        self.widgets.iter().find(|w| w.kind == kind)
    }
}

pub fn host_exe(asked: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = asked {
        return Some(path.to_owned());
    }
    if !cfg!(windows) {
        return None;
    }
    let path = std::env::current_exe().ok()?.with_file_name(EXE);
    path.is_file().then_some(path)
}

pub fn build(app_dir: &Path, app: &App, config: &Config, exe: &Path) -> anyhow::Result<PathBuf> {
    let out = app_dir.join(DIR);
    std::fs::create_dir_all(&out)?;
    std::fs::copy(exe, out.join(EXE)).with_context(|| format!("copy {}", exe.display()))?;
    HostFile::from_config(config, &app.name).write(&out.join(FILE))?;
    Ok(out)
}
