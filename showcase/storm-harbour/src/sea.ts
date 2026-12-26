// The night the game is played in: a gale over an open sea with a swell under
// it, rain, lightning, and a moon low behind broken cloud that lights the
// crests from behind. The boat floats on the same waves the frame draws.
import { og, type Entity, type World } from "@origingame/engine";
import { must } from "./must.ts";

export const SEA = "sea";

/** Downwind, in xz: the seas run at the harbour, so going out is into them and coming home is before them. */
export const DOWNWIND = { x: 0.28, y: 0, z: -0.96 };

/** The storm's own lightning: strikes a minute, over the open sea. */
export const LIGHTNING = { rate: 9, center: { x: 0, y: 0, z: 500 }, radius: 1400 } as const;

/** What a system reads to ask og.physics.waterHeight of this sea. */
export const SEA_READS = [og.Water, og.Sea, og.Transform, og.Wind, og.Weather] as const;

/**
 * The swell, m and s. A sea this high is never steeper: a storm's peak period is at least 3.6 times
 * the root of its height, and in a shorter one the crests drop from under a boat and throw her clear.
 */
export const SWELL = { height: 8.5, period: 12.5 } as const;

export function startSea(world: World): void {
  Object.assign(must(world.resource(og.Wind)), { direction: DOWNWIND, speed: 5, gust: 0.5, turbulence: 0.5, gustSize: 40 });
  Object.assign(must(world.resource(og.Weather)), { kind: "storm", intensity: 1, change: 0, cover: 0.55, visibility: 1400, wind: 14, lightning: LIGHTNING.rate });
  Object.assign(must(world.resource(og.WeatherState)), { lightningRadius: LIGHTNING.radius, lightningCenter: LIGHTNING.center });
  Object.assign(must(world.resource(og.Clouds)), { enabled: true, lowCoverage: 0.6, seed: 5 });
  Object.assign(must(world.resource(og.LensRain)), { enabled: true, amount: 0.3 });
  // The sun has just set behind the land; the moon stands low out at sea, ahead of a boat leaving the harbour.
  Object.assign(must(world.resource(og.Sky)), { moonDirection: { x: 0.35, y: 0.42, z: 0.84 }, moonPhase: 0.5, stars: 0.5, haze: 2 });
  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: -0.5, y: -0.08, z: -0.86 }, { x: 0, y: 0, z: 0 }) }));
  must(world.insert(sun, og.DirectionalLight, { shadowDistance: 900 }));

  const sea = must(world.spawn({ name: SEA }));
  must(world.insert(sea, og.Water, { medium: "coastal", depth: 60, foamAmount: 3 }));
  must(world.insert(sea, og.Sea, { wind: { x: DOWNWIND.x * 25, y: DOWNWIND.z * 25 }, fetch: 60000, swellHeight: SWELL.height, swellPeriod: SWELL.period, swellDirection: { x: 0.05, y: -1 }, choppiness: 1 }));
}

/** The sea's height over a point, as drawn. */
export function waterAt(world: World, sea: Entity, x: number, z: number): number {
  return must(og.physics.waterHeight(world, sea, x, z));
}
