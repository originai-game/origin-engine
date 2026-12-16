// Contract fixture for deformable physics: og.Cloth + og.WindMotor flutter
// (measured via og.physics.clothPoints) and og.SoftBody sphere drop and rest
// against a static ground collider, verified deterministically across two runs.
import { defineResource, defineSystem, f32, og, u32, type Entity, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function named(world: World, name: string): Entity {
  const e = world.find(name);
  if (e === null) throw new Error(`missing entity: ${name}`);
  return e;
}

const DeformState = defineResource("DeformState", {
  tipX: f32(0),
  tipZ: f32(0),
  clothMotion: f32(0),
  softCenterY: f32(0),
  steadyTicks: u32(0),
});

const DeformProbe = defineSystem(
  "DeformProbe",
  {
    writes: [DeformState],
    access: { read: [og.Cloth, og.SoftBody] },
  },
  (_q, time, world) => {
    const st = must(world.resource(DeformState));
    if (time.tick > 0 && time.tick % 15 === 0) {
      const points = must(og.physics.clothPoints(world, named(world, "banner")));
      const tip = points[points.length - 1]!;
      if (time.tick === 15) {
        st.tipX = tip.x;
        st.tipZ = tip.z;
      }
      st.clothMotion = Math.max(st.clothMotion, Math.hypot(tip.x - st.tipX, tip.z - st.tipZ));
      if (st.clothMotion > 0.05) og.assert.reachable("cloth banner flutters in wind");
    }
    if (time.scaledDt > 0) {
      const orb = must(world.get(named(world, "orb"), og.SoftBody));
      const y = orb.center.y;
      const steady = Math.abs(y - orb.radius) < 0.15 && Math.abs(y - st.softCenterY) < 0.002;
      st.steadyTicks = steady ? Math.min(15, st.steadyTicks + 1) : 0;
      st.softCenterY = y;
      if (st.steadyTicks === 15) og.assert.reachable("soft body orb settles");
    }
  },
);

function start(world: World): void {
  const groundMat = must(og.render.standardMaterial(world, { color: { r: 0.4, g: 0.45, b: 0.4 }, roughness: 0.9 }));
  const ground = must(world.spawn({ name: "ground", position: { x: 0, y: -0.25, z: 0 } }));
  must(world.insert(ground, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: 20, height: 0.5, depth: 20 })),
    material: groundMat,
  }));
  must(world.insert(ground, og.Collider, { shape: "box", size: { x: 20, y: 0.5, z: 20 } }));

  const clothMat = must(og.render.standardMaterial(world, { color: { r: 0.84, g: 0.14, b: 0.22 }, roughness: 0.68, side: "double" }));
  const banner = must(world.spawn({ name: "banner", position: { x: -2.0, y: 3.1, z: 0 } }));
  must(world.insert(banner, og.Cloth, {
    columns: 6,
    rows: 13,
    spacing: 0.11,
    pins: 1,
    stiffness: 80000,
    bending: 0.02,
    damping: 0.92,
    drag: 0.2,
    wind: { x: 2.2, y: 0.2, z: 0.8 },
    gust: 0.8,
    material: clothMat,
  }));

  const breeze = must(world.spawn({ name: "wind", position: { x: -4.5, y: 2.6, z: 0 } }));
  must(world.insert(breeze, og.WindMotor, { kind: "directional", radius: 12, strength: 8.5 }));

  const orbMat = must(og.render.standardMaterial(world, { color: { r: 0.78, g: 0.9, b: 1.0 }, roughness: 0.2 }));
  const orb = must(world.spawn({ name: "orb", position: { x: 2.0, y: 1.65, z: 0 } }));
  must(world.insert(orb, og.SoftBody, {
    shape: "sphere",
    radius: 0.42,
    detail: 2,
    pressure: 1.4,
    stiffness: 65000,
    volumeStiffness: 75000,
    damping: 0.35,
    material: orbMat,
  }));

  const cam = must(world.resource(og.Camera));
  cam.position = { x: 0, y: 2.2, z: 7.5 };
  cam.quaternion = og.transform.lookAt(cam.position, { x: 0, y: 1.4, z: 0 });
}

export default og.game({
  tick: 60,
  seed: 7,
  resources: [DeformState],
  systems: [DeformProbe],
  start,
  facts(world: World) {
    const st = must(world.resource(DeformState));
    return {
      clothMotion: Number(st.clothMotion.toFixed(3)),
      softCenterY: Number(st.softCenterY.toFixed(3)),
      steadyTicks: st.steadyTicks,
    };
  },
});
