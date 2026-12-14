// The shrine is the checkpoint. A runner stepping into its sensor kindles
// it and what a checkpoint keeps is saved there (world.saveCheckpoint of the
// entities tagged Kept and the progress resources); a runner going down
// afterwards brings those back as they were (world.restoreCheckpoint of the
// selection), its og.WorldRestored counted. Before the shrine is kindled a
// fallen runner stands up again at the level's start.
import { og, defineResource, defineSystem, quat, u32, type World } from "@origingame/engine";
import altar from "../assets/shrine/altar.ts";
import crown from "../assets/shrine/crown.ts";
import heart from "../assets/shrine/heart.ts";
import { texels } from "./art.ts";
import { ambient, burst, FxCue } from "./fx.ts";
import { levelObjects } from "./level.ts";
import { isDown, Runner, RunnerDown } from "./runner.ts";
import { Embers } from "./pickups.ts";
import { Foes } from "./foes.ts";
import { BIT, Kept, LAYER, must } from "./state.ts";

/** Whether the shrine burns and how often a fallen runner came back. */
export const Shrine = defineResource("CavernShrine", { kindled: u32(), restores: u32(), respawns: u32() });

export function startCheckpoint(world: World): void {
  const o = levelObjects(world, "shrine")[0];
  if (!o) throw new Error("the level has no shrine");
  const shrine = must(world.spawn({ name: "shrine", position: { x: o.x, y: o.y, z: 0 } }));
  must(world.insert(shrine, og.Collider, { shape: "box", size: { x: 2, y: 3, z: 1 }, offset: { x: 0, y: 1.5, z: 0 }, sensor: true, layers: BIT.sensor, mask: BIT.runner }));

  // Tilt only the carving. The checkpoint sensor stays in the runner's plane.
  const pixelSize = 0.75 / texels(world);
  const parent = must(world.spawn({ parent: shrine, position: { x: 0, y: 3 * pixelSize, z: -4 }, quaternion: quat.fromEuler({ x: 0.18, y: 0, z: 0 }) }));
  const material = must(og.render.standardMaterial(world, { color: { r: 1, g: 1, b: 1 }, roughness: 1 }));
  for (const [name, stack, bottom] of [["altar", altar, 0], ["crown", crown, altar.layers], ["heart", heart, 24]] as const) {
    const part = must(world.spawn({ name: `shrine-${name}`, parent, position: { x: 0, y: bottom * pixelSize, z: 0 } }));
    const geometry = must(og.render.spriteStackGeometry(world, { ...stack, pixelSize }));
    must(world.insert(part, og.Mesh, { geometry, material }));
  }
  const light = must(world.spawn({ name: "shrine-light", parent: shrine, position: { x: -0.6, y: 2.2, z: -1.5 } }));
  must(world.insert(light, og.PointLight, { color: { r: 1, g: 0.95, b: 0.86 }, intensity: 20, distance: 4, castShadow: false }));
}

/** Kindle on entry, save; bring a fallen runner back. */
export const Checkpoint = defineSystem(
  "Checkpoint",
  {
    reads: [og.SensorEntered, RunnerDown, og.WorldRestored, Runner],
    writes: [Shrine, FxCue, og.Transform, og.PlatformerController, og.Health, og.Light2D, og.PointLight],
    state: "session",
    value: "playing",
  },
  (_q, _t, world) => {
    const shrine = must(world.resource(Shrine));
    for (const _ of world.events(og.WorldRestored)) {
      shrine.restores += 1;
      og.assert.reachable("the world comes back to the shrine");
    }
    let save = false;
    for (const ev of world.events(og.SensorEntered)) {
      if (shrine.kindled !== 0 || ev.sensor !== world.find("shrine") || !world.has(ev.other, Runner)) continue;
      shrine.kindled = 1;
      must(og.tween.to(world, { entity: world.find("shrine-light")!, component: og.PointLight, field: "intensity", to: 58, duration: 0.4 }));
      // One petal per turn. The crystal lifts free of the spinning crown.
      const turn = og.transform.fromHeading(2 * Math.PI / 3);
      must(og.tween.to(world, { entity: world.find("shrine-crown")!, field: "quaternion", to: [turn.x, turn.y, turn.z, turn.w], duration: 2, ease: "none", repeat: -1 }));
      must(og.tween.to(world, { entity: world.find("shrine-heart")!, field: "position.y", to: 0.55, relative: true, duration: 1.2, ease: "power1.inOut", yoyo: true, repeat: -1 }));
      const at = must(world.get(ev.sensor, og.Transform)).position;
      burst(world, "shrine", at.x, at.y, false, LAYER.props + 1);
      ambient(world, "shrine-glow", at.x, at.y, LAYER.props + 1);
      og.assert.reachable("a runner kindles the shrine");
      save = true;
    }
    for (const down of world.events(RunnerDown)) {
      // Sent each tick it was down: the first one stood it up, or brought back the shrine's world without it.
      if (!world.alive(down.runner) || !isDown(world, down.runner)) continue;
      if (shrine.kindled && !save) {
        must(world.restoreCheckpoint("shrine"));
        return;
      }
      const start = levelObjects(world, "spawn")[0]!;
      must(world.set(down.runner, og.Transform, { position: { x: start.x, y: start.y + 0.5, z: 0 } }));
      must(world.set(down.runner, og.PlatformerController, { velocityOp: "set", velocityArg: { x: 0, y: 0 } }));
      must(og.combat.heal(world, { target: down.runner, amount: 99, revive: true }));
      shrine.respawns += 1;
      og.assert.reachable("a fallen runner stands up at the start");
    }
    if (save) must(world.saveCheckpoint("shrine", { with: [Kept], resources: [Embers, Foes] }));
  },
);

export function checkpointFacts(world: World) {
  const s = must(world.resource(Shrine));
  return { kindled: s.kindled, restores: s.restores, respawns: s.respawns };
}
