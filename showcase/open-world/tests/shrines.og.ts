import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";
import { reasonOf, type DrawnDump } from "./drawn.ts";

interface GetDump<T> {
  value: T;
}

interface ExpeditionDump {
  discoveredCount: number;
  kindledCount: number;
}

interface SatchelDump {
  picked: number;
  relics: number;
}

interface UiDump {
  elements: { text?: string }[];
}

describe("the wayshrines", () => {
  test("the hearth ember is gathered on the way, the ward finds the shrine and holding use kindles it", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:discoveredCount<=3", "state:kindledCount<=3", "state:relics<=3", "entity:explorer:og.Transform.position.y>-15"],
      require: ["the explorer gathers a relic", "a wayshrine is discovered", "a wayshrine is kindled", "the camera frames a kindled wayshrine", "a kindled wayshrine opens a glade in the grove"],
      budget: budget(ISLAND_PASSES),
      commands: [
        "0.05:show:playing",
        "0.3:expect:state:focusShrine==0",
        // Sprint over the ember's cache and stop short of the hearth shrine.
        "0.35:key_down:ShiftLeft",
        "0.35:key_down:KeyW",
        "1.3:key_up:KeyW",
        "1.3:key_up:ShiftLeft",
        "1.55:get:Satchel:gathered.json",
        "1.6:expect:state:atShrine==1",
        "1.6:expect:state:focusShrine==1",
        "1.65:key_down:KeyE",
        "1.95:dump_ui:holding.json",
        "2.6:key_up:KeyE",
        "2.7:get:Expedition:kindled.json",
        "2.7:expect:state:relics==0",
        "2.8:expect:state:liveShot==shrine",
        "2.8:get:Grove:grove.json",
        "3:expect:entity:shrine-0:og.WindMotor.radius>1",
        "3:expect:entity:shrine-0:og.WindMotor.radius<8",
        "3.6:expect:entity:shrine-0:og.WindMotor.radius>8",
        "3.6:screenshot:kindled.png",
        "3.6:dump_drawn:kindled-drawn.json",
        "4.3:expect:entity:shrine-0:og.WindMotor.strength==0",
        "5.6:expect:state:liveShot==orbit",
        "5.7:quit",
      ].join(";"),
    });

    const gathered = run.json<GetDump<SatchelDump>>("gathered.json").value;
    const kindled = run.json<GetDump<ExpeditionDump>>("kindled.json").value;
    const holding = run.json<UiDump>("holding.json");
    const grove = run.json<GetDump<{ glades: number }>>("grove.json").value;

    expect(run.quit).toBe(true);
    expect(run.hashes[0], "kindling replays to the same world").toBe(run.hashes[1]);
    expect(gathered.relics, "the ember is in the satchel before the shrine").toBe(1);
    expect(kindled.discoveredCount).toBe(1);
    expect(kindled.kindledCount, "holding use for the hold time kindles the hearth shrine").toBe(1);
    expect(grove.glades, "the hearth's glade is the grove's only one").toBe(1);
    expect(holding.elements.some((e) => (e.text ?? "").includes("Hold to kindle")), "the HUD prompts while the shrine is in reach").toBe(true);
    run.frame("kindled.png", () => {
      // The kindled flame is drawn.
      expect(reasonOf(run.json<DrawnDump>("kindled-drawn.json"), "shrine-0/flame"), "the kindled shrine's flame is drawn").toBe("drawn");
    });
  });
});
