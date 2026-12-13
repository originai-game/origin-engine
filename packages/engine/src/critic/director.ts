import { anchorOf, type Trial } from "./experiment.ts";

export type Direction = {
  /** A visual requirement also enables independent paired hardware review. */
  visual?: string;
  beats: { domain: "gameplay" | "level" | "economy" | "story" | "audio" | "art"; intent: string;
    trigger: string; cue: string; withinTicks: number;
    /** Both events must carry the same scalar value, e.g. a purchase ID. */
    match?: string }[];
};

/** One cue pays for one trigger. A game event is evidence of a cue request,
 * not evidence that speakers played it or that a player understood it. */
export function direct(direction: Direction, cases: { player: string; trial: Trial }[]) {
  if (!cases.length || !direction.beats.length || direction.beats.some(b => !b.intent.trim() || !b.trigger || !b.cue ||
      b.trigger === b.cue || b.match !== undefined && !b.match.trim() || !Number.isSafeInteger(b.withinTicks) || b.withinTicks < 0)) throw new Error("invalid creative direction");
  const coverage = direction.beats.map(beat => {
    const runs = cases.map(({ player, trial }) => {
      const anchor = anchorOf(trial);
      const events = trial.evidence.events;
      if (!events) throw new Error("missing director event evidence");
      const timings: { trigger: number; cue: number | null }[] = [];
      const pending = new Map<unknown, number[]>();
      for (const e of events) {
        if (e.event !== beat.trigger && e.event !== beat.cue) continue;
        if (!Number.isSafeInteger(e.tick)) throw new Error("missing event tick");
        const tick = e.tick - trial.evidence.anchor.tick;
        const key = beat.match ? e.payload[beat.match] : true;
        const valid = typeof key === "string" || typeof key === "boolean" || Number.isFinite(key);
        const queue = pending.get(key) ?? [];
        if (e.event === beat.trigger) {
          timings.push({ trigger: tick, cue: null });
          if (valid) {
            queue.push(timings.length - 1);
            pending.set(key, queue);
          }
        } else {
          while (queue.length && tick - timings[queue[0]].trigger > beat.withinTicks) queue.shift();
          if (queue.length && tick >= timings[queue[0]].trigger) timings[queue.shift()!].cue = tick;
        }
      }
      const missed = timings.filter(t => t.cue === null).length;
      return { player, seed: trial.seed, anchor, timings, missed, passed: !trial.violations && timings.length > 0 && !missed };
    });
    return { beat, runs, failures: runs.filter(r => !r.passed).length };
  });
  // Plan independent fixes together. Feedback loops must be repaired as one unit.
  const remaining = coverage.filter(c => c.failures).sort((a, b) => b.failures - a.failures).map(c => c.beat);
  const stages = [];
  while (remaining.length) {
    const ready = remaining.filter(b => !remaining.some(other => other.cue === b.trigger));
    const batch = ready.length ? ready : remaining.slice();
    stages.push({ coupled: !ready.length, repair: batch });
    for (const beat of batch) remaining.splice(remaining.indexOf(beat), 1);
  }
  const priority = stages.flatMap(s => s.repair);
  return { coverage, stages, priority, passed: !priority.length, evidence: "event timing" as const };
}
