import { createHash } from "node:crypto";
import { anchorOf, type Experiment, type KeyStep, type Scenario } from "./experiment.ts";
import { pulse, validatePlayer, type Persona } from "./player.ts";
import { better, career, type Career, type StrategyRun } from "./career.ts";

/** Search legal input schedules, not world state. Each round changes one decision
 * of the best schedule so far. Repeated actions are the non-learning controls. */
export function adaptivePlay(run: Experiment, scene: Scenario, seed: number, persona: Persona, rounds: number, schedule?: Career, learning = false) {
  validatePlayer(persona, scene, rounds);
  const { actions, everyTicks, reactionTicks } = persona;
  const slots = Math.ceil((scene.maxTicks - reactionTicks) / everyTicks);
  if (slots < 2 || slots * actions.length > 256) throw new Error("expected 2 or more decisions and at most 256 action probes per round");
  const attempts: (StrategyRun & { round: number; inputs: KeyStep[]; trajectory: string })[] = [];
  const seen = new Set<string>();
  let anchor: string | undefined;
  function sample(plans: number[][], round: number) {
    const batch = [];
    for (const moves of plans) {
      const inputs = moves.flatMap((move, i) => pulse(actions[move], reactionTicks + i * everyTicks, scene.maxTicks));
      const key = JSON.stringify(inputs);
      if (seen.has(key)) continue;
      seen.add(key);
      batch.push({ moves, inputs, name: `probe${seen.size}` });
    }
    if (!batch.length) return;
    const rows = run({ ...scene, visual: false, captureTicks: undefined, seeds: [seed], variants: [{ name: "control" }],
      policies: batch.map(({ name, inputs }) => ({ name, inputs })) });
    for (const [i, { name, moves, inputs }] of batch.entries()) {
      const row = rows[i], trial = row.seeds[0];
      anchor ??= anchorOf(trial);
      if (row.policy !== name || row.name !== "control" || trial.seed !== seed || anchorOf(trial) !== anchor || !trial.evidence.trajectory) {
        throw new Error("unmatched adaptive playtest");
      }
      const { metrics, outcome } = trial.evidence.gameplay;
      attempts.push({ round, moves, inputs, win: !trial.violations && outcome === "met", ticks: metrics.elapsedTicks,
        risk: metrics.riskTicks ?? 0, progress: metrics.progress, trajectory: trial.evidence.trajectory, violations: trial.violations });
    }
  }
  const best = () => attempts.reduce((a, b) => better(a, b) ? a : b);
  const neighbors = (moves: number[]) => moves.flatMap((_, i) => actions.map((_, move) => moves.map((m, j) => i === j ? move : m)));
  sample(actions.map((_, i) => Array<number>(slots).fill(i)), 0);
  const constant = best();
  // Freeze the same library on both builds before outcome-driven search.
  if (schedule || learning) sample(neighbors(attempts[0].moves), 0);
  const history = schedule && career(attempts, schedule, everyTicks, reactionTicks);
  for (let round = 1; round <= rounds; round++) {
    const parent = best();
    sample(neighbors(parent.moves), round);
    if (parent === best()) break;
  }
  const winner = best();
  const wins = attempts.filter(a => a.win);
  const frontier = wins.filter(a => !wins.some(b => b.ticks <= a.ticks && b.risk <= a.risk && (b.ticks < a.ticks || b.risk < a.risk)));
  // Only compare schedules differing at one decision. Ignore scores and inputs after completion.
  const consequential = new Set<number>();
  for (const a of wins) for (const b of attempts) {
    if (b.win && a.ticks === b.ticks && a.risk === b.risk) continue;
    const diff = a.moves.flatMap((m, i) => m !== b.moves[i] ? [i] : []);
    if (diff.length === 1 && reactionTicks + diff[0] * everyTicks < Math.min(a.ticks, b.ticks)) consequential.add(diff[0]);
  }
  const metrics = {
    depth: consequential.size / slots,
    mastery: winner.win ? ((constant.win ? constant.ticks : scene.maxTicks + 1) - winner.ticks) / scene.maxTicks : 0,
    variety: new Set(wins.filter(a => a.ticks > reactionTicks).map(a => JSON.stringify(pulse(actions[a.moves[0]], reactionTicks, scene.maxTicks)))).size,
    tradeoffs: Math.max(0, new Set(frontier.map(a => `${a.ticks}:${a.risk}`)).size - 1),
  };
  const protocol = createHash("sha256").update(JSON.stringify([scene, actions, everyTicks, reactionTicks, rounds, schedule, learning])).digest("hex");
  // Relative action roles can transfer between games with unrelated controls.
  const played = winner.moves.slice(0, Math.max(0, Math.ceil((winner.ticks - reactionTicks) / everyTicks)));
  const rhythm = played.map((m, i) => !actions[m].key ? "rest" : played[i - 1] === m ? "repeat" : "act");
  return { seed, player: persona.name, protocol, anchor, attempts, winner, constant, metrics, history, rhythm, humanEnjoyment: "unmeasured" as const };
}

export type Playtest = ReturnType<typeof adaptivePlay>;
export type Experience = keyof Playtest["metrics"];
export type Goals = Partial<Record<Experience | "earlyWins" | "lateWins" | "lateNovelty" | "challenge", number>>;

/** The author picks the axis. A strong seed cannot compensate for a regression elsewhere. */
export function critique(before: Playtest[], after: Playtest[], axis: Experience, minimum: number, goals: Goals = {}, targetWinRate?: number) {
  if (!before.length || before.length !== after.length || !Number.isFinite(minimum) || minimum <= 0) throw new Error("expected paired playtests and positive gain");
  const thresholds = { ...goals, [axis]: minimum };
  function scores(p: Playtest): Record<string, number> {
    const h = p.history;
    return { ...p.metrics, ...(h && { earlyWins: h.earlyWins, lateWins: h.lateWins, lateNovelty: h.lateNovelty,
      ...(targetWinRate !== undefined && { challenge: 1 - Math.abs(h.lateWins - targetWinRate) }) }) };
  }
  const pairs = before.map((a, i) => {
    const b = after[i];
    if (a.seed !== b.seed || a.player !== b.player || a.protocol !== b.protocol) throw new Error("unpaired playtests");
    const left = scores(a), right = scores(b);
    const deltas = Object.fromEntries(Object.keys(thresholds).map(k => [k, right[k] - left[k]]));
    const passed = b.winner.win && !b.attempts.some(t => t.violations) && Object.entries(thresholds).every(([k, floor]) => deltas[k] >= floor);
    const strategy = (p: Playtest) => ({ moves: p.winner.moves, win: p.winner.win, ticks: p.winner.ticks,
      repeatedActionTicks: p.constant.win ? p.constant.ticks : null });
    return { seed: a.seed, player: a.player, before: left, after: right, gain: deltas[axis], deltas, passed,
      strategies: { before: strategy(a), after: strategy(b) } };
  });
  const gains = Object.fromEntries(Object.keys(thresholds).map(k => [k, Math.min(...pairs.map(p => p.deltas[k]))]));
  return { axis, minimum, thresholds, pairs, passed: pairs.every(p => p.passed), gains, gain: gains[axis], humanEnjoyment: "unmeasured" as const };
}
