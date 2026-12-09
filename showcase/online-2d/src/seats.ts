// Who farms. The world asks for lockstep with two seats (og.Lockstep): in a
// room of two peers every peer runs the whole farm, and what crosses the room
// is each seat's input and orders (src/input.ts) and the world's hash. Seat
// 1's farmer joins beside seat 0's on the tick lockstep starts, on every peer
// at once; outside a room a second pad brings it in as a couch partner. A
// seat whose player leaves or stalls is dropped (og.SeatDropped): its farmer
// dozes on the spot until a player takes the seat again (og.SeatRejoined).
// The room is joined, left and rejoined through og.platform's rooms; in
// rollback (`rollback`) ticks run ahead on predicted inputs.
import { og, defineResource, defineSystem, u32, type World } from "@origingame/engine";
import { Farmer, farmerOf, spawnFarmer } from "./farmers.ts";
import { FarmCommand, couchPad } from "./input.ts";
import { SEATS, must, type Command } from "./state.ts";

/** The room's story on this farm: joins, drops and rejoins (world state, the same on every peer). */
export const Seats = defineResource("FarmSeats", { joined: u32(), drops: u32(), rejoins: u32(), droppedAt: u32(), rejoinedAt: u32() });

export function startSeats(world: World): void {
  const lock = must(world.resource(og.Lockstep));
  lock.enabled = true;
  lock.players = SEATS;
  lock.inputDelayTicks = 2;
  lock.hashEveryTicks = 10;
  lock.stallTimeoutMs = 3000;
  must(og.net.shape(world, { command: FarmCommand, maxCommands: 8 }));
}

/** Seat 1's farmer joins when lockstep starts, or when a couch partner's pad connects; dropped seats doze and wake. */
export const JoinSeats = defineSystem(
  "JoinSeats",
  { reads: [og.SeatDropped, og.SeatRejoined, og.Gamepad], writes: [Seats], access: { resources: [og.Lockstep], write: [Farmer, og.Sprite, og.Transform, og.Flipbook, og.PlayerInput, og.Ability] } },
  (_q, _t, world) => {
    const seats = must(world.resource(Seats));
    const lock = must(world.resource(og.Lockstep));
    const partner = farmerOf(world, 1);
    if (partner === null && (lock.running || couchPad(world))) {
      const first = farmerOf(world, 0);
      const at = first === null ? { x: 23, y: 22.5 } : must(world.get(first, og.Transform)).position;
      spawnFarmer(world, 1, at.x + 1.2, at.y);
      seats.joined += 1;
      og.assert.reachable("a second farmer joins");
    }
    for (const ev of world.events(og.SeatDropped)) {
      seats.drops += 1;
      seats.droppedAt = ev.tick;
      const f = farmerOf(world, ev.seat);
      if (f !== null) {
        must(world.set(f, Farmer, { away: 1 }));
        must(world.set(f, og.Sprite, { opacity: 0.55 }));
      }
      og.assert.reachable("a dropped seat's farmer dozes", { seat: ev.seat, left: ev.left });
    }
    for (const ev of world.events(og.SeatRejoined)) {
      seats.rejoins += 1;
      seats.rejoinedAt = ev.tick;
      const f = farmerOf(world, ev.seat);
      if (f !== null) {
        must(world.set(f, Farmer, { away: 0 }));
        must(world.set(f, og.Sprite, { opacity: 1 }));
      }
      og.assert.reachable("a seat is taken again", { seat: ev.seat });
    }
  },
);

/** The room's facts: lockstep's state on this peer and the seats' story. */
export function seatFacts(world: World) {
  const s = must(world.resource(Seats));
  const st = og.net.status(world);
  const finalTick = st.finalTick ?? 0;
  return {
    seated: (farmerOf(world, 0) !== null ? 1 : 0) + (farmerOf(world, 1) !== null ? 1 : 0),
    joined: s.joined,
    drops: s.drops,
    rejoins: s.rejoins,
    running: st.running ? 1 : 0,
    rollback: st.rollback ? 1 : 0,
    rollbacks: st.rollbacks,
    // In lockstep every tick run is final: its shared hash is kept.
    finalKnown: st.running && og.net.finalHash(world, finalTick) !== null ? 1 : 0,
  };
}

export const seatCommands: Record<string, Command> = {
  rollback: {
    usage: "[ticks]",
    doc: "Play the room in rollback: ticks run ahead on predicted inputs, at most `ticks` (8), and rewind when an input differs. Before the room starts.",
    run: (world, args) => Object.assign(must(world.resource(og.Lockstep)), { mode: "rollback", maxPredictionTicks: Number(args[0] ?? 8) }),
  },
  leave: { usage: "", doc: "Leave the room: the other farmers see this seat dropped.", run: (world) => must(og.platform.roomLeave(world)) },
  rejoin: { usage: "<room>", doc: "Join room <room> again, taking the seat back from the room's world.", run: (world, args) => must(og.platform.roomJoin(world, args[0] ?? "farm")) },
};
