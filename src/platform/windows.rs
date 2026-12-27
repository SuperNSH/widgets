use std::{
    io::{BufRead as _, BufReader},
    os::windows::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

use serde_json::Value;

use crate::WidgetError;

const HOST: &str = "nsh-widgets-host.exe";
const BUNDLED: &str = r"nsh\assets\.nsh-widgets\windows";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ANSWER: Duration = Duration::from_secs(10);

fn app_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

pub(super) fn bundled_group() -> Option<String> {
    let text = std::fs::read_to_string(app_dir()?.join(BUNDLED).join("host.json")).ok()?;
    let host: Value = serde_json::from_str(&text).ok()?;
    host.get("group")?.as_str().map(str::to_owned)
}

fn host() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("NSH_WIDGETS_HOST") {
        return Some(PathBuf::from(path)).filter(|p| p.is_file());
    }
    let beside = app_dir().into_iter().flat_map(|d| [d.join(BUNDLED), d]);
    let path = std::env::var_os("PATH").unwrap_or_default();
    beside
        .chain(std::env::split_paths(&path))
        .map(|d| d.join(HOST))
        .find(|p| p.is_file())
}

pub(super) fn window(root: &str, kind: &str, close: bool) -> Result<(), WidgetError> {
    let io = |e: std::io::Error| WidgetError::Io(e.to_string());
    let mut command = Command::new(host().ok_or(WidgetError::NoWidgetHost)?);
    command
        .args(["window", kind, "--dir", root, "--ready"])
        .args(close.then_some("--close"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = command.spawn().map_err(io)?;
    let out = child
        .stdout
        .take()
        .ok_or_else(|| WidgetError::Io("no pipe to the widget window helper".into()))?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let read = BufReader::new(out).read_line(&mut line).map(|_| line);
        let _ = sender.send(read);
    });
    match receiver.recv_timeout(ANSWER) {
        Ok(Ok(line)) if line.trim() == "ready" => Ok(()),
        Ok(Ok(line)) if !line.trim().is_empty() => Err(WidgetError::Io(line.trim().to_owned())),
        Ok(Ok(_)) => Err(WidgetError::Io(
            "the widget window helper stopped without an answer".into(),
        )),
        Ok(Err(e)) => Err(io(e)),
        Err(_) => {
            let _ = child.kill();
            Err(WidgetError::Io(
                "the widget window helper did not answer in 10 seconds".into(),
            ))
        }
    }
}
