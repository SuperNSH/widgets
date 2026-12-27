use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::render::{self, Ctx};

const LIST_HEIGHT: f32 = 160.0;
const TOGGLE_GAP: f32 = 8.0;
const ROOT_RADIUS: f32 = 16.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    fn inset(&self, [top, right, bottom, left]: [f32; 4]) -> Rect {
        Rect {
            x: self.x + left,
            y: self.y + top,
            w: (self.w - left - right).max(0.0),
            h: (self.h - top - bottom).max(0.0),
        }
    }

    fn intersect(&self, other: Rect) -> Rect {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        Rect {
            x,
            y,
            w: ((self.x + self.w).min(other.x + other.w) - x).max(0.0),
            h: ((self.y + self.h).min(other.y + other.h) - y).max(0.0),
        }
    }
}

pub type Color = [f32; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Down,
    Right,
    Diagonal,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Fill {
        rect: Rect,
        radius: f32,
        from: Color,
        to: Color,
        dir: Dir,
    },
    Text {
        rect: Rect,
        text: String,
        size: f32,
        weight: u16,
        color: Color,
        strike: bool,
    },
    Push(Rect),
    Pop,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub rect: Rect,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scroll {
    pub rect: Rect,
    pub key: usize,
    pub max: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub width: f32,
    pub height: f32,
    pub items: Vec<Item>,
    pub hits: Vec<Hit>,
    pub scrolls: Vec<Scroll>,
}

impl Scene {
    pub fn action_at(&self, x: f32, y: f32) -> Option<&str> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(x, y))
            .map(|h| h.action.as_str())
    }

    pub fn scroll_at(&self, x: f32, y: f32) -> Option<&Scroll> {
        self.scrolls.iter().rev().find(|s| s.rect.contains(x, y))
    }
}

pub trait Measure {
    fn text(&self, text: &str, size: f32, weight: u16) -> (f32, f32);
}

pub struct View<'a> {
    pub family: &'a str,
    pub dark: bool,
    pub now_ms: i64,
    pub clock: &'a str,
    pub scroll: &'a HashMap<usize, f32>,
}

pub fn hex(color: &str) -> Option<Color> {
    let digits = color.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).map(|v| f32::from(v) / 255.0);
    Some([part(0).ok()?, part(2).ok()?, part(4).ok()?, 1.0])
}

fn kind(node: &Value) -> &str {
    node.get("t").and_then(Value::as_str).unwrap_or("")
}

fn amount(node: &Value, key: &str) -> Option<f32> {
    render::style(node).get(key).and_then(Value::as_f64).map(|v| v as f32)
}

fn word<'a>(node: &'a Value, key: &str) -> Option<&'a str> {
    render::style(node).get(key).and_then(Value::as_str)
}

fn grows(node: &Value) -> bool {
    render::style(node).get("grow").and_then(Value::as_bool) == Some(true)
}

fn pad(node: &Value) -> [f32; 4] {
    let mut out = [0.0; 4];
    if let Some(values) = render::style(node).get("pad").and_then(Value::as_array) {
        for (slot, v) in out.iter_mut().zip(values) {
            *slot = v.as_f64().unwrap_or(0.0).max(0.0) as f32;
        }
    }
    out
}

fn font(node: &Value) -> (f32, u16) {
    let weight = match word(node, "weight") {
        Some("medium") => 500,
        Some("semibold") => 600,
        Some("bold") => 700,
        _ => 400,
    };
    (amount(node, "size").unwrap_or(14.0), weight)
}

fn icon_size(node: &Value) -> f32 {
    amount(node, "height").or_else(|| amount(node, "size")).unwrap_or(18.0)
}

struct Layout<'a, M: Measure> {
    view: &'a View<'a>,
    measure: &'a M,
    scene: Scene,
    lists: usize,
}

