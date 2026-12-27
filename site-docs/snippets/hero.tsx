import { Widgets } from "nsh-widgets";
import { ActionButton, ButtonRow, Card, Header, Stat } from "nsh-widgets/kit";

const tree = Card(
  Header("COUNTER"),
  Stat("{count}", "taps"),
  ButtonRow([ActionButton("+1", "inc:count")]),
);

Widgets.setUi("Counter", tree);
Widgets.update("Counter", { count: 0 });
