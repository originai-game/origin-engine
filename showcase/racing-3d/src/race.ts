// The race. A request (the title's Race, or `race:<car>:<laps>`) lays the
// course along the circuit scene's line, spawns the rival and asks for the
// circuit's `race` stream group (the run-off barrier's model); once it is
// resident, behind a loading stage, it lays the hazards and grids both cars,
// held while the countdown (content/timelines/countdown.ts,
// og.timeline) calls the beats; its `go` lets them loose. The gates count
// each car's laps and the player's split times; the player's last lap ends
// the race.
import { bool, defineComponent, defineEvent, defineResource, defineSystem, f32, f64, list, og, str, u32, type Entity, type Value, type World } from "@origingame/engine";
import { Held } from "./car.ts";
import { Course, GATES, Gate, along, layCourse } from "./course.ts";
import { dressRoad } from "./paddock.ts";
import { must, named } from "./must.ts";
import { Cone, float, layHazards } from "./hazards.ts";
import { Pilot } from "./pilot.ts";
import { spawnRival } from "./rival.ts";
import { tune } from "./tuning.ts";

/** The circuit scene's stream group the race asks for (content/scenes/circuit.ts). */
export const RACE_GROUP = "race";

/** Where the race is: free driving (no race), the course placed and its stream group loading, counting down, racing, finished. */
export const Phase = { Free: 0, Grid: 1, Countdown: 2, Racing: 3, Finished: 4 } as const;

/** The race as the HUD, the results and the records read it; times are race seconds (scaled time). */
export const Race = defineResource("Race", {
  phase: u32(Phase.Free),
  car: str(16, "roadster"),
  laps: u32(3),
  clock: f64(),
  lapStart: f64(),
  lastLap: f32(),
  bestLap: f32(),
  total: f32(),
  place: u32(1),
  splitGate: u32(),
  splitDelta: f32(),
  splitShown: bool(false),
  splits: list(f32(), 4),
  bestSplits: list(f32(), 4),
  countdown: str(16),
  gates: u32(),
});

/** A car's lap (from 1), next gate and finish time in race seconds (zero until it finishes). */
export const Racer = defineComponent("Racer", { lap: u32(1), next: u32(1), total: f32() });

/** A request from the title, the results or a command: `start` a race, race `again`. */
export const RaceRequest = defineEvent("RaceRequest", { action: str(8), car: str(16), laps: u32() });
/** The cars are on the grid and the countdown has begun. */
export const RaceStaged = defineEvent("RaceStaged", { laps: u32() });
/** The countdown's `go`. */
export const RaceGo = defineEvent("RaceGo", { tick: u32() });
/** The player finished a lap, in race seconds. */
export const LapCompleted = defineEvent("LapCompleted", { lap: u32(), seconds: f32(), best: bool(false) });
/** The player passed a gate in order (0 the line). */
export const GatePassed = defineEvent("GatePassed", { gate: u32(), lap: u32() });
/** The player crossed the line after the last lap. */
export const RaceFinished = defineEvent("RaceFinished", { place: u32(), total: f32(), rivalTotal: f32(), bestLap: f32() });

/** Put both cars on the grid, held, and count down again. */
function stage(world: World, race: Value<typeof Race>): void {
  const course = must(world.resource(Course));
  // Keep the rival distinct even when the player also chooses the blue coupe.
  must(world.set(named(world, "rival/body"), og.Model, { tint: { r: 1, g: 0.16, b: 0.06 } }));
  const grid: ReadonlyArray<readonly [Entity, number, number]> = [[named(world, "car"), -9, 1.8], [named(world, "rival"), -16, -1.8]];
  for (const [car, back, side] of grid) {
    const at = along(world, course.length + back);
    const position = { x: at.position.x + at.left.x * side, y: at.position.y + 0.6, z: at.position.z + at.left.z * side };
    must(world.set(car, og.Transform, { position, quaternion: at.quaternion }));
    must(world.set(car, og.Velocity, { linear: { x: 0, y: 0, z: 0 }, angular: { x: 0, y: 0, z: 0 } }));
    if (world.has(car, Racer)) must(world.set(car, Racer, { lap: 1, next: 1, total: 0 }));
    else must(world.insert(car, Racer, {}));
    if (!world.has(car, Held)) must(world.insert(car, Held, {}));
  }
  const v = must(world.get(named(world, "car"), og.Vehicle));
  if (v.model === "drivetrain" && !v.automatic) must(world.set(named(world, "car"), og.Vehicle, { gear: 1 }));
  race.phase = Phase.Countdown;
  race.clock = 0;
  race.lapStart = 0;
  race.lastLap = 0;
  race.total = 0;
  race.place = 1;
  race.gates = 0;
  race.splitShown = false;
  race.splits = [0, 0, 0, 0];
  const countdown = named(world, "countdown");
  must(og.timeline.stop(world, countdown));
  must(og.timeline.play(world, countdown));
  must(world.emit(RaceStaged, { laps: race.laps }));
}

