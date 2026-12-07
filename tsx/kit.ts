import { Button, Col, Link, Row, Spacer, Text, type Child, type Node } from "./base";

export type Variant = "primary" | "secondary" | "accent" | "ghost";
export type Size = "sm" | "md";

const variants: Record<Variant, string> = {
  primary: "bg-primary text-on-primary",
  secondary: "bg-surface-2 text-text",
  accent: "bg-accent text-on-accent",
  ghost: "text-primary",
};
const sizes: Record<Size, string> = {
  sm: "rounded-full px-3 py-1 text-xs font-semibold",
  md: "rounded-full px-4 py-1.5 text-sm font-semibold",
};

export const Card = (...children: Child[]): Node => Col("bg-surface p-4 gap-1 grow", ...children);

export const Header = (title: string, trailing?: string): Node =>
  Row("gap-2 items-center", Text("text-xs font-semibold text-muted", title), Spacer(), trailing ? Text("text-xs text-muted small:hidden", trailing) : null);

export const Stat = (value: string, caption?: string): Node =>
  Col("gap-1", Text("text-5xl font-bold text-primary", value), caption ? Text("text-sm text-text", caption) : null);

export const ActionButton = (label: string, action: string, o: { variant?: Variant; size?: Size; hide?: string } = {}): Node =>
  Button(`${variants[o.variant ?? "primary"]} ${sizes[o.size ?? "md"]} ${o.hide ?? ""}`, action, label);

export const LinkButton = (label: string, url: string, o: { variant?: Variant; size?: Size; hide?: string } = {}): Node =>
  Link(`${variants[o.variant ?? "accent"]} ${sizes[o.size ?? "md"]} ${o.hide ?? ""}`, url, label);

export const ButtonRow = (buttons: Child[], trailing?: Child): Node => Row("gap-2 items-center", ...buttons, trailing ? Spacer() : null, trailing);

export const Gap = () => Spacer();

export const kitFont = "Onest";

export const kitTheme = {
  accent: ["#fef3c7", "#78350f"] as [string, string],
  "on-accent": ["#92400e", "#fde68a"] as [string, string],
};
