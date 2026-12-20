// og.motion's family runtime with people and animals in one scene, on
// og-motion-train's files: a soma30 humanoid walks over a step with a clip
// layered on its upper body, is cut into a trained clip mid-walk, and
// its layer is released; a canine, an ungulate and a feline play their
// embodied policies' rollouts; a feline is cut into its pounce mid-walk; a
// canine plays the feline's rollout retargeted by joint names; and a crowd
// of every family walks at middle and far distance from the camera.
import { defineSystem, og } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const EAST = Math.PI / 2;
// Literal asset ids: the cook finds what a game uses by them.
const SOMA30 = "motion/soma30.safetensors", CANINE = "motion/canine.safetensors";
const UNGULATE = "motion/ungulate.safetensors", FELINE = "motion/feline.safetensors";
const MODELS = [SOMA30, CANINE, UNGULATE, FELINE] as const;
/** The ticks the game acts at. */
export const CUT_HUMAN = 135, CUT_FELINE = 60, RELEASE_LAYER = 150;
export const CROWD_MIDDLE = 8, CROWD_FAR = 16;
/** The step the near agents cross: 0.15 m high from x 0 to x 2. */
export const STEP = { x0: 0, x1: 2, height: 0.15 };

function agent(world: World, name: string, model: string, x: number, z: number, heading: number, drive = true): Entity {
  const e = must(world.spawn({ name, position: { x, y: 0, z }, quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, heading) }));
  world.insert(e, og.MotionAgent, { drive });
  must(og.motion.setFamily(world, e, { model }));
  return e;
}

// Game logic owns every decision by tick; the presentation follows.
const Director = defineSystem("Director", { access: { write: [og.MotionAgent] } }, (_q, time, world) => {
  const human = world.find("human"), cat = world.find("feline");
  if (time.tick === CUT_HUMAN && human !== null) {
    must(og.motion.play(world, human, { clip: "motion/human-trained.safetensors", interrupt: true }));
  }
  if (time.tick === RELEASE_LAYER && human !== null) {
    must(og.motion.layer(world, human, { name: "arms", clip: "", blend: 0.3 }));
  }
  if (time.tick === CUT_FELINE && cat !== null) {
    must(og.motion.play(world, cat, { clip: "motion/feline-pounce.safetensors", interrupt: true, blend: 0.15 }));
  }
});

function build(world: World): void {
  // The agents first: their entity indices are their spawn order (tests/crowd.og.ts).
  const human = agent(world, "human", SOMA30, -3, 2, EAST);
  must(og.motion.walkTo(world, human, { position: { x: 3.5, y: 0, z: 2 }, speed: 1.2 }));
  must(og.motion.layer(world, human, { name: "arms", clip: "motion/human-trained.safetensors", mask: ["Spine2"], weight: 0.8, repeat: true }));

  const dog = agent(world, "canine", CANINE, -3, 0, EAST);
  must(og.motion.walkTo(world, dog, { position: { x: 3, y: 0, z: 0 }, speed: 1.0 }));
  must(og.motion.play(world, dog, { clip: "motion/canine-left.safetensors" }));

  const horse = agent(world, "ungulate", UNGULATE, 4, -1, 0);
  must(og.motion.play(world, horse, { clip: "motion/ungulate-left.safetensors" }));

  const cat = agent(world, "feline", FELINE, -4, 4, EAST);
  must(og.motion.walkTo(world, cat, { position: { x: 4, y: 0, z: 4 }, speed: 0.8 }));

  const mix = agent(world, "canine-feline", CANINE, -4, -1, 0);
  must(og.motion.play(world, mix, { clip: "motion/feline-left.safetensors" }));

  const runner = agent(world, "human-trained", SOMA30, 5, 5, -EAST);
  must(og.motion.play(world, runner, { clip: "motion/human-trained.safetensors" }));

  // The crowd: every family, walking back and forth at middle and far distance.
  for (let i = 0; i < CROWD_MIDDLE + CROWD_FAR; i++) {
    const far = i >= CROWD_MIDDLE;
    const k = far ? i - CROWD_MIDDLE : i;
    const z = far ? -60 - 2 * Math.floor(k / 8) : -20 - 2 * Math.floor(k / 8);
    const x = -14 + 4 * (k % 8);
    const e = agent(world, `crowd-${i}`, MODELS[i % 4]!, x, z, EAST);
    for (let lap = 0; lap < 3; lap++) {
      must(og.motion.walkTo(world, e, { position: { x: x + 2.5, y: 0, z }, speed: 1.0 }));
      must(og.motion.walkTo(world, e, { position: { x, y: 0, z }, speed: 1.0 }));
    }
  }

  const plane = must(og.render.planeGeometry(world, { width: 160, height: 160 }));
  const field = must(og.render.standardMaterial(world, { color: { r: 0.34, g: 0.36, b: 0.33 }, roughness: 0.95 }));
  const ground = must(world.spawn({ name: "ground", position: { x: 0, y: 0, z: -30 }, quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2) }));
  world.insert(ground, og.Mesh, { geometry: plane, material: field, receiveShadow: true });
  const slab = must(world.spawn({ name: "ground-collider", position: { x: 0, y: -0.5, z: -30 } }));
  world.insert(slab, og.Collider, { shape: "box", size: { x: 160, y: 1, z: 160 } });
  const box = must(og.render.boxGeometry(world, {}));
  const stone = must(og.render.standardMaterial(world, { color: { r: 0.5, g: 0.42, b: 0.34 }, roughness: 0.9 }));
  const size = { x: STEP.x1 - STEP.x0, y: STEP.height, z: 6 };
  const step = must(world.spawn({ name: "step", position: { x: (STEP.x0 + STEP.x1) / 2, y: STEP.height / 2, z: 2 } }));
  world.set(step, og.Transform, { scale: size });
  world.insert(step, og.Mesh, { geometry: box, material: stone, castShadow: true, receiveShadow: true });
  const stepCollider = must(world.spawn({ name: "step-collider", position: { x: (STEP.x0 + STEP.x1) / 2, y: STEP.height / 2, z: 2 } }));
  world.insert(stepCollider, og.Collider, { shape: "box", size });

  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.45, y: -0.7, z: -0.55 }) }));
  world.insert(sun, og.DirectionalLight, { intensity: 1, castShadow: true });
  const cam = must(world.resource(og.Camera));
  const eye = { x: 0, y: 7, z: 10 };
  cam.position = eye;
  cam.quaternion = og.transform.lookAt(eye, { x: 0, y: 0, z: 0 });
  cam.fov = 55;
  must(world.resource(og.RenderSettings)).sky = true;
}

export default og.game({
  tick: 30,
  seed: 1,
  systems: [Director],
  start(world) {
    build(world);
  },
});
