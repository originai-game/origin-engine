// The game names its facts and budgets. All times here are fixed steps
// since the anchor; sample 0 establishes the baseline, not an elapsed tick.
export type Gameplay = {
  goal: { target: string; atLeast: number };
  progress: string;
  maxStallTicks: number | null;
  risk: null | { target: string; below: number; stableTicks: number | null; maxTicks: number | null; maxRecoveryTicks: number | null };
};

type Episode = { start: number; recovered: number | null };

export class GameplayTrace {
  private readonly spec: Gameplay;
  private readonly episodes: Episode[] = [];
  private readonly milestones: { tick: number; value: number }[] = [];
  private longestStall = 0;
  private stallStart = 0;
  private riskTicks = 0;
  private safeTicks = 0;
  private reached = false;
  private elapsed = 0;

  constructor(spec: Gameplay) {
    this.spec = spec;
  }

  sample(t: number, read: (target: string) => number): boolean {
    this.elapsed = t;
    const { progress, goal, risk } = this.spec;
    const value = read(progress);
    const best = this.milestones.at(-1);
    if (!best || value > best.value) this.milestones.push({ tick: t, value });
    else if (t - best.tick > this.longestStall) {
      this.longestStall = t - best.tick;
      this.stallStart = best.tick;
    }
    if (risk && t > 0) {
      const last = this.episodes.at(-1);
      if (read(risk.target) < risk.below) {
        this.riskTicks++;
        this.safeTicks = 0;
        if (last?.recovered !== null) this.episodes.push({ start: t, recovered: null });
      } else if (last?.recovered === null && ++this.safeTicks >= (risk.stableTicks ?? 1)) {
        last.recovered = t;
      }
    }
    this.reached = read(goal.target) >= goal.atLeast;
    return this.reached;
  }

  report() {
    const { maxStallTicks, risk } = this.spec;
    const missed: string[] = [];
    const unclear: string[] = [];
    if (!this.reached) missed.push("goal");
    if (maxStallTicks != null && this.longestStall > maxStallTicks) missed.push("stall");
    if (risk?.maxTicks != null && this.riskTicks > risk.maxTicks) missed.push("risk");
    let recovered = 0;
    let longestRecovery = 0;
    for (const e of this.episodes) {
      if (e.recovered !== null) {
        recovered++;
        longestRecovery = Math.max(longestRecovery, e.recovered - e.start);
      }
    }
    const last = this.episodes.at(-1);
    const pending = last?.recovered === null ? this.elapsed - last.start : null;
    if (risk?.maxRecoveryTicks != null) {
      if (longestRecovery > risk.maxRecoveryTicks || (pending !== null && pending >= risk.maxRecoveryTicks)) missed.push("recovery");
      else if (pending !== null || !this.episodes.length) unclear.push("recovery");
    }
    const metrics = {
      reached: this.reached, elapsedTicks: this.elapsed,
      ...(this.reached ? { finishTicks: this.elapsed } : {}),
      progress: this.milestones.at(-1)!.value - this.milestones[0]!.value,
      longestStallTicks: this.longestStall,
      ...(risk ? { riskTicks: this.riskTicks, episodes: this.episodes.length, recovered,
        ...(recovered ? { longestRecoveryTicks: longestRecovery } : {}) } : {}),
    };
    return { metrics, stallStart: this.stallStart, milestones: this.milestones, episodes: this.episodes,
      outcome: missed.length ? "missed" : unclear.length ? "unclear" : "met", missed, unclear };
  }
}
