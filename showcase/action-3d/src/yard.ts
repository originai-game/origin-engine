// What the knight can work in the courtyard besides the fight: the crates
// split under the blade (og.Destructible, cut as wood), a winch by the west
// wall raises the portcullis when held (og.Interactable, og.Door), and a
// worn pressure plate by the south wall (a sensor, og.Toggle) is held down
// by a barrel he carries and throws onto it (og.Grab).
import { og, defineSystem, MATERIAL_WOOD, type World } from "@origingame/engine";
import { HALF, PROPS } from "./courtyard.ts";
import { Fight, Revenant } from "./state.ts";
import { must, yaw } from "./util.ts";

/** The winch's hold, in ticks at 60 Hz. */
export const HOLD = 45;
export const WINCH = { x: -10.2, y: 1.2, z: 2.2 };
export const PLATE = { x: -7.5, y: 0.05, z: 9.2 };
/** The portcullis rises this far, m, at this many m a tick. */
const LIFT = { height: 3.2, rate: 0.03 };
/** Where `drill` puts the knight, and which way he faces. */
export const DRILLS: Record<string, { x: number; z: number; facing: number }> = {
  barrels: { x: -8.2, z: 5.4, facing: -Math.PI / 2 },
  crates: { x: -7.9, z: -3.6, facing: -Math.PI / 2 },
  winch: { x: -8.6, z: 2.2, facing: -Math.PI / 2 },
};

export function buildYard(world: World): void {
  const wood = must(og.destruction.material(world, MATERIAL_WOOD));
  for (let i = 0; ; i++) {
    const e = world.find(`crate-${i}`);
    if (e === null) break;
    must(world.insert(e, og.Destructible, wood));
  }
  // A barrel the knight can lift (barrel-5, by the west wall).
  must(world.insert(world.find("barrel-5")!, og.Interactable, {}));
  must(world.insert(world.find("barrel-5")!, og.Grab, { carry: { x: 0, y: 1.1, z: 0.7 }, throwSpeed: 6 }));

  const iron = must(og.render.standardMaterial(world, { color: { r: 0.06, g: 0.055, b: 0.05 }, roughness: 0.5, metalness: 0.9 }));
  const oak = must(og.render.standardMaterial(world, { color: { r: 0.22, g: 0.14, b: 0.08 }, roughness: 0.85 }));
  // The winch: a drum on a post against the west wall.
  const winch = must(world.spawn({ name: "winch", position: WINCH }));
  must(world.insert(winch, og.Mesh, { geometry: must(og.render.cylinderGeometry(world, { radiusTop: 0.22, radiusBottom: 0.22, height: 0.9 })), material: oak, castShadow: true }));
  must(world.set(winch, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, Math.PI / 2) }));
  must(world.insert(winch, og.Interactable, { holdTicks: HOLD }));
  must(world.insert(winch, og.Toggle, {}));
  const post = must(world.spawn({ name: "winch-post", position: { x: WINCH.x, y: 0.5, z: WINCH.z } }));
  must(world.insert(post, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 0.25, height: 1, depth: 1.1 })), material: iron, castShadow: true, receiveShadow: true }));
  must(world.insert(post, og.Collider, { shape: "box", size: { x: 0.25, y: 1, z: 1.1 }, layers: 1 }));
  must(world.insert(world.find("portcullis")!, og.Door, { toggle: winch }));

  // The plate: an iron slab flush with the flags, a sensor over it.
  const plate = must(world.spawn({ name: "plate", position: PLATE }));
  must(world.insert(plate, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 1.6, height: 0.06, depth: 1.6 })), material: iron, receiveShadow: true }));
  must(world.insert(plate, og.Collider, { shape: "box", size: { x: 1.6, y: 0.5, z: 1.6 }, offset: { x: 0, y: 0.25, z: 0 }, sensor: true, layers: PROPS, mask: PROPS }));
  must(world.insert(plate, og.Toggle, { plate: true }));
}

/**
 * `drill:<place>[:slash]`: the revenants stand down and the knight is put at
 * one of the yard's things (DRILLS); with `slash` he swings at once, so a
 * screen needs no timed input.
 */
export function drill(world: World, args: readonly string[]): void {
  const at = DRILLS[args[0] ?? ""];
  if (!at) throw new Error(`drill: one of ${Object.keys(DRILLS).join(", ")}`);
  for (let i = 0; ; i++) {
    const e = world.find(`revenant-${i}`);
    if (e === null) break;
    must(world.set(e, og.AiAgent, { active: false }));
    must(world.set(e, og.NavAgent, { seeking: false, drive: false }));
  }
  const k = world.find("knight")!;
  must(world.set(k, og.Transform, { position: { x: at.x, y: 0, z: at.z }, quaternion: yaw(at.facing) }));
  must(og.render.snap(world, k));
  const fight = must(world.resource(Fight));
  fight.facing = at.facing;
  fight.drill = Object.keys(DRILLS).indexOf(args[0]!) + 1;
  if (args[1] === "slash") must(world.set(k, og.Attack, { next: world.find("move/slash")! }));
}

