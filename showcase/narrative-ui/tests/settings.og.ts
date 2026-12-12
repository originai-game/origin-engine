import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { ALWAYS, type UiDump, elementWithText, press, texts } from "./study.ts";

describe("settings and controls", () => {
  test("the settings screen changes the mix, pace, language, name, motion and the skip key, and they survive a relaunch", async () => {
    const run = await runPlaytest({
      runs: 2,
      store: "keep",
      invariants: ALWAYS,
      require: ["a key is rebound", "a clashing rebind is refused", "a screen-reader request reaches the study", "saved preferences are applied"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      // Every value is set outright, so the second run (which starts from the first's saved
      // preferences) ends in the same world.
      commands: [
        "0.10:ui:activate:#title-settings",
        "0.20:expect:state:settingsOpen==1",
        // The general section: language, pace, text, motion and the inspector's name.
        "0.25:ui:select:#language:en",
        "0.30:ui:set:#scene-pace:1.5",
        "0.35:ui:set:#text-scale:1.1",
        "0.40:ui:act:#reduced-motion:setChecked:true",
        "0.45:ui:set:#inspector-name:Hart",
        // The audio section.
        "0.50:ui:act:#settings-page:section:audio",
        "0.60:ui:set:#volume-music:0.8",
        // The controls section. The skip key: back to S, then K; J is the folio's and is refused.
        "0.65:ui:act:#settings-page:section:controls",
        "0.75:ui:activate:#reset-keys",
        "0.80:expect:state:skipKey==KeyS",
        "0.85:ui:activate:button/Skip key",
        ...press(0.90, "KeyK"),
        "1.00:expect:state:rebinds==1",
        "1.00:expect:state:skipKey==KeyK",
        "1.05:ui:activate:button/Skip key",
        ...press(1.10, "KeyJ"),
        "1.20:expect:state:rebindsRefused==1",
        "1.20:expect:state:skipKey==KeyK",
        "1.20:dump_ui:controls.json",
        "1.25:ui:act:#settings-page:section:general",
        "1.40:move_to_text:=English",
        "1.43:touch_start",
        "1.46:touch_end",
        "1.65:move_to_text:=العربية",
        "1.68:touch_start",
        "1.71:touch_end",
        "1.95:expect:state:musicVolume==0.8",
        "1.95:expect:state:pace==1.5",
        "1.95:expect:state:textScale==1.1",
        "1.95:expect:state:reducedMotion==1",
        "1.95:expect:state:locale==ar",
        "1.95:expect:state:a11y>=5",
        "1.95:dump_ui:settings.json",
        "2.00:screenshot:settings.png",
        "2.05:quit",
      ].join(";"),
      then: [
        {
          commands: [
            "0.50:expect:state:musicVolume==0.8",
            "0.50:expect:state:pace==1.5",
            "0.50:expect:state:locale==ar",
            "0.50:expect:state:skipKey==KeyK",
            "0.50:expect:state:reducedMotion==1",
            "0.55:show:playing",
            "0.80:expect:state:flowSpeed==1.5",
            "0.80:dump_ui:relaunched.json",
            "0.90:quit",
          ].join(";"),
        },
      ],
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const settings = texts(run.json<UiDump>("settings.json"));
    expect(settings, "the Arabic settings title").toContain("الإعدادات");
    expect(settings, "the inspector's new name").toContain("Hart");
    const relaunched = run.then[0]!;
    expect(relaunched.json<UiDump>("relaunched.json").elements.some((e) => (e.text ?? "").includes("Hart")), "Solen greets the renamed inspector").toBe(true);
    // The refused key is told to the player: the row names the action that holds it.
    expect(texts(run.json<UiDump>("controls.json")), "the clash notice").toContain("Already used by Journal");
    // The page's title is on screen.
    const heading = elementWithText(run.json<UiDump>("settings.json"), "الإعدادات");
    expect(heading && heading.x >= 0 && heading.x + heading.width <= 1280 && heading.y >= 0 && heading.y + heading.height <= 720, "the settings title on screen").toBe(true);
    run.frame("settings.png", () => {
      const px = run.pixels("settings.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });

  test("a pad moves focus along the title, and the action wheel opens on its key", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["a screen-reader request reaches the study"],
      budget: budget("main", "overlay", "gi-probes", "prepass"),
      commands: [
        // A pad on the title: focus moves right to the settings and A opens them.
        "0.05:gamepad:-",
        "0.10:expect:state:padConnected==1",
        "0.15:gamepad:right",
        "0.20:gamepad:-",
        "0.25:gamepad:a",
        "0.30:gamepad:-",
        "0.40:expect:state:settingsOpen==1",
        "0.40:expect:state:device==gamepad",
        "0.45:gamepad:b",
        "0.50:gamepad:-",
        "0.60:expect:state:settingsOpen==0",
        "0.65:show:playing",
        ...press(1.05, "ArrowDown"),
        "1.15:dump_ui:before.json",
        "1.20:key_down:KeyQ",
        "1.40:expect:state:wheelOpen==1",
        "1.40:move_to_text:Replay beat",
        "1.55:dump_ui:wheel.json",
        "1.55:screenshot:wheel.png",
        ...press(1.60, "ArrowLeft"),
        "1.70:dump_ui:previous.json",
        "1.75:key_up:KeyQ",
        "2.00:dump_ui:returned.json",
        "2.05:key_down:KeyQ",
        ...press(2.25, "ArrowRight"),
        ...press(2.35, "Enter"),
        "2.50:expect:state:wheelOpen==0",
        "2.50:expect:state:drawerOpen==1",
        "2.55:key_up:KeyQ",
        // A screen reader closes the folio again.
        "2.65:ui:activate:#toggle-journal",
        "2.75:expect:state:drawerOpen==0",
        "2.75:expect:state:a11y>=1",
        "2.80:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const focused = (file: string) => run.json<UiDump>(file).elements.find((e) => e.states.includes("focused"))?.id;
    expect(focused("before.json")).toBe("choice-1");
    expect(focused("wheel.json")).toBe("action-wheel");
    expect(focused("returned.json")).toBe("choice-1");
    // The highlighted label appears twice: on its sector and in the hub.
    const labels = (file: string, label: string) => run.json<UiDump>(file).elements.filter((e) => e.path.includes("/action-wheel/") && e.text === label);
    expect(labels("wheel.json", "Replay beat")).toHaveLength(2);
    expect(labels("previous.json", "Journal")).toHaveLength(2);
    expect(texts(run.json<UiDump>("wheel.json")), "the wheel's folio entry").toContain("Journal");
    // The wheel sits whole on screen, around its centre.
    const wheel = run.json<UiDump>("wheel.json").elements.find((e) => e.id === "action-wheel");
    expect(wheel, "the wheel is drawn").toBeDefined();
    expect(wheel!.x >= 0 && wheel!.x + wheel!.width <= 1280 && wheel!.y >= 0 && wheel!.y + wheel!.height <= 720, "the wheel on screen").toBe(true);
    expect(Math.abs(wheel!.x + wheel!.width / 2 - 640), "the wheel centred").toBeLessThan(64);
    run.frame("wheel.png", () => {
      const px = run.pixels("wheel.png");
      expect(px.width).toBeGreaterThan(px.height);
    });
  });
});
