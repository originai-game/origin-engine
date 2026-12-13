import { anchorOf, type Experiment, type Scenario } from "./experiment.ts";
import { pulse, validatePlayer, type Persona } from "./player.ts";
import type { Playtest } from "./playtest.ts";

export type Lab = {
  /** Maximum unique input schedules per persona and seed. */
  budget: number;
  /** Terminal balances the player values, e.g. { "facts.energy": "more" }. */
  resources?: Record<string, "more" | "less">;
  minimumChoices?: number;
  /** Reject a formerly efficient route that now loses or is strictly dominated. */
  preserveFrontier?: boolean;
};

/** Freeze the probes before seeing any candidate or holdout. Probe single
 * mistakes around successful plans, then interactions between two decisions. */
export function planLab(scene: Scenario, personas: Persona[], training: Playtest[], lab: Lab) {
  const { budget, resources = {}, minimumChoices = 1 } = lab;
  if (!Number.isSafeInteger(budget) || budget < 2 || budget > 256 || !Number.isSafeInteger(minimumChoices) ||
      minimumChoices < 1 || minimumChoices > budget || !personas.length || new Set(personas.map(p => p.name)).size !== personas.length ||
      Object.entries(resources).some(([k, v]) => !k.trim() || !["more", "less"].includes(v))) throw new Error("invalid lab contract");
  const groups = personas.map(p => {
    validatePlayer(p, scene, 1);
    const slots = Math.ceil((scene.maxTicks - p.reactionTicks) / p.everyTicks);
    const tests = training.filter(t => t.player === p.name);
    if (!tests.length || slots < 2 || slots * p.actions.length > 256) throw new Error("missing lab training or invalid horizon");
    const seen = new Set<string>();
    const probes: { name: string; moves: number[]; inputs: ReturnType<typeof pulse> }[] = [];
    function add(moves: number[]) {
      if (moves.length !== slots || moves.some(m => !Number.isInteger(m) || !p.actions[m])) throw new Error("incompatible lab actions");
      const inputs = moves.flatMap((m, i) => pulse(p.actions[m], p.reactionTicks + i * p.everyTicks, scene.maxTicks));
      const key = JSON.stringify(inputs);
      if (seen.has(key)) return;
      seen.add(key);
      probes.push({ name: `lab${seen.size}`, moves, inputs });
    }
    for (const t of tests) add(t.winner.moves);
    if (seen.size > budget) throw new Error("lab budget cannot cover training winners");
    const roots = probes.slice();
    for (const t of tests) {
      if (seen.size >= budget) break;
      add(t.constant.moves);
    }
    // Breadth first, so a second mutation never crowds out a single one.
    let start = 0;
    for (let depth = 1; depth <= 2 && seen.size < budget; depth++) {
      const parents = depth === 1 ? roots : probes.slice(start);
      start = probes.length;
      for (let slot = 0; slot < slots && seen.size < budget; slot++) for (const parent of parents) {
        if (seen.size >= budget) break;
        for (let m = 0; m < p.actions.length && seen.size < budget; m++) add(parent.moves.map((v, i) => i === slot ? m : v));
      }
    }
    if (seen.size < 2) throw new Error("lab needs distinct actions");
    return { player: p.name, probes };
  });
  return structuredClone({ scene, lab, groups });
}

type Plan = ReturnType<typeof planLab>;
type Result = { moves: number[]; win: boolean; violations: number; ticks: number; risk: number; balances: number[]; trajectory: string };