/** The yard's things: the portcullis follows its door, the plate's contents are checked, what the knight used is counted. */
export const Yard = defineSystem("Yard", {
  reads: [og.Interacted, og.Door, og.Toggle, og.Interactor, og.Contact, Revenant],
  writes: [og.Transform, og.Collider, Fight],
  after: ["og.interact"],
  state: "session",
  value: "playing",
}, (_q, _time, world) => {
  const fight = must(world.resource(Fight));
  for (const _ of world.events(og.Interacted)) {
    fight.used += 1;
    og.assert.reachable("the knight uses something");
  }
  // The portcullis: its bars ride up while its door is open, and it stops nothing once they clear a body.
  const gate = world.find("portcullis")!;
  const open = must(world.get(gate, og.Door)).open;
  const lifted = must(world.get(gate, og.Transform)).position.y - 1.8;
  const y = Math.max(0, Math.min(LIFT.height, lifted + (open ? LIFT.rate : -LIFT.rate)));
  // The bars are moved only while they rise or fall: f32 positions never return 1.8 exactly, so compare within a millimetre.
  if (Math.abs(y - lifted) > 1e-3) {
    must(world.set(gate, og.Transform, { position: { x: 0, y: 1.8 + y, z: -HALF - 0.4 } }));
    for (let i = 0; i < 9; i++) {
      const bar = world.find(`portcullis-bar-${i}`)!;
      const p = must(world.get(bar, og.Transform)).position;
      must(world.set(bar, og.Transform, { position: { x: p.x, y: 1.8 + y, z: p.z } }));
    }
    for (const r of [0.9, 1.9, 2.9]) {
      const rail = world.find(`portcullis-rail-${r}`)!;
      must(world.set(rail, og.Transform, { position: { x: 0, y: r + y, z: -HALF - 0.4 } }));
    }
    must(world.set(gate, og.Collider, { enabled: y < 2 }));
  }
  // The plate is on exactly while something lies in its sensor.
  const plate = world.find("plate")!;
  const inside = must(og.physics.sensorContents(world, plate));
  for (let i = 1; i < inside.length; i++) og.assert.always(inside[i - 1]! < inside[i]!, "the plate's contents in entity order, each once", { inside });
  og.assert.sometimes(inside.length > 0, "something lies on the plate");
});

/** No chunk of a broken crate falls through the flags. */
export const Rubble = defineSystem("Rubble", { reads: [og.Chunk, og.MatrixWorld], writes: [], state: "session", value: "playing" }, (q) => {
  // No chunk of a broken crate falls through the flags.
  let lowest = Infinity;
  for (const a of q.archetypes()) {
    const m = a.column(og.MatrixWorld).matrix;
    for (let i = 0; i < a.count; i++) {
      const [x, y, z] = [m[i * 16 + 12]!, m[i * 16 + 13]!, m[i * 16 + 14]!];
      if (Math.abs(x) < HALF && Math.abs(z) < HALF) lowest = Math.min(lowest, y);
    }
  }
  og.assert.always(lowest > -0.1, "no chunk falls through the flags", { lowest });
});

/** The yard's facts (`state:<name>`). */
export function yardFacts(world: World) {
  const k = world.find("knight")!;
  const me = must(world.get(k, og.Interactor));
  const names = ["winch", "barrel-5"];
  const plate = world.find("plate")!;
  const inside = must(og.physics.sensorContents(world, plate));
  let broken = 0;
  for (let i = 0; ; i++) {
    const e = world.find(`crate-${i}`);
    if (e === null) break;
    if (must(world.get(e, og.Destructible)).fractured) broken += 1;
  }
  return {
    focus: names.findIndex((n) => world.find(n) === me.focus) + 1,
    progress: me.progress,
    holding: me.holding !== 0 ? 1 : 0,
    gateOpen: must(world.get(world.find("portcullis")!, og.Door)).open ? 1 : 0,
    gateRaised: must(world.get(world.find("portcullis")!, og.Transform)).position.y > 4.5 ? 1 : 0,
    plateOn: must(world.get(plate, og.Toggle)).on ? 1 : 0,
    onPlate: inside.length,
    cratesBroken: broken,
  };
}
