// A round world 20 m across and what comes to its edge in every way
// (world-edge.test.ts): thrown, walking, carried by a parent, wrapping, falling out and
// put back, flying out and gone. The players' orders decide where each goes; without a
// session a script gives them.
import { og, defineComponent, defineResource, defineSystem, f32, f64, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const EdgeCursor = defineComponent("EdgeCursor", { player: u32(), tick: u32(), x: f32(), y: f32() });
const EdgeOrder = defineComponent("EdgeOrder", { player: u32(), turn: f32() });
export const EdgeTally = defineResource("EdgeTally", { orders: u32(), wrapped: u32(), back: u32(), gone: u32(), held: u32(), sum: f64() });
/** Eight headings, exact on every host. */
const D = 0.7071;
const WAYS = [[1, 0], [D, D], [0, 1], [-D, D], [-1, 0], [-D, -D], [0, -1], [D, -D]] as const;

const Give = defineSystem("Give", { reads: [og.Lockstep] }, (_q, time, world) => {
  const lock = must(world.resource(og.Lockstep)), t = time.tick;
  if (!lock.running || t < 60) return;
  must(og.net.submitInput(world, EdgeCursor, { x: 0, y: 0 }));
  if (t >= 100 && t < 400 && (t + lock.localPlayer * 2) % 12 === 0) must(og.net.command(world, EdgeOrder, { turn: t % 7 }));
});

const Drive = defineSystem("Drive", { reads: [og.EdgeEvent, og.Lockstep], writes: [EdgeTally, og.Transform, og.Velocity, og.CharacterController, og.RigidBody, og.Collider, og.EdgeRule] }, (_q, time, world) => {
  const tally = must(world.resource(EdgeTally)), t = time.tick;
  for (const e of world.events(og.EdgeEvent)) {
    if (e.acted) tally[e.action === "wrap" ? "wrapped" : e.action === "back" ? "back" : "gone"]++;
    else if (e.place === "out" && e.action === "hold") tally.held++;
    tally.sum = (tally.sum * 31 + Math.round(e.distance * 1024) + 65536) % 1000003;
  }
  // Against the edge it stands on its ground still, and jumps from it.
  const walker = world.find("walker")!;
  if (t % 30 === 0 && must(world.get(walker, og.EdgeRule)).place === "out") must(world.set(walker, og.CharacterController, { jump: true }));
  const alone = !must(world.resource(og.Lockstep)).enabled;
  const orders = alone ? (t % 12 === 0 ? [{ player: t % 24 ? 1 : 0, turn: t % 7 }] : []) : must(og.net.commands(world, EdgeOrder));
  for (const o of orders) {
    tally.orders++;
    const [x, z] = WAYS[(o.turn + o.player * 3 + tally.orders) % 8]!;
    const go = (name: string, speed: number) => must(world.set(world.find(name)!, og.Velocity, { linear: { x: x * speed, y: 0, z: z * speed } }));
    // 100 m in a tick, five times across.
    go("shot", 6000);
    go("ball", 30);
    go("loop", 40);
    // Far enough one way to meet the edge.
    const [wx, wz] = WAYS[(tally.orders >> 3) % 8]!;
    must(world.set(world.find("hub")!, og.Velocity, { linear: { x: wx * 6, y: 0, z: wz * 6 } }));
    must(world.set(world.find("walker")!, og.CharacterController, { move: { x: wx * 9, y: 0, z: wz * 9 } }));
    if (tally.orders % 5 === 0) must(world.set(world.find("lost")!, og.Transform, { position: { x: 0, y: -4, z: 0 } }));
    const spark = must(world.spawn({ name: `spark-${tally.orders}`, position: { x: 0, y: 12, z: 0 } }));
    must(world.insert(spark, og.RigidBody, { kind: "kinematic" }));
    must(world.insert(spark, og.Velocity, { linear: { x: x * 60, y: 0, z: z * 60 } }));
    must(world.insert(spark, og.EdgeRule, { action: "despawn", after: 0.1 }));
  }
});

function start(world: World): void {
  must(og.net.shape(world, { input: EdgeCursor, command: EdgeOrder, maxCommands: 4 }));
  Object.assign(must(world.resource(og.WorldBounds)), { shape: "ellipse", min: { x: -10, y: -5, z: -10 }, max: { x: 10, y: 30, z: 10 } });
  const floor = must(world.spawn({ position: { x: 0, y: -0.5, z: 0 } }));
  must(world.insert(floor, og.RigidBody, { kind: "fixed" }));
  // Past the edge on every side: only the rule holds the walker.
  must(world.insert(floor, og.Collider, { shape: "box", size: { x: 80, y: 1, z: 80 } }));
  const body = (name: string, y: number, kind: "dynamic" | "kinematic", solid: boolean) => {
    const e = must(world.spawn({ name, position: { x: 0, y, z: 0 } }));
    must(world.insert(e, og.RigidBody, { kind, gravityScale: 0 }));
    must(world.insert(e, og.Velocity, {}));
    if (solid) must(world.insert(e, og.Collider, { shape: "sphere", radius: 0.5 }));
    return e;
  };
  must(world.insert(body("shot", 6, "dynamic", true), og.EdgeRule, { action: "hold", radius: 0.5 }));
  must(world.insert(body("ball", 9, "dynamic", true), og.EdgeRule, { action: "bounce", radius: 0.5, restitution: 0.8 }));
  must(world.insert(body("loop", 15, "kinematic", false), og.EdgeRule, { action: "wrap" }));
  must(world.insert(body("hub", 20, "kinematic", false), og.EdgeRule, { action: "tell" }));
  const arm = must(world.spawn({ name: "arm", parent: world.find("hub")!, position: { x: 3, y: 0, z: 0 } }));
  must(world.insert(arm, og.EdgeRule, { action: "hold", radius: 0.25 }));
  const lost = body("lost", -4, "dynamic", true);
  must(world.set(lost, og.RigidBody, { gravityScale: 1 }));
  must(world.insert(lost, og.EdgeRule, { below: "back", after: 0.3, radius: 0.5, to: { x: 2, y: 25, z: 2 } }));
  const walker = must(world.spawn({ name: "walker", position: { x: 0, y: 1, z: 0 } }));
  must(world.insert(walker, og.Collider, { shape: "capsule", radius: 0.4, height: 1 }));
  must(world.insert(walker, og.CharacterController, {}));
  must(world.insert(walker, og.EdgeRule, { action: "hold", radius: 0.4 }));
  for (const player of [0, 1]) must(world.insert(must(world.spawn({ name: `cursor-${player}` })), EdgeCursor, { player }));
}

const seat = (world: World, mode?: number) => {
  const lock = must(world.resource(og.Lockstep));
  Object.assign(lock, { enabled: true, players: 2, hashEveryTicks: 10, stallTimeoutMs: 0 });
  if (mode) Object.assign(lock, { mode: "rollback", maxPredictionTicks: mode });
};

/** The game, for a session or alone. */
export const edgeGame = (alone: boolean) => og.game({
  tick: 60,
  seed: 1,
  resources: [EdgeTally],
  systems: [Give, Drive],
  start: world => { start(world); if (!alone) seat(world); },
  commands: { rollback: (world, args) => seat(world, Number(args[0] ?? 8)) },
  facts: (world) => {
    const { orders, wrapped, back, gone, held, sum } = must(world.resource(EdgeTally));
    return { orders, wrapped, back, gone, held, sum };
  },
});

export default edgeGame(false);
