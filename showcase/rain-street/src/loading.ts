// The street is built a step at a time behind the loading screen
// (src/loading-ui.tsx): the engine shows a frame between two steps.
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
  must(og.loading.stage(world, { fraction: 0 }));
}

const BUILT: readonly (AnyComponent | AnyResource)[] = [
  Swing, og.Mesh, og.Collider, og.RigidBody, og.Transform, og.Parent, og.PointLight, og.RectLight, og.SpotLight, og.Volume, og.FogVolume, og.ReflectionProbe, og.IrradianceRegion,
  og.ParticleSystem, og.Model, og.Skeleton, og.AnimationGraph, og.Blendshapes, og.LookAt, og.FootLock, Takeoff, og.Interactable, og.Interactor, og.Door, og.CharacterController, og.OrbitCamera, og.VirtualCamera,
  og.RenderSettings, og.Weather, og.WeatherState, og.LensRain, og.GlobalIllumination, og.Camera,
];

export const Build = defineSystem("Build", { writes: [Loading, ...BUILT] }, (_q, _time, world) => {
  const loading = must(world.resource(Loading));
  if (loading.step === STEPS.length) return;
  STEPS[loading.step++]![1](world);
  const next = STEPS[loading.step]?.[0] ?? "light";
  must(og.loading.stage(world, { fraction: loading.step / STEPS.length, label: og.i18n.t(world, `load.${next}`) }));
  // Last, so that what a new game rewinds to is built, and says so.
  if (loading.step === STEPS.length) keepStart(world);
});

/** Whether the street stands: at the same tick on every host. */
export const built = (world: World): boolean => must(world.resource(Loading)).step === STEPS.length;
