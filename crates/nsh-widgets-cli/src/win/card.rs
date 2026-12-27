use base64::Engine as _;
use serde_json::{Map, Value, json};

use crate::render::{self, Ctx};

use super::{
    hostfile::HostWidget,
    layout::{Color, hex},
};

const WIDTH: u32 = 300;
const SETUP: &str = "Open the app to set up this widget";

fn literal(text: &str) -> String {
    text.replace("${", "$\u{200b}{")
}

fn card(body: Vec<Value>) -> Value {
    json!({
        "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
        "type": "AdaptiveCard",
        "version": "1.6",
        "body": body,
    })
}

fn execute(title: &str, verb: &str) -> Value {
    json!({ "type": "Action.Execute", "title": literal(title), "verb": verb })
}

pub fn template(snapshot: Option<&Value>, ctx: &Ctx) -> String {
    let Some(root) = snapshot.and_then(|s| s.get("root")) else {
        return card(vec![json!({ "type": "TextBlock", "text": SETUP, "wrap": true })]).to_string();
    };
    let themed = |dark: bool, when: &str| {
        let ctx = Ctx {
            dark,
            clock: ctx.clock.clone(),
            ..*ctx
        };
        json!({
            "type": "Container",
            "$when": when,
            "height": "stretch",
            "spacing": "none",
            "items": element(root, &ctx, false).into_iter().collect::<Vec<_>>(),
        })
    };
    let mut out = card(vec![
        themed(false, "${$host.hostTheme != \"dark\"}"),
        themed(true, "${$host.hostTheme == \"dark\"}"),
    ]);
    if let Some(url) = snapshot.and_then(|s| s.get("url")).and_then(Value::as_str) {
        out["selectAction"] = json!({ "type": "Action.Execute", "verb": format!("open:{url}") });
    }
    out.to_string()
}

pub fn settings(widget: &HostWidget, current: &str) -> String {
    let actions: Vec<Value> = widget
        .options
        .iter()
        .map(|value| {
            let mark = if value == current { "✓ " } else { "" };
            execute(&format!("{mark}{value}"), &format!("option:{value}"))
        })
        .collect();
    card(vec![
        json!({ "type": "TextBlock", "text": literal(&widget.option_title), "weight": "bolder", "wrap": true }),
        json!({ "type": "ActionSet", "actions": actions }),
    ])
    .to_string()
}

fn spacing(gap: f64) -> &'static str {
    match gap {
        g if g <= 0.0 => "none",
        g if g <= 4.0 => "small",
        g if g <= 8.0 => "default",
        g if g <= 12.0 => "medium",
        _ => "large",
    }
}

fn spaced(items: impl Iterator<Item = Value>, gap: f64) -> Vec<Value> {
    items
        .enumerate()
        .map(|(i, mut item)| {
            if i > 0 {
                item["spacing"] = json!(spacing(gap));
            }
            item
        })
        .collect()
}

fn tone(color: Color, custom: bool) -> (&'static str, bool) {
    let [r, g, b, _] = color;
    let light = 0.299 * r + 0.587 * g + 0.114 * b;
    if custom {
        return (if light > 0.6 { "light" } else { "dark" }, false);
    }
    let high = r.max(g).max(b);
    if high - r.min(g).min(b) < 0.2 {
        return ("default", (0.3..0.75).contains(&light));
    }
    let name = if b >= high {
        "accent"
    } else if g >= high {
        "good"
    } else if g > 0.35 {
        "warning"
    } else {
        "attention"
    };
    (name, false)
}

fn text_block(node: &Value, ctx: &Ctx, text: &str, custom: bool) -> Value {
    let style = render::style(node);
    let pixels = style
        .get("size")
        .or_else(|| style.get("height"))
        .and_then(Value::as_f64)
        .unwrap_or(14.0);
    let size = match pixels {
        p if p <= 12.0 => "small",
        p if p <= 14.0 => "default",
        p if p <= 18.0 => "medium",
        p if p <= 24.0 => "large",
        _ => "extraLarge",
    };
    let mut out = json!({ "type": "TextBlock", "text": literal(text), "size": size, "wrap": false });
    if matches!(style.get("weight").and_then(Value::as_str), Some("semibold" | "bold")) {
        out["weight"] = json!("bolder");
    }
    let fg = render::pick(style.get("fg"), ctx.dark).and_then(hex);
    if let Some(fg) = fg {
        let (color, subtle) = tone(fg, custom);
        out["color"] = json!(color);
        if subtle {
            out["isSubtle"] = json!(true);
        }
    } else if custom {
        out["color"] = json!(if ctx.dark { "light" } else { "dark" });
    }
    out
}

