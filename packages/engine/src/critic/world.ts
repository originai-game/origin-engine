import { anchorOf, type Change, type Experiment, type Player, type Scenario, type Trial } from "./experiment.ts";

export type WorldStudy = {
  rules: Pick<Change, "name" | "sets" | "tablePatches">[];
  /** End-of-run numeric facts or probe reads. Runs stop on goal or timeout. */
  resources: string[];
  /** Optional signed interaction required on every policy and seed. */
  require?: { pair: [string, string]; metric: string; direction: "increase" | "decrease"; minimum: number };
};

function writes(rule: Change) {
  return [...(rule.sets ?? []).map(s => JSON.stringify([s.target])),
    ...(rule.tablePatches ?? []).flatMap(p => Object.keys(p.values).map(k => JSON.stringify([p.table, p.row, k])))];
}

/** Full two-factor contrasts. Keep the four observations together: different
 * seeds, policies or stop times can otherwise manufacture an interaction. */
export function modelWorld(run: Experiment, scene: Scenario, seeds: number[], policies: Player[], study: WorldStudy) {
  const { rules, resources, require } = study;
  const names = rules.map(r => r.name);
  const targets = rules.map(writes);
  if (!seeds.length || !policies.length || !rules.length || rules.length > 12 || names.some(n => !n.trim()) ||
      rules.some(r => "commands" in r || "decision" in r) ||
      new Set(names).size !== rules.length || targets.some(t => !t.length || new Set(t).size !== t.length) ||
      new Set(seeds).size !== seeds.length || new Set(policies.map(p => p.name)).size !== policies.length) throw new Error("invalid world experiment");
  const variants: Change[] = [{ name: "control" }, ...rules.map((r, i) => ({ name: `rule${i}`, sets: r.sets ?? [], tablePatches: r.tablePatches ?? [] }))];
  const pairs = rules.flatMap((a, i) => rules.flatMap((b, j) => {
    if (i >= j) return [];
    const conflicts = targets[i].filter(t => targets[j].includes(t));
    const column = conflicts.length ? null : variants.push({ name: `pair${i}_${j}`,
      sets: [...a.sets ?? [], ...b.sets ?? []], tablePatches: [...a.tablePatches ?? [], ...b.tablePatches ?? []] }) - 1;
    return [{ i, j, column, conflicts, pair: [a.name, b.name] }];
  }));
  const required = require && pairs.find(p => p.pair.every(n => require.pair.includes(n)));
  if (require && (!required || required.column === null || !Number.isFinite(require.minimum) || require.minimum <= 0 ||
      !["increase", "decrease"].includes(require.direction))) throw new Error("invalid required interaction");
  const reads = [...new Set([...scene.reads ?? [], ...resources.filter(r => !r.startsWith("facts."))])];
  const rows = run({ ...scene, visual: false, captureTicks: undefined, reads, policies, seeds, variants });
  const measure = (t: Trial) => {
    const state = Object.fromEntries(resources.map(r => {
      if (!Number.isFinite(t.numeric[r])) throw new Error(`missing world resource ${r}`);
      return [r, t.numeric[r]];
    }));
    const { metrics, outcome, milestones } = t.evidence.gameplay;
    const events = (t.evidence.events ?? []).map(e => e.event);
    return { state, events, milestones, outcome, violations: t.violations, uncovered: t.uncovered,
      values: { ...Object.fromEntries(resources.map(r => [`resource:${r}`, state[r]])),
        progress: metrics.progress, elapsedTicks: metrics.elapsedTicks, success: Number(outcome === "met" && !t.violations),
        ...(metrics.riskTicks !== undefined && { riskTicks: metrics.riskTicks }) } as Record<string, number> };
  };
  const samples = policies.flatMap(({ name }, p) => seeds.map((seed, s) => {
    const block = variants.map((v, k) => {
      const row = rows[p * variants.length + k], t = row?.seeds[s];
      if (row?.policy !== name || row.name !== v.name || t?.seed !== seed) throw new Error("unmatched world branch");
      return t;
    });
    const anchor = anchorOf(block[0]);
    if (block.some(t => anchorOf(t) !== anchor)) throw new Error("unpaired world anchor");
    const states = block.map(measure);
    const control = states[0];
    const contrast = (k: number, i?: number, j?: number) => Object.fromEntries(Object.keys(control.values).map(metric => {
      const value = (n: number) => states[n].values[metric];
      const delta = i === undefined ? value(k) - value(0) : value(k) - value(i) - value(j!) + value(0);
      if (!Number.isFinite(delta)) throw new Error("invalid world contrast");
      return [metric, delta];
    }));
    const effects = names.map((rule, i) => ({ rule, result: states[i + 1], delta: contrast(i + 1) }));
    const interactions = pairs.flatMap(({ i, j, pair, column }) => column === null ? [] : [{ pair, result: states[column],
      equalHorizon: [i + 1, j + 1, column].every(k => states[k].values.elapsedTicks === control.values.elapsedTicks),
      residual: contrast(column, i + 1, j + 1) }]);
    const match = interactions.find(x => x.pair === required?.pair);
    const passed = !require || !!match && (match.equalHorizon || ["success", "elapsedTicks"].includes(require.metric)) &&
      ![control, effects[required!.i].result, effects[required!.j].result, match.result].some(t => t.violations) &&
      match.residual[require.metric] * (require.direction === "increase" ? 1 : -1) >= require.minimum;
    return { seed, policy: name, anchor, control, effects, interactions, passed };
  }));
  return { gameplay: scene.gameplay, rules, require, conflicts: pairs.filter(p => p.column === null), samples, passed: samples.every(s => s.passed) };
}
