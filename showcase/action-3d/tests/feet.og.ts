// og.motion's drawn feet on the victory lap, measured from where they are
// drawn (dump_motion's `footing`, never a contact channel): the knight (an
// og.MotionAgent with his og.CharacterController) cheers as the gate opens
// and walks through it; the squire (one without) walks his round by the gate,
// hails and cheers. The thresholds are the animation guide's
// (`og api show animation`, §2.1). The motion model runs only with a renderer.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { OPEN, script } from "./support.ts";

interface Slides {
  samples: number;
  over0_1: number;
  over0_3: number;
  maxMps: number;
}
interface Agent {
  entity: number;
  footing: { segments: Record<string, Slides>; held: { frames: number; floating: number; maxM: number } };
}

/** The animation guide's footing guards for one agent, its airborne frames aside. */
function expectFooting(a: Agent): void {
  const segments = Object.entries(a.footing.segments).filter(([s]) => s !== "air");
  const sum = (f: (s: Slides) => number) => segments.reduce((n, [, s]) => n + f(s), 0);
  const samples = sum((s) => s.samples);
  const slow = sum((s) => s.over0_1);
  const fast = segments.filter(([s]) => s !== "takeoff").reduce((n, [, s]) => n + s.over0_3, 0);
  const what = `agent ${a.entity}: ${JSON.stringify(a.footing)}`;
  expect(samples, `${what}: feet on the ground in at least 300 samples`).toBeGreaterThanOrEqual(300);
  expect(slow, `${what}: at most 5% of samples on the ground faster than 0.1 m/s`).toBeLessThanOrEqual(0.05 * samples);
  expect(fast, `${what}: no foot on the ground faster than 0.3 m/s outside a takeoff`).toBe(0);
  expect(a.footing.held.frames, `${what}: a pose is held`).toBeGreaterThan(0);
  expect(a.footing.held.floating, `${what}: a held pose never holds a foot over 3 cm`).toBe(0);
}

describe("feet", () => {
  test("planted feet stay put through the cheer and the walk through the gate", async () => {
    const run = await runPlaytest({
      require: ["the knight cheers"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        "1.00:kill",
        "4.50:expect:state:victoryStage==2",
        "4.60:teleport:knight:0,0.02,-6",
        "4.60:set:knight.Hero.facing=3.1416",
        "4.60:set:knight.og.OrbitCamera.azimuth=0",
        "7.20:key_down:KeyW",
        "8.20:key_up:KeyW",
        "8.30:screenshot:lap.png",
        "8.30:dump_motion:feet.json",
        "8.35:quit",
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    run.frame("lap.png", () => {
      const agents = run.json<{ model: { agents: Agent[] } }>("feet.json").model.agents;
      expect(agents, "the knight and the squire are drawn motion agents").toHaveLength(2);
      for (const a of agents) expectFooting(a);
    });
  });

  test("the squire's planted feet stay put on his round, his hail and his cheer", async () => {
    const run = await runPlaytest({
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([...OPEN, "11.00:expect:state:squireGoalsDone==6", "11.00:expect:state:squireGoal==none", "11.00:screenshot:round.png", "11.00:dump_motion:round.json", "11.05:quit"]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    run.frame("round.png", () => {
      const agents = run.json<{ model: { agents: Agent[] } }>("round.json").model.agents;
      expect(agents, "the squire is the one drawn motion agent before the victory").toHaveLength(1);
      expectFooting(agents[0]!);
    });
  });
});
