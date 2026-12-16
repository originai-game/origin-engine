// The headlights: two spot lights on the player's car, switched by the
// `lights` action (L, pad up). They are spawned when switched on and
// despawned when off, so a car with its lights off draws as one without.
import { defineSystem, og, type World } from "@origingame/engine";
import { must, named } from "./must.ts";

const LAMPS = ["car/lamp-l", "car/lamp-r"] as const;

export function startLights(world: World): void {
  must(og.input.defineAction(world, { name: "lights", label: "Headlights", actionMap: "vehicle", bindings: [{ control: "KeyL" }, { control: "pad.up" }] }));
}

export const Headlights = defineSystem(
  "Headlights",
  { reads: [], writes: [og.SpotLight], access: { write: [og.Transform, og.Parent], resources: [og.Input] } },
  (_q, _t, world) => {
    if (!og.input.isActionJustPressed(world, "lights")) return;
    const on = world.find(LAMPS[0]) !== null;
    if (on) {
      for (const name of LAMPS) must(world.despawn(named(world, name)));
      return;
    }
    const car = named(world, "car");
    // Each lamp looks down the road ahead of the car, which faces +Z.
    const ahead = og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0, y: -0.12, z: 1 });
    for (const [i, name] of LAMPS.entries()) {
      const lamp = must(world.spawn({ name, parent: car, position: { x: i === 0 ? 0.6 : -0.6, y: 0.35, z: 2.0 }, quaternion: ahead }));
      must(world.insert(lamp, og.SpotLight, { color: { r: 1, g: 0.93, b: 0.8 }, intensity: 680, distance: 40, angle: 0.45, penumbra: 0.5, mobility: "movable" }));
    }
    og.assert.reachable("the headlights come on");
  },
);

export function lightsFacts(world: World) {
  return { lights: world.find(LAMPS[0]) !== null ? 1 : 0 };
}
