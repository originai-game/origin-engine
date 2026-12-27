// How the detective and Mei stand, walk and run: clips cut from the 100STYLE dataset
// for each of them (credited on the credits screen), which their models carry. The
// others stand on lib/person-graph.ts.
import { defineComponent, og, u32, type Entity, type GraphTransition, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** Start and stop timing at 60 Hz. A trailing support foot can need a second step. */
export const Takeoff = defineComponent("Takeoff", { ticks: u32(0), settle: u32(0), gather: u32(0) });

/** The strides, slowest first, each at the speed (m/s) it was walked. */
const STRIDES = [["still", 0], ["slow", 1], ["walk", 1.4], ["brisk", 1.6], ["run", 3.6]] as const;
const CLOSES = [["closeL", 1], ["closeR", 2]] as const;

/** A body on `model`, which speaks with the hands of `speak`. */
export function giveBody(world: World, e: Entity, who: string, model: string, speak: string): void {
  const { skeleton, clips } = must(og.load.animation(world, model));
  const clip = (name: string) => {
    const found = clips.find((c) => c.name === name);
    if (!found) throw new Error(`${model} has no clip ${name}`);
    return found;
  };
  const own = [...STRIDES.map(([name]) => name), "first", ...CLOSES.map(([name]) => name)];
  const play = (name: string, looping: boolean) => [name, { kind: "clip", clip: name, looping }] as const;

  const still = { param: "speed", op: "eq", value: 0 } as const;
  const transitions: GraphTransition[] = [
    // The first step is a clip of its own, and hands over to the stride where it ends.
    { from: "rest", to: "launch", conditions: [{ param: "speed", op: "gt", value: 0 }], fade: 0.04 },
    { from: "launch", to: "rest", conditions: [still], fade: 0.22 },
    { from: "launch", to: "move", exit: 0.97, fade: 0.017 },
    { from: "move", to: "rest", conditions: [still], fade: 0.18 },
    { from: "rest", to: "talk", conditions: [{ param: "talk", op: "eq", value: 1 }], fade: 0.25 },
    { from: "talk", to: "rest", conditions: [{ param: "talk", op: "eq", value: 0 }], fade: 0.3 },
    // Stopping, the foot in the air is set beside the one that stands.
    ...CLOSES.flatMap(([name, side]): GraphTransition[] => [
      { from: "move", to: name, conditions: [{ param: "stop", op: "eq", value: side }], fade: 0.32, inertialize: true },
      { from: "rest", to: name, conditions: [still, { param: "stop", op: "eq", value: side }], fade: 0.04 },
      { from: name, to: "rest", conditions: [still, { param: "stop", op: "eq", value: 0 }], fade: 0.1 },
      { from: name, to: "move", conditions: [{ param: "stop", op: "eq", value: 0 }], fade: 0.15 },
    ]),
  ];
  const asset = must(og.anim.graph(world, {
    clips: [
      ...own.map((name) => must(og.anim.retarget(world, { clip: clip(name).clip, source: skeleton, target: skeleton, footIk: true, naturalStance: true }))),
      clip(speak),
    ],
    params: ["speed", "talk", "stop"],
    motions: {
      ...Object.fromEntries([...STRIDES.map(([name]) => play(name, true)), play("first", false), ...CLOSES.map(([name]) => play(name, false)), play(speak, true)]),
      move: { kind: "blend1d", param: "speed", children: STRIDES.map(([motion, threshold]) => ({ motion, threshold })) },
    },
    layers: [{
      name: "body",
      entry: "rest",
      states: [
        { name: "rest", motion: "still" }, { name: "launch", motion: "first", duration: 0.317 }, { name: "move", motion: "move", sync: "stride", gait: true },
        { name: "talk", motion: speak }, ...CLOSES.map(([name]) => ({ name, motion: name })),
      ],
      transitions,
    }],
  }));
  must(world.insert(e, og.AnimationGraph, { asset }));
  must(world.insert(e, Takeoff, {}));
  for (const bone of ["foot_l", "foot_r"]) {
    must(world.insert(must(world.spawn({ parent: e, name: `${who}/${bone}` })), og.FootLock, { skeleton: e, bone, groundReach: 0.35, pelvisDrop: 0.06, maxPlantSpeed: 0.65, maxDistance: 0.55, release: 0 }));
  }
}

/** The face of a body on `model`: it blinks, its hands hang relaxed, and the shapes named in `held` stay at their weights. */
export function giveFace(world: World, e: Entity, model: string, held: Readonly<Record<string, number>> = {}): void {
  const { skeleton } = must(og.load.animation(world, model));
  const influences: number[] = [];
  for (const [name, weight] of Object.entries({ RelaxHands: 1, ...held })) {
    const at = og.anim.morphIndex(world, skeleton, name);
    if (at === null) throw new Error(`${model} has no shape ${name}`);
    while (influences.length <= at - 8) influences.push(0);
    influences[at - 8] = weight;
  }
  must(world.insert(e, og.Blendshapes, { autoBlink: true, influences }));
}

/** Each tick: how fast he goes (m/s) and whether he means to stop. */
export function steer(world: World, e: Entity, who: string, speed: number, stopping: boolean): void {
  const l = world.find(`${who}/foot_l`)!, r = world.find(`${who}/foot_r`)!;
  const left = must(world.get(l, og.FootLock)), right = must(world.get(r, og.FootLock));
  // Which foot closes: the other one stands.
  const stop = stopping && speed > 0.05 ? (left.alwaysGround || (!right.alwaysGround && left.locked) ? 2 : 1) : 0;
  const previous = must(world.get(e, Takeoff));
  const ticks = speed > 0 && !stopping ? Math.min(40, previous.ticks + 1) : 0;
  // Once the first foot has landed and the fade to rest is over, measure the
  // locked pose. A reachable support foot can still be a stride out of place.
  let settle = speed > 0 ? 8 : stopping ? Math.max(0, previous.settle - 1) : 0;
  let gather = settle > 0 && speed === 0 ? previous.gather : 0;
  if (settle === 1 && !gather && left.locked && right.locked) {
    const { nodes } = must(og.load.animation(world, `base/models/${who}`));
    const z = (name: string) => must(og.anim.getNodeMatrix(world, e, nodes.indexOf(name))).elements[14]!;
    const rest = z("pelvis") - 0.01;
    const dl = Math.abs(z("foot_l") - rest), dr = Math.abs(z("foot_r") - rest);
    if (Math.max(dl, dr) > 0.04) {
      gather = dl > dr ? 1 : 2;
      settle = 22;
    }
  }
  must(world.set(e, Takeoff, { ticks, settle, gather }));
  // The first step pushes off the left foot and lands on the right.
  const release = speed > 1.6 ? 0.12 : 0;
  must(world.set(l, og.FootLock, { alwaysGround: stop === 2 || gather === 2 || (ticks > 0 && ticks <= 23), release: gather === 1 ? 0.2 : release }));
  must(world.set(r, og.FootLock, { alwaysGround: stop === 1 || gather === 1 || (ticks >= 18 && ticks <= 26), release: gather === 2 ? 0.2 : release }));
  must(og.anim.setParams(world, e, { speed, stop: gather || stop }));
}
