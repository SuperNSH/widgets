use std::collections::HashMap;

use serde_json::{Value, json};

use super::{
    card,
    hostfile::{self, HostFile, HostWidget},
    layout::{self, Item, Measure, Scene, View},
    manifest, package,
};
use crate::{
    config::{App, Config},
    nshjson,
    render::Ctx,
    source,
};

struct Half;

impl Measure for Half {
    fn text(&self, text: &str, size: f32, _weight: u16) -> (f32, f32) {
        (text.chars().count() as f32 * size / 2.0, size * 1.25)
    }
}

fn draw(snapshot: Value, data: Value, family: &str, size: (f32, f32), scroll: &HashMap<usize, f32>) -> Scene {
    let view = View {
        family,
        dark: false,
        now_ms: 0,
        clock: "09:30",
        scroll,
    };
    layout::layout(Some(&snapshot), data.as_object().unwrap(), &view, size, &Half)
}

fn texts(scene: &Scene) -> Vec<&str> {
    scene
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn center(scene: &Scene, action: &str) -> (f32, f32) {
    let hit = scene.hits.iter().find(|h| h.action == action).unwrap();
    (hit.rect.x + hit.rect.w / 2.0, hit.rect.y + hit.rect.h / 2.0)
}

fn counter() -> Value {
    json!({ "v": 1, "url": "demo://counter", "root": { "t": "col", "style": { "gap": 8 }, "children": [
        { "t": "text", "text": "Count {count}", "style": { "size": 20 } },
        { "t": "text", "text": "not on small", "style": { "hide": ["small"] } },
        { "t": "clock" },
        { "t": "row", "children": [
            { "t": "button", "text": "-", "action": "dec:count" },
            { "t": "spacer" },
            { "t": "button", "text": "+", "action": "inc:count" },
        ] },
    ] } })
}

#[test]
fn the_window_lays_out_buttons_and_the_widget_url() {
    let scene = draw(
        counter(),
        json!({ "count": 5 }),
        "small",
        (170.0, 170.0),
        &HashMap::new(),
    );
    assert_eq!((scene.width, scene.height), (170.0, 170.0));
    assert_eq!(texts(&scene), ["Count 5", "09:30", "-", "+"]);
    for action in ["inc:count", "dec:count"] {
        let (x, y) = center(&scene, action);
        assert_eq!(scene.action_at(x, y), Some(action));
    }
    assert!(
        center(&scene, "inc:count").0 > 140.0,
        "the spacer pushes + to the right"
    );
    assert_eq!(scene.action_at(2.0, 2.0), Some("open:demo://counter"));
    assert_eq!(scene.action_at(200.0, 2.0), None);
    let medium = draw(
        counter(),
        json!({ "count": 5 }),
        "medium",
        (340.0, 0.0),
        &HashMap::new(),
    );
    assert!(texts(&medium).contains(&"not on small"));
    assert!(medium.height < 170.0, "a medium widget is as tall as its content");
}

#[test]
fn a_long_list_scrolls_inside_its_box() {
    let snapshot = json!({ "v": 1, "root": { "t": "list", "key": "items", "max": 20, "children": [
        { "t": "toggle", "text": "{item.name}", "key": "done", "action": "toggle:done" },
    ] } });
    let items: Vec<Value> = (0..20).map(|i| json!({ "name": format!("n{i}") })).collect();
    let data = json!({ "items": items });
    let top = draw(snapshot.clone(), data.clone(), "large", (340.0, 360.0), &HashMap::new());
    let list = top.scrolls.first().unwrap().clone();
    assert!(list.max > 0.0);
    assert!(
        top.hits
            .iter()
            .all(|h| h.rect.y + h.rect.h <= list.rect.y + list.rect.h + 0.01)
    );
    assert_eq!(
        top.scroll_at(list.rect.x + 1.0, list.rect.y + 1.0).map(|s| s.key),
        Some(list.key)
    );
    let moved = draw(
        snapshot,
        data,
        "large",
        (340.0, 360.0),
        &HashMap::from([(list.key, 10_000.0)]),
    );
    let ys = |s: &Scene| -> Vec<f32> {
        s.items
            .iter()
            .filter_map(|i| match i {
                Item::Text { rect, text, .. } if text == "n19" => Some(rect.y),
                _ => None,
            })
            .collect()
    };
    assert!(ys(&top)[0] > list.rect.y + list.rect.h);
    assert!(
        ys(&moved)[0] < list.rect.y + list.rect.h,
        "scrolling stops at the last row"
    );
}

#[test]
fn a_toggle_without_an_action_toggles_its_key_and_strikes_when_on() {
    let snapshot = json!({ "v": 1, "root": { "t": "toggle", "text": "Ship", "key": "t1" } });
    let scene = draw(snapshot, json!({ "t1": true }), "medium", (340.0, 0.0), &HashMap::new());
    assert_eq!(scene.hits[0].action, "toggle:t1");
    assert!(scene.items.iter().any(|i| matches!(i, Item::Text { strike: true, .. })));
}

#[test]
fn an_unpublished_widget_says_to_open_the_app() {
    let view = View {
        family: "medium",
        dark: true,
        now_ms: 0,
        clock: "",
        scroll: &HashMap::new(),
    };
    let scene = layout::layout(None, &Default::default(), &view, (340.0, 0.0), &Half);
    assert_eq!(texts(&scene), ["Open the app to set up this widget"]);
}

#[test]
fn widget_colors_are_six_hex_digits() {
    assert_eq!(layout::hex("#ff0000"), Some([1.0, 0.0, 0.0, 1.0]));
    for bad in ["ff0000", "#fff", "#gg0000", "#ééé"] {
        assert_eq!(layout::hex(bad), None, "{bad}");
    }
}

fn template(snapshot: &Value, data: Value, family: &str) -> Value {
    let data = data.as_object().unwrap().clone();
    let ctx = Ctx {
        data: &data,
        family,
        dark: false,
        now_ms: 0,
        clock: "09:30".into(),
    };
    serde_json::from_str(&card::template(Some(snapshot), &ctx)).unwrap()
}

#[test]
fn the_card_has_a_light_and_a_dark_tree_with_verbs() {
    let snapshot = json!({ "v": 1, "url": "demo://x", "root": { "t": "col", "style": { "bg": ["#ffffff", "#000000"] }, "children": [
        { "t": "text", "text": "Hi {who}" },
        { "t": "row", "children": [{ "t": "button", "text": "Add", "action": "inc:n" }] },
        { "t": "progress", "key": "p" },
    ] } });
    let card = template(&snapshot, json!({ "who": "${data}", "p": 0.5 }), "medium");
    assert_eq!(card["version"], "1.6");
    assert_eq!(card["selectAction"]["verb"], "open:demo://x");
    let body = card["body"].as_array().unwrap();
    assert_eq!(body.len(), 2);
    assert_eq!(body[1]["$when"], "${$host.hostTheme == \"dark\"}");
    let root = &body[0]["items"][0];
    assert!(
        root["backgroundImage"]["url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    assert_eq!(root["items"][0]["text"], "Hi $\u{200b}{data}", "data is not a template");
    assert_eq!(root["items"][1]["actions"][0]["verb"], "inc:n");
    assert_eq!(root["items"][2]["altText"], "50%");
    assert_ne!(
        body[0]["items"][0]["backgroundImage"],
        body[1]["items"][0]["backgroundImage"]
    );
}

fn weather() -> HostWidget {
    HostWidget {
        kind: "Weather".into(),
        name: "Weather".into(),
        families: vec!["small".into(), "large".into()],
        option_title: "City".into(),
        options: vec!["Karachi".into(), "London".into()],
        ..Default::default()
    }
}

#[test]
fn the_settings_card_offers_each_value() {
    let card: Value = serde_json::from_str(&card::settings(&weather(), "London")).unwrap();
    let actions = card["body"][1]["actions"].as_array().unwrap();
    assert_eq!(actions[0]["verb"], "option:Karachi");
    assert_eq!(actions[1]["title"], "✓ London");
}

#[test]
fn a_widget_takes_its_families_and_first_option() {
    let widget = weather();
    assert_eq!(widget.sizes(), ["small", "large"]);
    assert_eq!(widget.family(), "small");
    assert_eq!(widget.option(None).as_deref(), Some("Karachi"));
    assert_eq!(widget.option(Some("London")).as_deref(), Some("London"));
    assert_eq!(widget.option(Some("Paris")).as_deref(), Some("Karachi"));
    let config: Config = serde_json::from_value(json!({ "appGroup": "group.x", "widgets": [
        { "kind": "Lock", "name": "Lock", "families": ["circular"] },
        { "kind": "Home", "name": "Home", "families": ["small", "medium"], "options": { "title": "City", "values": ["A"] } },
    ] }))
    .unwrap();
    let host = HostFile::from_config(&config, "Demo");
    assert_eq!(host.widgets.len(), 1);
    assert_eq!(host.widget("Home").unwrap().family(), "medium");
    assert_eq!(host.widget("Home").unwrap().options, ["A"]);
}

#[test]
fn the_build_ships_the_host_and_its_config() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("fake.exe");
    std::fs::write(&exe, b"MZ").unwrap();
    let config: Config =
        serde_json::from_value(json!({ "appGroup": "group.x", "widgets": [{ "kind": "K", "name": "Kay" }] })).unwrap();
    let app = App {
        id: "dev.x".into(),
        name: "Demo".into(),
        version: "1.0.0".into(),
        build: "1".into(),
    };
    let out = hostfile::build(dir.path(), &app, &config, &exe).unwrap();
    assert_eq!(out, dir.path().join(".nsh-widgets/windows"));
    assert!(out.join("nsh-widgets-host.exe").is_file());
    let host = HostFile::read(&out.join("host.json")).unwrap();
    assert_eq!((host.group.as_str(), host.name.as_str()), ("group.x", "Demo"));
    let mut nsh = json!({ "windows": { "assets": ["helper"] } });
    assert!(!nshjson::ships_windows(&nsh));
    let built = nshjson::Built {
        windows: true,
        ..Default::default()
    };
    nshjson::apply(&mut nsh, &config, built);
    nshjson::apply(&mut nsh, &config, built);
    assert_eq!(nsh["windows"]["assets"], json!(["helper", ".nsh-widgets/windows"]));
    assert!(nshjson::ships_windows(&nsh));
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10" xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10" IgnorableNamespaces="uap rescap">
  <Identity Name="Dev.Demo" Publisher="CN=Demo" Version="1.0.0.0" ProcessorArchitecture="arm64"/>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0"/>
  </Dependencies>
  <Applications>
    <Application Id="App" Executable="demo.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="Demo"/>
      <Extensions>
        <uap:Extension Category="windows.protocol"><uap:Protocol Name="demo"/></uap:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>"#;

#[test]
fn the_package_manifest_declares_the_widget_provider() {
    assert_eq!(manifest::attribute(MANIFEST, "Identity", "Name"), Some("Dev.Demo"));
    assert_eq!(
        manifest::attribute(MANIFEST, "Identity", "ProcessorArchitecture"),
        Some("arm64")
    );
    let clsid = manifest::clsid("Dev.Demo");
    assert_eq!(clsid, manifest::clsid("Dev.Demo"));
    assert_ne!(clsid, manifest::clsid("Dev.Other"));
    assert_eq!(clsid.len(), 36);
    assert_eq!(&clsid[14..15], "8");
    let host = HostFile {
        group: "group.x".into(),
        name: "A & B".into(),
        clsid: None,
        widgets: vec![weather()],
    };
    let out = manifest::add_widgets(MANIFEST, &host, &clsid).unwrap();
    for expected in [
        "xmlns:com=",
        "IgnorableNamespaces=\"uap3 com uap rescap\"",
        "Microsoft.WindowsAppRuntime.2",
        r#"Executable="nsh\assets\.nsh-widgets\windows\nsh-widgets-host.exe""#,
        r#"DisplayName="A &amp; B""#,
        r#"<Size Name="small"/></Capability><Capability><Size Name="large"/>"#,
        r#"Path="Assets\nsh-widgets\Weather.png""#,
        r#"IsCustomizable="true""#,
    ] {
        assert!(out.contains(expected), "missing {expected} in\n{out}");
    }
    assert_eq!(out.matches("<Extensions>").count(), 1);
    assert_eq!(out.matches(&format!("\"{clsid}\"")).count(), 2);
    assert!(manifest::add_widgets(&out, &host, &clsid).is_err());
    let plain = MANIFEST.replace("<Extensions>", "").replace("</Extensions>", "");
    let added = manifest::add_widgets(&plain, &host, &clsid).unwrap();
    assert!(added.find("<Extensions>").unwrap() < added.find("</Application>").unwrap());
    let none = HostFile::default();
    assert!(manifest::add_widgets(MANIFEST, &none, &clsid).is_err());
}

#[test]
fn the_architecture_comes_from_the_program_header() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("a.exe");
    let mut bytes = vec![0u8; 0x90];
    bytes[0x3c] = 0x80;
    for (machine, arch) in [([0x64, 0x86], "x64"), ([0x64, 0xaa], "arm64")] {
        bytes[0x84..0x86].copy_from_slice(&machine);
        std::fs::write(&exe, &bytes).unwrap();
        assert_eq!(package::machine(&exe).unwrap(), arch);
    }
    std::fs::write(&exe, b"MZ").unwrap();
    assert!(package::machine(&exe).is_err());
}

#[test]
fn an_option_lays_its_data_over_the_widget_data() {
    let mut data = json!({ "temp": 1, "London": { "temp": 12 } })
        .as_object()
        .unwrap()
        .clone();
    source::overlay(&mut data, None);
    assert_eq!(data["temp"], 1);
    source::overlay(&mut data, Some("London"));
    assert_eq!(
        (data["temp"].clone(), data["option"].clone()),
        (json!(12), json!("London"))
    );
}

#[test]
fn widget_urls_open_schemes_and_never_files() {
    for url in ["nshwidgets://x", "https://a.example", "mailto:a@b.example"] {
        assert!(source::openable(url), "{url}");
    }
    for url in [
        "C:\\Windows\\calc.exe",
        "file:///c:/x",
        "calc.exe",
        "\\\\host\\share",
        "",
    ] {
        assert!(!source::openable(url), "{url}");
    }
}
