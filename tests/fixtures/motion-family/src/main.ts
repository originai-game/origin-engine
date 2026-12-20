// og.motion's skeleton families on og-motion-train's real files: a Wolf
// and a Horse (CC0 Quaternius meshes) retargeted from the canine and
// ungulate models, a mesh-free feline walking, turning and pouncing once,
// a soma30 humanoid family, a rig-only agent playing a clip, and a feline
// agent steered with a turning training case's own inputs.
import { defineSystem, og } from "@origingame/engine";
import type { Entity, WireValue, World } from "@origingame/engine";
import * as kase from "./case.ts";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const floor = () => og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2);
const EAST = Math.PI / 2;
// Quaternius quadrupeds name the feet after their IK bones.
const QUAD_FEET = ["FrontFoot.L=IKFrontLeg.L", "FrontToe.L=FF.L", "BackFoot.L=IKBackLeg.L", "BackToe.L=FFB.L",
  "FrontFoot.R=IKFrontLeg.R", "FrontToe.R=FF.R", "BackFoot.R=IKBackLeg.R", "BackToe.R=FFB.R"];

function mesh(world: World, name: string, model: string, x: number, z: number, heading: number): Entity {
  const e = must(world.instantiate(must(og.load.gltf(world, model)), { name, position: { x, y: 0, z } }));
  world.set(e, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, heading) });
  world.insert(e, og.Skeleton, { asset: must(og.load.animation(world, model)).skeleton, rootMotion: "off" });
  return e;
}

function bare(world: World, name: string, x: number, z: number, heading: number): Entity {
  const e = must(world.spawn({ name, position: { x, y: 0, z }, quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, heading) }));
  return e;
}

// The case agent asks its model what the case asked at each step. The
// model steps as a tick starts, from the world the tick before left: the
// steer for step k is set in start (k = 0), then at tick k - 1.
function steer(world: World, e: Entity, k: number): void {
  const t = Math.min(k, kase.frames - 1);
  const s = kase.styles.length / kase.frames;
  must(og.motion.steer(world, e, {
    trajectory: kase.trajectory.slice(t * 12, t * 12 + 12),
    styles: kase.styles.slice(t * s, t * s + s),
  }));
}

const Steer = defineSystem("Steer", { access: { write: [og.MotionAgent] } }, (_q, time, world) => {
  const e = world.find("case");
  if (e !== null) steer(world, e, time.tick + 1);
});

