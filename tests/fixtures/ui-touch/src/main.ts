// A game written for a keyboard and played on a phone, held to by
// tests/*.og.ts: what its HUD puts under the thumb unasked, and how screens
// laid out for a monitor stand on a small one.
import { defineResource, defineSystem, og, u32, type InputBinding } from "@origingame/engine";
import { mountUi, mode, screens } from "./ui.tsx";

const Count = defineResource("Count", { strike: u32(0), guard: u32(0) });

const Fight = defineSystem("Fight", { reads: [], access: { resourcesWrite: [Count] } }, (_q, _t, world) => {
  const count = world.resource(Count);
  if (!count.ok) return;
  if (og.input.isActionJustPressed(world, "strike")) count.value.strike += 1;
  if (og.input.isActionJustPressed(world, "guard")) count.value.guard += 1;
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
    // What no thumb should be shown.
    define("give-gold", ["F3"]);
    define("console", ["KeyC"], { locked: true });
    define("photo", ["pad.back"]);
    define("tap", ["Space", "touch"]);
    define("buy", ["KeyB"], { actionMap: "shop" });
    define("horn", ["KeyH"]);
    define("ask", ["Digit1"]);
    define("lamp", ["KeyL"]);
    const loaded = og.i18n.load(world, "base/strings/game.en");
    if (!loaded.ok) throw new Error(loaded.reason);
    og.ui.configure(world, { unitScale: 0 });
    screens.start(world);
  },
  ui: mountUi,
  facts(world) {
    const count = world.resource(Count);
    return { strike: count.ok ? count.value.strike : 0, guard: count.ok ? count.value.guard : 0, screen: screens.top(world) };
  },
});
