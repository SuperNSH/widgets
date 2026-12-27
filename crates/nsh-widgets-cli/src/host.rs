use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use serde_json::{Value, json};

use crate::{Args, config::WidgetKind};

const COMMON: &str = include_str!("../js/common.js");
pub const ST: &str = include_str!("../js/st.js");
pub const GTK: &str = include_str!("../js/gtk.js");

pub struct Host {
    pub kind: String,
    pub store: String,
    pub source: Vec<String>,
    pub command: String,
    pub title: String,
    pub description: String,
}

impl Host {
    pub fn read(args: &Args, what: &str) -> anyhow::Result<Host> {
        let kind = args
            .kind
            .as_deref()
            .with_context(|| format!("{what} needs a widget kind: nsh-widgets {what} KIND --group NAME"))?;
        if !crate::config::valid_kind(kind) {
            bail!("{kind:?} is not a widget kind");
        }
        let (store, source) = match (&args.group, &args.source.dir) {
            (Some(g), _) => (g.clone(), vec!["--group".into(), g.clone()]),
            (None, Some(d)) => ("local".into(), vec!["--dir".into(), d.to_string_lossy().into_owned()]),
            _ => bail!("{what} needs --group NAME (as the app's Widgets.configure(NAME)) or --dir ROOT"),
        };
        let command = match &args.exe {
            Some(c) => c.clone(),
            None => std::env::current_exe()
                .context("the nsh-widgets path")?
                .to_string_lossy()
                .into_owned(),
        };
        let widgets = crate::config::Config::read(&args.app.join("widgets.json")).ok();
        let w = widgets.as_ref().and_then(|c| c.widgets.iter().find(|w| w.kind == kind));
        let mut source = source;
        if let Some(value) = option(args, w, kind)? {
            source.extend(["--option".into(), value]);
        }
        let title = w.map(|w| w.name.clone()).unwrap_or_else(|| kind.to_owned());
        let description = w
            .map(|w| w.description.clone())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| title.clone());
        Ok(Host {
            kind: kind.to_owned(),
            store,
            source,
            command,
            title,
            description,
        })
    }

    pub fn uuid(&self) -> String {
        let safe = self
            .store
            .replace(|c: char| !c.is_ascii_alphanumeric() && c != '.', "-");
        format!("{safe}.{}@widgets.supernsh.dev", self.kind.to_lowercase())
    }

    pub fn config(&self) -> Value {
        json!({ "kind": self.kind, "command": self.command, "source": self.source })
    }

    pub fn write(&self, args: &Args, host: &str, files: &[(&str, String)]) -> anyhow::Result<PathBuf> {
        let out = match &args.out {
            Some(o) => o.clone(),
            None => Path::new(".nsh-widgets").join(host).join(self.uuid()),
        };
        std::fs::create_dir_all(&out)?;
        for (name, text) in files {
            std::fs::write(out.join(name), text)?;
        }
        println!("wrote {}", out.display());
        Ok(out)
    }
}

pub fn option(args: &Args, widget: Option<&WidgetKind>, kind: &str) -> anyhow::Result<Option<String>> {
    let values = widget.and_then(|w| w.options.as_ref()).map(|o| &o.values);
    match &args.option {
        Some(asked) if widget.is_some() && !values.is_some_and(|v| v.contains(asked)) => {
            bail!("--option {asked}: {kind} has no such option")
        }
        Some(asked) => Ok(Some(asked.clone())),
        None => Ok(values.and_then(|v| v.first().cloned())),
    }
}

pub fn pretty(v: &Value) -> String {
    format!("{v:#}\n")
}

pub fn with_renderer(script: &str, renderer: &str) -> String {
    script.replace("//@RENDERER@", &format!("{COMMON}\n{renderer}"))
}
