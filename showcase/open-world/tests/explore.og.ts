import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";
import { reasonOf, type DrawnDump } from "./drawn.ts";

interface UiDump {
  elements: { text?: string }[];
}

describe("crossing the island", () => {
  test("sprints to the hearth, glides on the chase camera, and steps the weather into the sea gale", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["entity:explorer:og.Transform.position.y>-15", "state:stamina>=0", "state:stamina<=100"],
      require: ["a wayshrine is discovered", "lightning strikes the island"],
      budget: budget(ISLAND_PASSES),
      commands: [
        "0.05:show:playing",
        "0.3:expect:state:grounded==1",
        "0.3:expect:state:liveShot==orbit",
        "0.35:key_down:ShiftLeft",
        "0.35:key_down:KeyW",
        "2.0:key_up:KeyW",
        "2.0:key_up:ShiftLeft",
        "2.1:expect:state:discoveredCount==1",
        // Jump and hold Space past the apex: the glider opens and the brain cuts to the chase camera.
        "2.2:key_down:Space",
        "2.95:expect:state:gliding==1",
        "3.0:expect:state:liveShot==glide",
        "3.0:screenshot:glide.png",
        "3.0:dump_drawn:glide-drawn.json",
        "3.05:key_up:Space",
        "3.15:dump_ui:hud.json",
        // R steps fair, cloudy, rain, fog, storm, then the island's own gale.
        ...[3.3, 3.4, 3.5, 3.6, 3.7].flatMap((t) => [`${t}:key_down:KeyR`, `${t + 0.04}:key_up:KeyR`]),
        "3.8:expect:state:weatherKind==gale",
        "3.8:expect:state:galeDrawn==1",
        "6.0:expect:state:strikes>=1",
        "6.1:quit",
      ].join(";"),
    });

    const ui = run.json<UiDump>("hud.json");
    expect(run.quit).toBe(true);
    expect(run.hashes[0], "crossing the island replays to the same world").toBe(run.hashes[1]);
    expect(ui.elements.some((e) => (e.text ?? "").includes("Gliding")), "the HUD marks the glide").toBe(true);
    expect(ui.elements.some((e) => (e.text ?? "").includes("1 / 3")), "the HUD counts the found shrine").toBe(true);
    run.frame("glide.png", () => {
      // Gliding over the island: the island is drawn below.
      expect(reasonOf(run.json<DrawnDump>("glide-drawn.json"), "island"), "the island is drawn under the glider").toBe("drawn");
    });
  });
});
