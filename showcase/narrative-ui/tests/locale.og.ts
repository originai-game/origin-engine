import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, type DrawnDump, OPEN, STUDY_SEEN, type UiDump, drawn, press, texts } from "./study.ts";

describe("the study in three languages", () => {
  test("English, Chinese and Arabic switch at run time, with plurals, formats and a mirrored HUD", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "640x360",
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
        "1.70:key_down:KeyQ",
        "2.00:dump_ui:wheel.json",
        ...press(2.05, "KeyL"),
        "2.25:expect:state:locale==en",
        "2.25:expect:state:cluesLabel==2 clues of 4",
        "2.25:dump_ui:english-wheel.json",
        "2.30:key_up:KeyQ",
        "2.35:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);

    const en = run.json<UiDump>("en.json");
    expect(texts(en), "the English beat title").toContain("The Candlelit Study");
    expect(texts(en)).toContain("Chapter I · Midnight Audit");
    expect(texts(en)).not.toContain("0 clues of 4");
    expect(texts(en)).not.toContain("Solen's Trust");
    expect(texts(en)).not.toContain("LTR");
    expect(en.elements.some((e) => e.role === "radio")).toBe(false);
    const journal = en.elements.find((e) => e.id === "toggle-journal")!;
    const inspect = en.elements.find((e) => e.id === "inspect-lamp")!;
    expect(journal.y + journal.height).toBeLessThanOrEqual(inspect.y);
    expect(texts(run.json<UiDump>("zh.json")), "the Chinese beat title").toContain("烛光书房");
    const ar = run.json<UiDump>("ar.json");
    expect(texts(ar), "the Arabic verdict title").toContain("حكم أمين الأرشيف");
    expect(ar.elements.find((e) => e.id === "toggle-journal")!.x).toBeLessThan(320);
    expect(journal.x).toBeGreaterThan(320);
    const wheel = run.json<UiDump>("wheel.json");
    for (const label of ["السجل", "إعادة المشهد", "تخطي المشهد", "الإعدادات"]) expect(texts(wheel)).toContain(label);
    expect(texts(wheel)).not.toContain("Replay beat");
    const switched = texts(run.json<UiDump>("english-wheel.json"));
    expect(switched).toContain("Replay beat");
    expect(switched).not.toContain("إعادة المشهد");

    // The study behind the HUD is drawn and its fill light is on (the step at 1.62).
    expect(drawn(run.json<DrawnDump>("drawn.json")).length, "the study drawn").toBeGreaterThanOrEqual(STUDY_SEEN);
    run.frame("arabic.png", () => {
      const px = run.pixels("arabic.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });
});
