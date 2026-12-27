use std::{
    cell::RefCell,
    collections::HashMap,
    io::Write as _,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context as _, bail};
use serde_json::{Value, json};
use windows::{
    Win32::{
        Foundation::{
            APPMODEL_ERROR_NO_PACKAGE, COLORREF, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, GetLastError, HINSTANCE, HWND,
            LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
        },
        Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, MONITOR_DEFAULTTONULL, MonitorFromPoint},
        Storage::Packaging::Appx::GetCurrentPackageFullName,
        System::{
            LibraryLoader::GetModuleHandleW,
            Registry::{
                HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
                RegSetKeyValueW,
            },
            Threading::CreateMutexW,
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext},
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            Shell::ShellExecuteW,
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

use super::{
    hostfile::{HostFile, HostWidget},
    layout::{Scene, View, layout},
    manifest,
    paint::{Bitmap, Painter},
};
use crate::{
    Args,
    config::{Config, valid_kind},
    source,
};

const CLASS: PCWSTR = w!("NshWidgetWindow");
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const THEME_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
const TICK_MS: u32 = 500;
const DRAG_SLOP: i32 = 4;
const WHEEL_STEP: f32 = 40.0;
const CLOSE_WAIT: Duration = Duration::from_secs(5);
const MENU_STARTUP: usize = 1;
const MENU_CLOSE: usize = 2;
const MENU_OPTION: usize = 100;

struct Target {
    root: PathBuf,
    widget: HostWidget,
    family: &'static str,
}

struct Drag {
    cursor: POINT,
    origin: POINT,
    moved: bool,
}

struct State {
    painter: Painter,
    target: Target,
    anchor: String,
    margin: [i32; 2],
    option: Option<String>,
    position: Option<(i32, i32)>,
    scroll: HashMap<usize, f32>,
    drawn: Option<(Scene, f32, (i32, i32))>,
    drag: Option<Drag>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

fn family(name: &str) -> anyhow::Result<&'static str> {
    match name {
        "small" => Ok("small"),
        "medium" => Ok("medium"),
        "large" => Ok("large"),
        other => bail!("--family {other}: use small, medium or large"),
    }
}

fn target(args: &Args) -> anyhow::Result<Target> {
    let kind = args
        .kind
        .clone()
        .context("window needs a widget kind: nsh-widgets window KIND --group NAME")?;
    if !valid_kind(&kind) {
        bail!("{kind:?} is not a widget kind");
    }
    let host = HostFile::beside_exe();
    let root = match (source::store_root(args), &host) {
        (Ok(root), _) => root,
        (Err(_), Some(host)) => source::group_root(&host.group)?,
        (Err(e), None) => return Err(e),
    };
    let widget = host
        .and_then(|h| h.widget(&kind).cloned())
        .or_else(|| {
            let config = Config::read(&args.app.join("widgets.json")).ok()?;
            HostFile::from_config(&config, "").widget(&kind).cloned()
        })
        .unwrap_or_else(|| HostWidget {
            name: kind.clone(),
            families: vec!["medium".into()],
            kind,
            ..Default::default()
        });
    let family = match &args.family {
        Some(name) => family(name)?,
        None => widget.family(),
    };
    Ok(Target {
        root: std::path::absolute(root)?,
        widget,
        family,
    })
}

fn extent(family: &str) -> (f32, f32) {
    match family {
        "small" => (170.0, 170.0),
        "large" => (340.0, 360.0),
        _ => (340.0, 0.0),
    }
}

fn scene(painter: &Painter, target: &Target, option: Option<&str>, scroll: &HashMap<usize, f32>, dark: bool) -> Scene {
    let (snapshot, mut data) = source::read_state(&target.root, &target.widget.kind);
    source::overlay(&mut data, option);
    let clock = source::clock();
    let view = View {
        family: target.family,
        dark,
        now_ms: source::now_ms(),
        clock: &clock,
        scroll,
    };
    layout(snapshot.as_ref(), &data, &view, extent(target.family), painter)
}

fn dark_mode() -> bool {
    let mut light = 1u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: light and size describe a DWORD buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            THEME_KEY,
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    status == ERROR_SUCCESS && light == 0
}

fn packaged() -> bool {
    let mut length = 0u32;
    // SAFETY: a null buffer with length 0 only asks for the size.
    unsafe { GetCurrentPackageFullName(&mut length, None) != APPMODEL_ERROR_NO_PACKAGE }
}

fn startup_value(target: &Target) -> HSTRING {
    let id = manifest::clsid(&target.root.to_string_lossy());
    HSTRING::from(format!("nsh-widgets {} {}", target.widget.kind, &id[..8]))
}

fn startup_enabled(target: &Target) -> bool {
    let mut size = 0u32;
    let value = startup_value(target);
    // SAFETY: only the size is asked for.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            &value,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    status == ERROR_SUCCESS
}

fn set_startup(target: &Target, on: bool) -> anyhow::Result<()> {
    let value = startup_value(target);
    let status = if on {
        let exe = std::env::current_exe()?;
        let command = format!(
            "\"{}\" window {} --dir \"{}\" --family {}",
            exe.display(),
            target.widget.kind,
            target.root.display(),
            target.family
        );
        let wide: Vec<u16> = command.encode_utf16().chain([0]).collect();
        // SAFETY: wide is a null-terminated string of the given byte length.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                &value,
                REG_SZ.0,
                Some(wide.as_ptr().cast()),
                (wide.len() * 2) as u32,
            )
        }
    } else {
        // SAFETY: the strings are null-terminated.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, &value) }
    };
    status.ok()?;
    Ok(())
}

