// The farmers: one per seat, walking the farm from their seat's input
// (src/input.ts). The walk is a flipbook cut from a GIF whose `step` frames
// fire og.FlipbookEvent; each step is counted here and heard in
// src/audio.ts. Each peer's camera (og.Camera, the peer's own) eases toward
// its own farmer in a room, and toward the two between them on one screen;
// the farm is heard from `ears`, one entity amid the farmers, the same on every peer.
import { og, math, defineComponent, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import { MAP } from "./art.ts";
import { TILE, cellOf, tileAt } from "./farm.ts";
import { seatWalk } from "./input.ts";
import { LAYER, TEX, must, type Command } from "./state.ts";

/** A farmer: its seat, the way it faces (a unit step on the grid), its steps, and whether its player is away. */
export const Farmer = defineComponent("Farmer", { seat: u32(), faceX: f32(), faceY: f32(-1), steps: u32(), away: u32() });

/** Where seat s's farmer starts, on the path by the well; and how fast farmers walk and run (tiles a second). */
export const START = { x: 23, y: 22.5 };
const WALK = 2.4;
const RUN = 3.6;

/** Seat `seat`'s farmer, or null before it joined. */
export function farmerOf(world: World, seat: number): Entity | null {
  return world.find(`farmer-${seat}`);
}

/** The tools' tuning: the hoe's swing, the can's pours. */
const HOE_LOCK = 14;
const CAN_POURS = 6;

/** Seat `seat`'s hoe or can (og.Ability, src/crops.ts uses them). */
export const toolOf = (world: World, seat: number, tool: "hoe" | "can"): Entity | null => world.find(`${tool}-${seat}`);

/** Spawn seat `seat`'s farmer at (x, y), its og.PlayerInput carrying the seat's input, with its hoe and its can. */
export function spawnFarmer(world: World, seat: number, x: number, y: number): Entity {
  const sheet = must(og.load.flipbook(world, seat === 1 ? "base/farmer/farmer_p2" : "base/farmer/farmer"));
  const e = must(world.spawn({ name: `farmer-${seat}`, position: { x, y, z: 0 } }));
  must(world.insert(e, og.Sprite, { width: sheet.frameWidth * TEX, height: sheet.frameHeight * TEX, sortY: true, shadow: 0.4, layer: LAYER.ground }));
  must(world.insert(e, og.Flipbook, { sheet: sheet.sheet, clip: og.anim.clip(sheet, "walk"), playing: false }));
  must(world.insert(e, og.PlayerInput, { player: seat }));
  must(world.insert(e, Farmer, { seat }));
  const hoe = must(world.spawn({ name: `hoe-${seat}`, bare: true }));
  must(world.insert(hoe, og.Ability, { owner: e, maxCharges: 1, charges: 1, rechargeTicks: 1, lockTicks: HOE_LOCK }));
  const can = must(world.spawn({ name: `can-${seat}`, bare: true }));
  must(world.insert(can, og.Ability, { owner: e, maxCharges: CAN_POURS, charges: CAN_POURS }));
  return e;
}

/** How much of the farm the camera shows, in tiles. */
const VIEW_H = 540 / 48;
const VIEW_W = (VIEW_H * 16) / 9;

/** How fast the camera catches up with its farmer (per second). */
const CATCH = 7;

/** Where `look` holds the camera, and whether it does. */
export const Look = defineResource("FarmLook", { on: u32(), x: f32(), y: f32() });

export function startFarmers(world: World): void {
  must(og.load.flipbook(world, "base/farmer/farmer_p2"));
  spawnFarmer(world, 0, START.x, START.y);
  must(world.insert(must(world.spawn({ name: "ears", position: { x: START.x, y: START.y, z: 0 } })), og.AudioListener, {}));
  // The top-down view: an orthographic camera over the farm, at the first farmer.
  Object.assign(must(world.resource(og.Camera)), { orthographic: true, height: VIEW_H, viewportFit: "keep4By3", position: { x: START.x, y: START.y, z: 20 } });
}

/** Each farmer walks where its seat's input points, faces that way and counts its steps. */
export const Walk = defineSystem(
  "Walk",
  { reads: [og.FlipbookEvent, og.PlayerInput, og.Input], writes: [Farmer, og.Flipbook, og.Transform, og.Sprite], access: { resources: [og.Lockstep] } },
  (q, time, world) => {
    const walking = [false, false];
    // On one screen the view holds both: a farmer goes no further than the view from its partner.
    const oneScreen = !must(world.resource(og.Lockstep)).running;
    for (const a of q.archetypes()) {
      for (let i = 0; i < a.count; i++) {
        const e = a.entity(i);
        const f = must(world.get(e, Farmer));
        const t = must(world.get(e, og.Transform));
        const walk = f.away ? { x: 0, y: 0, run: false } : seatWalk(world, f.seat, e);
        const len = Math.sqrt(walk.x * walk.x + walk.y * walk.y);
        const moving = len > 0.2;
        if (moving) walking[f.seat] = true;
        must(world.set(e, og.Flipbook, { playing: moving, speed: walk.run ? 1.5 : 1 }));
        if (!moving) continue;
        const speed = (walk.run ? RUN : WALK) * Math.min(1, len);
        const other = oneScreen ? farmerOf(world, 1 - f.seat) : null;
        const o = other === null ? null : must(world.get(other, og.Transform)).position;
        const reach = (v: number, at: number | undefined, half: number) => (at === undefined ? v : Math.min(at + half, Math.max(at - half, v)));
        const x = reach(Math.min(MAP.w - 0.5, Math.max(0.5, t.position.x + (walk.x / len) * speed * time.dt)), o?.x, VIEW_W - 2);
        const y = reach(Math.min(MAP.h - 0.2, Math.max(0.2, t.position.y + (walk.y / len) * speed * time.dt)), o?.y, VIEW_H - 2);
        must(world.set(e, og.Transform, { position: { x, y, z: 0 } }));
        // Facing snaps to the grid's four ways: what the farmer works on is the cell ahead.
        const side = Math.abs(walk.x) > Math.abs(walk.y);
        must(world.set(e, Farmer, { faceX: side ? Math.sign(walk.x) : 0, faceY: side ? 0 : Math.sign(walk.y) }));
        if (Math.abs(walk.x) > 0.2) must(world.set(e, og.Sprite, { flipX: walk.x < 0 }));
      }
    }
    if (must(world.resource(og.Lockstep)).running) og.assert.sometimes(walking[0]! && walking[1]!, "both seats supply inputs");
    for (const ev of world.events(og.FlipbookEvent)) {
      if (ev.name !== "step" || !world.has(ev.entity, Farmer)) continue;
      const f = must(world.get(ev.entity, Farmer));
      must(world.set(ev.entity, Farmer, { steps: f.steps + 1 }));
      og.assert.reachable("a farmer steps", { seat: f.seat });
    }
  },
);

/** This peer's seat: og.Lockstep.localPlayer in a room, seat 0 alone or on one screen. */
export const localSeat = (world: World): number => {
  const lock = must(world.resource(og.Lockstep));
  return lock.running ? lock.localPlayer : 0;
};

/**
 * This peer's camera, after the tick's moves: it eases toward this peer's
 * farmer in a room, toward the farmers between them on one screen, and holds
 * where `look` put it. It writes og.Camera alone (each peer's own) and keeps
 * nothing in the world.
 */
export const View = defineSystem(
  "View",
  { phase: "late", reads: [Farmer, og.Transform], writes: [og.Camera], access: { resources: [og.Lockstep, Look] } },
  (q, time, world) => {
    const cam = must(world.resource(og.Camera));
    const look = must(world.resource(Look));
    const room = must(world.resource(og.Lockstep)).running;
    const sum = { x: 0, y: 0, n: 0 };
    for (const a of q.archetypes()) {
      for (let i = 0; i < a.count; i++) {
        const e = a.entity(i);
        if (room && must(world.get(e, Farmer)).seat !== localSeat(world)) continue;
        const p = must(world.get(e, og.Transform)).position;
        sum.x += p.x;
        sum.y += p.y;
        sum.n += 1;
      }
    }
    if (!look.on && sum.n === 0) return;
    const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
    const to = look.on ? { x: look.x, y: look.y } : { x: clamp(sum.x / sum.n, VIEW_W / 2, MAP.w - VIEW_W / 2), y: clamp(sum.y / sum.n, VIEW_H / 2, MAP.h - VIEW_H / 2) };
    const k = look.on ? 1 : 1 - math.exp(-CATCH * time.dt);
    cam.position = { x: cam.position.x + (to.x - cam.position.x) * k, y: cam.position.y + (to.y - cam.position.y) * k, z: cam.position.z };
  },
);

/**
 * The farm is heard from `ears` (og.AudioListener), kept amid the farmers: on
 * the farmer alone, between the two on one screen and in a room. Listening is
 * shared simulation, so every peer hears from the same place.
 */
export const Hear = defineSystem(
  "Hear",
  { reads: [Farmer, og.Transform], access: { write: [og.Transform] } },
  (q, _t, world) => {
    const ears = world.find("ears");
    if (ears === null) return;
    const sum = { x: 0, y: 0, n: 0 };
    for (const a of q.archetypes()) {
      for (let i = 0; i < a.count; i++) {
        const p = must(world.get(a.entity(i), og.Transform)).position;
        sum.x += p.x;
        sum.y += p.y;
        sum.n += 1;
      }
    }
    if (sum.n > 0) must(world.set(ears, og.Transform, { position: { x: sum.x / sum.n, y: sum.y / sum.n, z: 0 } }));
  },
);

/** The point a farmer works on: the middle of the cell ahead of its feet. */
export function aheadOf(world: World, farmer: Entity): { x: number; y: number } {
  const p = must(world.get(farmer, og.Transform)).position;
  const f = must(world.get(farmer, Farmer));
  return { x: p.x + f.faceX * 0.8, y: p.y + 0.3 + f.faceY * 0.8 };
}

export function farmerFacts(world: World) {
  const out: Record<string, number> = {};
  for (const seat of [0, 1]) {
    const e = farmerOf(world, seat);
    if (e === null) continue;
    const f = must(world.get(e, Farmer));
    const p = must(world.get(e, og.Transform)).position;
    out[`steps${seat}`] = f.steps;
    out[`x${seat}`] = Math.round(p.x * 100) / 100;
    out[`y${seat}`] = Math.round(p.y * 100) / 100;
    out[`away${seat}`] = f.away;
  }
  const me = farmerOf(world, 0);
  if (me !== null) {
    const c = cellOf(world, must(world.get(me, og.Transform)).position);
    out.onPath = (TILE.path as readonly number[]).includes(tileAt(world, c.x, c.y)) ? 1 : 0;
  }
  out.walked = farmerOf(world, 0) === null ? 0 : Math.round((START.y - must(world.get(farmerOf(world, 0)!, og.Transform)).position.y) * 100) / 100;
  return out;
}

export const farmerCommands: Record<string, Command> = {
  look: {
    usage: "[x y]",
    doc: "The camera leaves the farmers and looks at (x, y): by default the west meadow, a tree and a pine.",
    run: (world, args) => void Object.assign(must(world.resource(Look)), { on: 1, x: Number(args[0] ?? 10), y: Number(args[1] ?? 11.5) }),
  },
};
