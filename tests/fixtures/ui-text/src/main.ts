// The interface's text, settings and saves, held to by tests/*.og.ts: three
// languages switched at run time (one right to left), a settings page whose
// choices outlive the session, and a case saved to a slot and continued.
import { defineEvent, defineResource, defineSystem, og, str, u32, type World } from "@origingame/engine";
import { defineSettings } from "@origingame/engine/ui/controls";
import { mountUi, screens, stores } from "./ui.tsx";

export const LOCALES = ["en", "zh-CN", "ar"] as const;
const SLOT = "case";
const CHARTER = 1_250_000;
export const TOTAL = 4;

/** What a save keeps: how many clues are filed. */
export const Case = defineResource("Case", { clues: u32(0) });
export const Saves = defineResource("Saves", { request: u32(0), pending: u32(0), made: u32(0), kept: u32(0), restored: u32(0) });
const Keys = defineResource("Keys", { rebinds: u32(0), refused: u32(0), a11y: u32(0) });

export const settings = defineSettings({ own: { name: "Vale" } });

/** What the interface asks of the world, through the recorded input path. */
export const Ask = defineEvent("Ask", { action: str(24), value: str(64) });
export const ask = (world: World, action: string, value = "") => { og.input.intent(world, Ask, { action, value }); };

/** Rebinds what the settings page asks, and turns the language with a key. */
const Controls = defineSystem(
  "Controls",
  { reads: [Ask, og.A11yAction], access: { resourcesWrite: [Keys, og.Audio] } },
  (_q, _t, world) => {
    const keys = world.resource(Keys);
    if (!keys.ok) return;
    keys.value.a11y += world.events(og.A11yAction).length;
    for (const { action, value } of world.events(Ask)) {
      if (action === "reset") og.input.resetBindings(world);
      else if (action === "rebind") {
        const bound = og.input.rebind(world, { action: "skip", slot: 0, binding: { control: value }, policy: "refuse" });
        if (bound.ok && bound.value.applied) keys.value.rebinds += 1;
        else keys.value.refused += 1;
      } else continue;
      settings.keepBindings(world);
    }
    if (og.input.isActionJustPressed(world, "language")) {
      const at = LOCALES.indexOf(og.i18n.locale(world).active as (typeof LOCALES)[number]);
      settings.set(world, { language: LOCALES[(at + 1) % LOCALES.length]! });
    }
  },
);

/** Files a clue, saves the case after it, and finds and restores the saved one. */
const Casework = defineSystem(
  "Casework",
  { reads: [Ask, og.PlatformAnswered, og.WorldRestored], access: { resourcesWrite: [Case, Saves] } },
  (_q, _t, world) => {
    const [file, saves] = [world.resource(Case), world.resource(Saves)];
    if (!file.ok || !saves.ok) return;
    const ui = stores(world);
    saves.value.restored += world.events(og.WorldRestored).length;
    for (const answer of world.events(og.PlatformAnswered)) {
      if (answer.request === saves.value.pending) {
        saves.value.pending = 0;
        if (answer.ok) saves.value.kept += 1;
      }
      if (answer.request !== saves.value.request) continue;
      const result = og.platform.result(world, answer.request);
      const text = result?.ok ? (result.data as { text?: string | null }).text : null;
      if (!text) continue;
      const edit = world.openSave(text);
      if (!edit.ok) throw new Error(edit.reason);
      const record = edit.value.records("Case");
      ui.found.set({ text, clues: record.ok ? (record.value[0]?.value as { clues: number }).clues : 0 });
      edit.value.close();
    }
    const picked = screens.top(world) === "playing" && og.input.isActionJustPressed(world, "file");
    const asks = world.events(Ask).map((a) => a.action);
    if (asks.includes("continue")) {
      const found = ui.scope.get(ui.found);
      const restored = found && world.restore(found.text);
      if (restored && !restored.ok) throw new Error(restored.reason);
      return;
    }
    if ((!picked && !asks.includes("file")) || file.value.clues >= TOTAL) return;
    file.value.clues += 1;
    const text = world.snapshot();
    if (!text.ok) throw new Error(text.reason);
    const saved = og.platform.saveSlot(world, { slot: SLOT, text: text.value });
    if (!saved.ok) return;
    saves.value.pending = saved.value;
    saves.value.made += 1;
  },
);

/** The case's figures as the active language writes them. */
export function figures(world: World) {
  const file = world.resource(Case);
  return {
    clues: og.i18n.t(world, "case.clues", { count: file.ok ? file.value.clues : 0, total: TOTAL }),
    charter: og.i18n.t(world, "case.charter", { amount: og.i18n.formatCurrency(world, CHARTER, "GBP"), compact: og.i18n.formatCompact(world, CHARTER) }),
  };
}

export default og.game({
  states: screens.states,
  resources: [Case, Saves, Keys],
  systems: [screens.router, settings.system, Controls, Casework],
  commands: screens.commands,
  start(world) {
    for (const [name, ...controls] of [["file", "Digit1"], ["skip", "KeyS"], ["journal", "KeyJ"], ["wheel", "KeyQ"], ["language", "KeyL"]] as const) {
      og.input.defineAction(world, { name, label: name === "journal" ? "Journal" : name, actionMap: "gameplay", bindings: controls.map((control) => ({ control })) });
    }
    for (const locale of LOCALES) {
      const loaded = og.i18n.load(world, `base/strings/game.${locale}`);
      if (!loaded.ok) throw new Error(loaded.reason);
    }
    og.i18n.setLocale(world, "en");
    og.ui.configure(world, { unitScale: 0 });
    screens.start(world);
    const saves = world.resource(Saves);
    const slot = og.platform.loadSlot(world, { slot: SLOT });
    if (saves.ok && slot.ok) saves.value.request = slot.value;
  },
  ui: mountUi,
  facts(world) {
    const ui = stores(world);
    const [file, saves, keys, audio] = [world.resource(Case), world.resource(Saves), world.resource(Keys), world.resource(og.Audio)];
    const theme = og.ui.theme(world);
    const locale = og.i18n.locale(world);
    return {
      ...figures(world),
      locale: locale.active,
      direction: locale.direction,
      filed: file.ok ? file.value.clues : 0,
      music: audio.ok ? Math.round(audio.value.music * 100) / 100 : 0,
      textScale: Math.round(theme.textScale * 100) / 100,
      reducedMotion: theme.reducedMotion ? 1 : 0,
      name: settings.get(world).name,
      skipKey: og.input.glyph(world, "skip", "keyboardMouse")?.control ?? "",
      rebinds: keys.ok ? keys.value.rebinds : 0,
      refused: keys.ok ? keys.value.refused : 0,
      a11y: keys.ok ? keys.value.a11y : 0,
      saves: saves.ok ? saves.value.made : 0,
      kept: saves.ok ? saves.value.kept : 0,
      restored: saves.ok ? saves.value.restored : 0,
      found: ui.scope.get(ui.found)?.clues ?? -1,
      settings: ui.scope.get(ui.settings) ? 1 : 0,
      journal: screens.top(world) === "journal" ? 1 : 0,
      wheel: screens.top(world) === "wheel" ? 1 : 0,
      tab: ui.scope.get(ui.tab),
      entry: ui.scope.get(ui.entry),
    };
  },
});