impl<M: Measure> Layout<'_, M> {
    fn ctx<'d>(&'d self, data: &'d Map<String, Value>) -> Ctx<'d> {
        Ctx {
            data,
            family: self.view.family,
            dark: self.view.dark,
            now_ms: self.view.now_ms,
            clock: self.view.clock.to_owned(),
        }
    }

    fn color(&self, pair: Option<&Value>) -> Option<Color> {
        hex(render::pick(pair, self.view.dark)?)
    }

    fn foreground(&self) -> Color {
        if self.view.dark {
            [1.0, 1.0, 1.0, 1.0]
        } else {
            [0.067, 0.067, 0.067, 1.0]
        }
    }

    fn visible<'n>(&self, node: &'n Value) -> Vec<&'n Value> {
        render::children(node)
            .iter()
            .filter(|c| !render::hidden(c, self.view.family))
            .collect()
    }

    fn label(&self, node: &Value, data: &Map<String, Value>) -> String {
        match kind(node) {
            "timer" => render::timer(node, &self.ctx(data)),
            "clock" => self.view.clock.to_owned(),
            "icon" => render::icon_glyph(node.get("name").and_then(Value::as_str).unwrap_or("")).to_owned(),
            _ => render::fill(node.get("text").and_then(Value::as_str).unwrap_or(""), data),
        }
    }

    fn size(&self, node: &Value, data: &Map<String, Value>) -> (f32, f32) {
        let gap = amount(node, "gap").unwrap_or(0.0);
        let (w, h) = match kind(node) {
            t @ ("col" | "row") => {
                let sizes: Vec<_> = self.visible(node).iter().map(|c| self.size(c, data)).collect();
                let gaps = gap * sizes.len().saturating_sub(1) as f32;
                if t == "row" {
                    (
                        sizes.iter().map(|s| s.0).sum::<f32>() + gaps,
                        sizes.iter().map(|s| s.1).fold(0.0, f32::max),
                    )
                } else {
                    (
                        sizes.iter().map(|s| s.0).fold(0.0, f32::max),
                        sizes.iter().map(|s| s.1).sum::<f32>() + gaps,
                    )
                }
            }
            "text" | "button" | "timer" | "clock" => {
                let (size, weight) = font(node);
                self.measure.text(&self.label(node, data), size, weight)
            }
            "icon" => self.measure.text(&self.label(node, data), icon_size(node), 400),
            "progress" => (40.0, amount(node, "height").unwrap_or(8.0)),
            "bars" => (
                (render::values(node, data).len() as f32 * 8.0).max(48.0),
                amount(node, "height").unwrap_or(48.0),
            ),
            "toggle" => {
                let (size, weight) = font(node);
                let mark = self.measure.text("☐", size + 4.0, 400);
                let label = self.measure.text(&self.label(node, data), size, weight);
                (mark.0 + TOGGLE_GAP + label.0, mark.1.max(label.1))
            }
            "rotate" => render::rotate_child(node, &self.ctx(data))
                .map(|c| self.size(c, data))
                .unwrap_or_default(),
            "list" => {
                let (w, h) = self.list_size(node, data);
                (w, h.min(LIST_HEIGHT))
            }
            _ => (0.0, 0.0),
        };
        let [top, right, bottom, left] = pad(node);
        (w + left + right, h + top + bottom)
    }

    fn list_size(&self, node: &Value, data: &Map<String, Value>) -> (f32, f32) {
        let Some(item) = render::children(node).first() else {
            return (0.0, 0.0);
        };
        let items = render::list_items(node, data);
        let gaps = amount(node, "gap").unwrap_or(0.0) * items.len().saturating_sub(1) as f32;
        items
            .iter()
            .map(|d| self.size(item, d))
            .fold((0.0, gaps), |(w, h), s| (f32::max(w, s.0), h + s.1))
    }

    fn background(&mut self, node: &Value, rect: Rect) {
        let style = render::style(node);
        let gradient = style.get("gradient").and_then(|g| {
            let dir = match g.get("dir").and_then(Value::as_str) {
                Some("r") => Dir::Right,
                Some("br") => Dir::Diagonal,
                _ => Dir::Down,
            };
            Some((self.color(g.get("from"))?, self.color(g.get("to"))?, dir))
        });
        let flat = self.color(style.get("bg")).map(|c| (c, c, Dir::Down));
        if let Some((from, to, dir)) = gradient.or(flat) {
            self.scene.items.push(Item::Fill {
                rect,
                radius: amount(node, "radius")
                    .unwrap_or(0.0)
                    .min(rect.w / 2.0)
                    .min(rect.h / 2.0),
                from,
                to,
                dir,
            });
        }
    }

    fn fill(&mut self, rect: Rect, radius: f32, color: Color) {
        self.scene.items.push(Item::Fill {
            rect,
            radius: radius.min(rect.w / 2.0).min(rect.h / 2.0),
            from: color,
            to: color,
            dir: Dir::Down,
        });
    }

    fn text(&mut self, rect: Rect, text: String, (size, weight): (f32, u16), color: Color, strike: bool) {
        self.scene.items.push(Item::Text {
            rect,
            text,
            size,
            weight,
            color,
            strike,
        });
    }

    fn hit(&mut self, rect: Rect, action: &str) {
        if !action.is_empty() {
            self.scene.hits.push(Hit {
                rect,
                action: action.to_owned(),
            });
        }
    }

    fn place(&mut self, node: &Value, data: &Map<String, Value>, rect: Rect, inherited: Color) {
        let t = kind(node);
        if !matches!(t, "progress" | "bars") {
            self.background(node, rect);
        }
        let inner = rect.inset(pad(node));
        let style = render::style(node);
        let own = self.color(style.get("fg"));
        let fg = own.unwrap_or(inherited);
        match t {
            "col" => self.column(node, data, inner, fg),
            "row" => self.row(node, data, inner, fg),
            "text" | "timer" | "clock" => {
                let label = self.label(node, data);
                self.text(inner, label, font(node), fg, false);
            }
            "icon" => {
                let label = self.label(node, data);
                self.text(inner, label, (icon_size(node), 400), fg, false);
            }
            "button" => {
                let label = self.label(node, data);
                let (size, weight) = font(node);
                let width = self.measure.text(&label, size, weight).0.min(inner.w);
                let centered = Rect {
                    x: inner.x + (inner.w - width) / 2.0,
                    w: width,
                    ..inner
                };
                self.text(centered, label, (size, weight), fg, false);
                self.hit(rect, node.get("action").and_then(Value::as_str).unwrap_or(""));
            }
            "progress" => {
                let track = self.color(style.get("bg")).unwrap_or([0.5, 0.5, 0.5, 0.25]);
                let bar = own.unwrap_or([0.145, 0.388, 0.922, 1.0]);
                let value = render::number(node, data).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
                self.fill(inner, inner.h / 2.0, track);
                if value > 0.0 {
                    let w = (inner.w * value).max(inner.h).min(inner.w);
                    self.fill(Rect { w, ..inner }, inner.h / 2.0, bar);
                }
            }
            "bars" => {
                let values = render::values(node, data);
                let color = own.unwrap_or([0.145, 0.388, 0.922, 1.0]);
                let gap = amount(node, "gap").unwrap_or(4.0);
                let top = values.iter().cloned().fold(1.0, f64::max);
                let count = values.len() as f32;
                let each = ((inner.w - gap * (count - 1.0)) / count).max(1.0);
                for (i, value) in values.iter().enumerate() {
                    let h = (inner.h * (*value / top) as f32).clamp(2.0, inner.h.max(2.0));
                    let bar = Rect {
                        x: inner.x + i as f32 * (each + gap),
                        y: inner.y + inner.h - h,
                        w: each,
                        h,
                    };
                    self.fill(bar, 3.0, color);
                }
            }
            "toggle" => {
                let on = render::bool_at(node, data);
                let (size, weight) = font(node);
                let mark = if on { "☑" } else { "☐" };
                let width = self.measure.text(mark, size + 4.0, 400).0;
                self.text(
                    Rect { w: width, ..inner },
                    mark.to_owned(),
                    (size + 4.0, 400),
                    fg,
                    false,
                );
                let label = Rect {
                    x: inner.x + width + TOGGLE_GAP,
                    w: (inner.w - width - TOGGLE_GAP).max(0.0),
                    ..inner
                };
                let color = if on { [fg[0], fg[1], fg[2], 0.55] } else { fg };
                let text = self.label(node, data);
                self.text(label, text, (size, weight), color, on);
                let fallback = node
                    .get("key")
                    .and_then(Value::as_str)
                    .map(|k| format!("toggle:{k}"))
                    .unwrap_or_default();
                self.hit(rect, node.get("action").and_then(Value::as_str).unwrap_or(&fallback));
            }
            "rotate" => {
                let child = render::rotate_child(node, &self.ctx(data)).cloned();
                if let Some(child) = child {
                    self.place(&child, data, inner, fg);
                }
            }
            "list" => self.list(node, data, inner, fg),
            _ => {}
        }
    }

    fn column(&mut self, node: &Value, data: &Map<String, Value>, inner: Rect, fg: Color) {
        let gap = amount(node, "gap").unwrap_or(0.0);
        let kids = self.visible(node);
        let sizes: Vec<_> = kids.iter().map(|c| self.size(c, data)).collect();
        let used = sizes.iter().map(|s| s.1).sum::<f32>() + gap * kids.len().saturating_sub(1) as f32;
        let flexible = |c: &Value| kind(c) == "spacer" || grows(c);
        let count = kids.iter().filter(|c| flexible(c)).count();
        let share = if count > 0 {
            (inner.h - used).max(0.0) / count as f32
        } else {
            0.0
        };
        let mut y = inner.y;
        for (child, (natural, h)) in kids.into_iter().zip(sizes) {
            let h = if flexible(child) { h + share } else { h };
            let narrow = natural.min(inner.w);
            let (x, w) = match word(node, "align") {
                Some("center") => (inner.x + (inner.w - narrow) / 2.0, narrow),
                Some("end") => (inner.x + inner.w - narrow, narrow),
                _ if matches!(kind(child), "button" | "rotate") && !grows(child) => (inner.x, narrow),
                _ => (inner.x, inner.w),
            };
            self.place(child, data, Rect { x, y, w, h }, fg);
            y += h + gap;
        }
    }

    fn row(&mut self, node: &Value, data: &Map<String, Value>, inner: Rect, fg: Color) {
        let gap = amount(node, "gap").unwrap_or(0.0);
        let kids = self.visible(node);
        let sizes: Vec<_> = kids.iter().map(|c| self.size(c, data)).collect();
        let gaps = gap * kids.len().saturating_sub(1) as f32;
        let used = sizes.iter().map(|s| s.0).sum::<f32>() + gaps;
        let flexible = |c: &Value| matches!(kind(c), "spacer" | "progress" | "bars") || grows(c);
        let count = kids.iter().filter(|c| flexible(c)).count();
        let free = inner.w - used;
        let share = if count > 0 { free.max(0.0) / count as f32 } else { 0.0 };
        let shrink = if free < 0.0 && used > gaps {
            ((inner.w - gaps) / (used - gaps)).max(0.0)
        } else {
            1.0
        };
        let mut x = inner.x;
        if count == 0 && free > 0.0 {
            x += match word(node, "align") {
                Some("center") => free / 2.0,
                Some("end") => free,
                _ => 0.0,
            };
        }
        for (child, (natural, h)) in kids.into_iter().zip(sizes) {
            let w = natural * shrink + if flexible(child) { share } else { 0.0 };
            let h = if kind(child) == "col" && grows(child) {
                inner.h
            } else {
                h.min(inner.h)
            };
            let y = match word(node, "align") {
                Some("start") => inner.y,
                Some("end") => inner.y + inner.h - h,
                _ => inner.y + (inner.h - h) / 2.0,
            };
            self.place(child, data, Rect { x, y, w, h }, fg);
            x += w + gap;
        }
    }

    fn list(&mut self, node: &Value, data: &Map<String, Value>, inner: Rect, fg: Color) {
        let Some(item) = render::children(node).first() else {
            return;
        };
        let key = self.lists;
        self.lists += 1;
        let gap = amount(node, "gap").unwrap_or(0.0);
        let max = (self.list_size(node, data).1 - inner.h).max(0.0);
        let offset = self.view.scroll.get(&key).copied().unwrap_or(0.0).clamp(0.0, max);
        self.scene.items.push(Item::Push(inner));
        let first_hit = self.scene.hits.len();
        let mut y = inner.y - offset;
        for d in render::list_items(node, data) {
            let h = self.size(item, &d).1;
            if !render::hidden(item, self.view.family) {
                self.place(item, &d, Rect { y, h, ..inner }, fg);
                y += h + gap;
            }
        }
        self.scene.items.push(Item::Pop);
        let inside = self.scene.hits.split_off(first_hit);
        self.scene.hits.extend(inside.into_iter().filter_map(|h| {
            let rect = h.rect.intersect(inner);
            (rect.w > 0.0 && rect.h > 0.0).then_some(Hit { rect, ..h })
        }));
        if max > 0.0 {
            self.scene.scrolls.push(Scroll { rect: inner, key, max });
        }
    }
}

