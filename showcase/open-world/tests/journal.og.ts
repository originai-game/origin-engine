import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";
import { reasonOf, type DrawnDump } from "./drawn.ts";

interface UiDump {
  elements: { text?: string }[];
}

describe("the expedition journal", () => {
  test("a kindled wayshrine is still kindled after a relaunch, and the title offers to continue", async () => {
    const run = await runPlaytest({
      store: "keep",
      platform: { outcomes: { "store.get": ["timeout", "ok"] } },
      invariants: ["state:kindledCount<=3"],
      require: ["a wayshrine is kindled", "a saved journal is found", "the journal is restored over the island"],
      budget: budget(ISLAND_PASSES),
      commands: [
        "0.1:expect:ui:text:Retry journal",
        "0.15:ui:activate:#embark",
        "0.3:expect:ui:text:New Game",
        "0.3:ui:activate:#embark",
        "0.35:key_down:ShiftLeft",
        "0.35:key_down:KeyW",
        "1.3:key_up:KeyW",
        "1.3:key_up:ShiftLeft",
        "1.65:key_down:KeyE",
        "2.6:key_up:KeyE",
        "2.7:expect:state:kindledCount==1",
        "2.9:expect:state:journalSaves>=1",
        "3.0:quit",
      ].join(";"),
      then: [
        {
          commands: [
            "0.1:expect:ui:text:Retry journal",
            "0.1:expect:state:journalSaves==0",
            "0.15:ui:activate:#embark",
            "0.3:expect:state:journalFound==1",
            "0.3:expect:state:journalFoundKindled==1",
            "0.3:expect:state:kindledCount==0",
            "0.35:dump_ui:title.json",
            "0.4:ui:activate:#embark",
            "0.8:expect:state:journalRestores==1",
            "0.8:expect:state:kindledCount==1",
            "0.8:expect:state:discoveredCount==1",
            "0.8:expect:state:relics==0",
            "1.4:screenshot:relit.png",
            "1.4:dump_drawn:relit-drawn.json",
            "1.5:show:paused",
            "1.6:ui:activate:#new-journey",
            "1.7:ui:activate:#replace-journal-confirm",
            "2:expect:ui:text:New Game",
            "2:ui:activate:#embark",
            "2.3:expect:state:kindledCount==0",
            "2.3:expect:state:journalRestores==0",
            "2.4:quit",
          ].join(";"),
        },
      ],
    });

    expect(run.quit).toBe(true);
    const relaunch = run.then[0]!;
    expect(relaunch.quit, "the relaunch reached its quit").toBe(true);
    const title = relaunch.json<UiDump>("title.json");
    expect(title.elements.some((e) => (e.text ?? "").includes("Continue")), "the title offers to continue").toBe(true);
    expect(title.elements.some((e) => (e.text ?? "").includes("1 of 3")), "the title reads the journal's kindled shrines").toBe(true);
    relaunch.frame("relit.png", () => {
      // The relaunched island's hearth shrine burns again: its flame is drawn.
      expect(reasonOf(relaunch.json<DrawnDump>("relit-drawn.json"), "shrine-0/flame"), "the restored flame is drawn").toBe("drawn");
    });
  });
});
