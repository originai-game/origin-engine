import { anchorOf, type Experiment, type Player, type Scenario, type Trial } from "./experiment.ts";

/** Only replay values that occurred naturally. Events on the same tick are
 * witnesses, not causes. The intervention identifies a total effect, not a
 * direct edge between two systems. */
export function learnEffects(run: Experiment, scene: Scenario, seeds: number[], players: Player[], writable: string[]) {
  const track = [...new Set([...scene.track ?? [], scene.gameplay.progress, scene.gameplay.goal.target, ...writable])];
  if (!seeds.length || !players.length || !writable.length || writable.length > 16 || writable.some(t => !t || t.startsWith("facts.")) ||
      new Set(writable).size !== writable.length || new Set(seeds).size !== seeds.length || new Set(players.map(p => p.name)).size !== players.length ||
      players.some(p => p.feedback || p.instrument?.length)) throw new Error("expected distinct resources and fixed input policies");
  const observations = players.flatMap(player => seeds.map(seed => {
    const request = { ...scene, track, visual: false, captureTicks: undefined, seeds: [seed], policies: [player] };
    const control = { name: "control" };
    const sample = run({ ...request, variants: [control] })[0];
    const base = sample.seeds[0];
    const anchor = anchorOf(base);
    if (sample.name !== control.name || sample.policy !== player.name || base.seed !== seed || !base.evidence.changes ||
        !base.evidence.trajectory || base.violations) throw new Error("missing clean causal trace");
    const probes = writable.flatMap(target => {
      const first = base.evidence.changes!.find(d => d.target === target);
      return first ? [{ target, value: first.after, from: first.before }] : [];
    });
    const variants = [control, ...probes.map(({ target, value }, i) => ({ name: `do${i}`, sets: [{ target, value }] }))];
    const rows = run({ ...request, variants });
    const trials = variants.map(({ name }, i) => {
      const row = rows[i], t = row.seeds[0];
      if (row.name !== name || row.policy !== player.name || t.seed !== seed || anchorOf(t) !== anchor || !t.evidence.changes || t.violations) throw new Error("invalid causal branch");
      return t;
    });
    if (trials[0].evidence.trajectory !== base.evidence.trajectory || JSON.stringify(trials[0].evidence.changes) !== JSON.stringify(base.evidence.changes)) {
      throw new Error("causal baseline replay mismatch");
    }
    const interventions = probes.map((probe, i) => {
      const other = trials[i + 1];
      const horizon = Math.min(base.evidence.gameplay.metrics.elapsedTicks, other.evidence.gameplay.metrics.elapsedTicks);
      const effects = track.filter(t => t !== probe.target).flatMap(target => {
        const changes = (trial: Trial) => trial.evidence.changes!.filter(d => d.target === target && d.tick <= horizon);
        const a = changes(base), b = changes(other);
        for (let j = 0; j < Math.max(a.length, b.length); j++) {
          const left = a[j], right = b[j];
          if (left && right && left.tick === right.tick && left.after === right.after) continue;
          const tick = Math.min(left?.tick ?? Infinity, right?.tick ?? Infinity);
          const before = left?.tick === tick ? left.after : right.before;
          const after = right?.tick === tick ? right.after : left.before;
          return [{ target, tick, before, after, controlEvents: left?.tick === tick ? left.events : [], candidateEvents: right?.tick === tick ? right.events : [] }];
        }
        return [];
      });
      return { ...probe, horizon, effects };
    });
    return { player: player.name, seed, anchor, interventions };
  }));
  const edges = writable.flatMap(source => track.flatMap(target => {
    const probes = observations.flatMap(o => o.interventions.filter(p => p.target === source));
    const effects = probes.flatMap(p => p.effects.filter(e => e.target === target));
    if (!effects.length) return [];
    const signs = new Set(effects.map(e => Math.sign(e.after - e.before)));
    return [{ source, target, observed: effects.length, tested: probes.length, total: observations.length,
      direction: signs.size > 1 ? "mixed" : effects[0].after > effects[0].before ? "increase" : "decrease",
      consistent: signs.size === 1 && effects.length === observations.length }];
  }));
  return { observations, edges };
}
