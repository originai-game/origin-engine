import type { PreferencePair } from "./preferences.ts";
import type { CareerProfile } from "./psychology.ts";

/** Host-owned immutable build IDs and matched simulations, never client input. */
export type LiveComparison = {
  pair: Omit<PreferencePair, "player">;
  baseline: CareerProfile; candidate: CareerProfile;
};

export type LiveSession = {
  id: string; token: string; build: string; session: string; started: number;
};

/** One fixed cohort per game. Each participant contributes one paired
 * candidate-minus-baseline observation in [-1,1]. The two-sided Hoeffding
 * bound assumes independent participants, not independent plays. Bonferroni
 * covers all planned games; no interim or missing-data winner calls. */
export function comparisonReport(plan: LiveComparison[], playersPerGame: number, minimumPlayers: number) {
  const groups = new Map(plan.map(({ pair: { game, baseline, candidate } }) => [game, {
    game, baseline, candidate, allocated: 0, enrolled: 0, paired: 0, pending: 0, lost: 0,
    baselineOnly: 0, candidateOnly: 0, both: 0, neither: 0,
  }]));
  return {
    group(game: string) { return groups.get(game)!; },
    results() {
      return [...groups.values()].map(g => {
        const denominator = g.baselineOnly + g.candidateOnly + g.both + g.neither;
        const delta = denominator ? (g.candidateOnly - g.baselineOnly) / denominator : null;
        const withdrawn = g.allocated - g.enrolled;
        const stopped = g.allocated === playersPerGame && denominator + g.lost === g.enrolled;
        const margin = Math.sqrt(2 * Math.log(40 * groups.size) / playersPerGame);
        const interval95 = stopped && !withdrawn && !g.lost && delta !== null
          ? { lower: Math.max(-1, delta - margin), upper: Math.min(1, delta + margin) } : null;
        const decision = !stopped ? "collecting" : !interval95 || denominator < minimumPlayers ? "insufficient"
          : interval95.lower > 0 ? "candidate" : interval95.upper < 0 ? "baseline" : "inconclusive";
        return { ...g, withdrawn, playersPerGame, minimumPlayers, denominator, delta, interval95, stopped, decision };
      });
    },
  };
}
