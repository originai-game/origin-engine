// What tests/crowd.og.ts checks of the presentation, from its dump_motion
// files: run inside its frame, where a renderer presents the families.
import { expect } from "bun:test";
import { CROWD_FAR, CROWD_MIDDLE, CUT_HUMAN, RELEASE_LAYER, STEP } from "../src/main.ts";

interface V { x: number; y: number; z: number }
export interface Pose { joints: string[]; positions: V[]; steps: number; clip: string; tier: number; layers: string[]; ground: number[]; inertia: number }
export interface Dump {
  agents: { entity: number; goal: string; completed: number }[];
  model: { families: { entity: number; pose: Pose | null }[] };
}

// Spawn order in src/main.ts.
export const HUMAN = 0, CANINE = 1, UNGULATE = 2, FELINE = 3, MIX = 4, RUNNER = 5, CROWD = 6;
/** The ticks dumped: every tick around the human's cut, and a few more. */
export const TICKS = [...new Set([...Array.from({ length: 50 }, (_, k) => 95 + k), 160, 175, 280])];
/** A command's time for tick `t`'s dump. */
export const at = (t: number) => ((t - 0.03) / 30).toFixed(4);
const index = (e: number) => e % 2 ** 32;
export const pose = (d: Dump, e: number) => d.model.families.find((f) => index(f.entity) === e)!.pose!;
export const goal = (d: Dump, e: number) => d.agents.find((a) => index(a.entity) === e)!;
/** The largest distance any joint moved between two poses, m. */
const moved = (a: Pose, b: Pose) => Math.max(...a.positions.map((p, k) => Math.hypot(p.x - b.positions[k]!.x, p.y - b.positions[k]!.y, p.z - b.positions[k]!.z)));

export function presented(read: (file: string) => Dump): void {
  const d = (t: number) => read(`t${t}.json`);
  const end = read("end.json");

  // The step: the human's and the canine's feet reach it, and stand on it.
  const onStep = (p: Pose) => p.ground.some((g) => Math.abs(g - STEP.height) < 0.01);
  const humanOn = TICKS.filter((t) => t <= CUT_HUMAN && onStep(pose(d(t), HUMAN)));
  expect(humanOn.length, "the human's ground reads the step while it crosses").toBeGreaterThan(5);
  for (const t of humanOn) {
    const p = pose(d(t), HUMAN);
    for (const [k, n] of ["LeftFoot", "RightFoot"].entries()) {
      const f = p.positions[p.joints.indexOf(n)]!;
      if (Math.abs(p.ground[k]! - STEP.height) < 0.01 && f.x > STEP.x0 + 0.15 && f.x < STEP.x1 - 0.15) {
        expect(f.y, `tick ${t}: ${n} over the step stands above it`).toBeGreaterThan(STEP.height);
      }
    }
  }
  expect(TICKS.some((t) => onStep(pose(d(t), CANINE))), "the canine's paws reach the step").toBe(true);

  // The cut: the pose is carried on, never jumps.
  const step = (t: number) => moved(pose(d(t - 1), HUMAN), pose(d(t), HUMAN));
  const walk = TICKS.filter((t) => t > 96 && t < CUT_HUMAN).map(step);
  const cut = TICKS.filter((t) => t >= CUT_HUMAN && t < CUT_HUMAN + 9).map(step);
  const worst = Math.max(...walk);
  expect(Math.max(...cut), `no joint jumps at the cut (walking ${worst.toFixed(3)} m a tick; cut ${cut.map((c) => c.toFixed(3))})`).toBeLessThanOrEqual(1.5 * worst + 0.02);
  expect(pose(d(CUT_HUMAN + 1), HUMAN).inertia, "the cut owes the pose a turn").toBeGreaterThan(0);
  expect(pose(d(CUT_HUMAN + 1), HUMAN).clip).toBe("motion/human-trained.safetensors");

  // The masked layer shows, then blends out once released.
  expect(pose(d(100), HUMAN).layers).toEqual(["arms"]);
  expect(pose(d(RELEASE_LAYER + 25), HUMAN).layers, "released and gone").toEqual([]);

  // Every trained clip plays: the embodied rollouts, the human's, one retargeted.
  expect(pose(d(100), UNGULATE).clip).toBe("motion/ungulate-left.safetensors");
  expect(pose(d(100), MIX).clip, "the feline's rollout on the canine").toBe("motion/feline-left.safetensors");
  expect(pose(d(100), MIX).joints).toHaveLength(34);
  expect(pose(d(100), RUNNER).clip).toBe("motion/human-trained.safetensors");
  expect(pose(end, CANINE).clip, "the canine walks, then plays its rollout").toBe("motion/canine-left.safetensors");
  expect(pose(end, FELINE).clip, "the pounce has ended").toBe("");

  // Tiers by distance; every model steps every tick at every tier.
  const tiers = end.model.families.map((f) => [index(f.entity), f.pose!.tier] as const);
  expect(tiers).toHaveLength(CROWD + CROWD_MIDDLE + CROWD_FAR);
  for (const [e, tier] of tiers) {
    expect(tier, `agent ${e}'s tier`).toBe(e < CROWD ? 0 : e < CROWD + CROWD_MIDDLE ? 1 : 2);
  }
  expect([...new Set(end.model.families.map((f) => f.pose!.steps))], "every model steps 30 times a second").toHaveLength(1);
}
