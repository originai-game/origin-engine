// The stage as the driver knows it: the graded road as a path, its split lines
// and the co-driver's notes, all read once from the terrain's own road.
import { defineResource, f32, list, og, u32, Path, type Vector3, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** Where the clock starts and stops, in metres from the road's ends. */
export const START = 30, RUN_OUT = 70;
/** What a note calls. */
export const Call = { Left: 1, Right: 2, Ford: 3, Bridge: 4, Finish: 5 } as const;

/** `path` runs along the road's stations; notes lie in order along it. */
export const Course = defineResource("Course", {
  path: Path(), whole: f32(0), finish: f32(0),
  splits: list(f32(), 4), noteAt: list(f32(), 64), noteCall: list(u32(), 64), noteGrade: list(u32(), 64),
});

export const course = (world: World) => must(world.resource(Course));

export function startCourse(world: World): void {
  const c = course(world), info = must(og.terrain.load(world, "base/terrain/gorge")), road = must(og.terrain.roads(world, info.data))[0]!;
  const path = must(og.path.create(world, { kind: "linear", points: road.stations.map((s) => s.position) }));
  c.path = path;
  c.whole = must(og.path.length(world, path));
  c.finish = c.whole - RUN_OUT;
  c.splits = [0.25, 0.5, 0.75, 1].map((s) => START + (c.finish - START) * s);

  const notes: { at: number; call: number; grade: number }[] = [{ at: c.finish, call: Call.Finish, grade: 0 }];
  let last = "ground";
  for (const s of road.stations) {
    if (s.crossing !== last && s.crossing !== "ground") notes.push({ at: s.distance, call: s.crossing === "ford" ? Call.Ford : Call.Bridge, grade: 0 });
    last = s.crossing;
  }
  // A bend is a stretch that keeps turning one way; its grade runs from 1, tight, to 6.
  let from = START, turned = 0;
  for (let d = START; d < c.finish; d += 6) {
    const a = headingAt(world, d), b = headingAt(world, d + 6), step = Math.atan2(Math.sin(b - a), Math.cos(b - a));
    if (Math.abs(step) > 0.035 && (turned === 0 || Math.sign(step) === Math.sign(turned))) {
      if (turned === 0) from = d;
      turned += step;
      continue;
    }
    if (Math.abs(turned) > 0.3) notes.push({ at: from, call: turned > 0 ? Call.Left : Call.Right, grade: Math.max(1, Math.min(6, Math.round((d - from) / Math.abs(turned) / 14))) });
    turned = 0;
  }
  notes.sort((p, q) => p.at - q.at).splice(64);
  c.noteAt = notes.map((n) => n.at);
  c.noteCall = notes.map((n) => n.call);
  c.noteGrade = notes.map((n) => n.grade);
}

export function pointAt(world: World, metres: number): Vector3 {
  const c = course(world);
  return must(og.path.sample(world, c.path, Math.max(0, Math.min(1, metres / c.whole)))).position;
}

/** The road's heading about +Y, from +Z towards +X. */
export function headingAt(world: World, metres: number): number {
  const a = pointAt(world, metres - 3), b = pointAt(world, metres + 3);
  return Math.atan2(b.x - a.x, b.z - a.z);
}

/** The nearest place on the road to a point: how far along it, and how far off its line. */
export function locate(world: World, p: Vector3): { along: number; off: number } {
  const c = course(world), n = must(og.path.nearest(world, c.path, p));
  return { along: n.t * c.whole, off: Math.hypot(p.x - n.position.x, p.z - n.position.z) };
}
