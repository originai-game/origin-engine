import { CHARACTER_FOOTSTEP, CHARACTER_LANDED, defineComponent, defineSystem, Entity, og, u32, type World } from "@origingame/engine";
import { Explorer } from "./explorer.ts";
import { Island, islandTerrain } from "./island.ts";
import { Village } from "./village.ts";

/** The island terrain's layers in their cooked order (content/terrain/island.ts), each with its step sound. */
export const SURFACES = ["grass", "rock", "sand"] as const;
const STEPS = [...SURFACES, "boards"] as const;

/** The explorer's audible contacts and the og.AudioEvent of each surface. */
export const Footsteps = defineComponent("Footsteps", {
  steps: u32(0),
  surface: u32(0),
  grass: Entity(),
  rock: Entity(),
  sand: Entity(),
  boards: Entity(),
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
  world.insert(explorer, Footsteps, { grass: events[0], rock: events[1], sand: events[2], boards: events[3] });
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

export const FootstepSounds = defineSystem(
  "FootstepSounds",
  {
    reads: [og.CharacterEvent, Explorer, og.CharacterController, og.Terrain, og.Transform, og.Parent, Island, Village],
    writes: [Footsteps, og.AudioEvent],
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
      const { groundBody, groundPoint } = cc.value;
      let surface = STEPS.indexOf("rock");
      if (island !== null && groundBody === island.entity && origin?.ok) {
        const under = og.terrain.sample(world, { data: island.data, origin: origin.value.position, x: groundPoint.x, z: groundPoint.z });
        if (under.ok && under.value.layer < SURFACES.length) surface = under.value.layer;
      } else if (onBoards(world, groundBody)) {
        surface = STEPS.indexOf("boards");
      }
      world.set(feet.value[STEPS[surface]!], og.AudioEvent, { trigger: true });
      world.set(entity, Footsteps, { steps: feet.value.steps + 1, surface });
    }
  },
);

export function footstepFacts(world: World) {
  const e = world.find("explorer");
  const feet = e !== null ? world.get(e, Footsteps) : null;
  if (!feet?.ok) return { steps: 0, stepsUnheard: 0, stepSurface: "" };
  // Every step is one play of its surface's event: a step the mixer never started is one unheard.
  const heard = STEPS.reduce((sum, surface) => {
    const played = world.get(feet.value[surface], og.AudioEvent);
    return sum + (played.ok ? played.value.played : 0);
  }, 0);
  return { steps: feet.value.steps, stepsUnheard: feet.value.steps - heard, stepSurface: STEPS[feet.value.surface] ?? "" };
}
