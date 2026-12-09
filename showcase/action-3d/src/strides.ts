// What the knight's step markers (og.AnimationEvent) say of the clips they
// came from. Each names its layer and its state; in the fade from his guarded
// walk into a full run (two clips, the walk faded from, the run faded to) the
// heavier is dominant, a tie going to the run; at a rattled run's pace the
// locomotion blend holds walk and run even, and the tie goes to the run, the
// blend's later clip.
import { defineResource, defineSystem, f64, og, u32, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** The knight graph's base states (content/anim/knight.ts) and the pace that is all run, and the tie. */
const STATE = { move: 0, guard: 6 } as const;
const PACE = { run: 3.75, tie: 2.5 } as const;
/** The longest fade into the locomotion state (from the guarded walk): past it, the state has settled. */
const SETTLE = 0.6;

/** Markers seen and those dominant; the walk and run clips' assets. */
export const Strides = defineResource("Strides", { markers: u32(0), dominant: u32(0), walk: f64(0), run: f64(0) });

export function startStrides(world: World): void {
  const clips = must(og.load.animation(world, "base/models/knight")).clips;
  const clip = (name: string) => {
    const c = clips.find((c) => c.name === name);
    if (!c) throw new Error(`the knight has no ${name} clip`);
    return c.clip;
  };
  const s = must(world.resource(Strides));
  s.walk = clip("Walk_Fight_Forward");
  s.run = clip("Run_02");
}

export const StrideMarkers = defineSystem(
  "StrideMarkers",
  { reads: [og.AnimationEvent, og.AnimationGraph], writes: [Strides], after: ["Knight"] },
  (_q, _time, world) => {
    const s = must(world.resource(Strides));
    const k = world.find("knight")!;
    const graph = must(world.get(k, og.AnimationGraph));
    const pace = graph.params[0] ?? 0;
    for (const e of world.events(og.AnimationEvent)) {
      if (e.entity !== k) continue;
      s.markers += 1;
      if (e.dominant) s.dominant += 1;
      og.assert.always(e.layer === 0, "the knight's graph has one layer", { layer: e.layer });
      const isWalk = e.clip === s.walk;
      og.assert.always(isWalk ? e.state === STATE.move || e.state === STATE.guard : e.state === STATE.move, "a marker names the state that played its clip", { state: e.state, walk: isWalk });
      const fading = e.weight < 1 - 1e-6;
      // Guarded walk (faded from) into a run that is all run clip (faded to): two clips.
      if (graph.state === STATE.move && pace >= PACE.run && fading && (isWalk ? e.state === STATE.guard : true) && graph.stateTime < SETTLE) {
        og.assert.always(e.dominant === (isWalk ? e.weight > 0.5 : e.weight >= 0.5), "the heavier clip of a cross-fade is dominant", { weight: e.weight, dominant: e.dominant, walk: isWalk });
        og.assert.sometimes(isWalk && e.dominant, "the clip faded from dominates the fade's first half");
        og.assert.sometimes(!isWalk && e.dominant, "the clip faded to dominates its second half");
        og.assert.sometimes(!e.dominant, "a marker of the lighter clip fires too");
      }
      // A settled locomotion blend at the tie's pace: walk and run even.
      if (graph.state === STATE.move && pace === PACE.tie && graph.stateTime >= SETTLE) {
        og.assert.always(Math.abs(e.weight - 0.5) < 1e-4 && e.dominant === !isWalk, "a blend's tie goes to its later clip, the run", { weight: e.weight, dominant: e.dominant, walk: isWalk });
        og.assert.sometimes(isWalk && !e.dominant, "a blend's tie goes to its later clip");
      }
    }
  },
);

export function strideFacts(world: World) {
  const s = must(world.resource(Strides));
  return { markers: s.markers, dominantMarkers: s.dominant };
}
