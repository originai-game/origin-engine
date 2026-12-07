import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface GetDump<T> {
  value: T;
}

interface TransformDump {
  position: [number, number, number];
}

interface HeroDump {
  hp: number;
}

interface CavernDump {
  shards: number;
}

interface UiDump {
  elements: { name?: string; text?: string; role?: string }[];
}

describe("Emberwood Cavern 2D platformer", () => {
  test("runs, jumps, dashes with velocityOp, collects shards, takes hazard knockback, and renders HUD", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["entity:hero:og.Transform.position.y>-5"],
      commands: [
        "0.05:shell_show:playing",
        "0.25:expect:state:grounded==1",
        "0.25:get:hero.og.Transform:start-pos.json",
        "0.25:get:hero.Runner:start-hero.json",
        // Jump arc check.
        "0.3:key_down:Space",
        "0.55:get:hero.og.Transform:airborne-pos.json",
        "0.6:key_up:Space",
        // Wait for landing, then run right to collect opening shard at x=10.
        "1.1:key_down:KeyD",
        "1.85:get:hero.og.Transform:ran-pos.json",
        // Trigger velocityOp="set" dash through destructible crate at x=12.5 toward patrolling slime at x=16.5.
        "1.9:key_down:ShiftLeft",
        "1.96:expect:state:vx>10",
        "2.02:key_up:ShiftLeft",
        // Continue running into patrolling slime to verify hazard knockback & HP reduction.
        "2.9:key_up:KeyD",
        "3.0:get:hero.Runner:after-hero.json",
        "3.0:get:CavernRun:after-cavern.json",
        "3.1:dump_ui:hud.json",
        "3.2:quit",
      ].join(";"),
    });

    const startPos = run.json<GetDump<TransformDump>>("start-pos.json").value.position;
    const startHero = run.json<GetDump<HeroDump>>("start-hero.json").value;
    const airbornePos = run.json<GetDump<TransformDump>>("airborne-pos.json").value.position;
    const ranPos = run.json<GetDump<TransformDump>>("ran-pos.json").value.position;
    const afterHero = run.json<GetDump<HeroDump>>("after-hero.json").value;
    const afterCavern = run.json<GetDump<CavernDump>>("after-cavern.json").value;
    const ui = run.json<UiDump>("hud.json");

    expect(run.quit).toBe(true);
    expect(run.hashes[0], "platformer simulation is deterministic across replays").toBe(run.hashes[1]);
    expect(airbornePos[1], "jump launches hero above ground").toBeGreaterThan(startPos[1] + 1.0);
    expect(ranPos[0], "running right advances hero position").toBeGreaterThan(startPos[0] + 2.5);
    expect(afterCavern.shards, "running through glowing ember collects shard").toBeGreaterThanOrEqual(1);
    expect(afterHero.hp, "contacting patrolling slime applies knockback damage").toBeLessThan(startHero.hp);
    expect(ui.elements.some((e) => (e.text ?? "").includes("Shards")), "platformer HUD renders shard counter").toBe(true);
    expect(ui.elements.some((e) => (e.text ?? "").includes("4 / 5")), "platformer HUD reflects reduced vitality").toBe(true);
  });
});