function build(world: World): void {
  const plane = must(og.render.planeGeometry(world, { width: 40, height: 40 }));
  const field = must(og.render.standardMaterial(world, { color: { r: 0.34, g: 0.36, b: 0.33 }, roughness: 0.95 }));
  const ground = must(world.spawn({ name: "ground", position: { x: 2, y: 0, z: 0 }, quaternion: floor() }));
  world.insert(ground, og.Mesh, { geometry: plane, material: field, receiveShadow: true });

  // What each file holds, as the game reads it.
  const expect: Record<string, [string, string]> = {
    "motion/canine.safetensors": ["og-lmm/1", "canine"],
    "motion/canine-rig.safetensors": ["og-rig/1", "canine"],
    "motion/canine-clip.safetensors": ["og-motion-clip/1", "canine"],
    "motion/feline.safetensors": ["og-lmm/1", "feline"],
    "motion/feline-pounce.safetensors": ["og-motion-clip/1", "feline"],
    "motion/soma30.safetensors": ["og-lmm/1", "humanoid"],
  };
  for (const [path, [format, family]] of Object.entries(expect)) {
    const i = must(og.motion.info(world, path));
    if (i.format !== format || i.family !== family) throw new Error(`${path}: ${i.format} ${i.family}`);
  }

  // The case agent at the origin facing +Z: the case's own start.
  const c = bare(world, "case", 0, 0, 0);
  world.insert(c, og.MotionAgent, { drive: false });
  must(og.motion.setFamily(world, c, { model: "motion/feline.safetensors" }));
  steer(world, c, 0);

  // A Wolf walking east, turning north, then playing the canine clip.
  const wolf = mesh(world, "wolf", "base/models/wolf", -3, -3, EAST);
  world.insert(wolf, og.MotionAgent, { drive: true });
  must(og.motion.setFamily(world, wolf, { model: "motion/canine.safetensors", bones: QUAD_FEET, preview: true }));
  must(og.motion.walkTo(world, wolf, { position: { x: 3, y: 0, z: -3 }, speed: 1.2 }));
  must(og.motion.walkTo(world, wolf, { position: { x: 3, y: 0, z: -6 }, speed: 1.0 }));
  must(og.motion.play(world, wolf, { clip: "motion/canine-clip.safetensors" }));

  // A Horse walking east.
  const horse = mesh(world, "horse", "base/models/horse", -3, -7, EAST);
  world.insert(horse, og.MotionAgent, { drive: true });
  must(og.motion.setFamily(world, horse, { model: "motion/ungulate.safetensors", bones: QUAD_FEET }));
  must(og.motion.walkTo(world, horse, { position: { x: 6, y: 0, z: -7 }, speed: 1.4 }));

  // A feline with no mesh, drawn as lines: east, a right-angle turn north
  // (-Z), then one pounce, 0.542 m on along its heading.
  const cat = bare(world, "feline", -5, 3, EAST);
  world.insert(cat, og.MotionAgent, { drive: true });
  must(og.motion.setFamily(world, cat, { model: "motion/feline.safetensors" }));
  must(og.motion.walkTo(world, cat, { position: { x: -2.5, y: 0, z: 3 }, speed: 0.8 }));
  must(og.motion.walkTo(world, cat, { position: { x: -2.5, y: 0, z: 0.5 }, speed: 0.8 }));
  must(og.motion.play(world, cat, { clip: "motion/feline-pounce.safetensors" }));

  // A soma30 humanoid family, lines only.
  const man = bare(world, "soma30", -3, 6, EAST);
  world.insert(man, og.MotionAgent, { drive: true });
  must(og.motion.setFamily(world, man, { model: "motion/soma30.safetensors" }));
  must(og.motion.walkTo(world, man, { position: { x: 4, y: 0, z: 6 }, speed: 1.3 }));

  // A rig with no model, playing a clip in place.
  const dog = bare(world, "rig-only", 6, 2, 0);
  world.insert(dog, og.MotionAgent, { drive: false });
  must(og.motion.setFamily(world, dog, { rig: "motion/canine-rig.safetensors" }));
  must(og.motion.play(world, dog, { clip: "motion/canine-clip.safetensors", speed: 0.5 }));

  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.45, y: -0.7, z: -0.55 }) }));
  world.insert(sun, og.DirectionalLight, { intensity: 1, castShadow: true });
  const cam = must(world.resource(og.Camera));
  const eye = { x: 1.5, y: 7, z: 13 };
  cam.position = eye;
  cam.quaternion = og.transform.lookAt(eye, { x: 1.5, y: 0, z: -0.5 });
  cam.fov = 50;
  must(world.resource(og.RenderSettings)).sky = true;
}

export default og.game({
  tick: 30,
  seed: 1,
  systems: [Steer],
  facts(world) {
    const out: Record<string, WireValue> = {};
    for (const p of ["canine", "canine-rig", "canine-clip", "feline", "feline-pounce", "soma30", "ungulate"]) {
      const r = og.motion.info(world, `motion/${p}.safetensors`);
      if (r.ok) {
        const i = r.value;
        out[p] = { format: i.format, family: i.family, rig: i.rig, joints: i.joints.length, styles: i.styles, contacts: i.contacts, name: i.name, category: i.category, frames: i.frames, fps: i.fps, duration: i.duration };
      } else out[p] = r.reason;
    }
    return out;
  },
  start(world) {
    build(world);
  },
});
