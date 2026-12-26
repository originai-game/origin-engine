// Presses as a game takes them: a jump kept for its bufferTicks until the
// game is ready for it, with the time in its tick the key went down; and a
// lever the walker's og.Interactor throws with the use key.
import { defineResource, defineSystem, f32, og, u32, type Entity, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export const LeverLog = defineResource("LeverLog", { presses: u32(0), pressedAt: f32(0), ready: u32(0), taken: u32(0), used: u32(0) });

export function startLever(world: World, walker: Entity): void {
  must(og.input.defineAction(world, { name: "jump", bufferTicks: 8, bindings: [{ control: "Space" }] }));
  must(og.input.defineAction(world, { name: "use", bindings: [{ control: "KeyE" }] }));
  must(world.insert(walker, og.Interactor, { action: "use", range: 2, aimMode: "entity", rule: "nearest" }));
  for (const [name, x] of [["lever", 1], ["far-lever", -1.5]] as const) {
    const lever = must(world.spawn({ name, position: { x, y: 0, z: 9 } }));
    must(world.insert(lever, og.Interactable, {}));
    must(world.insert(lever, og.Toggle, {}));
  }
}

export const Presses = defineSystem("Presses", { reads: [], writes: [LeverLog] }, (_q, _time, world) => {
  const log = must(world.resource(LeverLog));
  const jump = og.input.action(world, "jump");
  if (jump?.justPressed) {
    log.presses += 1;
    log.pressedAt = jump.pressedAt;
  }
  if (log.ready === 0) return;
  log.ready = 0;
  if (og.input.consume(world, "jump")) log.taken += 1;
  og.assert.always(!og.input.consume(world, "jump"), "a press is taken once");
});

export const Use = defineSystem("Use", { reads: [og.Interacted], writes: [LeverLog] }, (_q, _time, world) => {
  for (const e of world.events(og.Interacted)) {
    must(world.resource(LeverLog)).used += 1;
    og.assert.always(e.interactor === world.find("walker"), "the walker is who used it");
  }
});

export function leverFacts(world: World) {
  const log = must(world.resource(LeverLog));
  const on = (name: string) => (must(world.get(world.find(name)!, og.Toggle)).on ? 1 : 0);
  return { jumpPresses: log.presses, jumpAt: log.pressedAt, jumpsTaken: log.taken, used: log.used, leverOn: on("lever"), farLeverOn: on("far-lever") };
}
