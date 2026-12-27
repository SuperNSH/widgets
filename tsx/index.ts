import { NativeWidgets } from "nsh-widgets/native";
import { snapshot, type Node, type SnapshotOptions } from "./base";

export * from "./base";

export class WidgetError extends Error {
  constructor(
    readonly code: string,
    message: string,
  ) {
    super(message);
    this.name = "WidgetError";
  }
}

function call<T>(f: () => string): T {
  try {
    return JSON.parse(f()) as T;
  } catch (e) {
    throw asError(e);
  }
}

function asError(e: unknown): WidgetError {
  if (e instanceof WidgetError) return e;
  const text = e instanceof Error ? e.message : String(e);
  const m = /^([a-z_]+): ([\s\S]*)$/.exec(text);
  return m ? new WidgetError(m[1], m[2]) : new WidgetError("io", text);
}

async function settle(f: () => Promise<string>): Promise<void> {
  try {
    await f();
  } catch (e) {
    throw asError(e);
  }
}

export type WidgetData = Record<string, unknown>;
export type WidgetAction = { id: string; kind: string; action: string; at: number };

export const Widgets = {
  configure(group: string): void {
    NativeWidgets.configure(group);
  },
  setUi(kind: string, root: Node, options: SnapshotOptions = {}): void {
    call(() => NativeWidgets.setUi(kind, JSON.stringify(snapshot(root, options))));
  },
  setData(kind: string, data: WidgetData): void {
    call(() => NativeWidgets.setData(kind, JSON.stringify(data)));
  },
  update(kind: string, patch: WidgetData): WidgetData {
    return call<WidgetData>(() => NativeWidgets.updateData(kind, JSON.stringify(patch)));
  },
  data(kind: string): WidgetData {
    return call<WidgetData>(() => NativeWidgets.data(kind));
  },
  takeActions(): WidgetAction[] {
    return call<WidgetAction[]>(() => NativeWidgets.takeActions());
  },
  startActivity(kind: string, data: WidgetData = {}): void {
    call(() => NativeWidgets.startActivity(kind, JSON.stringify(data)));
  },
  updateActivity(kind: string, data: WidgetData): void {
    call(() => NativeWidgets.updateActivity(kind, JSON.stringify(data)));
  },
  endActivity(kind: string): void {
    call(() => NativeWidgets.endActivity(kind));
  },
  reload(kind: string): void {
    call(() => NativeWidgets.reload(kind));
  },
  openWindow(kind: string): Promise<void> {
    return settle(() => NativeWidgets.openWindow(kind));
  },
  closeWindow(kind: string): Promise<void> {
    return settle(() => NativeWidgets.closeWindow(kind));
  },
  onChange(kind: string, listener: (data: WidgetData) => void): () => void {
    let stopped = false;
    (async () => {
      while (!stopped) {
        let data: WidgetData;
        try {
          data = JSON.parse(await NativeWidgets.nextChange(kind)) as WidgetData;
        } catch (e) {
          const code = asError(e).code;
          if (code === "unsupported" || code === "no_group_configured") return;
          throw asError(e);
        }
        if (!stopped) listener(data);
      }
    })();
    return () => {
      stopped = true;
    };
  },
};
