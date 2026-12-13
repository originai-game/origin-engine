import { better, type StrategyRun } from "./career.ts";
import type { Playtest } from "./playtest.ts";

/** A level is a zero-based seed ordinal (first appearance in playtests). A stage
 * is a position in the proposed order. Unlocks cost once, before entering the
 * named level, and require clears of the listed levels. Rewards pay once per clear. */
export type Campaign = {
  population: { player: string; weight: number; memory: number; exploreEvery: number; prefer?: "safety" | "speed" }[];
  retries: number;
  /** Stop at this many consecutive losses or consecutive repeats after the first use. */
  maxLosses: number; maxRepeats: number; maxDropout: number;
  /** Weighted first-attempt loss rates among entrants, in stage order. */
  targets: number[]; tolerance: number;
  startingBalance: number; rewardBudget: number; maxReward: number;
  unlocks: { name: string; price: number; requires: number[]; before: number }[];
};

type Plan = { order: number[]; rewards: number[]; unlocks: { name: string; stage: number }[] };
const count = (x: number) => Number.isSafeInteger(x) && x >= 0;

function society(playtests: Playtest[], config: Campaign) {
  const { population, targets, retries, maxLosses, maxRepeats, maxDropout, tolerance, startingBalance, rewardBudget, maxReward, unlocks } = config;
  const seeds = [...new Set(playtests.map(p => p.seed))];
  const level = (i: number) => count(i) && i < seeds.length;
  if (!population.length || !targets.length || seeds.length !== targets.length || !seeds.every(Number.isSafeInteger) ||
      ![...targets, tolerance, maxDropout].every(x => Number.isFinite(x) && x >= 0 && x <= 1) ||
      ![retries, maxLosses, maxRepeats, startingBalance, rewardBudget, maxReward, startingBalance + rewardBudget].every(count) ||
      !maxLosses || !maxRepeats || retries >= 10000 || new Set(population.map(p => p.player)).size !== population.length ||
      population.some(p => !p.player || !(p.weight > 0) || !Number.isFinite(p.weight) || !count(p.memory) || !count(p.exploreEvery) || !p.exploreEvery) ||
      !Number.isFinite(population.reduce((sum, p) => sum + p.weight, 0)) ||
      new Set(unlocks.map(u => u.name)).size !== unlocks.length || !count(unlocks.reduce((sum, u) => sum + u.price, 0)) ||
      unlocks.some(u => !u.name || !count(u.price) || !level(u.before) || !u.requires.every(level))) throw new Error("invalid campaign");

  const members = population.map(person => {
    const rows = playtests.filter(p => p.player === person.player);
    const levels = seeds.map(seed => rows.find(p => p.seed === seed)?.attempts.filter(a => a.round === 0) ?? []);
    // Choice indices transfer only within the same fixed library, never from adaptive probes.
    const library = levels.map(runs => JSON.stringify(runs.map(r => r.moves)));
    if (rows.length !== seeds.length || !levels[0].length || new Set(library).size !== 1 || new Set(rows.map(p => p.protocol)).size !== 1) {
      throw new Error(`unmatched campaign playtests for ${person.player}`);
    }
    return { ...person, levels };
  });
  if (playtests.length !== members.length * seeds.length) throw new Error("unexpected campaign player");
  return { seeds, members, config };
}

/** Process purchases in deadline order. Search for the earliest funded stage
 * after prerequisites, then backfill the minimum necessary rewards as late as
 * possible. Earlier purchases cannot steal capacity from an earlier deadline. */
function schedule(order: number[], config: Campaign): Plan {
  const rewards = order.map(() => 0);
  let spent = 0, issued = 0, stage = 0;
  const due = config.unlocks.filter(u => order.includes(u.before)).sort((a, b) => order.indexOf(a.before) - order.indexOf(b.before));
  const unlocks = due.map(({ name, price, requires, before }) => {
    spent += price;
    const deadline = order.indexOf(before);
    for (const level of requires) stage = Math.max(stage, order.indexOf(level) + 1);
    stage = Math.min(stage, deadline);
    const need = Math.min(config.rewardBudget, spent - config.startingBalance);
    while (stage < deadline && stage * config.maxReward < need) stage++;
    for (let i = stage - 1; i >= 0 && issued < need; i--) {
      const grant = Math.min(need - issued, config.maxReward - rewards[i]);
      rewards[i] += grant;
      issued += grant;
    }
    return { name, stage };
  });
  return { order, rewards, unlocks };
}

