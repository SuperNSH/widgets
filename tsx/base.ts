export type Pair = [string, string];
export type Style = {
  fg?: Pair;
  bg?: Pair;
  size?: number;
  weight?: "regular" | "medium" | "semibold" | "bold";
  pad?: [number, number, number, number];
  gap?: number;
  radius?: number;
  align?: "start" | "center" | "end";
  grow?: boolean;
  hide?: string[];
  gradient?: { from: Pair; to: Pair; dir: "b" | "r" | "br" };
  animate?: "number";
  height?: number;
};
export type Node = {
  t: "col" | "row" | "text" | "button" | "spacer" | "progress" | "bars" | "icon" | "timer" | "clock" | "toggle" | "rotate" | "list";
  key?: string;
  mode?: "up" | "down";
  name?: string;
  interval?: number;
  max?: number;
  style?: Style;
  text?: string;
  action?: string;
  children?: Node[];
};

const palette: Record<string, string[]> = {
  slate: ["f8fafc", "f1f5f9", "e2e8f0", "cbd5e1", "94a3b8", "64748b", "475569", "334155", "1e293b", "0f172a", "020617"],
  neutral: ["fafafa", "f5f5f5", "e5e5e5", "d4d4d4", "a3a3a3", "737373", "525252", "404040", "262626", "171717", "0a0a0a"],
  blue: ["eff6ff", "dbeafe", "bfdbfe", "93c5fd", "60a5fa", "3b82f6", "2563eb", "1d4ed8", "1e40af", "1e3a8a", "172554"],
  emerald: ["ecfdf5", "d1fae5", "a7f3d0", "6ee7b7", "34d399", "10b981", "059669", "047857", "065f46", "064e3b", "022c22"],
  amber: ["fffbeb", "fef3c7", "fde68a", "fcd34d", "fbbf24", "f59e0b", "d97706", "b45309", "92400e", "78350f", "451a03"],
  rose: ["fff1f2", "ffe4e6", "fecdd3", "fda4af", "fb7185", "f43f5e", "e11d48", "be123c", "9f1239", "881337", "4c0519"],
  violet: ["f5f3ff", "ede9fe", "ddd6fe", "c4b5fd", "a78bfa", "8b5cf6", "7c3aed", "6d28d9", "5b21b6", "4c1d95", "2e1065"],
};
const shades = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];

export type Theme = Record<string, Pair>;
export const defaultTheme: Theme = {
  surface: ["#ffffff", "#171717"],
  "surface-2": ["#f1f5f9", "#262626"],
  text: ["#0f172a", "#fafafa"],
  muted: ["#64748b", "#a3a3a3"],
  primary: ["#2563eb", "#60a5fa"],
  "on-primary": ["#ffffff", "#0a0a0a"],
};

let current: Theme = defaultTheme;
export function setTheme(theme: Theme) {
  current = { ...defaultTheme, ...theme };
}
let font: string | undefined;
export function setFont(family: string | undefined) {
  font = family;
}
export const unknownClasses: string[] = [];

const sizes: Record<string, number> = { xs: 12, sm: 14, base: 16, lg: 18, xl: 20, "2xl": 24, "3xl": 30, "4xl": 36, "5xl": 48 };
const radii: Record<string, number> = { none: 0, sm: 2, "": 4, md: 6, lg: 8, xl: 12, "2xl": 16, "3xl": 24, full: 999 };

function color(name: string, theme: Theme): string | Pair | undefined {
  if (theme[name]) return theme[name];
  if (name === "white") return "#ffffff";
  if (name === "black") return "#000000";
  const m = /^([a-z]+)-(\d+)$/.exec(name);
  if (m && palette[m[1]]) {
    const i = shades.indexOf(Number(m[2]));
    if (i >= 0) return "#" + palette[m[1]][i];
  }
  return undefined;
}

type Slots = { fg: [string?, string?]; bg: [string?, string?] };
function setColor(slots: Slots, key: "fg" | "bg", value: string | Pair, dark: boolean) {
  const [l, d] = Array.isArray(value) ? value : [value, value];
  if (dark) slots[key][1] = d;
  else {
    slots[key][0] = l;
    if (slots[key][1] === undefined || Array.isArray(value)) slots[key][1] = d;
  }
}

