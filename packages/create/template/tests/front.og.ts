import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface UiDump { elements: { name?: string; role?: string; states?: string[] }[] }
const focused = (ui: UiDump) => ui.elements.find((e) => e.role === "button" && e.states?.includes("focused"))?.name ?? "";

// The first seconds a player has: a pad's press leaves the title, and the
// menu answers its stick, the focus moving to another row with a sound.
test("the menus answer a pad, with sound", async () => {
  const run = await runPlaytest({
    commands: "0.5:gamepad:a;0.55:gamepad:-;1.2:dump_ui:before.json;1.3:gamepad:down;1.35:gamepad:-;1.6:listen:move.wav:0.4;1.7:dump_ui:after.json;1.8:quit",
  });
  const before = focused(run.json<UiDump>("before.json")), after = focused(run.json<UiDump>("after.json"));
  expect(before, "the menu focuses a row for the pad").not.toBe("");
  expect(after, "the stick moves the focus to another row").not.toBe(before);
  expect(run.wav("move.wav").peak, "the focus move is heard").toBeGreaterThan(0.001);
});
