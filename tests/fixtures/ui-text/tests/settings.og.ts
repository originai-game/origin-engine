import { expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";
import { type UiDump, outside, press, texts } from "./dump.ts";

test("the settings page changes language, text, motion, name, mix and a key, refuses a clash, and all of it outlives the session", async () => {
  const run = await runPlaytest({
    runs: 2,
    store: "keep",
    size: "1280x720",
    // Every value is set outright: the second run starts from what the first kept.
    commands: timeline([
      [0.10, "ui:activate:#settings"],
      [0.20, "expect:state:settings==1"],
      [0.25, "ui:select:#language:en"],
      [0.30, "ui:set:#text-scale:1.1"],
      [0.35, "ui:act:#reduced-motion:setChecked:true"],
      [0.40, "ui:set:#name:Hart"],
      [0.45, "ui:act:#settings-page:section:audio"],
      [0.55, "ui:set:#music:0.8"],
      [0.60, "ui:act:#settings-page:section:controls"],
      [0.70, "ui:activate:#reset-keys"],
      [0.80, "expect:state:skipKey==KeyS"],
      [0.85, "ui:activate:button/Skip key"],
      ...press(0.9, "KeyK"),
      [1.00, "expect:state:rebinds==1"],
      [1.00, "expect:state:skipKey==KeyK"],
      [1.05, "ui:activate:button/Skip key"],
      ...press(1.1, "KeyJ"),
      [1.20, "expect:state:refused==1"],
      [1.20, "expect:state:skipKey==KeyK"],
      [1.20, "dump_ui:controls.json"],
      [1.25, "ui:act:#settings-page:section:general"],
      // The list opens and is picked from by touch.
      [1.40, "move_to_text:=English"],
      [1.43, "touch_start"],
      [1.46, "touch_end"],
      [1.65, "move_to_text:=العربية"],
      [1.68, "touch_start"],
      [1.71, "touch_end"],
      [1.95, "expect:state:locale==ar"],
      [1.95, "expect:state:a11y>=5"],
      [1.95, "dump_ui:settings.json"],
      [1.95, "screenshot:settings.png"],
      [2.05, "move_to_text:=اللغة"],
      [2.15, "ui:select:#language:en"],
      [2.30, "dump_ui:retold.json"],
      [2.35, "ui:select:#language:ar"],
      [2.50, "quit"],
    ]),
    then: [{
      commands: [
        "wait:0.5;expect:state:locale==ar",
        "expect:state:music==0.8",
        "expect:state:textScale==1.1",
        "expect:state:reducedMotion==1",
        "expect:state:skipKey==KeyK",
        "wait:0.05;show:playing",
        "wait:0.25;dump_ui:relaunched.json",
        "wait:0.1;quit",
      ].join(";"),
    }],
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
  // The row names the action that holds the key.
  expect(texts(run.json<UiDump>("controls.json"))).toContain("Already used by Journal");
  const settings = run.json<UiDump>("settings.json");
  expect(texts(settings)).toContain("الإعدادات");
  expect(texts(settings)).toContain("Hart");
  // A slider is held over the height of its row, however thin its skin draws the track.
  expect(settings.elements.find((e) => e.id === "text-scale")!.height).toBeGreaterThanOrEqual(40);
  // What describes the row under the pointer follows the language, though nothing entered the row anew.
  expect(texts(run.json<UiDump>("retold.json"))).toContain("Dialogue, journal, and menu language.");
  // The engine's own words on the page.
  expect(texts(settings)).toContain("رجوع");
  expect(texts(settings)).toContain("تشغيل");
  expect(outside(settings, 1280, 720)).toEqual([]);
  expect(texts(run.then[0]!.json<UiDump>("relaunched.json")).some((s) => s.includes("Hart"))).toBe(true);
});

test("a pad opens and leaves the settings, the wheel takes the focus over the HUD and gives it back, and a key opens the journal in its place", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: timeline([
      [0.05, "gamepad:-"],
      [0.15, "gamepad:right"],
      [0.20, "gamepad:-"],
      [0.25, "gamepad:a"],
      [0.30, "gamepad:-"],
      [0.40, "expect:state:settings==1"],
      [0.45, "gamepad:b"],
      [0.50, "gamepad:-"],
      [0.60, "expect:state:settings==0"],
      [0.65, "show:playing"],
      ...press(1.05, "ArrowDown"),
      [1.15, "dump_ui:before.json"],
      [1.20, "key_down:KeyQ"],
      [1.40, "expect:state:wheel==1"],
      [1.40, "move_to_text:Replay beat"],
      [1.55, "dump_ui:wheel.json"],
      [1.60, "key_up:KeyQ"],
      [1.85, "expect:state:wheel==0"],
      [1.85, "dump_ui:returned.json"],
      ...press(1.90, "KeyJ"),
      [2.20, "expect:state:journal==1"],
      [2.20, "dump_ui:journal.json"],
      ...press(2.25, "KeyJ"),
      [2.35, "expect:state:journal==0"],
      [2.40, "quit"],
    ]),
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
  const focused = (name: string) => run.json<UiDump>(`${name}.json`).elements.find((e) => e.states.includes("focused"))?.id;
  expect(focused("before")).toBe("choice-1");
  expect(focused("wheel")).toBe("wheel");
  expect(focused("returned")).toBe("choice-1");
  const hud = (name: string) => run.json<UiDump>(`${name}.json`).elements.some((e) => e.id === "open-journal");
  expect([hud("wheel"), hud("journal")]).toEqual([true, false]);
  // On its sector and in the hub.
  expect(run.json<UiDump>("wheel.json").elements.filter((e) => e.path.includes("/wheel/") && e.text === "Replay beat")).toHaveLength(2);
});
