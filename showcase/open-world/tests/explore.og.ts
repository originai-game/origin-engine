import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface GetDump<T> {
  value: T;
}

interface ExpeditionDump {
  semanticsQueried: boolean;
  nearestSiteName: string;
  discoveredCount: number;
  weatherKind: string;
}

interface UiDump {
  elements: { name?: string; text?: string; role?: string }[];
}

describe("Vaelen Reach open micro-world", () => {
  test("queries terrain semantics deterministically, discovers a shrine, glides, and cycles weather", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["entity:explorer:og.Transform.position.y>-15"],
      commands: [
        "0.05:shell_show:playing",
        "0.3:expect:state:semanticsQueried==1",
        "0.3:expect:state:grounded==1",
        "0.3:get:Expedition:start.json",
        // Sprint forward toward the first beacon shrine.
        "0.35:key_down:ShiftLeft",
        "0.35:key_down:KeyW",
        "2.0:key_up:KeyW",
        "2.0:key_up:ShiftLeft",
        "2.1:get:Expedition:discovered.json",
        // Cycle weather cleanly via KeyR.
        "2.2:key_down:KeyR",
        "2.25:key_up:KeyR",
        "2.4:expect:state:weatherKind==cloudy",
        // Jump and hold Space past apex to deploy glider in air.
        "2.5:key_down:Space",
        "3.25:expect:state:gliding==1",
        "3.35:key_up:Space",
        "3.45:dump_ui:hud.json",
        "3.55:quit",
      ].join(";"),
    });

    const start = run.json<GetDump<ExpeditionDump>>("start.json").value;
    const discovered = run.json<GetDump<ExpeditionDump>>("discovered.json").value;
    const ui = run.json<UiDump>("hud.json");

    expect(run.quit).toBe(true);
    expect(run.hashes[0], "open-world simulation is deterministic across replays").toBe(run.hashes[1]);
    expect(start.semanticsQueried, "og.terrain.sites/roads semantics queried cleanly").toBe(true);
    expect(start.nearestSiteName.length, "nearest landmark resolved").toBeGreaterThan(0);
    expect(discovered.discoveredCount, "traversing toward beacon discovers a shrine").toBeGreaterThanOrEqual(1);
    expect(ui.elements.some((e) => (e.text ?? "").includes("Stamina")), "reactive HUD renders stamina label").toBe(true);
    expect(ui.elements.some((e) => (e.text ?? "").includes("1 / 3")), "reactive HUD reflects discovered shrine count").toBe(true);
  });
});
