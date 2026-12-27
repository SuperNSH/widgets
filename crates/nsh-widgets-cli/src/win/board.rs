use std::{
    collections::BTreeMap,
    ffi::c_void,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
    time::{Duration, Instant, SystemTime},
};

use anyhow::Context as _;
use serde_json::json;
use windows::{
    Win32::{
        Foundation::CLASS_E_NOAGGREGATION,
        System::Com::{
            CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoRegisterClassObject,
            CoRevokeClassObject, IClassFactory, IClassFactory_Impl, REGCLS_MULTIPLEUSE,
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{BOOL, GUID, HSTRING, IInspectable, IUnknown, Interface, PCWSTR, Ref, implement, w},
};

use super::{
    bindings::{
        IWidgetProvider, IWidgetProvider_Impl, IWidgetProvider2, IWidgetProvider2_Impl, WidgetActionInvokedArgs,
        WidgetContext, WidgetContextChangedArgs, WidgetCustomizationRequestedArgs, WidgetManager, WidgetSize,
        WidgetUpdateRequestOptions,
    },
    card,
    hostfile::{HostFile, HostWidget},
};
use crate::{Args, render::Ctx, source};

const TICK: Duration = Duration::from_secs(1);
const TIME_REFRESH: Duration = Duration::from_secs(10);
const IDLE_EXIT: Duration = Duration::from_secs(60);
const OPTION_VERB: &str = "option:";
const OPEN_VERB: &str = "open:";

type Stamp = [Option<SystemTime>; 2];

struct Pinned {
    kind: String,
    size: &'static str,
    option: Option<String>,
    active: bool,
    customizing: bool,
    sent: Option<(String, Stamp, Instant)>,
}

struct Server {
    host: HostFile,
    root: PathBuf,
}

static SERVER: OnceLock<Server> = OnceLock::new();
static PINNED: Mutex<BTreeMap<String, Pinned>> = Mutex::new(BTreeMap::new());

fn pinned() -> MutexGuard<'static, BTreeMap<String, Pinned>> {
    PINNED.lock().unwrap_or_else(|e| e.into_inner())
}

fn size_name(size: WidgetSize) -> &'static str {
    match size {
        WidgetSize::Small => "small",
        WidgetSize::Large => "large",
        _ => "medium",
    }
}

fn widget<'a>(server: &'a Server, kind: &str) -> Option<&'a HostWidget> {
    server.host.widget(kind)
}

fn note(context: &WidgetContext, state: Option<String>, active: bool) -> windows::core::Result<String> {
    let id = context.Id()?.to_string();
    let kind = context.DefinitionId()?.to_string();
    let size = size_name(context.Size()?);
    let asked = state.filter(|s| !s.is_empty());
    let mut all = pinned();
    let entry = all.entry(id.clone()).or_insert_with(|| Pinned {
        kind: kind.clone(),
        size,
        option: None,
        active,
        customizing: false,
        sent: None,
    });
    entry.size = size;
    entry.active |= active;
    let known = asked.or_else(|| entry.option.clone());
    entry.option = SERVER
        .get()
        .and_then(|s| widget(s, &kind))
        .and_then(|w| w.option(known.as_deref()));
    entry.sent = None;
    Ok(id)
}

fn stamp(root: &Path, kind: &str) -> Stamp {
    let dir = root.join("nsh/widgets").join(kind);
    ["snapshot.json", "data.json"].map(|f| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok())
}

fn render(server: &Server, kind: &str, size: &str, option: Option<&str>, customizing: bool) -> String {
    if customizing && let Some(widget) = widget(server, kind) {
        return card::settings(widget, option.unwrap_or(""));
    }
    let (snapshot, mut data) = source::read_state(&server.root, kind);
    source::overlay(&mut data, option);
    let ctx = Ctx {
        data: &data,
        family: size,
        dark: false,
        now_ms: source::now_ms(),
        clock: source::clock(),
    };
    card::template(snapshot.as_ref(), &ctx)
}

