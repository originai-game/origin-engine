import type { Edit } from "./source.ts";
import type { Experience, Goals, Playtest, critique } from "./playtest.ts";
import type { Career } from "./career.ts";
import type { Campaign } from "./society.ts";
import type { Psychology } from "./psychology.ts";
import type { Learner } from "./learner.ts";
import type { Lab } from "./lab.ts";
import { preference, type PreferenceModel } from "./preferences.ts";

export type Evolution = {
  axis: Experience;
  minimum: number;
  population: number;
  rounds: number;
  /** Additional minimum paired changes. Zero protects an existing quality. */
  goals?: Goals;
  career?: Career;
  campaign?: Campaign;
  psychology?: Psychology;
  learner?: Learner;
  lab?: Lab;
  openEnded?: boolean;
  targetWinRate?: number;
  preferences?: PreferenceModel;
  memory?: { directory: string; game: string };
};

export const mechanisms = ["timing", "combo", "tradeoff", "recovery", "resource", "positioning", "other"] as const;
export type Prediction = { mechanism: typeof mechanisms[number]; trigger: string; strategy: string; gain: number };
export type Motif = { mechanism: Prediction["mechanism"]; rhythm: Playtest["rhythm"] };
export type Competitor = {
  edits: Edit[]; hypothesis?: string; prediction?: Prediction; generation?: number; parents?: number[];
  transfer?: Motif;
  discovery?: { goal?: { key: keyof Goals; minimum: number; gap: number; visits: number }; rhythms: string[] };
  playtests?: Playtest[]; critic?: ReturnType<typeof critique>; code?: { passed: boolean };
};

export function prediction(raw: unknown, minimum: number): Prediction {
  const p = raw as Prediction;
  if (!p || !mechanisms.includes(p.mechanism) || !Number.isFinite(p.gain) || p.gain < minimum ||
      [p.trigger, p.strategy].some(s => typeof s !== "string" || !s.trim() || s.length > 500)) throw new Error("invalid mechanism prediction");
  return { mechanism: p.mechanism, trigger: p.trigger, strategy: p.strategy, gain: p.gain };
}

/** Keep the full non-dominated training frontier. Preference can choose between
 * tradeoffs but cannot rescue a dominated, unreviewed or failed candidate. */
export function leaders(trials: Competitor[], model?: PreferenceModel) {
  const candidates = trials.flatMap((t, index) => t.code?.passed && t.critic?.passed ? [{ index, gain: t.critic.gain,
    gains: t.critic.gains, hypothesis: t.hypothesis, prediction: t.prediction, edits: t.edits }] : []);
  return candidates.filter(a => !candidates.some(b => {
    const axes = Object.keys(a.gains);
    return axes.every(k => b.gains[k] >= a.gains[k]) && axes.some(k => b.gains[k] > a.gains[k]);
  })).map(c => ({ ...c, preference: model && preference(model, c.gains) }))
    .sort((a, b) => (b.preference ?? 0) - (a.preference ?? 0) || b.gain - a.gain);
}

export const dimensions = {
  depth: "Fraction of decision slots where changing one action changes success, finish time or risk",
  mastery: "Finish ticks saved by adapting compared with the best repeated action, divided by the horizon; failure costs horizon plus one",
  variety: "Distinct opening inputs among successful strategies",
  tradeoffs: "Extra non-dominated finish time and exposure pairs among successful strategies",
};

const careerAxes = { earlyWins: "First-half win rate", lateWins: "Second-half win rate",
  lateNovelty: "Fraction of later runs won with previously unseen sequences", challenge: "Closeness of late win rate to the author's target" };

