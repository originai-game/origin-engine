import { defineResource, defineSystem, math, NAV_ARRIVED, Navigation, og, u32, type World } from "@origingame/engine";
import { LAMP_INTENSITY } from "../lib/lamp.ts";

const WISPS = 3;
/** Metres a wisp hovers over the ground it walks. */
const HOVER = 1.1;

/** The meadow's navmesh, and how often the wisps have reached where they drifted to. */
export const Meadow = defineResource("Meadow", { nav: Navigation(), polygons: u32(0), arrivals: u32(0) });

export function startMeadow(world: World): void {
  const baked = og.nav.load(world, "base/nav/meadow");
  if (!baked.ok) throw new Error(baked.reason);
  const meadow = world.resource(Meadow);
  if (meadow.ok) Object.assign(meadow.value, { nav: baked.value.mesh, polygons: baked.value.polygons });
}

/** Sample only after the grove has carved its trunks and rocks out of the meadow. */
export function startWisps(world: World): void {
  const meadow = world.resource(Meadow);
  if (!meadow.ok) throw new Error(meadow.reason);
  const nav = meadow.value.nav;
  const orb = og.render.sphereGeometry(world, { radius: 0.18 });
  const glow = og.render.standardMaterial(world, { color: { r: 0.6, g: 1, b: 0.9 }, emissive: { r: 0.5, g: 1, b: 0.85 }, emissiveIntensity: 8, unlit: true });
  for (let i = 0; i < WISPS; i++) {
    const at = og.nav.randomPoint(world, nav, 100 + i);
    if (at === null) continue;
    const wisp = world.spawn({ name: `wisp-${i}`, position: at });
    if (!wisp.ok) continue;
    const light = world.spawn({ name: `wisp-${i}/light`, parent: wisp.value, position: { x: 0, y: HOVER, z: 0 } });
    if (light.ok) {
      if (orb.ok && glow.ok) world.insert(light.value, og.Mesh, { geometry: orb.value, material: glow.value });
      world.insert(light.value, og.PointLight, { color: { r: 0.5, g: 1, b: 0.85 }, intensity: LAMP_INTENSITY * 0.15, distance: 6 });
      world.insert(light.value, og.WindMotor, { kind: "vortex", radius: 6, strength: i % 2 === 0 ? 14 : -14 });
      og.tween.to(world, { entity: light.value, field: "position.y", to: HOVER + 0.5, duration: 1.4 + i * 0.3, ease: "power1.inOut", repeat: -1, yoyo: true });
    }
    world.insert(wisp.value, og.NavAgent, { nav, speed: 2.4, acceleration: 8, radius: 0.4, stopDistance: 0.8, slowRadius: 2, faceMovement: true });
    world.insert(wisp.value, og.Steering, { seek: 1, wander: 0.6, wanderRadius: 1.5, wanderDistance: 3, flee: 2, fleeRadius: 5 });
  }
}

/** A wisp that has arrived drifts on a few metres over the meadow's navmesh, and shies from the explorer. */
export const WispDrift = defineSystem(
  "WispDrift",
  { reads: [og.Time, og.Transform], writes: [Meadow, og.NavAgent, og.Steering] },
  (_q, time, world) => {
    const meadow = world.resource(Meadow);
    if (!meadow.ok) return;
    const explorer = world.find("explorer");
    const at = explorer === null ? null : world.get(explorer, og.Transform);
    for (let i = 0; i < WISPS; i++) {
      const wisp = world.find(`wisp-${i}`);
      const agent = wisp === null ? null : world.get(wisp, og.NavAgent);
      if (wisp === null || !agent?.ok) continue;
      if (at?.ok) world.set(wisp, og.Steering, { fleeFrom: at.value.position });
      if (agent.value.seeking && agent.value.status !== NAV_ARRIVED) continue;
      if (agent.value.seeking) {
        meadow.value.arrivals += 1;
        og.assert.reachable("a wisp drifts across the meadow");
      }
      // A hop of a few metres in a heading that turns with time, snapped onto the navmesh.
      const here = world.get(wisp, og.Transform);
      const turn = time.tick * 0.37 + i * 2.1;
      const toward = here.ok ? { x: here.value.position.x + 5 * math.sin(turn), y: here.value.position.y, z: here.value.position.z + 5 * math.cos(turn) } : null;
      const next = toward === null ? null : og.nav.nearest(world, meadow.value.nav, toward, { x: 3, y: 6, z: 3 });
      if (next !== null) world.set(wisp, og.NavAgent, { target: next, seeking: true });
    }
  },
);

export function wispFacts(world: World) {
  const meadow = world.resource(Meadow);
  return { meadowPolygons: meadow.ok ? meadow.value.polygons : 0, wispArrivals: meadow.ok ? meadow.value.arrivals : 0 };
}
