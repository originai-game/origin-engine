import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface UiDump { elements: { id: string; name?: string; role?: string; states?: string[] }[] }
const focused = (ui: UiDump) => ui.elements.find((e) => e.role === "button" && e.states?.includes("focused"))?.name ?? "";

// The title menu answers the gamepad stick, moving focus between rows with sound.
test("the menus answer a pad, with sound", async () => {
  const run = await runPlaytest({
    commands: "0.3:dump_ui:before.json;0.4:gamepad:down;0.45:gamepad:-;0.7:listen:move.wav:0.4;0.8:dump_ui:after.json;0.9:quit",
  });
  const before = focused(run.json<UiDump>("before.json")), after = focused(run.json<UiDump>("after.json"));
  expect(before, "the menu focuses a row for the pad").not.toBe("");
  expect(after, "the stick moves the focus to another row").not.toBe(before);
  expect(run.wav("move.wav").peak, "the focus move is heard").toBeGreaterThan(0.001);
});

test("the pointer can focus and open settings through the screen safe area", async () => {
  const run = await runPlaytest({
    commands: "0:show:paused;0.5:touch_move_to:settings;0.7:dump_ui:hover.json;0.8:touch_start;0.9:touch_end;1.3:dump_ui:settings.json;1.4:quit",
  });
  const hover = run.json<UiDump>("hover.json").elements;
  expect(hover.find((e) => e.id === "settings")?.states).toContain("focused");
  expect(run.json<UiDump>("settings.json").elements.some((e) => e.role === "slider")).toBe(true);
});