fn saved_path(target: &Target) -> PathBuf {
    target
        .root
        .join("nsh/widgets")
        .join(&target.widget.kind)
        .join("window.json")
}

fn saved(target: &Target) -> Value {
    std::fs::read_to_string(saved_path(target))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}))
}

fn save(state: &State) {
    let path = saved_path(&state.target);
    let mut value = json!({});
    if let Some((x, y)) = state.position {
        value["x"] = json!(x);
        value["y"] = json!(y);
    }
    if let Some(option) = &state.option {
        value["option"] = json!(option);
    }
    if let Some(dir) = path.parent()
        && std::fs::create_dir_all(dir).is_ok()
    {
        let _ = std::fs::write(path, value.to_string());
    }
}

fn work_area() -> RECT {
    let mut area = RECT::default();
    // SAFETY: area receives the primary monitor's work area.
    let found = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if found.is_err() {
        area.right = 1280;
        area.bottom = 720;
    }
    area
}

fn on_screen(x: i32, y: i32) -> bool {
    // SAFETY: any point is valid.
    !unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL) }.is_invalid()
}

fn anchored(anchor: &str, [mx, my]: [i32; 2], scale: f32, width: i32, height: i32) -> (i32, i32) {
    let area = work_area();
    let (mx, my) = ((mx as f32 * scale) as i32, (my as f32 * scale) as i32);
    let x = if anchor.ends_with("left") {
        area.left + mx
    } else {
        area.right - width - mx
    };
    let y = if anchor.starts_with("top") {
        area.top + my
    } else {
        area.bottom - height - my
    };
    (x, y)
}

