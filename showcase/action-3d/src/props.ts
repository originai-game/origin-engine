// The courtyard's loose props (og.physics): barrels that roll when the knight
// shoulders them, a blade strikes them or the revenant's overhead slams the
// flagstones near them, and lanterns hung on chains from the side walls that
// swing when struck and drop when the chain snaps.
import { defineResource, defineSystem, math, og, u32, type Entity, type World } from "@origingame/engine";
import { sound } from "./audio.ts";
import { LAYER_BODIES, LAYER_PROPS, LAYER_WORLD, SURFACE_STONE, SURFACE_WOOD } from "./courtyard.ts";
import { must } from "./must.ts";
import { overheadLanding } from "./revenant.ts";

export const BARRELS: readonly (readonly [number, number])[] = [[-10.4, -9.8], [10.4, -9.8], [-10.5, 9.6], [10.5, 9.6]];
/** Where the lanterns hang (x, z) from brackets 2.35 m up the side walls. */
export const LANTERNS: readonly (readonly [number, number])[] = [[-11.7, -4.5], [11.7, -4.5], [-11.7, 4.5], [11.7, 4.5]];

/** How fast (m/s) a prop meets something for it to thud. */
const THUD_SPEED = 2.5;

export const Props = defineResource("Props", { knocks: u32(0), slams: u32(0), chainsSnapped: u32(0), thuds: u32(0) });

export function startProps(world: World): void {
  const barrel = must(og.load.gltf(world, "base/models/barrel"));
  for (const [i, [x, z]] of BARRELS.entries()) {
    const e = must(world.instantiate(barrel, { name: `barrel-${i}`, position: { x, y: 0, z } }));
    must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: 18, linearDamping: 0.4, angularDamping: 0.6 }));
    must(world.insert(e, og.Collider, { shape: "cylinder", radius: 0.32, height: 0.9, offset: { x: 0, y: 0.45, z: 0 }, layers: LAYER_PROPS, mask: LAYER_WORLD | LAYER_BODIES | LAYER_PROPS, friction: 0.7, surfaceTag: SURFACE_WOOD }));
  }
  const lantern = must(og.load.gltf(world, "base/models/lantern"));
  const bracketMat = must(og.render.standardMaterial(world, { color: { r: 0.14, g: 0.13, b: 0.14 }, metalness: 0.85, roughness: 0.45 }));
  const armGeo = must(og.render.boxGeometry(world, { width: 0.55, height: 0.07, depth: 0.07 }));
  const plateGeo = must(og.render.boxGeometry(world, { width: 0.06, height: 0.36, depth: 0.16 }));
  for (const [i, [x, z]] of LANTERNS.entries()) {
    const sign = x < 0 ? -1 : 1;
    const arm = must(world.spawn({ name: `lantern-bracket-${i}`, position: { x: sign * 11.75, y: 2.38, z } }));
    must(world.insert(arm, og.Mesh, { geometry: armGeo, material: bracketMat, castShadow: true, receiveShadow: true }));
    const plate = must(world.spawn({ name: `lantern-plate-${i}`, position: { x: sign * 11.98, y: 2.3, z } }));
    must(world.insert(plate, og.Mesh, { geometry: plateGeo, material: bracketMat, castShadow: true, receiveShadow: true }));
    // The chain: a rope from the bracket to the lantern's ring, which snaps under a hard blow.
    const e = must(world.instantiate(lantern, { name: `lantern-${i}`, position: { x, y: 1.4, z } }));
    must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: 3, angularDamping: 1.5 }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: 0.26, y: 0.4, z: 0.26 }, offset: { x: 0, y: 0.2, z: 0 }, layers: LAYER_PROPS, mask: LAYER_WORLD | LAYER_BODIES | LAYER_PROPS, surfaceTag: SURFACE_STONE }));
    must(world.insert(e, og.Joint, { kind: "rope", anchor: { x: 0, y: 0.42, z: 0 }, otherAnchor: { x, y: 2.35, z }, length: 0.5, breakForce: 900 }));
    const light = must(world.spawn({ name: `lantern-${i}/light`, parent: e, position: { x: 0, y: 0.2, z: 0 } }));
    must(world.insert(light, og.PointLight, { color: { r: 1, g: 0.62, b: 0.3 }, intensity: 5, distance: 6, radius: 0.1 }));
  }
}

function isProp(world: World, e: Entity): boolean {
  const name = world.nameOf(e) ?? "";
  return name.startsWith("barrel-") || name.startsWith("lantern-");
}

export const PropPhysics = defineSystem(
  "PropPhysics",
  { reads: [og.HitEvent, og.JointBroken, og.CollisionStarted, og.Attack, og.AttackMove, og.Transform], writes: [Props, og.RigidBody, og.Velocity], after: ["og.combat"] },
  (_q, _time, world) => {
    const props = must(world.resource(Props));
    // A blade's blow shoves what it strikes (a light hanging lantern takes a smaller impulse than an 18 kg barrel).
    for (const hit of world.events(og.HitEvent)) {
      if (hit.hurt !== 0 || !isProp(world, hit.target)) continue;
      const lantern = (world.nameOf(hit.target) ?? "").startsWith("lantern-");
      const horiz = lantern ? 45 : 160;
      const up = lantern ? -10 : 40;
      must(og.physics.applyImpulse(world, hit.target, { x: -hit.normal.x * horiz, y: up, z: -hit.normal.z * horiz }, hit.point));
      props.knocks += 1;
      og.assert.reachable("a blow knocks a prop");
    }
    // The overhead's landing throws the props near it outward.
    const at = overheadLanding(world);
    if (at !== null) {
      const near = must(og.physics.overlap(world, { shape: { shape: "sphere", radius: 3 }, position: at, filter: { mask: LAYER_PROPS } }));
      for (const e of near) {
        const p = must(world.get(e, og.Transform)).position;
        const dx = p.x - at.x;
        const dz = p.z - at.z;
        const d = Math.max(0.3, math.sqrt(dx * dx + dz * dz));
        must(og.physics.applyImpulse(world, e, { x: (dx / d) * 220, y: 120, z: (dz / d) * 220 }));
      }
      props.slams += 1;
    }
    for (const b of world.events(og.JointBroken)) {
      if (!isProp(world, b.body)) continue;
      props.chainsSnapped += 1;
      sound(world, "hit-armor", 0.5);
      og.assert.reachable("a lantern chain snaps");
    }
    // A prop that lands or strikes hard thuds.
    for (const c of world.events(og.CollisionStarted)) {
      const v = c.relativeVelocity;
      const speed = math.sqrt(v.x * v.x + v.y * v.y + v.z * v.z);
      if (speed < THUD_SPEED || !(isProp(world, c.a) || isProp(world, c.b))) continue;
      props.thuds += 1;
      sound(world, "body-fall", Math.min(0.6, speed / 10));
    }
  },
);

export function propFacts(world: World) {
  const props = must(world.resource(Props));
  const b = world.find("barrel-0");
  const at = b === null ? null : must(world.get(b, og.Transform)).position;
  return { propKnocks: props.knocks, slams: props.slams, chainsSnapped: props.chainsSnapped, thuds: props.thuds, barrel0X: at ? Number(at.x.toFixed(2)) : 0 };
}