/** How far round a car is: gates passed, then nearness to the next one. */
function standing(world: World, car: Entity): number {
  const r = must(world.get(car, Racer));
  if (r.total > 0) return r.lap * GATES;
  const passed = (r.lap - 1) * GATES + ((r.next - 1 + GATES) % GATES);
  const gate = must(world.get(named(world, `gate-${r.next}`), og.Transform)).position;
  const at = must(world.get(car, og.Transform)).position;
  return passed + 1 / (1 + Math.hypot(gate.x - at.x, gate.z - at.z));
}

export const RaceDirector = defineSystem(
  "RaceDirector",
  {
    reads: [RaceRequest, og.TimelineMarker],
    writes: [Race, RaceStaged, RaceGo],
    access: {
      read: [og.Terrain],
      write: [og.Transform, og.Parent, og.Velocity, og.Vehicle, og.VehicleWheel, og.RigidBody, og.Collider, og.Mesh, og.Trail, og.Timeline, og.Destructible, og.Model, og.Joint, og.ReflectionProbe, og.Water, og.Lake, og.Buoyancy, og.AudioSource, Gate, Racer, Held, Pilot, Cone],
      resourcesWrite: [Course],
    },
  },
  (_q, time, world) => {
    const race = must(world.resource(Race));
    if (race.phase === Phase.Grid) {
      const group = must(og.stream.status(world, RACE_GROUP));
      og.assert.always(group.state !== "failed", "the race's stream group loads", { reason: group.reason });
      if (group.state === "failed") throw new Error(`Circuit streaming failed: ${group.reason}`);
      if (group.state === "resident") {
        must(og.loading.done(world));
        // The barrier's model is in the group: the hazards are laid once it is resident, never hidden.
        if (world.find("barrier") === null) {
          const course = named(world, "course");
          layHazards(world, course, named(world, "hills"));
          dressRoad(world, course);
        }
        stage(world, race);
      } else {
        must(og.loading.stage(world, { id: RACE_GROUP, fraction: group.progress, label: "Circuit" }));
      }
    }
    for (const req of world.events(RaceRequest)) {
      if (req.action === "start" && race.phase === Phase.Free) {
        if (req.car !== "") race.car = req.car;
        if (req.laps > 0) race.laps = req.laps;
        const course = layCourse(world);
        tune(world, named(world, "car"), named(world, "car/body"), race.car);
        const at = along(world, 0);
        const rival = spawnRival(world, at.position, at.quaternion);
        for (const car of [named(world, "car"), rival]) if (!world.has(car, og.Buoyancy)) float(world, car);
        must(og.stream.request(world, RACE_GROUP));
        const countdown = must(world.spawn({ name: "countdown", parent: course }));
        must(world.insert(countdown, og.Timeline, { asset: must(og.load.timeline(world, "base/timelines/countdown")) }));
        // What was spawned is placed as this system ends: the grid is set next tick at the soonest.
        race.phase = Phase.Grid;
      } else if (req.action === "again" && race.phase >= Phase.Countdown) {
        stage(world, race);
      }
    }
    if (race.phase === Phase.Countdown) {
      for (const marker of world.events(og.TimelineMarker)) {
        if (marker.name === "beat") must(og.audio.cue(world, "beat"));
        if (marker.name !== "go") continue;
        must(og.audio.cue(world, "go"));
        for (const name of ["car", "rival"]) must(world.remove(named(world, name), Held));
        race.phase = Phase.Racing;
        race.lapStart = race.clock;
        must(world.emit(RaceGo, { tick: time.tick }));
        og.assert.reachable("the countdown lets the cars go");
      }
    }
    if (race.phase === Phase.Countdown || race.phase === Phase.Racing) {
      const [line] = og.timeline.captions(world);
      race.countdown = line?.text ?? "";
    }
    if (race.phase === Phase.Racing) {
      race.clock += time.scaledDt;
      race.place = standing(world, named(world, "rival")) > standing(world, named(world, "car")) ? 2 : 1;
    }
  },
);

