import { anchorOf, type Experiment, type Scenario } from "./experiment.ts";
import { replayMechanic, type Grammar, type MechanicCandidate } from "./grammar.ts";
import { pulse, validatePlayer, type Persona } from "./player.ts";

export type Workshop = { vocabulary: Grammar; player: Persona; scene: Scenario };

/** Check intermediate payments as well as the payout. An unrelated final
 * score or a feedback event at the wrong decision cannot satisfy a rule. */
export function verifyMechanic(run: Experiment, { player, scene }: Workshop, seeds: number[], mechanic: MechanicCandidate) {
  const { everyTicks, reactionTicks } = player;
  const { witness, resources, rule } = mechanic;
  const actions = new Map(player.actions.map(a => [a.label, a]));
  validatePlayer(player, scene, 1);
  if (!seeds.length || new Set(seeds).size !== seeds.length || actions.size !== player.actions.length ||
      witness.some(a => !actions.get(a)?.key) || actions.get(rule.setup)?.key === actions.get(rule.finish)?.key) throw new Error("invalid mechanic controls");
  const paths = Object.keys(resources);
  const cases = [witness, [...witness].reverse(), [rule.setup, null, ...witness.slice(1)], [...witness, ...witness]];
  const maxTicks = reactionTicks + witness.length * 2 * everyTicks;
  if (maxTicks > scene.maxTicks) throw new Error("mechanic witness exceeds horizon");
  const policies = cases.map((moves, i) => ({ name: `witness${i}`, inputs: moves.flatMap((a, j) =>
    a === null ? [] : pulse(actions.get(a)!, reactionTicks + j * everyTicks, maxTicks)) }));
  const { captureTicks, ...simulation } = scene;
  const rows = run({ ...simulation, visual: false, seeds, maxTicks, track: paths, reads: paths.filter(p => !p.startsWith("facts.")),
    policies, variants: [{ name: "control" }] });
  const checks = seeds.flatMap((seed, s) => cases.map((moves, i) => {
    const row = rows[i], t = row.seeds[s];
    const { changes, events, anchor, gameplay } = t.evidence;
    if (row.policy !== policies[i].name || row.name !== "control" || t.seed !== seed || !changes || !events ||
        anchorOf(t) !== anchorOf(rows[0].seeds[s])) throw new Error("unpaired mechanic trial");
    const steps = Array.from({ length: witness.length * 2 }, (_, j) => moves[j] ?? null);
    const failures: string[] = [];
    if (t.violations || gameplay.metrics.elapsedTicks !== maxTicks) failures.push("incomplete or invalid witness");
    for (const path of paths) {
      const actual = changes.filter(d => d.target === path);
      let value = actual[0]?.before ?? t.numeric[path], cursor = 0;
      if (value !== resources[path].initial) failures.push(`initial ${path}`);
      for (let step = 1; step <= steps.length; step++) {
        while (cursor < actual.length && actual[cursor].tick <= reactionTicks + step * everyTicks) value = actual[cursor++].after;
        if (value !== replayMechanic(mechanic, steps.slice(0, step)).resources[path]) failures.push(`step ${step}: ${path}`);
      }
    }
    const feedback = events.filter(e => e.event === rule.event).map(e => Math.floor((e.tick - anchor.tick - reactionTicks) / everyTicks));
    if (JSON.stringify(feedback) !== JSON.stringify(replayMechanic(mechanic, steps).events.map(e => e.step))) failures.push("feedback timing");
    return { seed, moves, feedback, failures, trajectory: t.evidence.trajectory };
  }));
  return { checks, passed: checks.every(c => !c.failures.length) };
}