export function runLab(run: Experiment, input: Plan, seeds: number[]) {
  if (!seeds.length || new Set(seeds).size !== seeds.length) throw new Error("expected distinct lab seeds");
  const plan = structuredClone(input);
  const { scene, groups, lab } = plan;
  const paths = Object.keys(lab.resources ?? {});
  const reads = [...new Set([...scene.reads ?? [], ...paths.filter(k => !k.startsWith("facts."))])];
  const samples = groups.flatMap(({ player, probes }) => {
    const rows = run({ ...scene, visual: false, captureTicks: undefined, reads, seeds,
      policies: probes.map(({ name, inputs }) => ({ name, inputs })), variants: [{ name: "control" }] });
    return seeds.map((seed, i) => {
      const anchor = anchorOf(rows[0].seeds[i]);
      const results = probes.map(({ name, moves }, j): Result => {
        const row = rows[j], t = row?.seeds[i];
        if (!t || row.name !== "control" || row.policy !== name || t.seed !== seed || anchorOf(t) !== anchor || !t.evidence.trajectory) {
          throw new Error("unmatched lab probe");
        }
        const { metrics, outcome } = t.evidence.gameplay;
        const balances = paths.map(k => t.numeric[k]);
        if (!balances.every(Number.isFinite)) throw new Error("missing terminal lab balance");
        return { moves, win: outcome === "met" && !t.violations, ticks: metrics.elapsedTicks, risk: metrics.riskTicks ?? 0,
          balances, violations: t.violations, trajectory: t.evidence.trajectory };
      });
      return { player, seed, anchor, results };
    });
  });
  return { plan, samples };
}

function frontier(results: Result[], lab: Lab) {
  const signs = Object.values(lab.resources ?? {}).map(v => v === "more" ? -1 : 1);
  const costs = results.map(r => [r.ticks, r.risk, ...r.balances.map((x, i) => x * signs[i])]);
  const wins = results.flatMap((r, i) => r.win ? [i] : []);
  const efficient = wins.filter(i => !wins.some(j => costs[j].every((x, k) => x <= costs[i][k]) && costs[j].some((x, k) => x < costs[i][k])));
  const choices = new Set(efficient.map(i => JSON.stringify(costs[i]))).size;
  return { efficient, choices, dominated: wins.length - efficient.length, wins: wins.length,
    monopoly: wins.length > 1 && choices === 1 && efficient.length < wins.length };
}

/** Only distinct terminal tradeoffs count. Input aliases and commands after
 * victory cannot inflate the number of choices. Keep a reproducible witness. */
export function compareLab(before: ReturnType<typeof runLab>, after: ReturnType<typeof runLab>) {
  if (JSON.stringify(before.plan) !== JSON.stringify(after.plan) || before.samples.length !== after.samples.length || !before.samples.length) {
    throw new Error("unpaired lab plans");
  }
  const { lab } = before.plan;
  const cases = before.samples.map(({ player, seed, results: a }, i) => {
    const other = after.samples[i], b = other.results;
    if (other.player !== player || other.seed !== seed || a.length !== b.length ||
        a.some((r, j) => JSON.stringify(r.moves) !== JSON.stringify(b[j].moves))) throw new Error("unpaired lab cases");
    const left = frontier(a, lab), right = frontier(b, lab);
    const lost = left.efficient.filter(j => !right.efficient.includes(j));
    const changed = a.flatMap((r, j) => r.win !== b[j].win || r.ticks !== b[j].ticks || r.risk !== b[j].risk ||
      r.balances.some((v, k) => v !== b[j].balances[k]) ? [j] : []);
    const violation = b.findIndex(r => r.violations > 0);
    const witness = (j: number) => ({ before: a[j], after: b[j] });
    const counterexample = violation >= 0 ? violation : lost[0];
    const passed = violation < 0 && right.choices >= (lab.minimumChoices ?? 1) && !(lab.preserveFrontier && lost.length);
    return { player, seed, passed, before: left, after: right, lost, changed: changed.length,
      contrast: changed.length ? witness(changed[0]) : null,
      counterexample: counterexample === undefined ? null : witness(counterexample),
      alternatives: right.efficient.map(j => b[j]).filter((r, j, all) => all.findIndex(x => x.ticks === r.ticks && x.risk === r.risk &&
        x.balances.every((v, k) => v === r.balances[k])) === j) };
  });
  return { passed: cases.every(c => c.passed), cases, humanEnjoyment: "unmeasured" as const };
}