/** The gates: each car's next gate counts, the start and finish line ends a lap; the player's splits against the best lap's. */
export const Laps = defineSystem(
  "Laps",
  { reads: [og.SensorEntered], writes: [Race, GatePassed, LapCompleted, RaceFinished], access: { read: [Gate], write: [Racer] }, after: ["RaceDirector"] },
  (_q, _t, world) => {
    const race = must(world.resource(Race));
    if (race.phase !== Phase.Racing) return;
    const player = named(world, "car");
    for (const entered of world.events(og.SensorEntered)) {
      if (!world.has(entered.sensor, Gate) || !world.has(entered.other, Racer)) continue;
      const gate = must(world.get(entered.sensor, Gate)).index;
      const racer = must(world.get(entered.other, Racer));
      if (racer.total > 0 || gate !== racer.next) continue;
      const mine = entered.other === player;
      const split = race.clock - race.lapStart;
      og.assert.each(gate, mine, "the player passes every gate");
      if (mine) {
        must(world.emit(GatePassed, { gate, lap: racer.lap }));
        race.gates += 1;
        race.splitGate = gate;
        const best = race.bestSplits[gate] ?? 0;
        race.splitShown = gate > 0 && best > 0;
        race.splitDelta = race.splitShown ? split - best : 0;
        if (gate > 0) race.splits = race.splits.map((s, i) => (i === gate ? split : s));
      }
      if (gate === 0) {
        if (mine) {
          const isBest = race.bestLap === 0 || split < race.bestLap;
          race.lastLap = split;
          if (isBest) {
            race.bestLap = split;
            race.bestSplits = race.splits;
          }
          race.lapStart = race.clock;
          race.splits = [0, 0, 0, 0];
          must(world.emit(LapCompleted, { lap: racer.lap, seconds: split, best: isBest }));
          og.assert.reachable("the player completes a lap", { seconds: split });
        }
        const done = racer.lap >= race.laps;
        must(world.set(entered.other, Racer, { lap: done ? racer.lap : racer.lap + 1, next: 1, total: done ? race.clock : 0 }));
        if (done && mine) {
          const rival = must(world.get(named(world, "rival"), Racer));
          race.place = rival.total > 0 ? 2 : 1;
          race.total = race.clock;
          race.phase = Phase.Finished;
        }
      } else {
        must(world.set(entered.other, Racer, { next: (gate + 1) % GATES }));
      }
    }
    // Keep the crossing order, but include a rival crossing later in this same tick.
    if (race.phase === Phase.Finished) {
      const rivalTotal = must(world.get(named(world, "rival"), Racer)).total;
      must(world.emit(RaceFinished, { place: race.place, total: race.total, rivalTotal, bestLap: race.bestLap }));
      og.assert.reachable("the player finishes the race", { place: race.place });
    }
  },
);

export const raceCommands = {
  /** `race[:<car>[:<laps>]]`: start a race in that car (a row of base/tables/cars) over that many laps. */
  race: (world: World, [car = "", laps = "0"]: readonly string[]) => {
    og.input.intent(world, RaceRequest, { action: "start", car, laps: Number(laps) });
  },
};

export function startRace(world: World): void {
  og.audio.defineCues(world, {
    beat: { layers: [{ wave: "square", freq: 660, attack: 0.005, sustain: 0.12, decay: 0.08, gain: 0.25 }] },
    go: { layers: [{ wave: "square", freq: 990, attack: 0.005, sustain: 0.4, decay: 0.2, gain: 0.3 }] },
  });
}

export function raceFacts(world: World) {
  const race = must(world.resource(Race));
  const car = world.find("car");
  const racer = car !== null && world.has(car, Racer) ? must(world.get(car, Racer)) : null;
  // The garage scene declares no such group.
  const group = og.stream.status(world, RACE_GROUP);
  return {
    phase: race.phase,
    lap: racer?.lap ?? 0,
    lastLap: Number(race.lastLap.toFixed(3)),
    bestLap: Number(race.bestLap.toFixed(3)),
    place: race.place,
    gates: race.gates,
    scene: og.scene.current(world) ?? "",
    countdown: race.countdown,
    raceGroup: group.ok ? group.value.state : "",
    raceGroupWanted: group.ok && group.value.wanted ? 1 : 0,
  };
}