export function validateGoals(e: Evolution, risk: boolean, visual = false) {
  if (e.psychology && !e.career) throw new Error("psychology requires a career");
  for (const [key, value] of Object.entries(e.goals ?? {})) {
    if (key === e.axis || !Number.isFinite(value) || !(Object.hasOwn(dimensions, key) || (e.career && Object.hasOwn(careerAxes, key)))) {
      throw new Error("invalid secondary goal or missing career");
    }
  }
  if ((e.axis === "tradeoffs" || e.goals?.tradeoffs !== undefined) && !risk) throw new Error("tradeoffs require exposure measurements");
  if ((e.goals?.challenge !== undefined || e.targetWinRate !== undefined) &&
      !(e.targetWinRate !== undefined && e.targetWinRate >= 0 && e.targetWinRate <= 1)) throw new Error("expected target win rate");
  const goals: Goals | undefined = e.openEnded ? { depth: 0, mastery: 0, variety: 0, ...(risk && { tradeoffs: 0 }),
    ...(e.career && { earlyWins: 0, lateNovelty: 0, ...(e.targetWinRate === undefined ? { lateWins: 0 } : { challenge: 0 }) }), ...e.goals } : e.goals;
  if (goals && e.openEnded) delete goals[e.axis];
  const replay = e.psychology?.replay;
  if (e.preferences) preference(e.preferences, { ...goals, [e.axis]: e.minimum, ...(visual && { visual: 0 }),
    ...(e.psychology?.quit && { quitReduction: 0 }),
    ...(replay && { [replay.outcome === "intent" ? "replayIntentProbability" : "returnProbability"]: 0 }) });
  return goals;
}

/** Find underexplored objectives with room for improvement on every training
 * case. A new winning rhythm is a separate goal when scalar metrics saturate. */
export function discoverGoal(config: Evolution, original: Playtest[], trials: Competitor[], risk: boolean, previous: (keyof Goals)[] = []) {
  const axes: (keyof Goals)[] = (Object.keys(dimensions) as Experience[]).filter(k => k !== config.axis && (risk || k !== "tradeoffs"));
  if (config.career) axes.push("earlyWins", "lateNovelty", config.targetWinRate === undefined ? "lateWins" : "challenge");
  const options = axes.flatMap(key => {
    const gaps = original.map(p => {
      if (key === "challenge") {
        const window = Math.floor(config.career!.episodes / 2), target = config.targetWinRate!;
        const closest = Math.round(target * window) / window;
        return (1 - Math.abs(closest - target)) - (1 - Math.abs(p.history!.lateWins - target));
      }
      if (key === "earlyWins" || key === "lateWins" || key === "lateNovelty") return 1 - p.history![key];
      const limit = key === "variety" ? new Set(p.attempts.map(a => a.moves[0])).size : 1;
      return (limit - p.metrics[key]) / limit;
    });
    const gap = Math.min(...gaps);
    const minimum = key === "variety" || key === "tradeoffs" ? 1 : Math.min(gap, config.minimum);
    const visits = previous.filter(k => k === key).length + trials.filter(t => t.discovery?.goal?.key === key).length;
    return gap > 0 ? [{ key, minimum: Math.max(minimum, config.goals?.[key] ?? 0), gap, visits }] : [];
  });
  const goal = options.sort((a, b) => a.visits - b.visits || b.gap - a.gap)[0];
  const archive = [original, ...trials.flatMap(t => t.code?.passed && t.critic?.passed && t.playtests ? [t.playtests] : [])];
  const rhythms = [...new Set(archive.flatMap(group => group.filter(p => p.winner.win).map(p => p.rhythm.join(","))))];
  return { goal, rhythms };
}

export function generation(config: Evolution, trials: Competitor[], motifs: Motif[] = [], discovery?: Competitor["discovery"]) {
  const index = Math.floor(trials.length / config.population);
  const slot = trials.length % config.population;
  const ranked = leaders(trials.slice(0, index * config.population), config.preferences);
  const parents = ranked.slice(0, 2);
  if (config.openEnded && ranked.length > 2) {
    const style = (i: number) => JSON.stringify(trials[i].playtests?.map(p => p.rhythm));
    const first = style(ranked[0].index);
    parents[1] = ranked.find(p => style(p.index) !== first) ?? parents[1];
  }
  const transfer = !index && slot < config.population - 1 ? motifs.filter(m => !discovery?.rhythms.includes(m.rhythm.join(",")))[slot] : undefined;
  const goal = discovery?.goal;
  const objectives = Object.entries({ ...config.goals, ...(goal && { [goal.key]: goal.minimum }) }).map(([key, minimum]) => ({ key, minimum,
    metric: { ...dimensions, ...careerAxes }[key as keyof Goals] }));
  return { index, slot, parents, axis: config.axis, metric: dimensions[config.axis], transfer, objectives,
    targetWinRate: config.targetWinRate, career: config.career, campaign: config.campaign, lab: config.lab, discovery, minimum: config.minimum, mechanisms };
}