fn send(id: &str, template: &str, state: &str) -> windows::core::Result<()> {
    let options = WidgetUpdateRequestOptions::CreateInstance(&HSTRING::from(id))?;
    options.SetTemplate(&HSTRING::from(template))?;
    options.SetData(&HSTRING::from("{}"))?;
    options.SetCustomState(&HSTRING::from(state))?;
    WidgetManager::GetDefault()?.UpdateWidget(&options)
}

fn push(id: &str, force: bool) {
    let Some(server) = SERVER.get() else { return };
    let Some((kind, size, option, customizing, sent)) = pinned()
        .get(id)
        .map(|p| (p.kind.clone(), p.size, p.option.clone(), p.customizing, p.sent.clone()))
    else {
        return;
    };
    let now = stamp(&server.root, &kind);
    let template = render(server, &kind, size, option.as_deref(), customizing);
    let due = match &sent {
        None => true,
        Some((old, _, _)) if *old == template => false,
        Some((_, seen, at)) => *seen != now || at.elapsed() >= TIME_REFRESH,
    };
    if !due && !force {
        return;
    }
    match send(id, &template, option.as_deref().unwrap_or("")) {
        Ok(()) => {
            if let Some(entry) = pinned().get_mut(id) {
                entry.sent = Some((template, now, Instant::now()));
            }
        }
        Err(e) => eprintln!("error: update widget {id}: {e}"),
    }
}

fn open_url(url: &str) {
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
}

fn invoke(id: &str, verb: &str) {
    let Some(server) = SERVER.get() else { return };
    let Some(kind) = pinned().get(id).map(|p| p.kind.clone()) else {
        return;
    };
    if let Some(url) = verb.strip_prefix(OPEN_VERB) {
        open_url(url);
        return;
    }
    if let Some(value) = verb.strip_prefix(OPTION_VERB) {
        let chosen = widget(server, &kind).and_then(|w| w.option(Some(value)));
        if let Some(entry) = pinned().get_mut(id) {
            entry.option = chosen;
            entry.customizing = false;
        }
    } else if let Err(e) = source::apply_action(&server.root, &kind, verb) {
        eprintln!("error: {e:#}");
    }
    push(id, true);
}

#[implement(IWidgetProvider, IWidgetProvider2)]
struct Provider;

impl IWidgetProvider_Impl for Provider_Impl {
    fn CreateWidget(&self, context: Ref<'_, WidgetContext>) -> windows::core::Result<()> {
        let id = note(context.ok()?, None, false)?;
        push(&id, true);
        Ok(())
    }

    fn DeleteWidget(&self, id: &HSTRING, _state: &HSTRING) -> windows::core::Result<()> {
        pinned().remove(&id.to_string());
        Ok(())
    }

    fn OnActionInvoked(&self, args: Ref<'_, WidgetActionInvokedArgs>) -> windows::core::Result<()> {
        let args = args.ok()?;
        let state = args.CustomState()?.to_string();
        let id = note(&args.WidgetContext()?, Some(state), true)?;
        invoke(&id, &args.Verb()?.to_string());
        Ok(())
    }

    fn OnWidgetContextChanged(&self, args: Ref<'_, WidgetContextChangedArgs>) -> windows::core::Result<()> {
        let id = note(&args.ok()?.WidgetContext()?, None, true)?;
        push(&id, true);
        Ok(())
    }

    fn Activate(&self, context: Ref<'_, WidgetContext>) -> windows::core::Result<()> {
        let id = note(context.ok()?, None, true)?;
        push(&id, true);
        Ok(())
    }

    fn Deactivate(&self, id: &HSTRING) -> windows::core::Result<()> {
        if let Some(entry) = pinned().get_mut(&id.to_string()) {
            entry.active = false;
        }
        Ok(())
    }
}