fn refresh(hwnd: HWND) {
    // SAFETY: hwnd is this thread's window.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let dark = dark_mode();
    let next = with(|state| {
        if state.drag.is_some() {
            return None;
        }
        let scene = scene(
            &state.painter,
            &state.target,
            state.option.as_deref(),
            &state.scroll,
            dark,
        );
        let width = (scene.width * scale).round() as i32;
        let height = (scene.height * scale).round() as i32;
        let position = state
            .position
            .filter(|&(x, y)| on_screen(x + width / 2, y + height / 2))
            .unwrap_or_else(|| anchored(&state.anchor, state.margin, scale, width, height));
        let same = state
            .drawn
            .as_ref()
            .is_some_and(|(s, k, p)| *s == scene && *k == scale && *p == position);
        if same {
            return None;
        }
        let bitmap = Bitmap::new(width, height).ok()?;
        state.painter.draw(&scene, &bitmap, scale).ok()?;
        state.drawn = Some((scene, scale, position));
        Some((bitmap, position))
    });
    let Some(Some((bitmap, (x, y)))) = next else {
        return;
    };
    let position = POINT { x, y };
    let size = SIZE {
        cx: bitmap.width,
        cy: bitmap.height,
    };
    let origin = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    // SAFETY: the bitmap's DC and the structures live across the call.
    let _ = unsafe {
        UpdateLayeredWindow(
            hwnd,
            None,
            Some(&position),
            Some(&size),
            Some(bitmap.dc),
            Some(&origin),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
    };
}

fn perform(hwnd: HWND, action: &str) {
    if let Some(url) = action.strip_prefix("open:") {
        if source::openable(url) {
            // SAFETY: the strings are null-terminated.
            unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    &HSTRING::from(url),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
            };
        }
    } else {
        with(|state| source::apply_action(&state.target.root, &state.target.widget.kind, action).ok());
        refresh(hwnd);
    }
}

fn menu(hwnd: HWND) -> anyhow::Result<()> {
    let Some((values, current, startup)) = with(|s| {
        let startup = (!packaged()).then(|| startup_enabled(&s.target));
        (s.target.widget.options.clone(), s.option.clone(), startup)
    }) else {
        return Ok(());
    };
    let checked = |on: bool| if on { MF_STRING | MF_CHECKED } else { MF_STRING };
    // SAFETY: the menu is destroyed below and the strings outlive the calls.
    let command = unsafe {
        let menu = CreatePopupMenu()?;
        for (i, value) in values.iter().enumerate() {
            let flags = checked(current.as_deref() == Some(value.as_str()));
            AppendMenuW(menu, flags, MENU_OPTION + i, &HSTRING::from(value))?;
        }
        if !values.is_empty() {
            AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?;
        }
        if let Some(on) = startup {
            AppendMenuW(menu, checked(on), MENU_STARTUP, w!("Start with Windows"))?;
        }
        AppendMenuW(menu, MF_STRING, MENU_CLOSE, w!("Close widget"))?;
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor)?;
        let _ = SetForegroundWindow(hwnd);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let command = TrackPopupMenu(menu, flags, cursor.x, cursor.y, None, hwnd, None);
        DestroyMenu(menu)?;
        command.0 as usize
    };
    match command {
        MENU_STARTUP => {
            if let Some(Err(e)) = with(|s| set_startup(&s.target, startup != Some(true))) {
                eprintln!("error: {e:#}");
            }
        }
        // SAFETY: hwnd is this thread's window.
        MENU_CLOSE => unsafe { DestroyWindow(hwnd)? },
        i if i >= MENU_OPTION => {
            with(|s| {
                s.option = values.get(i - MENU_OPTION).cloned();
                s.scroll.clear();
                save(s);
            });
            refresh(hwnd);
        }
        _ => {}
    }
    Ok(())
}

fn point(lparam: LPARAM) -> (i32, i32) {
    let value = lparam.0 as u32;
    (i32::from(value as u16 as i16), i32::from((value >> 16) as u16 as i16))
}

fn window_origin(hwnd: HWND) -> POINT {
    let mut rect = RECT::default();
    // SAFETY: rect is a valid out pointer.
    let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
    POINT {
        x: rect.left,
        y: rect.top,
    }
}

fn cursor() -> POINT {
    let mut at = POINT::default();
    // SAFETY: at is a valid out pointer.
    let _ = unsafe { GetCursorPos(&mut at) };
    at
}

fn press(hwnd: HWND) {
    let drag = Drag {
        cursor: cursor(),
        origin: window_origin(hwnd),
        moved: false,
    };
    with(|s| s.drag = Some(drag));
    // SAFETY: hwnd is this thread's window.
    unsafe { SetCapture(hwnd) };
}

