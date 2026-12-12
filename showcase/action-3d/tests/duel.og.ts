import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { OPEN, drawn, script, type DrawnDump } from "./support.ts";

interface Get<T> {
  value: T;
}
interface UiDump {
  elements: { text?: string }[];
}

const ALWAYS = ["entity:knight:og.Transform.position.y>-1", "entity:knight:og.Health.value>=0", "state:foeHp>=0"];

/** Sword combos (slash, backslash, heavy) starting at each time. */
function combos(...starts: number[]): string[] {
  const steps: string[] = [];
  for (const base of starts) {
    for (const [dt, key] of [[0, "KeyJ"], [0.45, "KeyJ"], [1.05, "KeyK"]] as const) {
      steps.push(`${(base + dt).toFixed(2)}:key_down:${key}`, `${(base + dt + 0.08).toFixed(2)}:key_up:${key}`);
    }
  }
  return steps;
}

describe("the duel in the courtyard", () => {
  test("the knight runs, rolls with i-frames and the HUD reads the world", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the intro hands over the duel", "a footfall sounds", "the knight sees the revenant"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: [
        ...OPEN,
        "0.50:expect:state:heroGrounded==1",
        "0.50:expect:state:introDone==1",
        "0.50:get:knight.og.Transform:start.json",
        "0.55:key_down:KeyW",
        "1.30:key_up:KeyW",
        "1.35:get:knight.og.Transform:moved.json",
        "1.40:key_down:Space",
        "1.45:key_up:Space",
        "1.52:expect:state:heroInvulnerable==1",
        "1.52:expect:state:heroStamina<100",
        "1.52:expect:state:heroBusy==1",
        "1.60:dump_ui:hud.json",
        "1.60:dump_drawn:run.json",
        "1.60:screenshot:run.png",
        "1.70:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.quit).toBe(true);
    const start = run.json<Get<{ position: number[] }>>("start.json").value.position;
    const moved = run.json<Get<{ position: number[] }>>("moved.json").value.position;
    expect(Math.hypot(moved[0]! - start[0]!, moved[2]! - start[2]!), "the knight crosses the courtyard").toBeGreaterThan(1.5);
    const texts = run.json<UiDump>("hud.json").elements.map((e) => e.text ?? "");
    expect(texts.some((t) => t.includes("150 / 150")), "the HUD shows the knight's health").toBe(true);
    expect(texts.some((t) => t.includes("Ashfall Keep")), "the HUD shows the keep's name").toBe(true);
    expect(texts.filter((t) => t === "3").length, "the HUD counts three draughts and three knives").toBeGreaterThanOrEqual(2);
    run.frame("run.png", () => {
      const { width, height } = run.pixels("run.png");
      expect(width).toBeGreaterThan(height);
      expect(drawn(run.json<DrawnDump>("run.json")), "the rolling knight is drawn").toContain("knight");
    });
  });

  test("a parry staggers the revenant, which reels at a slower pace", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the revenant roars", "the camera cuts to the roar", "the revenant strikes", "a parry staggers the revenant", "the shield arm comes up"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: [
        ...OPEN,
        // Its second strike lands at about 7.2 s: the guard goes up just before it.
        "6.95:key_down:KeyF",
        "7.30:expect:state:heroGuarding==1",
        "7.30:expect:state:shieldArm==1",
        "7.30:expect:state:foeState==stagger",
        "7.30:expect:state:foePace==0.45",
        "7.30:expect:state:heroHp==150",
        "7.30:get:Arena:parried.json",
        "7.30:dump_drawn:parry.json",
        "7.30:screenshot:parry.png",
        "7.40:key_up:KeyF",
        "8.60:expect:state:foePace==1",
        "8.70:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.json<Get<{ parries: number; lastDamage: number }>>("parried.json").value.parries, "the axe met the parry").toBe(1);
    run.frame("parry.png", () => {
      const { width, height } = run.pixels("parry.png");
      expect(width).toBeGreaterThan(height);
      const shown = drawn(run.json<DrawnDump>("parry.json"));
      expect(shown, "the parrying knight is drawn").toContain("knight");
      expect(shown, "the staggered revenant is drawn").toContain("revenant-0");
    });
  });

  test("combos break the revenant's posture, kill it and the finisher plays in slow motion", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the revenant's posture breaks", "the revenant dies", "the finisher shot goes live"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        "0.50:get:revenant-0.og.Health:before.json",
        ...combos(1.6, 4.0),
        "3.80:get:revenant-0.og.Health:hit.json",
        "3.80:dump_ui:damage.json",
        "4.90:dump_ui:expired.json",
        "6.00:expect:state:liveShot==cam/finisher",
        "6.00:expect:state:timeScale<1",
        "6.00:get:Arena:arena.json",
        "6.00:dump_drawn:victory.json",
        "6.00:screenshot:victory.png",
        "6.10:quit",
      ]),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const health = (file: string) => run.json<Get<{ value: number }>>(file).value.value;
    expect(health("before.json")).toBe(120);
    const loss = health("hit.json") - health("before.json");
    expect(loss).toBeLessThan(0);
    const popups = (file: string) => run.json<UiDump>(file).elements.filter(e => e.text === String(loss));
    expect(popups("damage.json")).toHaveLength(1);
    expect(popups("expired.json")).toHaveLength(0);
    const arena = run.json<Get<{ victory: boolean; foesAlive: number; postureBreaks: number; lastDamage: number }>>("arena.json").value;
    expect(arena.postureBreaks, "the posture broke").toBeGreaterThanOrEqual(1);
    expect(arena.victory, "killing the revenant wins the duel").toBe(true);
    expect(arena.foesAlive).toBe(0);
    run.frame("victory.png", () => {
      const { width, height } = run.pixels("victory.png");
      expect(width).toBeGreaterThan(height);
      expect(drawn(run.json<DrawnDump>("victory.json")), "the finisher's shot draws the fallen revenant").toContain("revenant-0");
    });
  });
});
