import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, type DrawnDump, OPEN, STUDY_SEEN, type UiDump, drawn, press, texts } from "./study.ts";

/** Trusting choices straight to Solen's trusted testimony. */
const TO_VERDICT = [...OPEN, ...press(0.25, "Digit1"), ...press(0.7, "Digit1")];

describe("Solen's testimony and the reliquary", () => {
  test("Solen testifies in shots, voiced, and the reliquary opens in its cutscene", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: [
        "a line's shot is live",
        "a story solo is one of the study's shots",
        "a line is voiced",
        "Solen barks",
        "Solen's testimony is heard to its end",
        "the reliquary cutscene starts",
        "the reliquary opens",
        "the audit is closed",
        "quest outcomes are reported",
        "the score's clock reaches a bar line",
        "a page turns as evidence is filed",
      ],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        // The welcome line, said in setup, holds the wide shot.
        ...OPEN,
        "0.10:expect:state:storyLines>=1",
        "0.10:expect:state:soloShot==shot-study",
        "0.10:expect:state:auditStage==gather",
        ...TO_VERDICT.slice(OPEN.length),
        "0.76:expect:state:barks>=1",
        "0.76:expect:state:pageTurns>=1",
        "1.30:expect:state:lineKey==testimony.trusted.1",
        "1.30:expect:state:lineSpeaker==solen",
        "1.30:expect:state:lineExpression==relieved",
        "1.30:expect:state:lineShot==shot-solen",
        "1.30:expect:state:liveShot==shot-solen",
        "1.30:expect:state:lineVoiceTicks>0",
        "1.30:expect:state:snapshotActive==1",
        "1.30:expect:state:auditStage==testimony",
        "1.30:dump_ui:testimony.json",
        ...press(1.4, "Space"),
        "1.60:expect:state:lineKey==testimony.trusted.2",
        "1.60:expect:state:liveShot==shot-codex",
        ...press(1.7, "Space"),
        // The testimony heard, the reliquary cutscene plays and the case closes.
        "1.90:expect:state:testimonyHeard==1",
        "1.90:expect:state:cutscenePlaying==1",
        "1.90:expect:state:auditStatus==completed",
        "1.90:expect:state:oathStatus==completed",
        "1.90:expect:state:snapshotActive==0",
        "3.70:expect:state:cutsceneOpened==1",
        // The close shot holds the reliquary in the middle of the frame.
        "3.70:expect:state:reliquaryX>=448",
        "3.70:expect:state:reliquaryX<=832",
        "3.70:expect:state:reliquaryY>=108",
        "3.70:expect:state:reliquaryY<=396",
        "3.70:dump_drawn:reliquary-drawn.json",
        "3.70:screenshot:reliquary.png",
        "5.20:expect:state:cutsceneEnded==1",
        "5.20:expect:state:cutscenePlaying==0",
        "5.20:expect:state:bars>=3",
        "5.30:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const ui = texts(run.json<UiDump>("testimony.json"));
    expect(ui.some((s) => s.includes("Inspector Vale")), "Solen names the inspector").toBe(true);
    expect(ui, "the objective belongs in the folio, not the testimony").not.toContain("Hear Solen's testimony");
    expect(drawn(run.json<DrawnDump>("reliquary-drawn.json")), "the reliquary drawn").toContain("vault-reliquary");
    run.frame("reliquary.png", () => {
      const px = run.pixels("reliquary.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });

  test("the reliquary cutscene can be skipped", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the reliquary cutscene starts", "the cutscene is skipped"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...TO_VERDICT,
        ...press(1.4, "Space"),
        ...press(1.6, "Space"),
        "1.90:expect:state:cutscenePlaying==1",
        ...press(2.0, "KeyS"),
        "2.10:expect:state:cutsceneSkipped==1",
        "2.10:expect:state:cutscenePlaying==0",
        "2.10:expect:state:cutsceneOpened==0",
        "2.20:dump_drawn:skipped-drawn.json",
        "2.20:screenshot:skipped.png",
        "2.30:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(drawn(run.json<DrawnDump>("skipped-drawn.json")).length, "the study drawn again").toBeGreaterThanOrEqual(STUDY_SEEN);
    run.frame("skipped.png", () => {
      const px = run.pixels("skipped.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });
});
