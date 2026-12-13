import { expect, test } from "bun:test";
import { GameplayTrace, type Gameplay } from "../src/node/gameplay.ts";

const spec: Gameplay = {
  goal: { target: "finish", atLeast: 1 }, progress: "score", maxStallTicks: 3,
  risk: { target: "safe", below: 1, stableTicks: 2, maxTicks: 2, maxRecoveryTicks: 4 },
};

function run(scores: number[], safe: number[]) {
  const trace = new GameplayTrace(spec);
  for (const [t, score] of scores.entries()) {
    const reached = trace.sample(t, key => key === "finish" ? Number(t === scores.length - 1) : key === "score" ? score : safe[t]!);
    if (reached) break;
  }
  return trace.report();
}

test("a transient safe tick does not split a recovery; regaining the old high is not new progress", () => {
  const r = run([5, 6, 4, 5, 6, 7], [0, 0, 1, 0, 1, 1]);
  expect(r.outcome).toBe("met");
  expect(r.episodes).toEqual([{ start: 1, recovered: 5 }]);
  expect(r.metrics).toMatchObject({ progress: 2, longestStallTicks: 3, riskTicks: 2, longestRecoveryTicks: 4 });
  expect(r.stallStart).toBe(1);
});

test("missing exposure and short follow-up leave recovery unknown, not a zero-duration success", () => {
  for (const safe of [[1, 1, 1], [1, 0, 1]]) {
    const r = run([0, 1, 2], safe);
    expect(r.unclear).toEqual(["recovery"]);
    expect(r.metrics.longestRecoveryTicks).toBeUndefined();
  }
  const overdue = run([0, 0, 0, 0, 0, 0], [1, 0, 0, 0, 0, 0]);
  expect(overdue.missed).toEqual(["stall", "risk", "recovery"]);
});

test("a recovered episode cannot hide another one still open at the end", () => {
  const r = run([0, 0, 1, 2, 3], [1, 0, 1, 1, 0]);
  expect(r.episodes).toEqual([{ start: 1, recovered: 3 }, { start: 4, recovered: null }]);
  expect(r.metrics.recovered).toBe(1);
  expect(r.outcome).toBe("unclear");
});
