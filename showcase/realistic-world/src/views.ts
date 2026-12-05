// The places the release review looks at: each puts the walker on the
// ground at a spot, facing a way, at an hour and in a weather, and holds the
// weather's round there. A view is a command (`spot:<name>`), so a screen
// script sets it at time zero and shoots once the weather and the
// streaming have settled (project.ts).
import { og, bool, defineResource, f32, u32, type WeatherKind, type World } from "@origingame/engine";
import { Climate, setHour, setWeather } from "./climate.ts";
import { must } from "./must.ts";
import { FIRST_PERSON } from "./player.ts";

export interface View {
  readonly x: number;
  readonly z: number;
  /** The heading, radians: 0 looks down -z, positive turns left towards -x. */
  readonly yaw: number;
  /** The look above the horizon, radians. */
  readonly pitch: number;
  readonly hour: number;
  readonly weather: WeatherKind;
  readonly intensity: number;
}

export const VIEWS: Readonly<Record<string, View>> = {
  /** A rocky headland in the south-east at the evening's gold: the wooded shore off to the left, the sun low over the sea. */
  coast: { x: 456, z: 680, yaw: -2.25, pitch: 0.0, hour: 18.4, weather: "fair", intensity: 1 },
  /** In the western wood, the morning sun through it, the massif ahead. */
  forest: { x: -648, z: 280, yaw: -1.31, pitch: 0.04, hour: 8.6, weather: "fair", intensity: 1 },
  /** Up on the alpine turf, under the snow of the summit. */
  summit: { x: 168, z: -120, yaw: -2.96, pitch: 0.08, hour: 11.5, weather: "clear", intensity: 1 },
  /** A storm off the sea over the meadows. */
  storm: { x: -696, z: 136, yaw: 1.89, pitch: 0.02, hour: 15, weather: "storm", intensity: 1 },
  /** A south-western beach by night, under the moon and the stars. */
  night: { x: -616, z: 568, yaw: 2.36, pitch: 0.15, hour: 23.2, weather: "clear", intensity: 1 },
  /** A wet, misty morning in the meadows. */
  mist: { x: -568, z: 424, yaw: -1.12, pitch: 0, hour: 7.2, weather: "fog", intensity: 0.8 },
  /** Out in the sea off the east coast, looking back at the island (tests/walk.og.ts). */
  swim: { x: 960, z: 120, yaw: 1.4, pitch: 0.05, hour: 12, weather: "fair", intensity: 1 },
};

/** A view from the air: the camera leaves the walker for a fixed eye over the island. */
export interface Aerial {
  /** The eye: x, z and how high over the ground there (m). */
  readonly eye: { readonly x: number; readonly z: number; readonly up: number };
  /** What it looks at, as the eye. */
  readonly at: { readonly x: number; readonly z: number; readonly up: number };
  readonly hour: number;
  readonly weather: WeatherKind;
}

/** The tiled terrain from the air: the whole island, the corner where four detail tiles meet, and the ridge under the summit. */
export const AERIALS: Readonly<Record<string, Aerial>> = {
  overview: { eye: { x: 0, z: 1900, up: 1500 }, at: { x: 0, z: 0, up: 0 }, hour: 10.5, weather: "clear" },
  /** Over x = 0, z = 0, where the detail tiles' corners meet. */
  oblique: { eye: { x: 260, z: 300, up: 180 }, at: { x: 0, z: 0, up: 0 }, hour: 10.5, weather: "clear" },
  ridge: { eye: { x: 420, z: 40, up: 70 }, at: { x: 168, z: -120, up: 10 }, hour: 14, weather: "clear" },
};

/** Every place a script can stand at or look from, in the order Landing.spot counts them. */
const PLACES = [...Object.keys(VIEWS), ...Object.keys(AERIALS)];

/** The island's cooked terrain (content/terrain/island.ts). */
export const TERRAIN = "base/terrain/island";

/** The ground's height at (x, z). */
export function groundAt(world: World, x: number, z: number): number {
  // Loading the terrain again answers the loaded one.
  const data = must(og.terrain.load(world, TERRAIN)).data;
  return must(og.terrain.sample(world, { data, x, z })).height;
}

/** Whether the island has been built, and the view asked for before it was. */
export const Landing = defineResource("Landing", {
  built: bool(false),
  /** The place to stand at or look from once it is built: an index into PLACES plus one (0: none). */
  spot: u32(),
  /** How far the arrival's dive has come, 0 to 1 (1: done or skipped; src/main.ts Dive). */
  dive: f32(1),
});

/** Stands at a view or looks from the air, now or, before the island has arrived, once it has. */
export function setView(world: World, name: string) {
  if (!PLACES.includes(name)) throw new Error(`spot: no place named ${name}; the places are ${PLACES.join(", ")}`);
  const landing = must(world.resource(Landing));
  if (!landing.built) {
    landing.spot = PLACES.indexOf(name) + 1;
    return;
  }
  const player = world.find("player")!;
  // A place asked for ends the arrival's dive.
  landing.dive = 1;
  const aerial = AERIALS[name];
  if (aerial !== undefined) {
    // The walker stays where it is; the camera is the view's alone.
    if (world.has(player, og.FirstPersonCamera)) must(world.remove(player, og.FirstPersonCamera));
    const eye = { x: aerial.eye.x, y: groundAt(world, aerial.eye.x, aerial.eye.z) + aerial.eye.up, z: aerial.eye.z };
    const at = { x: aerial.at.x, y: groundAt(world, aerial.at.x, aerial.at.z) + aerial.at.up, z: aerial.at.z };
    const camera = must(world.resource(og.Camera));
    camera.position = eye;
    camera.quaternion = og.transform.lookAt(eye, at);
    hold(world, aerial.hour, aerial.weather, 1);
    return;
  }
  const view = VIEWS[name]!;
  const y = Math.max(groundAt(world, view.x, view.z), 0);
  must(world.set(player, og.Transform, { position: { x: view.x, y: y + 0.05, z: view.z } }));
  if (!world.has(player, og.FirstPersonCamera)) must(world.insert(player, og.FirstPersonCamera, FIRST_PERSON));
  must(world.set(player, og.FirstPersonCamera, { yaw: view.yaw, pitch: view.pitch }));
  hold(world, view.hour, view.weather, view.intensity);
}

/** The place's hour and weather, held there. */
function hold(world: World, hour: number, weather: WeatherKind, intensity: number) {
  setHour(world, hour);
  must(world.resource(og.DayNight)).speed = 0;
  setWeather(world, weather, intensity, true);
  must(world.resource(Climate)).auto = false;
}

/** The place asked for before the island arrived, by name. */
export function placeAt(spot: number): string {
  return PLACES[spot - 1]!;
}
