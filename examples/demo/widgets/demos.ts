import { Bars, Clock, Col, ICONS, Icon, type IconName, List, Progress, Rotate, Row, Spacer, Text, Timer, Toggle } from "nsh-widgets/base";
import { ActionButton, ButtonRow, Card, Header } from "nsh-widgets/kit";

export const dashboardWidget = () =>
  Col(
    "bg-surface p-4 gap-2 grow",
    Row(
      "gap-2 items-center rounded-xl px-3 py-2 bg-gradient-to-r from-blue-500 to-violet-600 dark:from-blue-700 dark:to-violet-800",
      Icon("text-white h-4", "bolt"),
      Text("text-sm font-semibold text-white", "Today"),
      Spacer(),
      Text("text-sm font-bold text-white animate-number", "{steps} steps"),
    ),
    Row("gap-2 items-center", Text("text-xs text-muted", "Goal {goal}"), Spacer(), Text("text-xs font-semibold text-primary", "{percent}%")),
    Progress("text-primary bg-surface-2 h-2", "progress"),
    Bars("text-primary h-16 gap-1 small:hidden", "week"),
    Row(
      "gap-2 items-center",
      Icon("text-amber-500 h-4", "star"),
      Text("text-xs text-text animate-number", "{streak} day streak"),
      Spacer(),
      Icon("text-rose-500 h-4", "flame"),
      Text("text-xs text-text", "{kcal} kcal"),
    ),
    ButtonRow([ActionButton("+1 day", "inc:streak", { size: "sm" }), ActionButton("−1", "dec:streak", { size: "sm", variant: "secondary" })]),
  );

export const liveWidget = () =>
  Col(
    "bg-gradient-to-b from-slate-800 to-slate-950 p-4 gap-1 grow",
    Row("gap-2 items-center", Icon("text-amber-400 h-4", "play"), Text("text-xs font-semibold text-slate-300", "FOCUS SESSION"), Spacer(), Clock("text-xs text-slate-400")),
    Timer("text-4xl font-bold text-white", "focusStart", "up"),
    Row("gap-1 items-center", Text("text-xs text-slate-400", "Break in"), Timer("text-xs font-semibold text-amber-300", "breakAt", "down")),
    Spacer(),
    Rotate(
      "small:hidden",
      3,
      Text("text-sm text-slate-200", "Tip: phone face down"),
      Text("text-sm text-slate-200", "Tip: one tab at a time"),
      Text("text-sm text-slate-200", "Tip: water, then work"),
    ),
  );

export const tasksWidget = () =>
  Card(
    Header("TODAY'S TASKS", "tap to toggle"),
    Toggle("text-sm text-text text-primary", "t1", "Ship the widget spike"),
    Toggle("text-sm text-text text-primary", "t2", "Review the NSH PR"),
    Toggle("text-sm text-text text-primary", "t3", "Update the plan"),
    Spacer(),
  );

export const stepsWidget = () =>
  Col(
    "bg-gradient-to-br from-emerald-500 to-blue-600 dark:from-emerald-700 dark:to-blue-800 p-4 gap-1 grow",
    Row("gap-1 items-center", Icon("text-white h-4", "bolt"), Text("text-xs font-semibold text-white", "STEPS")),
    Spacer(),
    Text("text-3xl font-bold text-white animate-number", "{steps}"),
    Progress("text-white bg-emerald-900 h-1.5", "progress"),
    Text("text-xs text-emerald-50", "{percent}% of {goal}"),
  );

export const stepsAccessory = () =>
  Row("gap-1 items-center", Icon("h-3", "bolt"), Text("text-sm font-semibold", "{steps}"), Text("text-xs circular:hidden", "steps"));

export const iconsWidget = () => {
  const row = (names: IconName[]) => Row("gap-3 items-center", ...names.map((n) => Icon("text-white h-5", n)));
  return Col(
    "bg-gradient-to-r from-violet-600 to-rose-500 dark:from-violet-800 dark:to-rose-700 p-4 gap-3 grow",
    Text("text-xs font-semibold text-white", "SHARED ICONS"),
    row(ICONS.slice(0, 7) as IconName[]),
    row(ICONS.slice(7, 14) as IconName[]),
    row(ICONS.slice(14) as IconName[]),
  );
};

export const agendaWidget = () =>
  Card(
    Header("AGENDA", "{count} events"),
    List(
      "gap-2 grow",
      "events",
      Row("gap-2 items-center", Text("text-xs font-semibold text-primary", "{item.time}"), Text("text-sm text-text", "{item.title}")),
      12,
    ),
  );

export const weatherWidget = () =>
  Col(
    "bg-gradient-to-b from-blue-500 to-blue-700 dark:from-blue-800 dark:to-slate-900 p-4 gap-1 grow",
    Row("gap-1 items-center", Icon("text-white h-4", "cloud"), Text("text-xs font-semibold text-white", "{option}")),
    Spacer(),
    Text("text-4xl font-bold text-white", "{temp}°"),
    Text("text-sm text-blue-50", "{cond}"),
  );

export const orderActivity = () =>
  Col(
    "bg-gradient-to-r from-emerald-600 to-emerald-800 p-4 gap-2",
    Row("gap-2 items-center", Icon("text-white h-5", "home"), Text("text-sm font-semibold text-white", "Order {order}"), Spacer(), Text("text-xs text-emerald-100", "{status}")),
    Progress("text-white bg-emerald-900 h-1.5", "progress"),
    Row("gap-1 items-center", Text("text-xs text-emerald-100", "Arrives in"), Timer("text-xs font-semibold text-white", "eta", "down")),
  );

export const orderAccessory = () => Row("gap-1 items-center", Icon("text-emerald-400 h-3", "home"), Timer("text-xs font-semibold text-white", "eta", "down"));
