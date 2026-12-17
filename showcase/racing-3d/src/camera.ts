// The cameras. Free driving and racing share a chase shot; og.CameraBrain
// switches between it and the title portrait or the race shots: the grid
// from the roadside closing in through the countdown, the chase from the `go`,
// a solo shot by the line zooming on the player's finish (in slow motion), then
// on the results a rail (og.CameraRail) round the course above the line,
// tracking the car. A hard knock shakes the view (og.camera.shake), the
// `go` punches it.
import { Path, defineResource, defineSystem, f64, og, u32, type Entity, type World } from "@origingame/engine";
import { Course, along, sampleLoop } from "./course.ts";
import { Hazards } from "./hazards.ts";
import { screens } from "./ui.tsx";
import { must, named } from "./must.ts";
import { RaceFinished, RaceGo, RaceRequest, RaceStaged } from "./race.ts";

/** The chase's ease: the gap it closes each 60 Hz tick is 1 - e^(-4/60), a quarter second's lag. */
const CHASE_SMOOTH = 0.2584;
/** Seconds of slow motion as the player crosses the line (simulation time, which runs on unscaled), and its scale. */
const SLOW_SECONDS = 1.5;
const SLOW_SCALE = 0.3;
const CRASH_SCALE = 0.25;
/** Seconds the grid shot takes to close in from 40 to 26 degrees: the countdown's length (content/timelines/countdown.ts). */
const COUNTDOWN_SECONDS = 4.4;

/** The shots' state: the replay's rail, when the slow motion began (in simulation seconds, 0 none), and knocks felt. */
export const Shots = defineResource("Shots", { rail: Path(), slowSince: f64(), knocks: u32() });

export function startCamera(world: World): void {
  const car = named(world, "car");
  const chase = must(world.spawn({ name: "cam/chase" }));
  must(world.insert(chase, og.VirtualCamera, { priority: 5, blendTime: 0, fov: 50 }));
  must(world.insert(car, og.FollowCamera, { vcam: chase, offset: { x: 0, y: 2.65, z: 6.8 }, lookOffset: { x: 0, y: 0.86, z: 0 }, followRotation: true, smoothTime: CHASE_SMOOTH }));
  const title = must(world.spawn({ name: "cam/title" }));
  must(world.insert(title, og.VirtualCamera, {
    enabled: false, priority: 6, follow: car, smoothTime: 0,
    followOffset: { x: -5.2, y: 1.25, z: 4.6 }, lookAt: car,
    lookOffset: { x: -0.8, y: 0.36, z: -0.8 }, fov: 36, blendTime: 0,
  }));
}

/** The race's shots, spawned as the first race lays the course, a tick before it is staged. */
function spawnShots(world: World): void {
  const car = named(world, "car");
  must(world.set(named(world, "cam/chase"), og.VirtualCamera, { blendTime: 1.2 }));
  // Keep the camera above a drafting rival instead of trailing behind it.
  must(world.set(car, og.FollowCamera, { offset: { x: 0, y: 3.2, z: 8 }, smoothTime: 0.095, collide: true, radius: 0.4, recoverTime: 0.35 }));
  const grid = along(world, must(world.resource(Course)).length - 4);
  const start = must(world.spawn({ name: "cam/start", position: { x: grid.position.x + grid.left.x * 9, y: grid.position.y + 2.5, z: grid.position.z + grid.left.z * 9 } }));
  must(world.insert(start, og.VirtualCamera, { priority: 10, lookAt: car, lookOffset: { x: 0, y: 0.42, z: 0 }, fov: 40, blendTime: 1.5 }));
  const line = along(world, 6);
  const finish = must(world.spawn({ name: "cam/finish", position: { x: line.position.x - line.left.x * 6, y: line.position.y + 2.1, z: line.position.z - line.left.z * 6 } }));
  must(world.insert(finish, og.VirtualCamera, { priority: 0, enabled: false, lookAt: car, fov: 48, blendTime: 0 }));
  // Follow the shoulder inside the tunnel bore and below the timing gantries.
  const steps = 64;
  const { positions, tangents } = sampleLoop(world, must(world.resource(Course)).line, steps);
  const points = Array.from({ length: steps }, (_, i) => ({
    x: positions[3 * i]! - tangents[3 * i + 2]! * 2.8,
    y: positions[3 * i + 1]! + 1.7,
    z: positions[3 * i + 2]! + tangents[3 * i]! * 2.8,
  }));
  must(world.resource(Shots)).rail = must(og.path.create(world, { points, closed: true }));
}

