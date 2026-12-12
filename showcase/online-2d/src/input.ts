// The farmers' controls and how they reach the simulation. The top-down
// rig's actions (og.rig.defineInput: WASD, the left stick, the d-pad; the
// touch stick drives the same `rig.move`, src/hud.tsx) and the game's own
// `work` and `use` buttons. Each tick this peer's walk goes out through
// og.net.submit, so every farmer reads its seat's og.PlayerInput, the same
// on every peer of a room; a press of work or use is a one-tick order,
// og.net.command, read back on every peer by og.net.commands on one tick.
// A second pad on the same machine is a second local seat (og.input
// assignPlayerDevice): outside a room its farmer is moved by that pad.
import { og, TableRow, defineComponent, defineEvent, defineSystem, i32, u32, type Entity, type World } from "@origingame/engine";
import { BUTTON, must } from "./state.ts";

/** A one-tick order of a seat: `player` is the engine's (the seat that gave it). */
export const FarmCommand = defineComponent("FarmCommand", { player: u32(), verb: u32(), item: TableRow(), count: i32(), ref: u32() });

/** What a FarmCommand asks for. */
export const VERB = { work: 1, use: 2, buy: 3, sell: 4, deliver: 5, gift: 6, pack: 7 } as const;

/** An order the HUD gives for this peer's seat (src/hud.tsx), sent on as a FarmCommand; `item` is a row of the goods table. */
export const Order = defineEvent("FarmOrder", { verb: u32(), item: TableRow(), count: i32(), ref: u32() });

/** The view the farm is played from. */
const VIEW = "top-down-2d";

export function startInput(world: World): void {
  must(og.rig.defineInput(world, VIEW));
  const def = (desc: Parameters<typeof og.input.defineAction>[1]) => must(og.input.defineAction(world, { actionMap: "gameplay", ...desc }));
  def({ name: "work", label: "Work", bufferTicks: 8, bindings: [{ control: "Space" }, { control: "KeyJ" }, { control: "pad.a" }] });
  def({ name: "use", label: "Use", bufferTicks: 8, bindings: [{ control: "KeyE" }, { control: "pad.x" }] });
  def({ name: "run", label: "Run", bindings: [{ control: "ShiftLeft" }, { control: "pad.rightTrigger" }] });
  // The keyboard and the first pad play seat 0; the second pad a couch partner's seat 1.
  must(og.input.assignPlayerDevice(world, 0, { kind: "keyboardAndPad", pad: 0 }));
  must(og.input.assignPlayerDevice(world, 1, { kind: "pad", pad: 1 }));
}

/** This peer's walk and presses: og.net.submit for the walk, og.net.command for each press and each order. */
export const SubmitInput = defineSystem(
  "SubmitInput",
  { reads: [og.Input, Order], access: { resources: [og.Lockstep] } },
  (_q, _t, world) => {
    const lock = must(world.resource(og.Lockstep));
    const seat = lock.localPlayer;
    const me = world.find(`farmer-${seat}`);
    const move = me === null ? { x: 0, y: 0 } : og.rig.move(world, me, VIEW);
    // In a room every device here is this seat's; on one screen seat 0's devices alone (the couch pad is seat 1's).
    const pressed = (action: string) => (lock.running ? og.input.consume(world, action) : og.input.consumeFor(world, 0, action));
    must(og.net.submit(world, { x: move.x, y: move.y, buttons: og.input.isActionDown(world, "run") ? BUTTON.run : 0 }));
    if (pressed("work")) must(og.net.command(world, FarmCommand, { verb: VERB.work }));
    if (pressed("use")) must(og.net.command(world, FarmCommand, { verb: VERB.use }));
    for (const o of world.events(Order)) must(og.net.command(world, FarmCommand, { verb: o.verb, item: o.item, count: o.count, ref: o.ref }));
  },
);

/** One seat's walk this tick: its og.PlayerInput, or outside a room a couch seat's own pad. */
export function seatWalk(world: World, seat: number, farmer: Entity): { x: number; y: number; run: boolean } {
  const lock = must(world.resource(og.Lockstep));
  if (!lock.running && seat !== lock.localPlayer) {
    const v = og.input.actionFor(world, seat, "rig.move")?.vector ?? { x: 0, y: 0 };
    return { x: v.x, y: v.y, run: og.input.actionFor(world, seat, "run")?.down ?? false };
  }
  const input = must(world.get(farmer, og.PlayerInput));
  return { x: input.x, y: input.y, run: (input.buttons & BUTTON.run) !== 0 };
}

type Verb = (typeof VERB)[keyof typeof VERB];

/** The orders of one verb every seat gave for this tick, the same list on every peer; outside a room, a couch seat's presses too. Call it once a tick per verb. */
export function seatOrders(world: World, verb: Verb): ReadonlyArray<{ player: number; item: TableRow | null; count: number; ref: number }> {
  const all: Array<{ player: number; item: TableRow | null; count: number; ref: number }> = must(og.net.commands(world, FarmCommand)).filter((c) => c.verb === verb).map((c) => ({ player: c.player, item: c.item, count: c.count, ref: c.ref }));
  const lock = must(world.resource(og.Lockstep));
  const press = verb === VERB.work ? "work" : verb === VERB.use ? "use" : null;
  if (!lock.running && press !== null && couchPad(world) && og.input.consumeFor(world, 1, press)) all.push({ player: 1, item: null, count: 0, ref: 0 });
  return all;
}

/** Whether a couch partner's pad is connected (outside a room). */
export function couchPad(world: World): boolean {
  return og.input.padDevice(world, 1) !== null;
}
