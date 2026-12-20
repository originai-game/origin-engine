// og.motion's skeleton families on og-motion-train's own files: the feline
// agent steered with a turning case's inputs draws the reference's answers,
// a walking feline turns with its path and pounces once, the Wolf and Horse
// drive every bone, and clips play through goals.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { expected } from "../src/case.ts";

interface V { x: number; y: number; z: number }
interface Pose { joints: string[]; positions: V[]; modelPositions: V[]; root: V; heading: number; steps: number; clip: string; bones: number }
interface Dump {
  agents: { entity: number; goal: string; completed: number }[];
  model: { families: { entity: number; pose: Pose | null }[] };
}
interface Entity { components: { "og.Transform": { position: [number, number, number] } } }

// Spawn order in src/main.ts.
const CASE = 1, WOLF = 2, HORSE = 3, FELINE = 4, SOMA = 5, RIG = 6;
const index = (e: number) => e % 2 ** 32;
const STEPS = [15, 30, 60, 90, 120, 150, 180, 209];
// The feline's pounce: after its walks end at (-2.5, 0.5) facing -Z, about 6.7 s.
const POUNCE = Array.from({ length: 18 }, (_, k) => 6.4 + 0.15 * k);
const POUNCE_CLIP = "motion/feline-pounce.safetensors";

const pose = (d: Dump, e: number) => d.model.families.find((f) => index(f.entity) === e)!.pose!;
const goal = (d: Dump, e: number) => d.agents.find((a) => index(a.entity) === e)!;
/** The body's heading from its root to its head: 0 down +Z, π/2 down +X. */
const body = (p: Pose) => {
  const head = p.positions[p.joints.indexOf("Head")]!, root = p.positions[0]!;
  return Math.atan2(head.x - root.x, head.z - root.z);
};

test("families move by their models, turn, pounce once and match og-motion-train's reference", async () => {
  const steps = STEPS.map((t) => [(t - 0.03) / 30, `dump_motion:step${t}.json`] as const);
  const pounce = POUNCE.map((t, k) => [t, `dump_motion:p${k}.json`] as const);
  const script = [...steps, [2, "dump_motion:east.json"] as const, [4.5, "dump_motion:north.json"] as const, ...pounce]
    .sort((a, b) => a[0] - b[0])
    .map(([t, c]) => `${t.toFixed(4)}:${c}`);
  const run = await runPlaytest({
    size: "640x360",
    commands: [...script, "6.5:dump_entity:feline:before.json", "12:dump_motion:end.json", "12:dump_entity:feline:after.json", "12:screenshot:family.png", "12.1:quit"]
      .sort((a, b) => parseFloat(a) - parseFloat(b)).join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  const end = run.json<Dump>("end.json");
  expect(goal(end, WOLF).goal, "the Wolf walked twice, then plays its clip").toBe("play");
  expect(goal(end, WOLF).completed).toBe(2);
  expect(goal(end, RIG).goal, "the rig-only agent still plays its half-speed clip").toBe("play");

  // The pounce is one goal: the feline's two walks, then one play, then nothing.
  const goals = POUNCE.map((_, k) => goal(run.json<Dump>(`p${k}.json`), FELINE).goal);
  const runs = goals.filter((g, k) => g === "play" && goals[k - 1] !== "play").length;
  expect(runs, `one pounce: ${goals.join(",")}`).toBe(1);
  expect(goal(end, FELINE)).toMatchObject({ goal: "none", completed: 3 });
  // ... carrying the Transform its clip's 0.542 m on, along the cat's heading (-Z).
  const at = (f: string) => run.json<Entity>(f).components["og.Transform"].position;
  expect(at("before.json")[2], "the walk ended at z 0.5, before the pounce").toBeGreaterThan(0.45);
  const [x, , z] = at("after.json");
  expect(Math.abs(x + 2.5) + Math.abs(z - (0.5 - 0.542)), `the pounce ends 0.542 m on: ${x}, ${z}`).toBeLessThanOrEqual(1e-3);

  run.frame("family.png", () => {
    for (const t of STEPS) {
      const p = pose(run.json<Dump>(`step${t}.json`), CASE);
      expect(p.steps - 1, "one step a tick").toBe(t);
      const want = expected[t]!;
      const got = p.modelPositions.flatMap((q) => [q.x, q.y, q.z]);
      const worst = Math.max(...got.map((v, k) => Math.abs(v - want.joints[k]!)));
      expect(worst, `step ${t}: every joint within 10 µm of the reference`).toBeLessThanOrEqual(1e-5);
      expect(Math.abs(p.root.x - want.root[0]!) + Math.abs(p.root.z - want.root[1]!), `step ${t}: the root`).toBeLessThanOrEqual(1e-5);
      expect(Math.abs(p.heading - want.heading), `step ${t}: the heading`).toBeLessThanOrEqual(1e-5);
    }
    // The walking feline's body turns with its path: east, then north (-Z).
    expect(Math.abs(body(pose(run.json<Dump>("east.json"), FELINE)) - Math.PI / 2), "facing east on the first walk").toBeLessThanOrEqual(0.15);
    expect(Math.abs(Math.abs(body(pose(run.json<Dump>("north.json"), FELINE))) - Math.PI), "facing north after the turn").toBeLessThanOrEqual(0.15);
    // The pounce is drawn while its goal runs and never after; the cat lands and stands.
    const clips = POUNCE.map((_, k) => pose(run.json<Dump>(`p${k}.json`), FELINE).clip);
    expect(clips.filter((c, k) => c === POUNCE_CLIP && clips[k - 1] !== POUNCE_CLIP), `drawn once: ${clips.join(",")}`).toHaveLength(1);
    clips.forEach((c, k) => expect(c === POUNCE_CLIP, `p${k}: the clip is drawn exactly while its goal runs`).toBe(goals[k] === "play"));
    const cat = pose(end, FELINE);
    expect(cat.clip, "the cat is back on its model").toBe("");
    const toes = ["FrontToe.L", "FrontToe.R", "BackToe.L", "BackToe.R"].map((n) => cat.positions[cat.joints.indexOf(n)]!.y);
    expect(Math.max(...toes), "every toe on the ground after the pounce").toBeLessThanOrEqual(0.02);
    expect(cat.positions[0]!.y, "standing, not crouched").toBeGreaterThan(0.2);

    const poses = new Map(end.model.families.map((f) => [index(f.entity), f.pose!]));
    expect(poses.get(WOLF)!.bones, "the Wolf's 34 joints each drive a bone").toBe(34);
    expect(poses.get(HORSE)!.bones, "the Horse's too").toBe(34);
    expect(poses.get(SOMA)!.joints, "the soma30 family's joints").toHaveLength(30);
    expect(poses.get(RIG)!.clip).toBe("motion/canine-clip.safetensors");
    expect(poses.get(SOMA)!.steps, "the model steps 30 times a second").toBe(361);
  });
});
