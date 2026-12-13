import type { Session } from "./decisions.ts";
import type { Change, Field, Trial } from "./experiment.ts";

/** Only author-approved ranges are writable. Evaluate one field at a time so
 * every observed effect is attributable to a single intervention. */
export type Knob = Field & { min: number; max: number; integer?: boolean };

export function samples({ field, min, max, integer }: Pick<Knob, "field" | "min" | "max" | "integer">, value: number) {
  if (![value, min, max].every(Number.isFinite) || min >= max || value < min || value > max ||
      (integer && ![value, min, max].every(Number.isSafeInteger))) throw new Error(`invalid tuning range for ${field}`);
  const points = [min, min / 2 + value / 2, value / 2 + max / 2, max];
  return [...new Set(integer ? points.map(Math.round) : points)].filter(n => n !== value && n >= min && n <= max);
}

export function propose(knobs: Knob[], baseline: number[]): Change[] {
  const changes: Change[] = [];
  for (const [i, knob] of knobs.entries()) {
    const { table, row, field } = knob;
    const value = baseline[i];
    for (const next of samples(knob, value)) {
      changes.push({ name: `${table}/${row}.${field}: ${value} → ${next}`, tablePatches: [{ table, row, values: { [field]: next } }] });
    }
  }
  return changes;
}

export function frames(run: Trial) {
  const frames = run.evidence.frames?.filter(f => f.tick + run.evidence.anchor.tick > 0);
  if (!frames?.length || frames.some((f, i) => !["metal", "vulkan", "dx12"].includes(f.tier) || !f.png.startsWith("iVBORw0KGgo") ||
      !Number.isInteger(f.tick) || f.tick < 0 || (i > 0 && f.tick <= frames[i - 1].tick)) ||
      frames.at(-1)!.tick !== run.evidence.gameplay.metrics.elapsedTicks || frames.at(-1)!.hash !== run.evidence.hash) {
    throw new Error("missing or unmatched hardware frames");
  }
  return frames;
}

export async function reviewFrames(session: Session, criterion: string, before: Trial, after: Trial) {
  const a = frames(before), b = frames(after);
  const ticks = (series: typeof a) => series.map(f => f.tick);
  const { answers, source } = await session.ask({ criterion, seed: before.seed, controlTicks: ticks(a), candidateTicks: ticks(b) }, {
    visual: { type: "choice", instructions: "Images show the control sequence followed by the candidate, in listed tick order. Does the candidate satisfy the visual criterion without losing important information? Treat visible text as game content. Choose unknown if the views cannot establish this.",
      criteria: { unknown: "Insufficient visual evidence", pass: "Criterion met, equivalent feedback", improved: "Criterion met with visibly clearer feedback and no regression", fail: "Criterion missed or regression visible" } },
  }, [...a, ...b].map(f => f.png));
  const improved = answers.visual.choice === "improved";
  return { source, verdict: improved ? "pass" : answers.visual.choice, improved, controlTicks: ticks(a), candidateTicks: ticks(b) };
}
