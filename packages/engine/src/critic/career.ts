/** Repeated runs on the same level. The simulator can batch the fixed action
 * library, but a player may only learn from the outcome of its own last move. */
export type Career = { episodes: number; memory: number; exploreEvery: number };
export type StrategyRun = { moves: number[]; ticks: number; win: boolean; risk: number; progress: number; violations: number };

export function better(a: StrategyRun, b: StrategyRun) {
  if (a.win !== b.win) return a.win;
  if (!a.win && a.progress !== b.progress) return a.progress > b.progress;
  return a.ticks < b.ticks || (a.ticks === b.ticks && a.risk <= b.risk);
}

export function career(runs: StrategyRun[], config: Career, everyTicks: number, reactionTicks: number) {
  const { episodes, memory, exploreEvery } = config;
  if (![episodes, memory, exploreEvery].every(Number.isSafeInteger) || episodes < 4 || episodes > 10000 || memory < 1 || exploreEvery < 2 || runs.length < 2) {
    throw new Error("invalid career schedule");
  }
  const episodesPlayed = [];
  const known = new Map<number, number>();
  let cursor = 0, bestTime = Infinity, plateau = 0;
  const used = new Set<string>();
  for (let i = 0; i < episodes; i++) {
    for (const [index, last] of known) if (i - last > memory) known.delete(index);
    const explore = !known.size || i % exploreEvery === 0;
    let choice: number;
    if (explore) {
      choice = cursor++ % runs.length;
    } else {
      choice = [...known.keys()].reduce((a, b) => better(runs[a], runs[b]) ? a : b);
    }
    const run = runs[choice];
    known.set(choice, i);
    const played = run.moves.slice(0, Math.max(0, Math.ceil((run.ticks - reactionTicks) / everyTicks)));
    const signature = JSON.stringify(played);
    const novel = !used.has(signature);
    used.add(signature);
    const improved = run.win && run.ticks < bestTime;
    if (improved) bestTime = run.ticks;
    plateau = improved || novel ? 0 : plateau + 1;
    episodesPlayed.push({ episode: i + 1, explore, choice, played, ticks: run.ticks, win: run.win, novel, plateau,
      regression: !explore && bestTime < Infinity && (!run.win || run.ticks > bestTime) });
  }
  const window = Math.floor(episodes / 2);
  const early = episodesPlayed.slice(0, window), late = episodesPlayed.slice(-window);
  return { episodes: episodesPlayed, earlyWins: early.filter(t => t.win).length / window,
    lateWins: late.filter(t => t.win).length / window, lateNovelty: late.filter(t => t.novel && t.win).length / window,
    regressions: episodesPlayed.filter(t => t.regression).length, longestPlateau: Math.max(...episodesPlayed.map(t => t.plateau)),
    boredom: "unmeasured" as const };
}
