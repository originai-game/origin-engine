import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, type DrawnDump, OPEN, STUDY_SEEN, type UiDump, drawn, press, texts } from "./study.ts";

describe("the study in three languages", () => {
  test("English, Chinese and Arabic switch at run time, with plurals, formats and a mirrored HUD", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["each locale titles the study", "the study reads right to left"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        ...OPEN,
        "0.20:expect:state:locale==en",
        "0.20:expect:state:localesLoaded==3",
        "0.20:expect:state:cluesLabel==0 clues of 4",
        "0.20:expect:state:charter==Charter insured for £1,250,000.00 (1.3M)",
        "0.25:dump_ui:en.json",
        // The language key cycles English, Chinese, Arabic.
        ...press(0.3, "KeyL"),
        "0.40:expect:state:locale==zh-CN",
        "0.40:expect:state:direction==ltr",
        "0.45:dump_ui:zh.json",
        ...press(0.5, "KeyL"),
        "0.60:expect:state:locale==ar",
        "0.60:expect:state:direction==rtl",
        "0.60:expect:state:cluesLabel==لا أدلة من 4",
        // Arabic plurals: one clue, then two.
        ...press(0.7, "Digit1"),
        "1.10:expect:state:cluesLabel==دليل واحد من 4",
        ...press(1.2, "Digit1"),
        "1.60:expect:state:cluesLabel==دليلان من 4",
        "1.60:dump_ui:ar.json",
        "1.62:expect:state:fillIntensity>0",
        "1.62:dump_drawn:drawn.json",
        "1.62:screenshot:arabic.png",
        // The language buttons pick a language by pointer too.
        "1.70:move_to_text:=EN",
        "1.72:touch_start",
        "1.75:touch_end",
        "1.85:expect:state:locale==en",
        "1.85:expect:state:cluesLabel==2 clues of 4",
        "1.90:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);

    expect(texts(run.json<UiDump>("en.json")), "the English beat title").toContain("The Candlelit Study");
    expect(texts(run.json<UiDump>("zh.json")), "the Chinese beat title").toContain("烛光书房");
    const ar = run.json<UiDump>("ar.json");
    expect(texts(ar), "the Arabic verdict title").toContain("حكم أمين الأرشيف");
    // Right to left: the chapter panel, at the start edge, sits on the right half.
    const chapter = ar.elements.find((e) => e.text === "الفصل الأول · تدقيق منتصف الليل");
    expect(chapter, "the Arabic chapter line").toBeDefined();
    expect(chapter!.x).toBeGreaterThan(640);

    // The study behind the HUD is drawn and its fill light is on (the step at 1.62).
    expect(drawn(run.json<DrawnDump>("drawn.json")).length, "the study drawn").toBeGreaterThanOrEqual(STUDY_SEEN);
    run.frame("arabic.png", () => {
      const px = run.pixels("arabic.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });
});