/** Point the brain at a staged race: the grid shot over the chase. */
function gridShots(world: World): void {
  must(world.set(named(world, "cam/start"), og.VirtualCamera, { enabled: true }));
  must(world.set(named(world, "cam/chase"), og.VirtualCamera, { enabled: true }));
  const car = named(world, "car");
  if (world.has(car, og.CameraRail)) must(world.remove(car, og.CameraRail));
  must(world.resource(og.CameraBrain)).solo = 0 as Entity;
}

export const ShotDirector = defineSystem(
  "ShotDirector",
  {
    reads: [RaceRequest, RaceStaged, RaceGo, RaceFinished, og.CollisionStarted],
    writes: [Shots, Hazards, og.CameraBrain, og.Camera],
    access: { write: [og.VirtualCamera, og.FollowCamera, og.CameraRail, og.Transform, og.Parent], resources: [Course] },
    after: ["Hazard"],
  },
  (_q, time, world) => {
    const shots = must(world.resource(Shots));
    const hazards = must(world.resource(Hazards));
    const screen = screens.top(world);
    const title = named(world, "cam/title");
    const onTitle = screen === "title" || screen === "settings" || screen === "cars";
    if (must(world.get(title, og.VirtualCamera)).enabled !== onTitle) must(world.set(title, og.VirtualCamera, { enabled: onTitle }));
    for (const req of world.events(RaceRequest)) {
      if (req.action === "start" && world.find("cam/start") === null && must(world.resource(Course)).laid) spawnShots(world);
    }
    for (const _ of world.events(RaceStaged)) {
      // A rematch can leave results before the finish shot hands off to the rail.
      shots.slowSince = 0;
      hazards.slowSince = 0;
      gridShots(world);
      must(og.tween.fromTo(world, { entity: named(world, "cam/start"), component: og.VirtualCamera, field: "fov", from: 40, to: 26, duration: COUNTDOWN_SECONDS, ease: "power1.inOut" }));
    }
    for (const _ of world.events(RaceGo)) {
      must(world.set(named(world, "cam/start"), og.VirtualCamera, { enabled: false }));
      must(og.camera.punch(world, 0.4));
      og.assert.reachable("the grid shot hands over to the chase");
    }
    for (const _ of world.events(RaceFinished)) {
      const brain = must(world.resource(og.CameraBrain));
      brain.solo = named(world, "cam/finish");
      // The zoom runs on real ticks: the slow motion does not slow it.
      must(og.tween.fromTo(world, { entity: brain.solo, component: og.VirtualCamera, field: "fov", from: 48, to: 36, duration: SLOW_SECONDS, ease: "power2.out", unscaled: true }));
      shots.slowSince = time.elapsed;
      og.assert.reachable("the finish is shown slowed by the line");
    }
    if (shots.slowSince > 0 && time.elapsed - shots.slowSince >= SLOW_SECONDS) {
      shots.slowSince = 0;
      // The results: the rail round the course follows the car; the brain lets go of og.Camera.
      must(world.resource(og.CameraBrain)).solo = 0 as Entity;
      must(world.set(named(world, "cam/chase"), og.VirtualCamera, { enabled: false }));
      must(world.resource(og.Camera)).fov = 48;
      must(world.insert(named(world, "car"), og.CameraRail, { path: shots.rail, smoothTime: 0.45 }));
      og.assert.reachable("the results ride the rail");
    }
    // A crash ending under the finish shot must not return the race to full speed.
    screens.setRunScale(world, shots.slowSince > 0 ? SLOW_SCALE : hazards.slowSince > 0 ? CRASH_SCALE : 1);
    const car = named(world, "car");
    for (const hit of world.events(og.CollisionStarted)) {
      if ((hit.a !== car && hit.b !== car) || hit.impulse < 4000) continue;
      shots.knocks += 1;
      must(og.camera.shake(world, Math.min(1, hit.impulse / 20000)));
      og.assert.reachable("a hard knock shakes the view");
    }
  },
);

export function cameraFacts(world: World) {
  const shots = must(world.resource(Shots));
  const brain = world.resource(og.CameraBrain);
  const live = brain.ok ? brain.value.live : 0;
  return { shot: live !== 0 ? (world.nameOf(live) ?? "") : "", knocks: shots.knocks, slow: shots.slowSince > 0 ? 1 : 0, timeScale: must(world.resource(og.Time)).scale };
}
