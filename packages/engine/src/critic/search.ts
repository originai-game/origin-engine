import type { Session } from "./decisions.ts";

export type Strategy = "adaptive" | "grid" | "random" | "binary";
export type Finding = { passed: boolean; evidence: unknown };

export async function chooseNext(session: Session, context: unknown, labels: string[], remaining = labels.map((_, i) => i)) {
  if (remaining.length === 1) return { index: remaining[0], source: "only candidate" };
  const criteria = Object.fromEntries(remaining.map(i => [`c${i}`, labels[i]]));
  const record = await session.ask(context, {
    next: { type: "choice", instructions: "Choose the next untested candidate most likely to meet the objective given previous results.", criteria },
  });
  return { index: Number(record.answers.next.choice.slice(1)), source: record.source };
}

/** Each strategy sees only its own previous trials. Order candidates by increasing
 * intervention for binary search (assumes monotone pass, explores gaps after convergence). */
export async function search<T extends Finding>(session: Session, strategy: Strategy, objective: string,
  labels: string[], budget: number, evaluate: (index: number) => T | Promise<T>, seed = 1) {
  if (labels.length > 255 || new Set(labels).size !== labels.length || labels.some(s => !s.trim()) ||
      !Number.isSafeInteger(budget) || budget < 1 || budget > labels.length) throw new Error("invalid candidates or search budget");
  const remaining = labels.map((_, i) => i);
  const trials: { index: number; label: string; source: string; result: T }[] = [];
  let low = 0, high = labels.length - 1;
  for (let step = 0; step < budget; step++) {
    let index = remaining[Math.floor(remaining.length / 2)];
    let source: string = strategy;
    if (strategy === "grid" && budget > 1) index = Math.round(step * (labels.length - 1) / (budget - 1));
    if (strategy === "random") {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      index = remaining[Math.floor(seed / 2 ** 32 * remaining.length)];
    }
    if (strategy === "binary" && low <= high) index = Math.floor((low + high) / 2);
    if (strategy === "adaptive" && remaining.length > 1) {
      const history = trials.map(({ label, result }) => ({ label, passed: result.passed, evidence: result.evidence }));
      ({ index, source } = await chooseNext(session, { objective, trials: history }, labels, remaining));
    }
    remaining.splice(remaining.indexOf(index), 1);
    const result = await evaluate(index);
    trials.push({ index, label: labels[index], result, source });
    if (strategy === "binary" && low <= high) {
      if (result.passed) high = index - 1;
      else low = index + 1;
    }
  }
  const first = trials.findIndex(t => t.result.passed);
  return { strategy, trials, firstPass: first < 0 ? null : first + 1 };
}