fn drag(hwnd: HWND) {
    let at = cursor();
    let to = with(|s| {
        let drag = s.drag.as_mut()?;
        let (dx, dy) = (at.x - drag.cursor.x, at.y - drag.cursor.y);
        drag.moved |= dx.abs() > DRAG_SLOP || dy.abs() > DRAG_SLOP;
        drag.moved.then_some((drag.origin.x + dx, drag.origin.y + dy))
    });
    if let Some(Some((x, y))) = to {
        // SAFETY: hwnd is this thread's window.
        let _ = unsafe { SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER) };
    }
}

fn release(hwnd: HWND, lparam: LPARAM) {
    let Some(Some(drag)) = with(|s| s.drag.take()) else {
        return;
    };
    // SAFETY: capture was taken in press.
    let _ = unsafe { ReleaseCapture() };
    if drag.moved {
        let at = window_origin(hwnd);
        with(|s| {
            s.position = Some((at.x, at.y));
            s.drawn = None;
            save(s);
        });
        refresh(hwnd);
        return;
    }
    let (x, y) = point(lparam);
    let action = with(|s| {
        let (scene, scale, _) = s.drawn.as_ref()?;
        scene.action_at(x as f32 / scale, y as f32 / scale).map(str::to_owned)
    });
    if let Some(Some(action)) = action {
        perform(hwnd, &action);
    }
}

