import { expect, test } from "nsh/test";
import { WidgetError, Widgets } from "nsh-widgets";

const code = async (call: Promise<void>): Promise<string> => {
  const error = await call.then(() => undefined).catch((e: unknown) => e);
  return error instanceof WidgetError ? error.code : "no error";
};

test("a widget window needs Windows", async () => {
  expect(await code(Widgets.openWindow("Counter"))).toBe("unsupported");
  expect(await code(Widgets.closeWindow("Counter"))).toBe("unsupported");
  expect(await code(Widgets.openWindow("1x"))).toBe("invalid_kind");
});
