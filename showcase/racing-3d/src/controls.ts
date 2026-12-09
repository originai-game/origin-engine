// The driver's controls as og.input actions in the `vehicle` action map: keys,
// a pad's triggers, shoulders and left stick, each rebindable by the player.
// The player's bindings are kept in the game's settings (og.input.saveBindings
// into og.platform.saveSettings) and taken back at launch and after a restore.
import { defineResource, defineSystem, og, u32, type SavedInputBindings, type WireValue, type World } from "@origingame/engine";
import { must } from "./must.ts";

/** The vehicle actions, in the order a controls screen lists them. */
export const DRIVE_ACTIONS = ["throttle", "brake", "steer", "handbrake", "shiftUp", "shiftDown"] as const;

/** The settings read asked for (a request id, 0 none), and how often saved bindings were taken back. */
export const Controls = defineResource("Controls", { loading: u32(), loaded: u32() });

interface Settings {
  bindings?: SavedInputBindings;
}

export function startControls(world: World): void {
  const map = "vehicle";
  must(og.input.defineAction(world, { name: "throttle", label: "Throttle", actionMap: map, bindings: [{ control: "KeyW" }, { control: "ArrowUp" }, { control: "pad.rightTrigger" }] }));
  must(og.input.defineAction(world, { name: "brake", label: "Brake", actionMap: map, bindings: [{ control: "KeyS" }, { control: "ArrowDown" }, { control: "pad.leftTrigger" }] }));
  must(og.input.defineAction(world, {
    name: "steer",
    label: "Steer",
    kind: "axis",
    actionMap: map,
    bindings: [{ negative: "KeyA", positive: "KeyD" }, { negative: "ArrowLeft", positive: "ArrowRight" }, { control: "pad.leftX", deadzone: 0.12 }],
  }));
  must(og.input.defineAction(world, { name: "handbrake", label: "Handbrake", actionMap: map, bindings: [{ control: "Space" }, { control: "pad.a" }] }));
  must(og.input.defineAction(world, { name: "shiftUp", label: "Shift up", actionMap: map, bindings: [{ control: "KeyE" }, { control: "pad.rightBumper" }] }));
  must(og.input.defineAction(world, { name: "shiftDown", label: "Shift down", actionMap: map, bindings: [{ control: "KeyQ" }, { control: "pad.leftBumper" }] }));
  must(world.resource(Controls)).loading = og.platform.loadSettings(world);
}

/** Keep the player's bindings as they are now: call it after a rebind. */
export function saveControls(world: World): void {
  const settings: Settings = { bindings: must(og.input.saveBindings(world)) };
  must(og.platform.saveSettings(world, settings as unknown as WireValue));
}

export const ControlKeeper = defineSystem(
  "ControlKeeper",
  { reads: [og.PlatformAnswered, og.WorldRestored], writes: [Controls], access: { resources: [og.Input] } },
  (_q, _t, world) => {
    const controls = must(world.resource(Controls));
    // A restored world (a new game, a reset) reads the player's settings again.
    for (const _ of world.events(og.WorldRestored)) controls.loading = og.platform.loadSettings(world);
    for (const answered of world.events(og.PlatformAnswered)) {
      if (answered.request !== controls.loading) continue;
      controls.loading = 0;
      const result = og.platform.result(world, answered.request);
      const settings = result !== null && result.ok ? ((result.data as { value: Settings | null }).value ?? {}) : {};
      if (settings.bindings === undefined) continue;
      const refused = must(og.input.loadBindings(world, settings.bindings));
      og.assert.always(refused.length === 0, "every saved binding is taken back", { refused: refused.join("; ") });
      controls.loaded += 1;
      og.assert.reachable("the player's bindings come back from the settings");
    }
  },
);

export function controlsFacts(world: World) {
  const throttle = og.input.actions(world).find((a) => a.name === "throttle");
  return { throttleKey: throttle?.bindings[0]?.control ?? "", bindingsLoaded: must(world.resource(Controls)).loaded };
}