pub fn framed(snapshot: Option<&Value>) -> Value {
    let mut root = snapshot
        .and_then(|s| s.get("root"))
        .cloned()
        .unwrap_or_else(|| json!({ "t": "text", "text": "Open the app to set up this widget" }));
    if let Some(node) = root.as_object_mut() {
        let style = node.entry("style").or_insert_with(|| json!({}));
        if let Some(style) = style.as_object_mut() {
            style.entry("pad").or_insert_with(|| json!([16, 16, 16, 16]));
            if !style.contains_key("bg") && !style.contains_key("gradient") {
                style.insert("bg".into(), json!(["#ffffff", "#1c1c1e"]));
            }
            style.insert("radius".into(), json!(ROOT_RADIUS));
        }
    }
    root
}

pub fn layout<M: Measure>(
    snapshot: Option<&Value>,
    data: &Map<String, Value>,
    view: &View,
    (width, min_height): (f32, f32),
    measure: &M,
) -> Scene {
    let root = framed(snapshot);
    let mut layout = Layout {
        view,
        measure,
        scene: Scene::default(),
        lists: 0,
    };
    let height = layout.size(&root, data).1.max(min_height).ceil();
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: width,
        h: height,
    };
    if let Some(url) = snapshot.and_then(|s| s.get("url")).and_then(Value::as_str) {
        layout.hit(rect, &format!("open:{url}"));
    }
    let fg = layout.foreground();
    layout.place(&root, data, rect, fg);
    Scene {
        width,
        height,
        ..layout.scene
    }
}
