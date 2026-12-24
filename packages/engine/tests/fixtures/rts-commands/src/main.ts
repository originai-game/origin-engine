// A game's own input shape over a room (og.net.shape, rooms.test.ts): each
// seat's input is a Cursor (in place of og.PlayerInput) and its orders are
// commands, one Order record each, that act on one tick only. Each peer's
// bot gives two orders every 20 ticks from tick 100 to 399 (30 per seat),
// by the tick alone, so a lockstep and a rollback session play the same
// inputs; Apply counts each order once, by the seat that gave it, and Drop
// lets a ball fall where it points: Hear folds every og.SurfaceContact the balls make
// into the world, so its hash tells peers that heard others or in another order,
// and an og.ContactResponse answers each with a click.
import { og, defineComponent, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** The seat's input: a cursor the engine writes every tick, as og.PlayerInput. */
const Cursor = defineComponent("Cursor", { player: u32(), tick: u32(), x: f32(), y: f32() });
/** One order: move `unit` to (x, y). `player` is the seat that gave it. */
const Order = defineComponent("Order", { player: u32(), unit: u32(), x: f32(), y: f32() });
/** A unit, owned by a seat, walking to its target. */
const Unit = defineComponent("Unit", { owner: u32(), index: u32(), x: f32(), y: f32(), tx: f32(), ty: f32() });
const Tally = defineResource("Tally", { orders0: u32(), orders1: u32(), lastTick: u32(), cursor: f32(), contacts: u32(), told: u32(), heard: f32() });

const Give = defineSystem("Give", { reads: [og.Lockstep] }, (_q, time, world) => {
  const lock = must(world.resource(og.Lockstep));
  if (!lock.running) return;
  const seat = lock.localPlayer;
  const t = time.tick;
  // Still for the first 60 ticks, so any session that starts before then plays the same inputs.
  if (t < 60) return;
  must(og.net.submitInput(world, Cursor, { x: (t % 13) + seat, y: seat * 2 }));
  if (t >= 100 && t < 400 && t % 20 === 0) {
    for (const k of [0, 1]) must(og.net.command(world, Order, { unit: (t / 20 + k) % 3, x: seat * 10 + (t % 7), y: k + (t % 11) }));
  }
});

const Steer = defineSystem("Steer", { reads: [Cursor], writes: [Tally] }, (q, _time, world) => {
  const tally = must(world.resource(Tally));
  for (const a of q.archetypes()) {
    const c = a.column(Cursor);
    for (let i = 0; i < a.count; i++) tally.cursor += c.x[i]! * (c.player[i]! + 1);
  }
});

const Apply = defineSystem("Apply", { writes: [Unit, Tally] }, (q, time, world) => {
  const tally = must(world.resource(Tally));
  for (const o of must(og.net.commands(world, Order))) {
    if (o.player === 0) tally.orders0++;
    else tally.orders1++;
    tally.lastTick = time.tick;
    for (const a of q.archetypes()) {
      const u = a.column(Unit);
      for (let i = 0; i < a.count; i++) if (u.owner[i] === o.player && u.index[i] === o.unit) {
        u.tx[i] = o.x;
        u.ty[i] = o.y;
      }
    }
  }
  for (const a of q.archetypes()) {
    const u = a.column(Unit);
    for (let i = 0; i < a.count; i++) {
      u.x[i] += (u.tx[i]! - u.x[i]!) * 0.125;
      u.y[i] += (u.ty[i]! - u.y[i]!) * 0.125;
    }
  }
});

const Drop = defineSystem("Drop", { writes: [og.Transform, og.RigidBody, og.Collider] }, (_q, _time, world) => {
  for (const o of must(og.net.commands(world, Order))) {
    const ball = must(world.spawn({ position: { x: o.x, y: 3, z: o.y } }));
    must(world.insert(ball, og.RigidBody, {}));
    must(world.insert(ball, og.Collider, { shape: "sphere", radius: 0.4, restitution: 0.4, surfaceTag: 1 + o.player }));
  }
});

const Hear = defineSystem("Hear", { reads: [og.SurfaceContact], writes: [Tally] }, (_q, _time, world) => {
  const tally = must(world.resource(Tally));
  for (const c of world.events(og.SurfaceContact)) {
    tally.contacts += 1 + c.merged;
    tally.told++;
    tally.heard = tally.heard * 0.5 + c.impulse + c.point.x + c.surfaceTag;
  }
});

function start(world: World): void {
  const ground = must(world.spawn({ name: "ground", position: { x: 0, y: -0.5, z: 0 } }));
  must(world.insert(ground, og.Collider, { shape: "box", size: { x: 80, y: 1, z: 80 } }));
  const click = must(og.audio.createSound(world, { samples: new Float32Array(480).fill(0.25), rate: 48000, channels: 1 }));
  const answer = must(world.spawn({ name: "answer" }));
  must(world.insert(answer, og.AudioEvent, { sounds: [click], pitchJitter: 2 }));
  must(world.insert(answer, og.ContactResponse, { by: "approach", strongest: 6, volume: { x: 0.2, y: 1 } }));
  must(og.net.shape(world, { input: Cursor, command: Order, maxCommands: 4 }));
  const lock = must(world.resource(og.Lockstep));
  lock.enabled = true;
  lock.players = 2;
  lock.hashEveryTicks = 10;
  // The room waits for a slow peer however long it is silent: a host
  // starved for 5 s (a loaded gate) must not drop a seat and change the game.
  lock.stallTimeoutMs = 0;
  for (const player of [0, 1]) {
    must(world.insert(must(world.spawn({ name: `cursor-${player}` })), Cursor, { player }));
    for (const index of [0, 1, 2]) must(world.insert(must(world.spawn({ name: `unit-${player}-${index}` })), Unit, { owner: player, index }));
  }
}

export default og.game({
  tick: 60,
  seed: 1,
  resources: [Tally],
  systems: [Give, Steer, Apply, Drop, Hear],
  start,
  commands: {
    rollback: (world, args) => {
      const lock = must(world.resource(og.Lockstep));
      lock.mode = "rollback";
      lock.maxPredictionTicks = Number(args[0] ?? 8);
    },
  },
  facts: (world) => {
    const t = must(world.resource(Tally));
    const answer = world.find("answer")!;
    const { answered } = must(world.get(answer, og.ContactResponse));
    const { played } = must(world.get(answer, og.AudioEvent));
    return { orders0: t.orders0, orders1: t.orders1, lastTick: t.lastTick, cursor: t.cursor, contacts: t.contacts, told: t.told, answered, played };
  },
});