fn wheel(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) {
    let notches = f32::from((wparam.0 >> 16) as u16 as i16) / WHEEL_DELTA as f32;
    let (x, y) = point(lparam);
    let origin = window_origin(hwnd);
    with(|s| {
        let (scene, scale, _) = s.drawn.as_ref()?;
        let at = ((x - origin.x) as f32 / scale, (y - origin.y) as f32 / scale);
        let list = scene.scroll_at(at.0, at.1)?;
        let offset = s.scroll.entry(list.key).or_insert(0.0);
        *offset = (*offset - notches * WHEEL_STEP).clamp(0.0, list.max);
        Some(())
    });
    refresh(hwnd);
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_WINDOWPOSCHANGING => {
            // SAFETY: for this message lparam points at the WINDOWPOS being applied.
            if let Some(change) = unsafe { (lparam.0 as *mut WINDOWPOS).as_mut() } {
                change.hwndInsertAfter = HWND_BOTTOM;
                change.flags &= !SWP_NOZORDER;
            }
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => press(hwnd),
        WM_MOUSEMOVE => drag(hwnd),
        WM_LBUTTONUP => release(hwnd, lparam),
        WM_CAPTURECHANGED => {
            with(|s| s.drag = None);
        }
        WM_RBUTTONUP => {
            if let Err(e) = menu(hwnd) {
                eprintln!("error: {e:#}");
            }
        }
        WM_MOUSEWHEEL => wheel(hwnd, wparam, lparam),
        WM_TIMER | WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => refresh(hwnd),
        WM_CLOSE => {
            // SAFETY: hwnd is this thread's window.
            let _ = unsafe { DestroyWindow(hwnd) };
        }
        // SAFETY: ends this thread's message loop.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: the arguments are the ones Windows passed.
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}

fn title(target: &Target) -> String {
    format!("nsh-widgets {} {}", target.root.display(), target.widget.kind)
}

fn close(title: &str) -> anyhow::Result<()> {
    let title = HSTRING::from(title);
    // SAFETY: both strings are null-terminated.
    let Ok(hwnd) = (unsafe { FindWindowW(CLASS, &title) }) else {
        return Ok(());
    };
    // SAFETY: posting to another process's window is allowed for WM_CLOSE.
    unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }?;
    let deadline = Instant::now() + CLOSE_WAIT;
    // SAFETY: IsWindow accepts stale handles.
    while unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        if Instant::now() > deadline {
            bail!("the widget window did not close");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn ready(args: &Args) {
    if args.ready {
        let mut out = std::io::stdout();
        let _ = writeln!(out, "ready").and_then(|()| out.flush());
    }
}

fn picture(args: &Args, target: &Target, option: Option<&str>, path: &Path) -> anyhow::Result<()> {
    let painter = Painter::new()?;
    let scene = scene(&painter, target, option, &HashMap::new(), args.dark);
    let bitmap = Bitmap::new(scene.width as i32, scene.height as i32)?;
    painter.draw(&scene, &bitmap, 1.0)?;
    bitmap.save_png(path)?;
    let hits: Vec<Value> = scene
        .hits
        .iter()
        .map(|h| json!({ "x": h.rect.x, "y": h.rect.y, "w": h.rect.w, "h": h.rect.h, "action": h.action }))
        .collect();
    println!(
        "{}",
        json!({ "width": bitmap.width, "height": bitmap.height, "hits": hits })
    );
    Ok(())
}

pub fn screenshot(widget: &HostWidget, path: &Path) -> anyhow::Result<()> {
    let about = if widget.description.is_empty() {
        &widget.name
    } else {
        &widget.description
    };
    let snapshot = json!({ "v": 1, "root": { "t": "col", "style": { "gap": 8, "align": "center" }, "children": [
        { "t": "spacer" },
        { "t": "text", "text": widget.name, "style": { "size": 24, "weight": "bold" } },
        { "t": "text", "text": about, "style": { "size": 13 } },
        { "t": "spacer" },
    ] } });
    let painter = Painter::new()?;
    let view = View {
        family: "medium",
        dark: false,
        now_ms: 0,
        clock: "",
        scroll: &HashMap::new(),
    };
    let scene = layout(Some(&snapshot), &Default::default(), &view, (300.0, 304.0), &painter);
    let bitmap = Bitmap::new(300, 304)?;
    painter.draw(&scene, &bitmap, 1.0)?;
    bitmap.save_png(path)
}

fn open(args: &Args, target: Target) -> anyhow::Result<()> {
    let name = title(&target);
    let mutex = HSTRING::from(format!("nsh-widgets-{}", manifest::clsid(&name)));
    // SAFETY: the name is null-terminated; the handle lives until the process ends.
    unsafe { CreateMutexW(None, false, &mutex) }?;
    // SAFETY: reads the status CreateMutexW left.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        ready(args);
        return Ok(());
    }
    let (anchor, margin) = crate::window::placement(args)?;
    let saved = saved(&target);
    let coordinate = |key: &str| saved.get(key).and_then(Value::as_i64).map(|v| v as i32);
    let asked = args
        .option
        .as_deref()
        .or_else(|| saved.get("option").and_then(Value::as_str));
    let state = State {
        painter: Painter::new()?,
        option: target.widget.option(asked),
        position: coordinate("x").zip(coordinate("y")),
        anchor,
        margin,
        scroll: HashMap::new(),
        drawn: None,
        drag: None,
        target,
    };
    // SAFETY: the class and window use this process's module and a procedure that lives as long as it.
    let hwnd = unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            bail!("register the widget window: {}", windows::core::Error::from_thread());
        }
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            &HSTRING::from(name),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )?
    };
    STATE.with(|s| *s.borrow_mut() = Some(state));
    refresh(hwnd);
    // SAFETY: hwnd was just created on this thread.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), 1, TICK_MS, None);
    }
    ready(args);
    let mut message = MSG::default();
    // SAFETY: message is a valid out pointer for this thread's queue.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: message was filled by GetMessageW.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

pub fn run(args: &Args) -> anyhow::Result<()> {
    // SAFETY: called before any window exists; it fails harmlessly if already set.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let target = target(args)?;
    if let Some(value) = &args.option
        && !target.widget.options.contains(value)
    {
        bail!("--option {value}: {} has no such option", target.widget.kind);
    }
    if args.close {
        close(&title(&target))?;
        ready(args);
        return Ok(());
    }
    if let Some(path) = &args.png {
        let option = target.widget.option(args.option.as_deref());
        return picture(args, &target, option.as_deref(), path);
    }
    open(args, target)
}
