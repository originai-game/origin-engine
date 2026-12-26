// The run against the clock: the countdown, the splits, the time allowed to
// each, and the end of the stage.
import { defineResource, defineSystem, f32, list, og, u32, type World } from "@origingame/engine";
import { Course, START, course, locate } from "./course.ts";
import { must } from "./must.ts";

/** phase: 0 on the line, 1 racing, 2 finished, 3 out of time. */
export const Rally = defineResource("Rally", { phase: u32(0), countdown: f32(3.5), clock: f32(0), penalty: f32(0), along: f32(START), off: f32(0), split: u32(0), left: f32(0), splitShown: f32(0), splitTime: f32(0), times: list(f32(), 4), ended: f32(0), best: f32(0), record: u32(0), auto: u32(0) });

/** Seconds allowed from each split to the next, at a steady club driver's pace. */
const PACE = 11.5, GRACE = 12;

/** The stage time each medal asks for at most, by the pace it takes: gold, silver, bronze. */
const MEDALS = [18.5, 15.5, 12];
export const medals = (world: World) => MEDALS.map((pace) => (course(world).finish - START) / pace);

export const allowance = (world: World, split: number) => {
  const splits = course(world).splits;
  return (splits[split]! - (splits[split - 1] ?? START)) / PACE + (split === 0 ? GRACE : 0);
};

export const Timing = defineSystem(
  "Timing",
  { reads: [og.Transform, Course], writes: [Rally], after: ["Driving"], state: "session", value: "playing" },
  (_q, time, world) => {
    const r = must(world.resource(Rally)), splits = course(world).splits;
    const at = must(world.get(world.find("truck")!, og.Transform)).position;
    if (r.phase === 0) {
      r.countdown -= time.dt;
      r.left = allowance(world, 0);
      if (r.countdown <= 0) r.phase = 1;
      return;
    }
    if (r.phase !== 1) { r.ended += time.dt; return; }
    r.clock += time.dt;
    r.left -= time.dt;
    r.splitShown = Math.max(0, r.splitShown - time.dt);
    const here = locate(world, at);
    r.off = here.off;
    // A short cut across the hill does not count.
    if (here.off < 25 && Math.abs(here.along - r.along) < 60) r.along = here.along;
    if (r.along >= splits[r.split]!) {
      r.splitTime = r.clock + r.penalty;
      r.times = [...r.times, r.splitTime];
      r.splitShown = 3;
      r.split += 1;
      if (r.split >= splits.length) {
        r.phase = 2;
        const best = og.platform.submitBest(world, "stage-time", r.splitTime, { lowerIsBetter: true });
        Object.assign(r, { best: best.best, record: best.isNewBest ? 1 : 0 });
        og.assert.reachable("the truck finishes the stage");
        return;
      }
      r.left += allowance(world, r.split);
      og.assert.reachable("the truck passes a split");
    }
    if (r.left <= 0) { r.phase = 3; og.assert.reachable("the time runs out"); }
  },
);