impl IWidgetProvider2_Impl for Provider_Impl {
    fn OnCustomizationRequested(&self, args: Ref<'_, WidgetCustomizationRequestedArgs>) -> windows::core::Result<()> {
        let args = args.ok()?;
        let state = args.CustomState()?.to_string();
        let id = note(&args.WidgetContext()?, Some(state), true)?;
        if let Some(entry) = pinned().get_mut(&id) {
            entry.customizing = true;
        }
        push(&id, true);
        Ok(())
    }
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let provider: IWidgetProvider = Provider.into();
        // SAFETY: COM passes valid iid and object pointers.
        unsafe { provider.query(iid, object) }.ok()
    }

    fn LockServer(&self, _lock: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

fn restore() {
    let infos = match WidgetManager::GetDefault().and_then(|m| m.GetWidgetInfos()) {
        Ok(infos) => infos,
        Err(e) => {
            eprintln!("error: read the pinned widgets: {e}");
            return;
        }
    };
    for info in infos.iter().flatten() {
        let state = info.CustomState().ok().map(|s| s.to_string());
        let noted = info
            .WidgetContext()
            .and_then(|c| note(&c, state, c.IsActive().unwrap_or(false)));
        if let Ok(id) = noted {
            push(&id, true);
        }
    }
}

fn class_id(host: &HostFile) -> anyhow::Result<GUID> {
    let clsid = host
        .clsid
        .as_deref()
        .context("host.json has no widget provider id: package the app with nsh-widgets msix")?;
    Ok(GUID::try_from(clsid)?)
}

fn host() -> anyhow::Result<HostFile> {
    HostFile::beside_exe().context("no host.json beside this program: it runs from a packaged app")
}

fn serve() -> anyhow::Result<()> {
    let host = host()?;
    let clsid = class_id(&host)?;
    let root = source::group_root(&host.group)?;
    let _ = SERVER.set(Server { host, root });
    // SAFETY: called once, before any COM use on this thread.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
    let factory: IClassFactory = Factory.into();
    // SAFETY: the factory lives until it is revoked below.
    let cookie = unsafe { CoRegisterClassObject(&clsid, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE) }?;
    restore();
    let mut idle = Instant::now();
    loop {
        std::thread::sleep(TICK);
        let (ids, empty): (Vec<String>, bool) = {
            let all = pinned();
            let ids = all.iter().filter(|(_, p)| p.active).map(|(id, _)| id.clone()).collect();
            (ids, all.is_empty())
        };
        for id in ids {
            push(&id, false);
        }
        if !empty {
            idle = Instant::now();
        } else if idle.elapsed() >= IDLE_EXIT {
            break;
        }
    }
    // SAFETY: cookie came from CoRegisterClassObject.
    unsafe { CoRevokeClassObject(cookie) }?;
    Ok(())
}

fn probe(out: &Path) -> anyhow::Result<()> {
    let clsid = class_id(&host()?)?;
    // SAFETY: called once, before any COM use on this thread.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
    let provider = (|| -> windows::core::Result<()> {
        // SAFETY: creates the packaged class in its own process.
        let provider: IWidgetProvider = unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) }?;
        provider.Deactivate(&HSTRING::from("nsh-widgets-check"))?;
        provider.cast::<IWidgetProvider2>()?;
        Ok(())
    })();
    let runtime = WidgetUpdateRequestOptions::CreateInstance(&HSTRING::from("nsh-widgets-check"))
        .and_then(|o| o.SetTemplate(&HSTRING::from("{}")));
    let class = windows::core::factory::<WidgetManager, IInspectable>();
    let manager = WidgetManager::GetDefault();
    let found = if manager.is_ok() {
        "GetWidgetInfos"
    } else {
        "GetDefault"
    };
    let widgets = manager.and_then(|m| m.GetWidgetInfos()).map(|a| a.len());
    let text = |e: windows::core::Error| format!("error: {e}");
    let report = json!({
        "provider": provider.map_or_else(text, |()| "ok".into()),
        "runtime": runtime.map_or_else(text, |()| "ok".into()),
        "managerClass": class.map_or_else(text, |_| "ok".into()),
        "widgetManager": widgets.map_or_else(|e| format!("error at {found}: {e}"), |n| format!("ok: {n} pinned")),
    });
    std::fs::write(out, format!("{report}\n"))?;
    Ok(())
}

pub fn run(args: &Args) -> anyhow::Result<()> {
    match &args.out {
        Some(out) => probe(out),
        None => serve(),
    }
}
