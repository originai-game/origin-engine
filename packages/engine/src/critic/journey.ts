import { createHash } from "node:crypto";
import { anchorOf, type Experiment, type Player, type Scenario } from "./experiment.ts";

export type Journey = {
  /** Stage order is the frozen campaign order, or the supplied seed order. */
  stages: { scene: Scenario; player: Pick<Player, "name" | "inputs">; slot: string; field?: string;
    /** The game exposes the loaded value separately from the newly earned one. */
    loaded?: string; saved: string }[];
};

/** Re-launch the game per stage. Only the game's own platform writes cross
 * the boundary. Model services receive no other contents of the save. */
export function replayJourney(run: Experiment, seeds: number[], journey: Journey, order = seeds.map((_, i) => i)) {
  if (journey.stages.length < 2 || journey.stages.length !== seeds.length || new Set(seeds).size !== seeds.length ||
      order.length !== seeds.length || !seeds.every((_, i) => order.includes(i))) throw new Error("invalid journey order");
  let store: NonNullable<Scenario["store"]> = {};
  const stages = [];
  for (const [index, level] of order.entries()) {
    const { scene, player, slot, field, loaded, saved } = journey.stages[level];
    if (!slot || !saved.startsWith("facts.") || index && !loaded?.startsWith("facts.") || scene.store) throw new Error("invalid journey contract");
    const previous = store[slot];
    const seed = seeds[level];
    const row = run({ ...scene, visual: false, captureTicks: undefined, store: structuredClone(store), seeds: [seed], policies: [player], variants: [{ name: "control" }] })[0];
    const trial = row.seeds[0];
    if (row.name !== "control" || row.policy !== player.name || trial.seed !== seed || !trial.evidence.store || !trial.evidence.trajectory) {
      throw new Error("missing journey evidence");
    }
    const anchor = anchorOf(trial);
    store = trial.evidence.store;
    const next = store[slot];
    const read = (v: unknown) => field ? (v as Record<string, unknown> | null)?.[field] : v;
    const restored = !index || !!previous && Number.isFinite(read(previous.value)) && trial.numeric[loaded!] === read(previous.value);
    const persisted = !!next && Number.isFinite(read(next.value)) && read(next.value) === trial.numeric[saved] && next.revision > (previous?.revision ?? 0);
    const passed = restored && persisted && !trial.violations && trial.evidence.gameplay.outcome === "met";
    stages.push({ index, level, seed, anchor, trajectory: trial.evidence.trajectory, restored, persisted, passed,
      revision: next?.revision, saved: trial.numeric[saved], digest: createHash("sha256").update(JSON.stringify(store)).digest("hex") });
    if (!passed) break;
  }
  return { stages, passed: stages.length === order.length && stages.every(s => s.passed) };
}
