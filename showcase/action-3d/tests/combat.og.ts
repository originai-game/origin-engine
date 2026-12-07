import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface GetDump<T> {
  value: T;
}

interface TransformDump {
  position: [number, number, number];
}

interface HealthDump {
  value: number;
}

interface ArenaDump {
  foesAlive: number;
  victory: boolean;
  lastDamage: number;
}

interface UiDump {
  elements: { name?: string; text?: string; role?: string; bounds?: { width: number; height: number } }[];
}

describe("Ashfall Keep combat arena", () => {
  test("spawns grounded, moves, dodges with invulnerability, and renders HUD", async () => {
    const run = await runPlaytest({
      invariants: ["entity:knight:og.Transform.position.y>-1"],
      commands: [
        "0.05:shell_show:playing",
        "0.3:expect:state:heroGrounded==1",
        "0.3:get:knight.og.Transform:start.json",
        "0.35:key_down:KeyW",
        "1.1:key_up:KeyW",
        "1.15:get:knight.og.Transform:moved.json",
        "1.2:key_down:Space",
        "1.25:key_up:Space",
        "1.32:expect:state:heroInvulnerable==1",
        "1.32:expect:state:heroStamina<100",
        "1.4:dump_ui:hud.json",
        "1.5:quit",
      ].join(";"),
    });

    const start = run.json<GetDump<TransformDump>>("start.json").value.position;
    const moved = run.json<GetDump<TransformDump>>("moved.json").value.position;
    const ui = run.json<UiDump>("hud.json");

    expect(run.quit).toBe(true);
    expect(Math.hypot(moved[0] - start[0], moved[2] - start[2]), "hero advances across courtyard").toBeGreaterThan(1.5);
    expect(ui.elements.some((e) => (e.text ?? "").includes("150 / 150")), "combat HUD renders hero health readout").toBe(true);
    expect(ui.elements.some((e) => (e.text ?? "").includes("Ashfall Keep")), "combat HUD renders arena title").toBe(true);
  });

  test("melee combo damages and defeats the keep revenant", async () => {
    const steps = [
      "0.05:shell_show:playing",
      "0.2:get:revenant-0.og.Health:before.json",
      "0.25:key_down:KeyW",
      "0.9:key_up:KeyW",
    ];
    // Execute 3 full 3-hit combos (slash -> backslash -> heavy) to defeat the revenant.
    for (const base of [0.95, 3.3, 5.65]) {
      if (base > 1.0) {
        steps.push(`${(base - 0.25).toFixed(2)}:key_down:KeyW`);
        steps.push(`${(base - 0.05).toFixed(2)}:key_up:KeyW`);
      }
      for (const [dt, key] of [[0, "KeyJ"], [0.45, "KeyJ"], [1.05, "KeyK"]] as const) {
        const t = base + dt;
        steps.push(`${t.toFixed(2)}:key_down:${key}`);
        steps.push(`${(t + 0.08).toFixed(2)}:key_up:${key}`);
      }
    }
    steps.push("8.6:get:revenant-0.og.Health:after-foe.json", "8.6:get:Arena:arena.json", "8.8:quit");

    const run = await runPlaytest({
      invariants: ["entity:knight:og.Transform.position.y>-1"],
      commands: steps.join(";"),
    });

    const before = run.json<GetDump<HealthDump>>("before.json").value;
    const afterFoe = run.json<GetDump<HealthDump>>("after-foe.json").value;
    const arena = run.json<GetDump<ArenaDump>>("arena.json").value;

    expect(run.quit).toBe(true);
    expect(before.value).toBeGreaterThan(0);
    expect(arena.lastDamage, "melee strike recorded damage").toBeGreaterThan(0);
    expect(afterFoe.value, "melee combo reduced revenant HP").toBeLessThan(before.value);
    expect(arena.victory, "defeating revenant triggers arena victory").toBe(true);
    expect(arena.foesAlive).toBe(0);
  });
});
