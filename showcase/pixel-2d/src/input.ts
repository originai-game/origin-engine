// The runner's controls and how they reach the simulation. Keys, a pad and
// the touch stick (VirtualJoystick, src/hud.tsx) drive one set of actions;
// each tick this peer's actions are packed into og.net.submit, and every
// runner reads its seat's og.PlayerInput, so a second runner in a lockstep
// room plays from the same bits. A jump, a dash or a slash pressed a little
// early is kept by the action's bufferTicks and taken (og.input.consume) on
// the first tick the runner can act: a jump within the controller's coyote
// time after running off an edge still counts. JumpLog keeps when in its
// tick the last jump went down (ActionState.pressedAt) and how many ticks it
// waited before it was taken: this peer's own presses, so it keeps them only
// while the world is not shared in lockstep, where every peer must hash the
// same world.
import { og, defineResource, defineSystem, f32, u32, type World } from "@origingame/engine";
import { Runner } from "./runner.ts";
import { BUTTON, must } from "./state.ts";

export function startInput(world: World): void {
  const def = (desc: Parameters<typeof og.input.defineAction>[1]) => must(og.input.defineAction(world, { actionMap: "gameplay", ...desc }));
  def({
    name: "move", label: "Run", kind: "axis2", deadzone: 0.2,
    bindings: [
      { left: "KeyA", right: "KeyD", up: "KeyW", down: "KeyS" },
      { left: "ArrowLeft", right: "ArrowRight", up: "ArrowUp", down: "ArrowDown" },
      { control: "pad.leftXY" },
    ],
  });
  def({ name: "jump", label: "Jump", bufferTicks: 8, bindings: [{ control: "Space" }, { control: "KeyW" }, { control: "ArrowUp" }, { control: "pad.a" }] });
  def({ name: "dash", label: "Dash", bufferTicks: 6, bindings: [{ control: "ShiftLeft" }, { control: "KeyK" }, { control: "pad.b" }] });
  def({ name: "attack", label: "Slash", bufferTicks: 8, bindings: [{ control: "KeyJ" }, { control: "KeyX" }, { control: "pad.x" }] });
  def({ name: "down", label: "Drop", bindings: [{ control: "KeyS" }, { control: "ArrowDown" }, { control: "pad.down" }, { control: "pad.leftY-" }] });
  def({ name: "use", label: "Use", bufferTicks: 6, bindings: [{ control: "KeyE" }, { control: "pad.y" }] });
}

/** The jump presses this peer made and took: the last one's time in its tick (s), its tick, and the ticks it waited to be taken. */
export const JumpLog = defineResource("CavernJumpLog", { presses: u32(), taken: u32(), at: f32(), pressTick: u32(), wait: u32() });

/** This peer's controls, packed for its seat: a press is taken only when its runner can act on it. */
export const SubmitInput = defineSystem(
  "SubmitInput",
  { reads: [Runner, og.PlatformerController], writes: [JumpLog], access: { read: [og.Ability, og.Stat, og.Parent], resources: [og.Lockstep] }, state: "session", value: "playing" },
  (q, time, world) => {
    const lock = must(world.resource(og.Lockstep));
    const seat = lock.localPlayer;
    let pc = null;
    let runner = null;
    for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) {
      const e = a.entity(i);
      const r = must(world.get(e, Runner));
      if (r.seat === seat) {
        runner = r;
        pc = must(world.get(e, og.PlatformerController));
      }
    }
    const move = og.input.actionVector(world, "move");
    const log = lock.running ? null : must(world.resource(JumpLog));
    const press = og.input.action(world, "jump");
    if (press?.justPressed) {
      if (log) {
        log.presses += 1;
        log.at = press.pressedAt;
        log.pressTick = time.tick;
      }
      og.assert.always(Math.abs(press.pressedAt) <= time.dt, "a press's time lies within a tick of its tick", { at: press.pressedAt });
    }
    let buttons = 0;
    const canJump = pc !== null && (pc.grounded || pc.coyote > 0 || pc.airJumpsLeft > 0 || pc.onWall !== 0);
    if (canJump && og.input.consume(world, "jump")) {
      buttons |= BUTTON.jump;
      if (log) {
        log.taken += 1;
        log.wait = time.tick - log.pressTick;
      }
      og.assert.always(!og.input.consume(world, "jump"), "a jump press is taken once");
      if (pc && !pc.grounded && pc.coyote > 0) og.assert.reachable("a jump is taken in coyote time");
      if (pc && pc.grounded && !og.input.action(world, "jump")?.justPressed) og.assert.reachable("a buffered jump is taken on landing");
    }
    if (og.input.isActionDown(world, "jump")) buttons |= BUTTON.jumpHeld;
    if (og.input.isActionDown(world, "down") || move.y < -0.6) buttons |= BUTTON.down;
    if (runner && og.abilities.ready(world, runner.dash) && og.input.consume(world, "dash")) buttons |= BUTTON.dash;
    if (runner && og.abilities.ready(world, runner.slash) && og.input.consume(world, "attack")) buttons |= BUTTON.slash;
    if (og.input.consume(world, "use")) buttons |= BUTTON.use;
    must(og.net.submit(world, { x: move.x, y: move.y, buttons }));
  },
);

export function inputFacts(world: World) {
  const log = world.resource(JumpLog);
  if (!log.ok) return { jumpPresses: 0, jumpsTaken: 0, jumpAt: 0, jumpWait: 0 };
  return { jumpPresses: log.value.presses, jumpsTaken: log.value.taken, jumpAt: log.value.at, jumpWait: log.value.wait };
}
