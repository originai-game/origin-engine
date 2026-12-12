import { defineResource, defineSystem, og, str, u32, type World } from "@origingame/engine";
import { StudyRequest } from "./state.ts";

/** The actions the player may rebind from the settings screen. */
export const REBINDABLE: readonly string[] = ["skip", "journal", "replay"];

/** What the controls saw: rebinds applied or refused, screen-reader requests, the device in use. */
export const ControlsLog = defineResource("ControlsLog", {
  rebinds: u32(0),
  refused: u32(0),
  a11y: u32(0),
  lastA11y: str(16, ""),
  device: str(16, ""),
});

/** The study's actions: keyboard, mouse and pad bindings for every beat of the case. */
export function defineStudyInputs(world: World): void {
  const def = (name: string, label: string, controls: string[], actionMap = "gameplay") =>
    og.input.defineAction(world, { name, label, actionMap, bindings: controls.map((control) => ({ control })) });
  def("choice1", "Choice 1", ["Digit1"]);
  def("choice2", "Choice 2", ["Digit2"]);
  def("advance", "Continue", ["Space", "pad.rightBumper"]);
  def("skip", "Skip", ["KeyS", "pad.y"]);
  def("replay", "Replay", ["KeyR", "pad.x"]);
  def("journal", "Journal", ["KeyJ", "pad.back"]);
  def("wheel", "Actions", ["KeyQ", "pad.leftBumper"]);
  def("locale_cycle", "Language", ["KeyL"]);
}

/** Asks for an action's first key to become `control` (the settings' KeybindCapture). */
export function requestRebind(world: World, action: string, control: string): void {
  og.input.intent(world, StudyRequest, { action: `rebind.${action}`, value: control });
}

/**
 * Applies rebinding requests (refusing one that would take another action's key, and
 * reporting it), resets bindings on request, and notes screen-reader requests and the
 * device the player is using.
 */
export const StudyControls = defineSystem(
  "StudyControls",
  { reads: [StudyRequest, og.A11yAction], access: { resourcesWrite: [ControlsLog] } },
  (_q, _t, world) => {
    const log = world.resource(ControlsLog);
    if (!log.ok) return;
    for (const req of world.events(StudyRequest)) {
      if (req.action === "resetBindings") og.input.resetBindings(world);
      if (!req.action.startsWith("rebind.")) continue;
      const action = req.action.slice("rebind.".length);
      if (!REBINDABLE.includes(action)) continue;
      const desc = { action, slot: 0, binding: { control: req.value }, policy: "refuse" as const };
      const clash = og.input.conflicts(world, desc);
      const answer = og.input.rebind(world, desc);
      const applied = answer.ok && answer.value.applied;
      og.assert.always(!applied || (clash.ok && clash.value.length === 0), "a refused policy never binds over another action", { action, control: req.value });
      if (applied) {
        log.value.rebinds += 1;
        og.assert.reachable("a key is rebound", { action, control: req.value });
      } else {
        log.value.refused += 1;
        og.assert.reachable("a clashing rebind is refused", { action, control: req.value });
      }
    }
    for (const ev of world.events(og.A11yAction)) {
      log.value.a11y += 1;
      log.value.lastA11y = ev.action;
      og.assert.reachable("a screen-reader request reaches the study", { action: ev.action });
    }
    log.value.device = og.input.device(world);
  },
);

/** Controls facts for tests. */
export function controlsFacts(world: World) {
  const log = world.resource(ControlsLog);
  const pad = world.resource(og.Gamepad);
  return {
    skipKey: og.input.glyph(world, "skip", "keyboardMouse")?.control ?? "",
    skipGlyphs: og.input.glyphs(world, "skip").map((g) => g.text).join(" / "),
    rebinds: log.ok ? log.value.rebinds : 0,
    rebindsRefused: log.ok ? log.value.refused : 0,
    a11y: log.ok ? log.value.a11y : 0,
    device: log.ok ? log.value.device : "",
    padConnected: pad.ok && (pad.value.connectedMask & 1) !== 0 ? 1 : 0,
    padDevice: og.input.padDevice(world, 0) ?? "",
  };
}
