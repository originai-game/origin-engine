import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, type DrawnDump, OPEN, STUDY_SEEN, type UiDump, drawn, press, texts } from "./study.ts";

/** Trusting choices to the verdict, then the testimony heard to its end. */
const TO_CLOSED_CASE = [...OPEN, ...press(0.25, "Digit1"), ...press(0.7, "Digit1"), ...press(1.4, "Space"), ...press(1.6, "Space")];

describe("the case on the platform", () => {
  test("the case is saved as it goes and continues after a relaunch", async () => {
    const run = await runPlaytest({
      runs: 2,
      store: "keep",
      invariants: ALWAYS,
      require: ["the case is saved to its slot", "a saved case is found on the title", "the case is restored from its slot"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...OPEN,
        ...press(0.25, "Digit1"),
        "0.70:expect:state:saves==1",
        "0.70:expect:state:savesAnswered==1",
        ...press(0.75, "Digit2"),
        "1.30:expect:state:saves==2",
        "1.30:expect:state:node==reckoning_guarded",
        "1.30:dump_ui:saved.json",
        "1.40:quit",
      ].join(";"),
      then: [
        {
          commands: [
            // The title reads the slot through world.openSave and offers to continue.
            "0.30:expect:state:saveFound==1",
            "0.30:expect:state:saveVersion==2",
            "0.30:expect:state:savedClues==2",
            "0.30:expect:state:savedNode==reckoning_guarded",
            "0.30:dump_ui:title.json",
            "0.32:screenshot:title.png",
            "0.40:ui:activate:#continue-case",
            "0.60:expect:state:restores==1",
            "0.60:expect:state:node==reckoning_guarded",
            "0.60:expect:state:clueCount==2",
            "0.60:expect:state:artifactCount==2",
            "0.60:expect:state:rapport==45",
            "0.70:quit",
          ].join(";"),
        },
      ],
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(texts(run.json<UiDump>("saved.json")), "the save is toasted").toContain("Case saved");
    const relaunched = run.then[0]!;
    const title = texts(relaunched.json<UiDump>("title.json"));
    expect(title, "the title offers the saved case").toContain("Continue the Case");
    expect(title.some((s) => s.includes("2 clues")), "with its clues").toBe(true);
    // The key art fills the title screen behind its menu.
    const art = relaunched.json<UiDump>("title.json").elements.filter((e) => e.kind === "image");
    expect(art.some((e) => e.width >= 1280 && e.height >= 720), "the key art covers the screen").toBe(true);
    relaunched.frame("title.png", () => {
      const px = relaunched.pixels("title.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });

  test("closing the audit unlocks the verdict achievement", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the verdict achievement is unlocked", "the audit is closed"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...TO_CLOSED_CASE,
        "1.80:expect:state:auditStatus==completed",
        "1.90:expect:state:achievementUnlocked==1",
        "1.90:expect:state:achievementNew==1",
        "1.90:expect:state:folioPercent==50",
        "1.90:dump_ui:unlocked.json",
        "1.92:dump_drawn:unlocked-drawn.json",
        "1.92:screenshot:unlocked.png",
        "2.00:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(texts(run.json<UiDump>("unlocked.json")), "the achievement's toast").toContain("Achievement unlocked");
    expect(drawn(run.json<DrawnDump>("unlocked-drawn.json")).length, "the study drawn").toBeGreaterThanOrEqual(STUDY_SEEN);
    run.frame("unlocked.png", () => {
      const px = run.pixels("unlocked.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });

  test("a platform that refuses the achievement and the save shows neither as done", async () => {
    const refused = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the audit is closed"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      platform: { unavailable: ["achievement.unlock", "store.set"] },
      commands: [
        ...TO_CLOSED_CASE,
        "1.90:expect:state:saves==2",
        "1.90:expect:state:savesAnswered==0",
        "1.90:expect:state:auditStatus==completed",
        "1.90:expect:state:achievementUnlocked==0",
        "1.90:dump_ui:refused.json",
        "1.92:dump_drawn:refused-drawn.json",
        "1.92:screenshot:refused.png",
        "2.00:quit",
      ].join(";"),
    });
    expect(refused.hashes[0], "the run replays to the same world").toBe(refused.hashes[1]);
    expect(texts(refused.json<UiDump>("refused.json")), "no toast for an achievement refused").not.toContain("Achievement unlocked");
    expect(drawn(refused.json<DrawnDump>("refused-drawn.json")).length, "the study drawn").toBeGreaterThanOrEqual(STUDY_SEEN);
    refused.frame("refused.png", () => {
      const px = refused.pixels("refused.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });
});
