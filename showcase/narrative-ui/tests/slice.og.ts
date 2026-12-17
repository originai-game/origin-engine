// The Archivist's Study 1280x720 vertical slice and sole GPU-budgeted playtest:
// key-art title, opening wide study, trusted verdict over the illuminated ledger,
// the grounded reliquary cutscene close-up, and the inspector's folio transcript.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, press } from "./study.ts";

test("The Archivist's Study vertical slice: title, study, verdict, reliquary, and folio", async () => {
  const frames = ["title.png", "study.png", "verdict.png", "reliquary.png", "folio.png"] as const;
  const run = await runPlaytest({
    size: "1280x720",
    runs: 2,
    invariants: ALWAYS,
    require: [
      "a flow choice is taken",
      "the flow reaches a verdict",
      "the reliquary cutscene starts",
      "the reliquary opens",
    ],
    budget: budget("main", "overlay", "gi-probes", "prepass"),
    commands: [
      "0.25:screenshot:title.png",
      "0.35:show:playing",
      "0.60:expect:state:flowNode==arrival",
      "0.60:screenshot:study.png",
      ...press(0.65, "Digit1"),
      ...press(1.10, "Digit1"),
      "1.80:expect:state:node==reckoning_trusted",
      "1.80:expect:state:lineKey==testimony.trusted.1",
      "1.85:screenshot:verdict.png",
      ...press(1.90, "Space"),
      ...press(2.15, "Space"),
      "2.35:expect:state:cutscenePlaying==1",
      "4.15:expect:state:cutsceneOpened==1",
      "4.15:screenshot:reliquary.png",
      "5.65:expect:state:cutscenePlaying==0",
      ...press(5.70, "KeyJ"),
      "5.85:expect:state:drawerOpen==1",
      "5.90:move_to_text:=Transcript",
      "5.92:touch_start",
      "5.95:touch_end",
      "6.10:screenshot:folio.png",
      "6.20:quit",
    ].join(";"),
  });
  expect(run.quit, "the slice reached quit").toBe(true);
  expect(run.hashes[0], "the slice is deterministic on replay").toBe(run.hashes[1]);
  run.frame([...frames], () => {
    for (const f of frames) {
      const { width, height } = run.png(f);
      expect([width, height], `${f} is 1280x720`).toEqual([1280, 720]);
    }
  });
});
