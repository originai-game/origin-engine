import { expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";
import { type UiDump, press, texts } from "./dump.ts";

test("a saved case is told of, found on the title after a relaunch, and continued", async () => {
  const run = await runPlaytest({
    runs: 2,
    store: "keep",
    commands: timeline([
      [0.10, "ui:activate:#new"],
      ...press(0.3, "Digit1"),
      ...press(0.6, "Digit1"),
      [0.80, "expect:state:filed==2"],
      [0.80, "expect:state:kept==2"],
      [0.80, "dump_ui:saved.json"],
      [0.90, "quit"],
    ]),
    then: [{
      commands: [
        "wait:0.3;expect:state:found==2",
        "expect:state:filed==0",
        "dump_ui:title.json",
        "screenshot:title.png",
        "wait:0.1;ui:activate:#continue",
        "wait:0.2;expect:state:restored==1",
        "expect:state:filed==2",
        "dump_ui:continued.json",
        "wait:0.1;quit",
      ].join(";"),
    }],
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
  expect(texts(run.json<UiDump>("saved.json"))).toContain("Case saved");
  const title = texts(run.then[0]!.json<UiDump>("title.json"));
  expect(title).toContain("Continue the Case");
  expect(title.some((s) => s.includes("2 clues"))).toBe(true);
  expect(texts(run.then[0]!.json<UiDump>("continued.json"))).toContain("Archivist Solen");
});

test("a save the platform refuses is not told of as done", async () => {
  const run = await runPlaytest({
    platform: { unavailable: ["store.set"] },
    commands: timeline([[0.02, "show:playing"], ...press(0.3, "Digit1"), [0.60, "expect:state:saves==1"], [0.60, "expect:state:kept==0"], [0.60, "dump_ui:refused.json"], [0.70, "quit"]]),
  });
  expect(texts(run.json<UiDump>("refused.json"))).not.toContain("Case saved");
});

test("the journal's entries are one tab stop, picked by keys, pad and touch", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: timeline([
      [0.02, "show:playing"],
      [0.20, "move_to_text:=Journal"],
      [0.23, "touch_start"],
      [0.26, "touch_end"],
      [0.35, "expect:state:journal==1"],
      // A key after a touch only shows where the focus is.
      ...press(0.36, "Tab"),
      ...press(0.41, "Tab"),
      ...press(0.46, "End"),
      ...press(0.52, "Enter"),
      [0.60, "expect:state:entry==cipher"],
      [0.62, "gamepad:up"],
      [0.64, "gamepad:-"],
      [0.66, "gamepad:up"],
      [0.68, "gamepad:-"],
      [0.70, "gamepad:a"],
      [0.72, "gamepad:-"],
      [0.78, "expect:state:entry==ledger"],
      [0.78, "dump_ui:pad.json"],
      [0.79, "gamepad:off"],
      [0.81, "move_to_text:=Folded Margin Cipher"],
      [0.83, "touch_start"],
      [0.85, "touch_end"],
      [0.94, "expect:state:entry==cipher"],
      [0.96, "move_to_text:=Notes"],
      [0.98, "touch_start"],
      [1.00, "touch_end"],
      [1.10, "expect:state:tab==notes"],
      [1.10, "dump_ui:notes.json"],
      [1.20, "quit"],
    ]),
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
  // The list says its choice apart from the focus.
  expect(run.json<UiDump>("pad.json").elements.find((e) => e.role === "listbox")?.value).toBe("Smudged Margin Ink");
  expect(texts(run.json<UiDump>("notes.json"))).toContain("Charter insured for £1,250,000.00 (1.3M)");
});
