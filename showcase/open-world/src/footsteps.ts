import { defineComponent, defineSystem, Entity, f32, og, u32, type World } from "@origingame/engine";
import { Explorer } from "./explorer.ts";
import { Island, islandTerrain } from "./island.ts";

/** The island terrain's layers in their cooked order (content/terrain/island.ts), each with its step sound. */
export const SURFACES = ["grass", "rock", "sand"] as const;

/** Metres a stride covers at a horizontal speed: 2.8 steps a second at a walk, 3.6 at a sprint. */
const strideAt = (speed: number) => 1.1 + 0.16 * speed;

/** The explorer's stride: how far it has gone since its last step, and the og.AudioEvent of each surface. */
export const Footsteps = defineComponent("Footsteps", {
  travelled: f32(0),
  airTicks: u32(0),
  steps: u32(0),
  surface: u32(0),
  grass: Entity(),
  rock: Entity(),
  sand: Entity(),
});

/** One og.AudioEvent a surface, each holding every take of its step (file.sfx `variants`), shuffled. */
export function startFootsteps(world: World): void {
  const explorer = world.find("explorer");
  if (explorer === null) throw new Error("the explorer starts before its footsteps");
  const events = SURFACES.map((surface) => {
    const takes = og.load.soundVariants(world, `base/sounds/step-${surface}`);
    if (!takes.ok) throw new Error(takes.reason);
    const event = world.spawn({ name: `explorer/step-${surface}`, parent: explorer });
    if (!event.ok) throw new Error(event.reason);
    world.insert(event.value, og.AudioEvent, { sounds: takes.value, order: "shuffle", volume: 0.55, volumeJitter: 2, pitchJitter: 0.7, maxVoices: 3 });
    return event.value;
  });
  world.insert(explorer, Footsteps, { grass: events[0], rock: events[1], sand: events[2] });
}

export const FootstepSounds = defineSystem(
  "FootstepSounds",
  {
    queries: { walkers: { all: [Footsteps, Explorer, og.Transform, og.CharacterController], write: [Footsteps] } },
    access: { read: [og.Terrain, og.Transform], write: [og.AudioEvent], resources: [Island] },
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    const island = islandTerrain(world);
    const origin = island !== null ? world.get(island.entity, og.Transform) : null;
    for (const arch of q.archetypes()) {
      for (let i = 0; i < arch.count; i++) {
        const entity = arch.entity(i);
        const feet = world.get(entity, Footsteps);
        const ex = world.get(entity, Explorer);
        const cc = world.get(entity, og.CharacterController);
        const at = world.get(entity, og.Transform);
        if (!feet.ok || !ex.ok || !cc.ok || !at.ok) continue;
        const speed = Math.hypot(cc.value.velocity.x, cc.value.velocity.z);
        // A foot comes down a stride on, and at once where a fall or a glide ends.
        const landed = cc.value.grounded && feet.value.airTicks > 8;
        const airTicks = cc.value.grounded || ex.value.swimming ? 0 : feet.value.airTicks + 1;
        const walking = cc.value.grounded && !ex.value.swimming && speed > 0.5;
        const travelled = walking ? feet.value.travelled + speed * time.scaledDt : 0;
        if (!landed && travelled < strideAt(speed)) {
          world.set(entity, Footsteps, { travelled, airTicks });
          continue;
        }
        const under = island !== null && origin?.ok ? og.terrain.sample(world, { data: island.data, origin: origin.value.position, x: at.value.position.x, z: at.value.position.z }) : null;
        const surface = under?.ok && under.value.layer < SURFACES.length ? under.value.layer : 0;
        world.set([feet.value.grass, feet.value.rock, feet.value.sand][surface]!, og.AudioEvent, { trigger: true });
        world.set(entity, Footsteps, { travelled: 0, airTicks, steps: feet.value.steps + 1, surface });
      }
    }
  },
);

export function footstepFacts(world: World) {
  const e = world.find("explorer");
  const feet = e !== null ? world.get(e, Footsteps) : null;
  if (!feet?.ok) return { steps: 0, stepsUnheard: 0, stepSurface: "" };
  // Every step is one play of its surface's event: a step the mixer never started is one unheard.
  const heard = [feet.value.grass, feet.value.rock, feet.value.sand].reduce((sum, event) => {
    const played = world.get(event, og.AudioEvent);
    return sum + (played.ok ? played.value.played : 0);
  }, 0);
  return { steps: feet.value.steps, stepsUnheard: feet.value.steps - heard, stepSurface: SURFACES[feet.value.surface] ?? "" };
}
