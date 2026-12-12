import { defineSystem, math, og, type World } from "@origingame/engine";
import { must, ShrineState } from "./shrine.ts";
import { screens } from "./ui.tsx";

const scene = "base/workshop";

// A dedicated capture session: 0:show:workshop. Remove the courtyard (including its
// lights, orbit rig, physics and audio) rather than parking it outside the shot.
export const WorkshopDirector = defineSystem("WorkshopDirector", {
  writes: [ShrineState, og.Transform, og.Camera, og.MaterialStyle, og.Stylise, og.RenderSettings, og.PostEffects, og.Sky, og.Environment, og.Fog],
  without: [og.Parent],
  access: { write: [og.Model, og.Parent] },
  before: ["ShrineDirector"],
}, (q, _time, world) => {
  const state = must(world.resource(ShrineState));
  if (state.look !== "workshop") {
    if (screens.top(world) !== "workshop") return;
    for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) must(world.despawn(a.entity(i)));
    must(og.render.applyLook(world, must(og.load.look(world, "base/looks/workshop"))));
    must(world.instantiate(must(og.load.scene(world, scene)), { name: "loft" }));
    must(world.instantiate(must(og.load.gltf(world, "base/models/pendulum")), {
      name: "pendulum", position: { x: -0.2, y: 1.95, z: -2.24 },
    }));
    const camera = must(world.resource(og.Camera));
    camera.position = { x: 1.22, y: 1.54, z: 1.92 };
    camera.quaternion = og.transform.lookAt(camera.position, { x: -0.47, y: 1.24, z: -1.53 });
    camera.fov = 48;
    state.look = "workshop";
    return;
  }
  const bob = world.find("pendulum");
  if (bob === null) throw new Error("missing regulator pendulum");
  const angle = 0.46 * math.sin(world.tick * Math.PI / 45);
  must(world.set(bob, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, angle) }));
});

export function workshopFacts(world: World) {
  if (must(world.resource(ShrineState)).look !== "workshop") return null;
  const lighting = og.render.bakedLighting(world).find(b => b.scene === scene);
  return { look: "workshop", baked: lighting?.baked ? 1 : 0, probes: lighting?.probes ?? 0, bakeReason: lighting?.reason ?? "" };
}
