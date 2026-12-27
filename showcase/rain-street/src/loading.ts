// The street is built a step at a time behind the loading screen
// (src/loading-ui.tsx), a frame between two steps, so the screen is up from
// the first frame and its bar moves.
import { defineResource, defineSystem, og, u32, type AnyComponent, type AnyResource, type World } from "@origingame/engine";
import { beyond } from "./beyond.ts";
import { Takeoff } from "./body.ts";
import { must } from "./must.ts";
import { startFaces, startPeople } from "./people.ts";
import { Swing, followDetective, keepView, spawnDetective, startThings } from "./player.ts";
import { keepStart } from "./restart.ts";
import { furnish } from "./rooms.ts";
import { lightStreet } from "./signs.ts";
import { startNight } from "./sky.ts";
import { buildStreet, kit } from "./street.ts";

export const Loading = defineResource("Loading", { step: u32(0) });

function street(world: World): void {
  const k = kit(world), { doors, lips } = buildStreet(world, k);
  beyond(world, k, lips);
  lightStreet(world, k);
  furnish(world, k);
  startThings(world, doors);
}

/** Each step, under the line of the screen that is up while it runs. A step sees what the ones before it spawned. */
const STEPS: readonly (readonly [stage: "dark" | "street" | "people" | "light", run: (world: World) => void])[] = [
  ["dark", startNight],
  ["street", street],
  ["people", startPeople],
  ["people", (world) => { startFaces(world); spawnDetective(world); }],
  ["people", followDetective],
  ["light", (world) => { keepView(world); og.render.compile(world); }],
];
export function startLoading(world: World): void {
  must(og.loading.stage(world, { id: STEPS[0]![0] }));
}

/** One frame catches up at most four ticks (GameDesc.maxCatchUpTicks), so each step has a frame of its own. */
const EVERY = 4;

const BUILT: readonly (AnyComponent | AnyResource)[] = [
  Swing, og.Mesh, og.Collider, og.RigidBody, og.Transform, og.Parent, og.PointLight, og.RectLight, og.SpotLight, og.Volume, og.FogVolume, og.ReflectionProbe, og.IrradianceRegion,
  og.ParticleSystem, og.Model, og.Skeleton, og.AnimationGraph, og.Blendshapes, og.LookAt, og.FootLock, Takeoff, og.Interactable, og.Interactor, og.Door, og.CharacterController, og.OrbitCamera, og.VirtualCamera,
  og.RenderSettings, og.Weather, og.WeatherState, og.LensRain, og.GlobalIllumination, og.Camera,
];

export const Build = defineSystem("Build", { writes: [Loading, ...BUILT] }, (_q, _time, world) => {
  const loading = must(world.resource(Loading));
  // The first frame is the screen alone.
  if (loading.step > STEPS.length || !world.tick || world.tick % EVERY) return;
  const at = loading.step++;
  if (at < STEPS.length) {
    const next = STEPS[at + 1]?.[0] ?? "light";
    STEPS[at]![1](world);
    must(og.loading.stage(world, { id: next, fraction: (at + 1) / STEPS.length }));
  } else keepStart(world);
});

/** Whether the street stands: at the same tick on every host. */
export const built = (world: World): boolean => must(world.resource(Loading)).step > STEPS.length;

/** The cover comes off once a frame draws the whole street. Only the screen waits for it: the world is the same on every host. */
export const LoadingDone = defineSystem("LoadingDone", { reads: [Loading] }, (_q, _time, world) => {
  if (built(world) && !og.loading.status(world).done && og.loading.idle(world)) must(og.loading.done(world));
});