function simulate({ seeds, members, config }: ReturnType<typeof society>, plan: Plan) {
  const { order, rewards, unlocks } = plan;
  const failures: string[] = [];
  // Every entrant has cleared exactly the same prefix, regardless of retries.
  let balance = config.startingBalance, blocked = order.length;
  const ledger = order.map((level, stage) => {
    const purchases = unlocks.filter(u => u.stage === stage).map(u => config.unlocks.find(item => item.name === u.name)!);
    const price = purchases.reduce((sum, item) => sum + item.price, 0);
    for (const item of purchases) {
      if (item.requires.some(i => !order.slice(0, stage).includes(i)) || stage > order.indexOf(item.before)) {
        failures.push(`unlock prerequisite or deadline: ${item.name}`);
        blocked = Math.min(blocked, stage, order.indexOf(item.before));
      }
    }
    if (price > balance) {
      failures.push(`economic softlock at stage ${stage}`);
      blocked = Math.min(blocked, stage);
    }
    balance += rewards[stage] - price;
    if (members.some(m => m.levels[level].some(run => run.violations))) failures.push(`invariant violation at stage ${stage}`);
    return { stage, level, seed: seeds[level], price, reward: rewards[stage], balanceAfterClear: balance };
  });

  const cohorts = members.map(({ player, weight, memory, exploreEvery, prefer = "speed", levels }) => {
    function prefers(a: StrategyRun, b: StrategyRun) {
      if (prefer === "safety" && a.win && b.win && a.risk !== b.risk) return a.risk < b.risk;
      return better(a, b);
    }
    const known = new Map<number, { last: number; run: StrategyRun }>();
    let cursor = 0, losses = 0, repeats = 0, previous = -1;
    const attempts = [];
    let stop = "complete";
    campaign: for (const { stage, level } of ledger) {
      if (stage === blocked) { stop = "locked"; break; }
      const runs = levels[level];
      for (let retry = 0; retry <= config.retries; retry++) {
        const turn: number = attempts.length;
        for (const [i, observation] of known) if (turn - observation.last > memory) known.delete(i);
        const explore = !known.size || turn % exploreEvery === 0;
        const choice = explore ? cursor++ % runs.length : [...known.keys()].reduce((a, b) => prefers(known.get(a)!.run, known.get(b)!.run) ? a : b);
        const run = runs[choice];
        known.set(choice, { last: turn, run });
        repeats = choice === previous ? repeats + 1 : 0;
        previous = choice;
        losses = run.win ? 0 : losses + 1;
        attempts.push({ stage, retry, choice, explore, win: run.win, ticks: run.ticks, losses, repeats });
        if (run.win && stage === config.targets.length - 1) break;
        if (losses >= config.maxLosses) { stop = "losses"; break campaign; }
        if (repeats >= config.maxRepeats) { stop = "repetition"; break campaign; }
        if (run.win) break;
        if (retry === config.retries) { stop = "retries"; break campaign; }
      }
    }
    return { player, weight, prefer, attempts, stop };
  });
  const total = cohorts.reduce((sum, c) => sum + c.weight, 0);
  const dropout = cohorts.reduce((sum, c) => sum + (c.stop === "complete" ? 0 : c.weight), 0) / total;
  if (dropout > config.maxDropout || dropout === 1) failures.push("population dropout");
  const stages = ledger.map(entry => {
    const { stage } = entry, target = config.targets[stage];
    let entrants = 0, lost = 0;
    for (const cohort of cohorts) {
      const first = cohort.attempts.find(a => a.stage === stage);
      if (!first) continue;
      entrants += cohort.weight;
      if (!first.win) lost += cohort.weight;
    }
    const challenge = entrants ? lost / entrants : null;
    const error = challenge === null ? 1 : Math.abs(challenge - target);
    if (challenge === null || error > config.tolerance) failures.push(`challenge at stage ${stage}`);
    return { ...entry, reach: entrants / total, target, challenge, error };
  });
  return { passed: !failures.length, plan, cohorts, stages, failures, dropout, humanEnjoyment: "unmeasured" as const, humanDropout: "unmeasured" as const };
}

/** Beam search limits the number of prefixes retained at each stage. */
export function planCampaign(playtests: Playtest[], config: Campaign) {
  const group = society(playtests, config);
  let beam: number[][] = [[]];
  for (let stage = 0; stage < group.seeds.length; stage++) {
    const candidates = beam.flatMap(prefix => group.seeds.flatMap((_, level) => {
      if (prefix.includes(level)) return [];
      const order = [...prefix, level];
      const { failures, dropout, stages } = simulate(group, schedule(order, config));
      return [{ order, failures: failures.length, dropout, error: stages.reduce((sum, s) => sum + s.error, 0) }];
    }));
    candidates.sort((a, b) => a.failures - b.failures || a.dropout - b.dropout || a.error - b.error);
    beam = candidates.slice(0, 24).map(c => c.order);
  }
  return simulate(group, schedule(beam[0], config));
}

/** Replay the original ordinals and payments without fitting to holdout results. */
export function evaluateCampaign(playtests: Playtest[], config: Campaign, plan: Plan) {
  const group = society(playtests, config);
  const { order, rewards, unlocks } = plan;
  if (order.length !== group.seeds.length || !group.seeds.every((_, i) => order.includes(i)) ||
      rewards.length !== order.length || rewards.some(x => !count(x) || x > config.maxReward) ||
      rewards.reduce((sum, x) => sum + x, 0) > config.rewardBudget || unlocks.length !== config.unlocks.length ||
      !config.unlocks.every(u => unlocks.some(item => item.name === u.name && order.includes(item.stage)))) throw new Error("invalid campaign plan");
  return simulate(group, plan);
}
