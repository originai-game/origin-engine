import { CHARACTER_FOOTSTEP, CHARACTER_LANDED, defineComponent, defineSystem, Entity, math, og, u32, type World } from "@origingame/engine";
import { Explorer, EXPLORER_TUNING } from "./explorer.ts";
import { Island, islandTerrain } from "./island.ts";
import { Village } from "./village.ts";

/** The island terrain's layers in their cooked order (content/terrain/island.ts), each with its step sound. */
export const SURFACES = ["grass", "rock", "sand"] as const;
const STEPS = [...SURFACES, "boards", "water"] as const;

/** The explorer's audible contacts and the og.AudioEvent of each surface. */
export const Footsteps = defineComponent("Footsteps", {
  steps: u32(0),
  sprays: u32(0),
  dust: u32(0),
  surface: u32(0),
  grass: Entity(),
  rock: Entity(),
  sand: Entity(),
  boards: Entity(),
  water: Entity(),
});

/** One og.AudioEvent a surface, each holding every take of its step (file.sfx `variants`), shuffled. */
export function startFootsteps(world: World): void {
  const explorer = world.find("explorer");
  if (explorer === null) throw new Error("the explorer starts before its footsteps");
  const events = STEPS.map((surface) => {
    const takes = og.load.soundVariants(world, `base/sounds/step-${surface}`);
    if (!takes.ok) throw new Error(takes.reason);
    const event = world.spawn({ name: `explorer/step-${surface}`, parent: explorer });
    if (!event.ok) throw new Error(event.reason);
    world.insert(event.value, og.AudioEvent, { sounds: takes.value, order: "shuffle", volume: 0.55, volumeJitter: 2, pitchJitter: 0.7, maxVoices: 3 });
    return event.value;
  });
  world.insert(explorer, Footsteps, { grass: events[0], rock: events[1], sand: events[2], boards: events[3], water: events[4] });
}

function onBoards(world: World, body: Entity): boolean {
  const village = world.resource(Village);
  if (!village.ok) return false;
  while (body !== village.value.root) {
    const parent = world.get(body, og.Parent);
    if (!parent.ok) return false;
    body = parent.value.entity;
  }
  return true;
}

export const FootstepFeedback = defineSystem(
  "FootstepFeedback",
  {
    reads: [og.CharacterEvent, Explorer, og.CharacterController, og.Terrain, og.Parent, Island, Village, og.Water, og.Sea, og.TerrainWater, og.Wind, og.Weather],
    writes: [Footsteps, og.AudioEvent, og.Transform, og.Vfx],
    state: "session",
    value: "playing",
  },
  (_q, _time, world) => {
    for (const { entity, kind, speed } of world.events(og.CharacterEvent)) {
      if (kind !== CHARACTER_FOOTSTEP && !(kind === CHARACTER_LANDED && speed < -1.4)) continue;
      const feet = world.get(entity, Footsteps);
      const ex = world.get(entity, Explorer);
      const cc = world.get(entity, og.CharacterController);
      if (!feet.ok || !ex.ok || ex.value.swimming || !cc.ok) continue;
      const island = islandTerrain(world);
      const origin = island !== null ? world.get(island.entity, og.Transform) : null;
      const { groundBody, groundPoint, groundNormal } = cc.value;
      const { x, y, z } = groundPoint;
      // A wading boot needn't cross the surface with the capsule's centre (og.Splash).
      // Sample just above the bed: the collision and water grids can disagree at the sole.
      const water = og.physics.water(world, { x, y: y + 0.04, z });
      if (!water.ok) throw new Error(water.reason);
      const wet = water.value;
      let surface = STEPS.indexOf("rock");
      if (wet) {
        surface = STEPS.indexOf("water");
      } else if (island !== null && groundBody === island.entity && origin?.ok) {
        const under = og.terrain.sample(world, { data: island.data, origin: origin.value.position, x, z });
        if (under.ok && under.value.layer < SURFACES.length) surface = under.value.layer;
      } else if (onBoards(world, groundBody)) {
        surface = STEPS.indexOf("boards");
      }
      const material = STEPS[surface]!;
      const strength = Math.min(1, Math.abs(speed) / EXPLORER_TUNING.sprintSpeed);
      world.set(feet.value[material], og.AudioEvent, { trigger: true, volume: 0.35 + 0.35 * strength });
      const dust = material === "sand";
      if (wet || dust) {
        const asset = og.load.vfx(world, wet ? "base/fx/step-spray" : "base/fx/step-dust");
        if (!asset.ok) throw new Error(asset.reason);
        // Shortest turn from +Y to the sampled surface normal; leave the burst there, not parented to the walker.
        const n = wet ? wet.normal : groundNormal;
        const k = 1 / math.sqrt(2 * (1 + n.y));
        const played = og.vfx.spawn(world, {
          asset: asset.value, source: entity,
          position: wet ? { x, y: wet.height, z } : groundPoint,
          quaternion: { x: n.z * k, y: 0, z: -n.x * k, w: (1 + n.y) * k },
          scale: 0.5 + 0.65 * strength,
        });
        if (!played.ok) throw new Error(played.reason);
      }
      world.set(entity, Footsteps, { steps: feet.value.steps + 1, surface, sprays: feet.value.sprays + (wet ? 1 : 0), dust: feet.value.dust + (dust ? 1 : 0) });
    }
  },
);

export function footstepFacts(world: World) {
  const e = world.find("explorer");
  const feet = e !== null ? world.get(e, Footsteps) : null;
  if (!feet?.ok) return { steps: 0, stepsUnheard: 0, stepSurface: "", stepSprays: 0, stepDust: 0 };
  // Every step is one play of its surface's event: a step the mixer never started is one unheard.
  const heard = STEPS.reduce((sum, surface) => {
    const played = world.get(feet.value[surface], og.AudioEvent);
    return sum + (played.ok ? played.value.played : 0);
  }, 0);
  return { steps: feet.value.steps, stepsUnheard: feet.value.steps - heard, stepSurface: STEPS[feet.value.surface] ?? "", stepSprays: feet.value.sprays, stepDust: feet.value.dust };
}
