// Orbit through the +Z view seam and behind a pillar while the plume rises.
import { defineSystem, og } from "@origingame/engine";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

const orbit = defineSystem("Orbit", { writes: [og.Camera] }, (_, time, world) => {
  const angle = time.tick * 0.024 - 0.6;
  const camera = must(world.resource(og.Camera));
  camera.position = { x: 4.6 * Math.sin(angle), y: 1.65, z: 4.6 * Math.cos(angle) };
  camera.quaternion = og.transform.lookAt(camera.position, { x: 0, y: 1, z: 0 });
});

export default og.game({
  systems: [orbit],
  start(world) {
    const settings = must(world.resource(og.RenderSettings));
    settings.autoExposure = false;
    settings.sky = false;
    settings.bloom = true;
    const sun = must(world.spawn({ quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.5, y: -1, z: -0.4 }) }));
    must(world.insert(sun, og.DirectionalLight, { intensity: 1.5 }));
    const material = must(og.render.standardMaterial(world, { color: { r: 0.1, g: 0.13, b: 0.17 }, roughness: 0.7 }));
    for (const [x, y, z, width, height, depth] of [[0, -0.1, 0, 16, 0.2, 16], [0.57, 0.66, 0.65, 0.25, 1.32, 0.25], [-0.8, 0.22, -0.5, 1, 0.44, 1]]) {
      const e = must(world.spawn({ position: { x, y, z } }));
      const geometry = must(og.render.boxGeometry(world, { width, height, depth }));
      must(world.insert(e, og.Mesh, { geometry, material }));
      must(world.insert(e, og.Collider, { shape: "box", size: { x: width, y: height, z: depth } }));
    }
    must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/plume")), seed: 17 }));
  },
});
