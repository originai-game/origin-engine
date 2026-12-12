import { bool, defineResource, defineSystem, f32, og, u32, type SavedInputBindings, type World } from "@origingame/engine";
import { flowEntity } from "./story.ts";
import { Investigation, StudyRequest } from "./state.ts";

/** The player's preferences as applied now, and the platform request that loads them. */
export const Preferences = defineResource("Preferences", {
  loadRequest: u32(0),
  pace: f32(1),
  textScale: f32(1),
  reducedMotion: bool(false),
});

/** What og.platform.saveSettings keeps between sessions. */
interface SavedPreferences {
  readonly locale?: string;
  readonly volumes?: Readonly<Record<string, number>>;
  readonly pace?: number;
  readonly textScale?: number;
  readonly reducedMotion?: boolean;
  readonly inspector?: string;
  readonly bindings?: SavedInputBindings | undefined;
}

const SETTING_ACTIONS = ["locale", "pace", "inspector", "textScale", "reducedMotion", "resetBindings"];

/** Asks the platform for the saved preferences; StudyPreferences applies them when they arrive. */
export function startPreferences(world: World): void {
  const p = world.resource(Preferences);
  if (p.ok) p.value.loadRequest = og.platform.loadSettings(world);
}

function apply(world: World, saved: SavedPreferences, p: { pace: number; textScale: number; reducedMotion: boolean }): void {
  if (saved.locale) og.i18n.setLocale(world, saved.locale);
  const audio = world.resource(og.Audio);
  if (saved.volumes && audio.ok) {
    for (const [bus, v] of Object.entries(saved.volumes)) {
      if (bus === "master" || bus === "music" || bus === "sfx" || bus === "voice") audio.value[bus] = v;
    }
  }
  if (saved.pace) p.pace = saved.pace;
  if (saved.textScale) p.textScale = saved.textScale;
  if (saved.reducedMotion !== undefined) p.reducedMotion = saved.reducedMotion;
  if (saved.inspector) og.story.set(world, "inspector", saved.inspector);
  if (saved.bindings) og.input.loadBindings(world, saved.bindings);
}

function gather(world: World, p: { pace: number; textScale: number; reducedMotion: boolean }): SavedPreferences {
  const audio = world.resource(og.Audio);
  const bindings = og.input.saveBindings(world);
  const inspector = og.story.get(world, "inspector");
  return {
    locale: og.i18n.locale(world).active,
    volumes: audio.ok ? { master: audio.value.master, music: audio.value.music, sfx: audio.value.sfx, voice: audio.value.voice } : {},
    pace: p.pace,
    textScale: p.textScale,
    reducedMotion: p.reducedMotion,
    inspector: typeof inspector === "string" ? inspector : "",
    ...(bindings.ok ? { bindings: bindings.value } : {}),
  };
}

/**
 * Applies the saved preferences once the platform answers, applies the settings screen's
 * pace, text size and motion choices, and saves every preference again after any change.
 */
export const StudyPreferences = defineSystem(
  "StudyPreferences",
  { reads: [og.PlatformAnswered, og.WorldRestored, StudyRequest], access: { resources: [Investigation], resourcesWrite: [Preferences, og.Audio] } },
  (_q, _t, world) => {
    const p = world.resource(Preferences);
    if (!p.ok) return;
    let configure = false;
    // The player's current settings belong to the session, not to the chapter being restored.
    const session = og.ui.scope(world, "study-settings", { session: true });
    const current = session.writable<SavedPreferences | null>("current", null);
    if (world.events(og.WorldRestored).length) {
      const latest = session.get(current);
      if (latest) {
        apply(world, latest, p.value);
        configure = true;
      }
    }
    for (const ev of world.events(og.PlatformAnswered)) {
      if (ev.request !== p.value.loadRequest) continue;
      const result = og.platform.result(world, ev.request);
      const value = result && result.ok ? (result.data as { value?: SavedPreferences | null }).value : null;
      if (value) {
        apply(world, value, p.value);
        configure = true;
        og.assert.reachable("saved preferences are applied", {});
      }
    }
    let changed = false;
    let restoring = false;
    for (const req of world.events(StudyRequest)) {
      if (req.action === "continue" || req.action === "discard") restoring = true;
      if (req.action === "pace") p.value.pace = Number(req.value);
      else if (req.action === "textScale") p.value.textScale = Number(req.value);
      else if (req.action === "reducedMotion") p.value.reducedMotion = req.value === "on";
      if (req.action === "textScale" || req.action === "reducedMotion") configure = true;
      if (SETTING_ACTIONS.includes(req.action) || req.action.startsWith("volume.") || req.action.startsWith("rebind.")) changed = true;
    }
    if (configure) og.ui.configure(world, { textScale: p.value.textScale, reducedMotion: p.value.reducedMotion });
    const flow = flowEntity(world);
    if (flow !== null) {
      const view = og.flow.view(world, flow);
      if (view && view.speed !== p.value.pace) og.flow.setSpeed(world, flow, p.value.pace);
    }
    if (restoring || changed) {
      const latest = gather(world, p.value);
      if (restoring) {
        const kept = current.set(latest);
        if (!kept.ok) throw new Error(kept.reason);
      }
      if (changed) og.platform.saveSettings(world, latest as never);
    }
  },
);

/** Preference facts for tests. */
export function preferenceFacts(world: World) {
  const p = world.resource(Preferences);
  return {
    pace: p.ok ? Math.round(p.value.pace * 100) / 100 : 1,
    textScale: p.ok ? Math.round(p.value.textScale * 100) / 100 : 1,
    reducedMotion: p.ok && p.value.reducedMotion ? 1 : 0,
  };
}
