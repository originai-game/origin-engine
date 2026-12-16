// The day's cycle. The farm keeps its own clock (Daylight.hour), so it opens
// at dusk whenever the farm starts, a return to the title included (og.Time
// runs on); og.DayNight shows that hour (speed 0, its start the hour). The
// farm's 2D light follows it: a cool night, a warm day and the violet
// dusk the farm opens at (og.Lighting2D's ambient), and the lamps light at
// dusk and go out at dawn, faded by og.tween. Each dawn starts a new day
// (Dawn): the crops grow on it (src/crops.ts). Sleeping skips to the next
// dawn.
import { og, defineEvent, defineResource, defineSystem, f64, u32, type World } from "@origingame/engine";
import { prop } from "./farm.ts";
import { must, type Command } from "./state.ts";

/** The hour the farm opens at: dusk on the first day. */
const OPENS = 18.6;

/** The farm's clock: the day it is (1 on the first), whether the lamps are lit, the nights slept, the hour, and the hour last tick (-1 before the first). */
export const Daylight = defineResource("FarmDaylight", { day: u32(1), lit: u32(1), sleeps: u32(), hour: f64(OPENS), last: f64(-1) });

/** A new day began at dawn. */
export const Dawn = defineEvent("FarmDawn", { day: u32() });

/** How fast the clock runs (game hours a second: a day in eight minutes), and dawn and dusk. */
const SPEED = 0.05;
const DAWN = 6;
const DUSK = 18;

type Rgb = { r: number; g: number; b: number };
/** The ambient light through the day: hour, colour. */
const AMBIENT: ReadonlyArray<readonly [number, Rgb]> = [
  [0, { r: 0.1, g: 0.11, b: 0.22 }],
  [5.2, { r: 0.12, g: 0.12, b: 0.24 }],
  [7, { r: 0.92, g: 0.88, b: 0.8 }],
  [16.5, { r: 0.95, g: 0.9, b: 0.82 }],
  [18.6, { r: 0.3, g: 0.25, b: 0.44 }],
  [20.5, { r: 0.1, g: 0.11, b: 0.22 }],
  [24, { r: 0.1, g: 0.11, b: 0.22 }],
];

function ambientAt(hour: number): Rgb {
  for (let i = 1; i < AMBIENT.length; i++) {
    const [h1, c1] = AMBIENT[i]!;
    const [h0, c0] = AMBIENT[i - 1]!;
    if (hour <= h1) {
      const k = (hour - h0) / (h1 - h0);
      return { r: c0.r + (c1.r - c0.r) * k, g: c0.g + (c1.g - c0.g) * k, b: c0.b + (c1.b - c0.b) * k };
    }
  }
  return AMBIENT[0]![1];
}

const isNight = (hour: number) => hour >= DUSK || hour < DAWN;

function lamp(world: World, x: number, y: number): void {
  prop(world, "lamp", x, y, { shadow: 0.3, glow: 0.6 });
  const light = must(world.spawn({ name: `lamp${x},${y}`, position: { x, y: y + 1.7, z: 0 } }));
  must(world.insert(light, og.Light2D, { color: { r: 1, g: 0.72, b: 0.4 }, intensity: 1.4, distance: 5.2, falloff: 1.6, sourceRadius: 0.25, castShadows: true }));
}

function porchGlow(world: World, name: string, x: number, y: number, distance: number): void {
  const light = must(world.spawn({ name, position: { x, y, z: 0 } }));
  must(world.insert(light, og.Light2D, { color: { r: 1, g: 0.74, b: 0.42 }, intensity: 1.3, distance, falloff: 1.6, sourceRadius: 0.3, castShadows: false }));
}

export function startDaylight(world: World): void {
  Object.assign(must(world.resource(og.DayNight)), { enabled: true, start: OPENS, speed: 0 });
  const l = must(world.resource(og.Lighting2D));
  l.enabled = true;
  l.ambient = ambientAt(OPENS);
  const post = must(world.resource(og.PostEffects));
  post.vignette = true;
  post.vignetteIntensity = 0.4;
  post.temperature = 0.15;
  post.glow = true;
  for (const [x, y] of [[21.55, 24.6], [24.8, 17.6], [20.8, 11.4], [12.5, 16.4], [33.5, 16.4], [34.8, 10.3]] as const) lamp(world, x, y);
  porchGlow(world, "farmhouse-glow", 29.8, 27.0, 4.8);
  porchGlow(world, "barn-glow", 30.0, 6.6, 5.2);
}

/** Sleep through to the next dawn: the clock moves on, the day turns at once. */
export function sleep(world: World): void {
  const d = must(world.resource(Daylight));
  d.hour = DAWN + 0.01;
  d.sleeps += 1;
}

/** The light follows the clock; the lamps light at dusk and go out at dawn; each dawn is a new day. */
export const Daylit = defineSystem(
  "Daylit",
  { writes: [Daylight, Dawn, og.DayNight, og.Lighting2D, og.Light2D] },
  (q, time, world) => {
    const d = must(world.resource(Daylight));
    const hour = d.hour;
    must(world.resource(og.DayNight)).start = hour;
    must(world.resource(og.Lighting2D)).ambient = ambientAt(hour);
    const night = isNight(hour);
    if (night !== (d.lit === 1)) {
      d.lit = night ? 1 : 0;
      for (const a of q.archetypes()) {
        for (let i = 0; i < a.count; i++) {
          must(og.tween.to(world, { entity: a.entity(i), component: og.Light2D, field: "intensity", to: night ? 1.4 : 0, duration: 1.5, ease: "power2.inOut" }));
        }
      }
      og.assert.reachable(night ? "the lamps light at dusk" : "the lamps go out at dawn");
    }
    // Dawn is crossed when the clock passes six, or wraps past it (a night slept through).
    if (d.last >= 0 && hour >= DAWN && (d.last < DAWN || d.last > hour)) {
      d.day += 1;
      must(world.emit(Dawn, { day: d.day }));
      og.assert.reachable("a new day dawns", { day: d.day });
    }
    d.last = hour;
    d.hour = (hour + time.dt * SPEED) % 24;
  },
);

export function daylightFacts(world: World) {
  const d = must(world.resource(Daylight));
  return { day: d.day, hour: Math.round(d.hour * 100) / 100, lit: d.lit };
}

export const daylightCommands: Record<string, Command> = {
  sleep: { usage: "", doc: "Sleep through to the next dawn: a new day, and the crops grow.", run: (world) => sleep(world) },
};
