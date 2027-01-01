// A game written for a keyboard and played on a phone, held to by
// tests/*.og.ts: what its HUD puts under the thumb unasked, and how screens
// laid out for a monitor stand on a small one.
import { defineResource, defineSystem, f32, og, u32, type InputBinding } from "@origingame/engine";
import { lit, mountUi, mode, screens } from "./ui.tsx";

const Count = defineResource("Count", { strike: u32(0), guard: u32(0), turned: f32(0), moved: f32(0) });

const Fight = defineSystem("Fight", { reads: [], access: { resourcesWrite: [Count] } }, (_q, _t, world) => {
  const count = world.resource(Count);
  if (!count.ok) return;
  if (og.input.isActionJustPressed(world, "strike")) count.value.strike += 1;
  if (og.input.isActionJustPressed(world, "guard")) count.value.guard += 1;
  count.value.turned += Math.abs(og.input.action(world, "view")?.value ?? 0);
  count.value.moved += Math.abs(og.input.action(world, "rig.move")?.value ?? 0);
});

export default og.game({
  states: screens.states,
  resources: [Count],
  systems: [screens.router, Fight],
  commands: {
    ...screens.commands,
    hud: (world, [name = ""]) => { mode(world).set(name); },
  },
  start(world) {
    const define = (name: string, controls: string[], more: object = {}) =>
      og.input.defineAction(world, { name, bindings: controls.map((control): Partial<InputBinding> => ({ control })), ...more } as never);
    define("strike", ["mouse.left", "KeyJ", "pad.x"], { label: "act.strike" });
    define("guard", ["KeyK"], { label: "Guard" });
    define("rig.move", [], { kind: "axis2", bindings: [{ up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }] });
    define("view", ["mouse.xy"], { kind: "axis2" });
    // What no thumb should be shown.
    define("give-gold", ["F3"]);
    define("console", ["KeyC"], { locked: true });
    define("photo", ["pad.back"]);
    define("tap", ["Space", "touch"]);
    define("buy", ["KeyB"], { actionMap: "shop" });
    define("horn", ["KeyH"]);
    define("ask", ["Digit1"]);
    define("lamp", ["KeyL"]);
    // A car's: an axis on one key, one with a key each way, and the camera's.
    const car = (name: string, kind: string, ...bindings: Partial<InputBinding>[]) => define(name, [], { kind, bindings, actionMap: "car", label: name });
    car("gas", "axis", { control: "KeyW" }, { control: "pad.rightTrigger" });
    car("steer", "axis", { negative: "KeyA", positive: "KeyD" }, { control: "pad.leftX" });
    car("gaze", "axis2", { control: "mouse.xy" }, { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" }, { control: "pad.rightXY" });
    car("zoom", "axis", { control: "wheel.y" });
    const loaded = og.i18n.load(world, "base/strings/game.en");
    if (!loaded.ok) throw new Error(loaded.reason);
    og.ui.configure(world, { unitScale: 0 });
    screens.start(world);
  },
  ui: mountUi,
  facts(world) {
    const count = world.resource(Count);
    return { strike: count.ok ? count.value.strike : 0, guard: count.ok ? count.value.guard : 0, turned: count.ok ? count.value.turned : 0, moved: count.ok ? count.value.moved : 0, lit: og.ui.scope(world, "ui-touch", { session: true }).get(lit(world)), gas: og.input.action(world, "gas")?.value ?? 0, steer: og.input.action(world, "steer")?.value ?? 0, gaze: og.input.action(world, "gaze")?.value ?? 0, screen: screens.top(world) };
  },
});