fn data_url(width: u32, height: u32, pixel: impl Fn(f32, f32) -> Color) -> Option<String> {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let color = pixel(x as f32 + 0.5, y as f32 + 0.5);
            rgba.extend(color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&rgba).ok()?;
    writer.finish().ok()?;
    let text = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:image/png;base64,{text}"))
}

fn covers(x: f32, y: f32, [left, top, width, height]: [f32; 4], radius: f32) -> bool {
    let radius = radius.min(width / 2.0).min(height / 2.0);
    let dx = (left + radius - x).max(x - (left + width - radius)).max(0.0);
    let dy = (top + radius - y).max(y - (top + height - radius)).max(0.0);
    x >= left && x <= left + width && y >= top && y <= top + height && dx * dx + dy * dy <= radius * radius
}

fn progress(node: &Value, ctx: &Ctx) -> Option<Value> {
    let style = render::style(node);
    let value = render::number(node, ctx.data).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
    let height = style
        .get("height")
        .and_then(Value::as_f64)
        .unwrap_or(8.0)
        .clamp(2.0, 64.0) as u32;
    let bar = render::pick(style.get("fg"), ctx.dark)
        .and_then(hex)
        .unwrap_or([0.145, 0.388, 0.922, 1.0]);
    let track = render::pick(style.get("bg"), ctx.dark)
        .and_then(hex)
        .unwrap_or([0.5, 0.5, 0.5, 0.25]);
    let (w, h) = (WIDTH as f32, height as f32);
    let filled = if value > 0.0 { (w * value).max(h) } else { 0.0 };
    let url = data_url(WIDTH, height, |x, y| {
        if covers(x, y, [0.0, 0.0, filled, h], h / 2.0) {
            bar
        } else if covers(x, y, [0.0, 0.0, w, h], h / 2.0) {
            track
        } else {
            [0.0; 4]
        }
    })?;
    let percent = format!("{}%", (value * 100.0).round());
    Some(json!({ "type": "Image", "url": url, "size": "stretch", "altText": percent }))
}

fn bars(node: &Value, ctx: &Ctx) -> Option<Value> {
    let style = render::style(node);
    let values = render::values(node, ctx.data);
    if values.is_empty() {
        return None;
    }
    let height = style
        .get("height")
        .and_then(Value::as_f64)
        .unwrap_or(48.0)
        .clamp(8.0, 160.0) as u32;
    let color = render::pick(style.get("fg"), ctx.dark)
        .and_then(hex)
        .unwrap_or([0.145, 0.388, 0.922, 1.0]);
    let top = values.iter().cloned().fold(1.0, f64::max);
    let gap = 6.0;
    let each = ((WIDTH as f32 - gap * (values.len() as f32 - 1.0)) / values.len() as f32).max(1.0);
    let url = data_url(WIDTH, height, |x, y| {
        let i = (x / (each + gap)) as usize;
        let inside = values.get(i).is_some_and(|v| {
            let h = (height as f32 * (*v / top) as f32).max(2.0);
            covers(x, y, [i as f32 * (each + gap), height as f32 - h, each, h], 4.0)
        });
        if inside { color } else { [0.0; 4] }
    })?;
    let alt = values.iter().map(f64::to_string).collect::<Vec<_>>().join(", ");
    Some(json!({ "type": "Image", "url": url, "size": "stretch", "altText": alt }))
}

fn backdrop(node: &Value, ctx: &Ctx) -> Option<String> {
    let style = render::style(node);
    let pick = |v: Option<&Value>| render::pick(v, ctx.dark).and_then(hex);
    let gradient = style.get("gradient").and_then(|g| {
        let dir = g.get("dir").and_then(Value::as_str).unwrap_or("b");
        Some((pick(g.get("from"))?, pick(g.get("to"))?, dir.to_owned()))
    });
    let (from, to, dir) = gradient.or_else(|| pick(style.get("bg")).map(|c| (c, c, "b".to_owned())))?;
    data_url(64, 64, |x, y| {
        let at = match dir.as_str() {
            "r" => x / 64.0,
            "br" => (x + y) / 128.0,
            _ => y / 64.0,
        };
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * at)
    })
}

