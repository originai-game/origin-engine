import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, type DrawnDump, OPEN, STUDY_SEEN, type UiDump, drawn, press, texts } from "./study.ts";

describe("the investigation's flow", () => {
  test("a trusting inspector reaches the trusted verdict, by key and by pointer", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["a flow choice is taken", "the flow reaches a verdict", "a chapter checkpoint is taken", "evidence filed in the folio", "the study's prop tweens finish"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...OPEN,
        "0.20:expect:state:flowNode==arrival",
        "0.20:expect:state:windowOpen==1",
        "0.20:expect:state:choiceCount==2",
        "0.20:expect:state:chapter==story.chapter.1",
        "0.20:expect:state:rapport==50",
        "0.20:expect:state:caption==The brass lamp hums over",
        ...press(0.25, "Digit1"),
        "0.70:expect:state:flowNode==ledger",
        "0.70:expect:state:lastChoice==inspect_ledger",
        "0.70:expect:state:clueCount==1",
        "0.70:expect:state:rapport==60",
        // The reply is picked with the pointer.
        "0.75:move_to_text:Place the margin cipher",
        "0.78:touch_start",
        "0.82:touch_end",
        "1.40:expect:state:node==reckoning_trusted",
        "1.40:expect:state:rapport==80",
        "1.40:expect:state:endingsReached==1",
        "1.40:expect:state:studyDimmed==1",
        "1.40:expect:state:transcript>=4",
        "1.40:expect:state:caseMapReached==3",
        "1.40:dump_ui:verdict.json",
        "1.42:expect:state:fillIntensity>0",
        "1.42:dump_drawn:drawn.json",
        "1.42:screenshot:verdict.png",
        "4.60:dump_ui:quiet.json",
        "4.65:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const ui = texts(run.json<UiDump>("verdict.json"));
    expect(ui, "the verdict's title").toContain("The Archivist's Verdict");
    expect(ui.some((s) => s.includes("Solen's Trust") && s.includes("+20"))).toBe(true);
    const quiet = texts(run.json<UiDump>("quiet.json"));
    expect(quiet.some((s) => s.includes("Solen's Trust"))).toBe(false);
    expect(quiet).not.toContain("The Archivist's Verdict");
    expect(quiet).not.toContain("Case saved");
    expect(quiet).toContain("Journal");
    expect(quiet).toContain("Reopen the inquiry from the study threshold.");
    expect(ui, "the reopen reply").toContain("Reopen the inquiry from the study threshold.");
    // The study behind the dialogue is drawn and, though dimmed, still lit (the step at 1.42).
    expect(drawn(run.json<DrawnDump>("drawn.json")).length, "the study drawn").toBeGreaterThanOrEqual(STUDY_SEEN);
    run.frame("verdict.png", () => {
      const px = run.pixels("verdict.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });

  test("a guarded inspector breaks the oath, rewinds the chapter and reopens the case", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["a flow choice is taken", "the flow reaches a verdict", "the flow rewinds to the chapter's checkpoint", "Solen answers by a response rule", "an inspection counts toward the audit"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...OPEN,
        // The lamp is inspected: a hotspot of the opening beat, answered by Solen's rule.
        "0.20:expect:state:hotspots==1",
        "0.25:ui:activate:#inspect-lamp",
        "0.40:expect:state:hotspots==0",
        "0.40:expect:state:responses==1",
        "0.40:expect:state:lineKey==said",
        "0.40:expect:state:noteMask==7",
        ...press(0.5, "Digit2"),
        "0.95:expect:state:flowNode==seal",
        "0.95:expect:state:rapport==55",
        ...press(1.0, "Digit1"),
        "1.50:expect:state:node==reckoning_guarded",
        "1.50:expect:state:rapport==45",
        "1.50:expect:state:oathStatus==failed",
        // Paused, the chapter is rewound to its start.
        ...press(1.6, "Escape"),
        "1.75:expect:state:flowPaused==1",
        "1.75:dump_ui:paused.json",
        "1.80:ui:activate:#rewind",
        "2.00:expect:state:flowNode==arrival",
        "2.00:expect:state:rapport==50",
        "2.00:expect:state:flowPaused==0",
        // Through again, the verdict's reply reopens the case from the threshold.
        ...press(2.1, "Digit2"),
        ...press(2.6, "Digit2"),
        "3.10:expect:state:node==reckoning_trusted",
        ...press(3.2, "Digit1"),
        "3.60:expect:state:flowNode==arrival",
        "3.60:expect:state:studyDimmed==0",
        "3.70:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const bookmark = texts(run.json<UiDump>("paused.json"));
    expect(bookmark).toContain("Chapter I · Midnight Audit");
    expect(bookmark).toContain("The Archivist's Verdict");
  });
});