export function tw(classes: string, theme: Theme = current, unknown: string[] = unknownClasses): Style {
  const s: Style = {};
  const slots: Slots = { fg: [], bg: [] };
  const grad: { from?: Pair; to?: Pair; dir?: "b" | "r" | "br" } = {};
  const pad = [0, 0, 0, 0] as [number, number, number, number];
  let padded = false;
  for (const raw of classes.split(/\s+/).filter(Boolean)) {
    const fam = /^(small|medium|large|circular|rectangular|inline):hidden$/.exec(raw);
    if (fam || raw === "hidden") {
      (s.hide ??= []).push(...(fam ? [fam[1]] : ["small", "medium", "large"]));
      continue;
    }
    const dark = raw.startsWith("dark:");
    const c = dark ? raw.slice(5) : raw;
    let m: RegExpExecArray | null;
    if ((m = /^text-(xs|sm|base|lg|xl|2xl|3xl|4xl|5xl)$/.exec(c))) s.size = sizes[m[1]];
    else if ((m = /^font-(normal|medium|semibold|bold)$/.exec(c))) s.weight = m[1] === "normal" ? "regular" : (m[1] as Style["weight"]);
    else if ((m = /^text-(.+)$/.exec(c)) && color(m[1], theme)) setColor(slots, "fg", color(m[1], theme)!, dark);
    else if ((m = /^bg-(.+)$/.exec(c)) && color(m[1], theme)) setColor(slots, "bg", color(m[1], theme)!, dark);
    else if ((m = /^p([xytrbl]?)-(\d+(?:\.5)?)$/.exec(c))) {
      const v = Number(m[2]) * 4;
      padded = true;
      const sides = { "": [0, 1, 2, 3], x: [1, 3], y: [0, 2], t: [0], r: [1], b: [2], l: [3] }[m[1]]!;
      for (const i of sides) pad[i] = v;
    } else if ((m = /^gap-(\d+(?:\.5)?)$/.exec(c))) s.gap = Number(m[1]) * 4;
    else if ((m = /^rounded(?:-(none|sm|md|lg|xl|2xl|3xl|full))?$/.exec(c))) s.radius = radii[m[1] ?? ""];
    else if ((m = /^items-(start|center|end)$/.exec(c))) s.align = m[1] as Style["align"];
    else if (c === "grow" || c === "flex-1") s.grow = true;
    else if ((m = /^bg-gradient-to-(b|r|br)$/.exec(c))) grad.dir = m[1] as "b" | "r" | "br";
    else if ((m = /^(from|to)-(.+)$/.exec(c)) && color(m[2], theme)) {
      const v = color(m[2], theme)!;
      const pair: Pair = Array.isArray(v) ? v : [v, v];
      const slot = m[1] as "from" | "to";
      if (dark) grad[slot] = [grad[slot]?.[0] ?? pair[1], pair[1]];
      else grad[slot] = [pair[0], grad[slot]?.[1] ?? pair[1]];
    } else if (c === "animate-number") s.animate = "number";
    else if ((m = /^h-(\d+(?:\.5)?)$/.exec(c))) s.height = Number(m[1]) * 4;
    else unknown.push(raw);
  }
  if (padded) s.pad = pad;
  if (grad.dir && grad.from && grad.to) s.gradient = { from: grad.from, to: grad.to, dir: grad.dir };
  for (const k of ["fg", "bg"] as const) {
    const [l, d] = slots[k];
    if (l || d) s[k] = [l ?? d!, d ?? l!];
  }
  return s;
}

export type Child = Node | false | null | undefined;
const kids = (c: Child[]) => c.filter(Boolean) as Node[];
const ACTION = /^(inc|dec|toggle):[A-Za-z_][\w.]*$/;

export const Col = (cls: string, ...children: Child[]): Node => ({ t: "col", style: tw(cls), children: kids(children) });
export const Row = (cls: string, ...children: Child[]): Node => ({ t: "row", style: tw(cls), children: kids(children) });
export const Text = (cls: string, text: string): Node => ({ t: "text", style: tw(cls), text });
export const Spacer = (cls = ""): Node => ({ t: "spacer", style: tw(cls) });
export function Button(cls: string, action: string, label: string): Node {
  if (!ACTION.test(action)) throw new Error(`nsh-widgets: unknown button action "${action}" (use inc:, dec: or toggle:)`);
  return { t: "button", style: tw(cls), action, text: label };
}
export const Progress = (cls: string, key: string): Node => ({ t: "progress", style: tw(cls), key });
export const Bars = (cls: string, key: string): Node => ({ t: "bars", style: tw(cls), key });
export const ICONS = [
  "star", "bolt", "check", "play", "pause", "flame", "plus", "minus", "arrow-up", "arrow-down", "heart",
  "home", "person", "bell", "clock", "calendar", "cloud", "sun", "moon", "drop", "music",
] as const;
export type IconName = (typeof ICONS)[number];
export const Icon = (cls: string, name: IconName): Node => ({ t: "icon", style: tw(cls), name });
export const Timer = (cls: string, key: string, mode: "up" | "down" = "up"): Node => ({ t: "timer", style: tw(cls), key, mode });
export const Clock = (cls: string): Node => ({ t: "clock", style: tw(cls) });
export const Toggle = (cls: string, key: string, label: string): Node => ({ t: "toggle", style: tw(cls), key, text: label, action: `toggle:${key}` });
export const Rotate = (cls: string, interval: number, ...children: Child[]): Node => ({ t: "rotate", style: tw(cls), interval, children: kids(children) });

export const List = (cls: string, key: string, item: Node, max = 8): Node => ({ t: "list", style: tw(cls), key, max, children: [item] });

export const Link = (cls: string, url: string, label: string): Node => ({ t: "button", style: tw(cls), action: `open:${url}`, text: label });

export type Snapshot = { v: 1; font?: string; url?: string; root: Node; accessory?: Node };
export type SnapshotOptions = {
  url?: string;
  accessory?: Node;
};

export function snapshot(root: Node, options: SnapshotOptions = {}): Snapshot {
  const out: Snapshot = { v: 1, root };
  if (font) out.font = font;
  if (options.url) out.url = options.url;
  if (options.accessory) out.accessory = options.accessory;
  return out;
}