fn element(node: &Value, ctx: &Ctx, custom: bool) -> Option<Value> {
    if render::hidden(node, ctx.family) {
        return None;
    }
    let style = render::style(node);
    let gap = style.get("gap").and_then(Value::as_f64).unwrap_or(0.0);
    let text = || render::fill(node.get("text").and_then(Value::as_str).unwrap_or(""), ctx.data);
    let kind = node.get("t").and_then(Value::as_str).unwrap_or("");
    let backdrop = matches!(kind, "col" | "row").then(|| backdrop(node, ctx)).flatten();
    let custom = custom || backdrop.is_some();
    let kids: Vec<&Value> = render::children(node)
        .iter()
        .filter(|c| !render::hidden(c, ctx.family))
        .collect();
    let out = match kind {
        "col" => json!({
            "type": "Container",
            "items": spaced(kids.iter().filter_map(|c| element(c, ctx, custom)), gap),
        }),
        "row" if !kids.is_empty() && kids.iter().all(|c| c["t"] == "button") => {
            let actions: Vec<Value> = kids
                .iter()
                .map(|c| {
                    let label = render::fill(c.get("text").and_then(Value::as_str).unwrap_or(""), ctx.data);
                    execute(&label, c.get("action").and_then(Value::as_str).unwrap_or(""))
                })
                .collect();
            json!({ "type": "ActionSet", "actions": actions })
        }
        "row" => {
            let columns = kids.iter().map(|&c| {
                let t = c.get("t").and_then(Value::as_str).unwrap_or("");
                let grows = render::style(c).get("grow").and_then(Value::as_bool) == Some(true);
                let wide = grows || matches!(t, "spacer" | "progress" | "bars");
                let items: Vec<Value> = if t == "spacer" {
                    Vec::new()
                } else {
                    element(c, ctx, custom).into_iter().collect()
                };
                json!({
                    "type": "Column",
                    "width": if wide { "stretch" } else { "auto" },
                    "verticalContentAlignment": "center",
                    "items": items,
                })
            });
            json!({ "type": "ColumnSet", "columns": spaced(columns, gap) })
        }
        "text" => {
            let text = text();
            if text.is_empty() {
                return None;
            }
            text_block(node, ctx, &text, custom)
        }
        "timer" => text_block(node, ctx, &render::timer(node, ctx), custom),
        "clock" => text_block(node, ctx, &ctx.clock, custom),
        "icon" => {
            let name = node.get("name").and_then(Value::as_str).unwrap_or("");
            text_block(node, ctx, render::icon_glyph(name), custom)
        }
        "button" => {
            let action = node.get("action").and_then(Value::as_str).unwrap_or("");
            json!({ "type": "ActionSet", "actions": [execute(&text(), action)] })
        }
        "spacer" => json!({ "type": "Container", "height": "stretch", "items": [] }),
        "progress" => progress(node, ctx)?,
        "bars" => bars(node, ctx)?,
        "toggle" => {
            let on = render::bool_at(node, ctx.data);
            let key = node.get("key").and_then(Value::as_str).unwrap_or("");
            let action = node
                .get("action")
                .and_then(Value::as_str)
                .map_or_else(|| format!("toggle:{key}"), str::to_owned);
            let mut label = text_block(node, ctx, &text(), custom);
            if on {
                label["isSubtle"] = json!(true);
            }
            json!({
                "type": "ColumnSet",
                "selectAction": { "type": "Action.Execute", "verb": action },
                "columns": [
                    { "type": "Column", "width": "auto", "items": [text_block(node, ctx, if on { "☑" } else { "☐" }, custom)] },
                    { "type": "Column", "width": "stretch", "items": [label] },
                ],
            })
        }
        "rotate" => return render::rotate_child(node, ctx).and_then(|c| element(c, ctx, custom)),
        "list" => {
            let item = render::children(node).first()?;
            let rows: Vec<Map<String, Value>> = render::list_items(node, ctx.data);
            let items = rows.iter().filter_map(|data| {
                let row = Ctx {
                    data,
                    clock: ctx.clock.clone(),
                    ..*ctx
                };
                element(item, &row, custom)
            });
            json!({ "type": "Container", "items": spaced(items, gap) })
        }
        _ => return None,
    };
    let Some(url) = backdrop else { return Some(out) };
    let mut boxed = if out["type"] == "Container" {
        out
    } else {
        json!({ "type": "Container", "items": [out] })
    };
    boxed["backgroundImage"] = json!({ "url": url, "fillMode": "cover" });
    Some(boxed)
}
