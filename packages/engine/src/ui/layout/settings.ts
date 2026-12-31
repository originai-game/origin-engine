// The player's settings: what a settings screen changes. They are applied to
// the sound, the interface and the language, kept across sessions with the key
// bindings (og.platform.saveSettings), and outlive a world that is restored.
// The game draws the screen; nothing here is seen.
import { defineSystem, og, type Result, type SavedInputBindings, type System, type UiScope, type UiWritable, type World } from "@origingame/engine";

/** The settings every game has. */
export interface PlayerSettings {
  /** The master bus's gain, 0 to 1. */
  volume: number;
  /** The music bus's gain, 0 to 1. */
  music: number;
  /** The gain of the sfx and the ui bus, 0 to 1. */
  effects: number;
  /** The size of the interface's text, 1 to 1.5 (UiDesc.textScale). */
  textScale: number;
  /** Transitions only fade (UiDesc.reducedMotion). */
  reducedMotion: boolean;
  /** The language, a BCP 47 tag; "" is the one the browser or the platform asked for. */
  language: string;
}

/** A setting of the game's own. */
export type SettingValue = string | number | boolean;

export interface SettingsDesc<Own extends Readonly<Record<string, SettingValue>>> {
  /** What the settings every game has start as, where it is not full volume, text at its own size, motion on and the player's language. */
  defaults?: Partial<PlayerSettings> | undefined;
  /** The game's own settings with what they start as (`{ shake: 1, invertY: false }`): kept with the others, and read by the game where it needs them. */
  own?: Own | undefined;
}

export interface Settings<Values> {
  /** Applies and keeps them, for GameDesc.systems. */
  readonly system: System;
  /** The settings as a store: `const now = useStore(settings.store(world))` in a component. */
  store(world: World): UiWritable<Values>;
  /** The settings now. They are this player's: in an online game no rule of the shared world may follow from them. */
  get(world: World): Values;
  /** Changes some of them, heard and seen at once and kept: what a control's handler calls (`onValueChange={(music) => settings.set(world, { music })}`). A system that calls it declares og.Audio among its writes. */
  set(world: World, change: Partial<Values>): void;
  /** Puts every setting back to what it starts as; the key bindings stay (og.input.resetBindings). */
  reset(world: World): void;
  /** Keeps the key bindings as they are now: call it after og.input.rebind, applyCapture or resetBindings. */
  keepBindings(world: World): void;
}

/** What is on its way to the platform's store and back. */
interface Traffic {
  /** The language asked for before any setting was applied; null until the first tick. */
  host: string | null;
  /** The read in flight, 0 for none. */
  loading: number;
  /** The write in flight, 0 for none. */
  saving: number;
  /** Something changed since the last write was sent. */
  unsaved: boolean;
  /** The settings changed before the kept ones arrived, which win over those. */
  changed: readonly string[];
}

const START: PlayerSettings = { volume: 1, music: 1, effects: 1, textScale: 1, reducedMotion: false, language: "" };

function must<T>(result: Result<T>): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/**
 * The player's settings, with everything but the screen: volume, text size, motion and language are applied, kept for the next session with the key bindings, and stay through a new game or a loaded save. A game has one.
 *
 * ```tsx
 * export const settings = defineSettings({ own: { shake: 1 } });
 * // in og.game: systems: [screens.router, settings.system, ...]
 * // in the settings screen the game draws:
 * const now = useStore(settings.store(world));
 * <Slider label={t("settings.music")} value={now().music} min={0} max={1} step={0.05} onValueChange={(music) => settings.set(world, { music })} />
 * ```
 *
 * Also known as: options menu, settings screen, settings menu, audio settings, volume slider, save settings, preferences, accessibility options, language setting
 */
export function defineSettings<Own extends Readonly<Record<string, SettingValue>> = Record<never, never>>(desc: SettingsDesc<Own> = {}): Settings<PlayerSettings & Own> {
  type Values = PlayerSettings & Own;
  const start = { ...START, ...desc.defaults, ...desc.own } as Values;
  const cache = new WeakMap<World, { scope: UiScope; values: UiWritable<Values>; traffic: UiWritable<Traffic> }>();
  const stores = (world: World) => {
    const existing = cache.get(world);
    if (existing) return existing;
    const scope = og.ui.scope(world, "settings", { session: true });
    const created = {
      scope,
      values: scope.writable<Values>("values", start),
      traffic: scope.writable<Traffic>("traffic", { host: null, loading: 0, saving: 0, unsaved: false, changed: [] }),
    };
    cache.set(world, created);
    return created;
  };
  const apply = (world: World, now: Values, host: string) => {
    const audio = must(world.resource(og.Audio));
    Object.assign(audio, { master: now.volume, music: now.music, sfx: now.effects, ui: now.effects });
    must(og.ui.configure(world, { textScale: now.textScale, reducedMotion: now.reducedMotion }));
    const language = now.language || host;
    if (og.i18n.locale(world).requested !== language) og.i18n.setLocale(world, language);
  };
  const get = (world: World) => {
    const s = stores(world);
    return s.scope.get(s.values);
  };
  const set = (world: World, change: Partial<Values>) => {
    const s = stores(world), now = { ...s.scope.get(s.values), ...change }, traffic = s.scope.get(s.traffic);
    const host = traffic.host ?? og.i18n.locale(world).requested;
    must(s.values.set(now));
    must(s.traffic.set({ ...traffic, host, unsaved: true, changed: [...new Set([...traffic.changed, ...Object.keys(change)])] }));
    apply(world, now, host);
  };
  /** The kept settings this game still has, each of the kind it is. */
  const kept = (saved: Readonly<Record<string, unknown>>, except: readonly string[]) =>
    Object.fromEntries(Object.entries(saved).filter(([key, value]) => key in start && typeof value === typeof start[key as keyof Values] && !except.includes(key)));
  const system = defineSystem("PlayerSettings", { reads: [og.PlatformAnswered, og.WorldRestored], writes: [og.Audio] }, (_query, _time, world) => {
    const s = stores(world);
    const traffic = { ...s.scope.get(s.traffic) };
    const before = JSON.stringify(traffic);
    const restored = world.events(og.WorldRestored).length > 0;
    const first = traffic.host === null;
    traffic.host ??= og.i18n.locale(world).requested;
    let now = s.scope.get(s.values);
    let bindings: SavedInputBindings | undefined;
    // A restored world counts its requests from the save's: an answer still on its way is not known by its number.
    if (restored && traffic.saving !== 0) Object.assign(traffic, { saving: 0, unsaved: true });
    if (first || (restored && traffic.loading !== 0)) traffic.loading = og.platform.loadSettings(world);
    for (const { request } of world.events(og.PlatformAnswered)) {
      if (request === traffic.saving) traffic.saving = 0;
      if (request !== traffic.loading) continue;
      traffic.loading = 0;
      const answer = og.platform.result(world, request);
      const saved = answer?.ok ? (answer.data as { value?: { values?: Record<string, unknown>; bindings?: SavedInputBindings } | null }).value : null;
      if (!saved) continue;
      now = { ...now, ...kept(saved.values ?? {}, traffic.changed) };
      bindings = saved.bindings;
      must(s.values.set(now));
    }
    if (first || restored || bindings !== undefined) apply(world, now, traffic.host);
    if (bindings !== undefined && !traffic.changed.includes("bindings")) must(og.input.loadBindings(world, bindings));
    // One write at a time, and none before the kept settings are read: a slider being dragged writes its last value once.
    if (traffic.unsaved && traffic.loading === 0 && traffic.saving === 0) {
      const sent = og.platform.saveSettings(world, { values: now, bindings: must(og.input.saveBindings(world)) } as never);
      if (sent.ok) Object.assign(traffic, { saving: sent.value, unsaved: false });
    }
    if (JSON.stringify(traffic) !== before) must(s.traffic.set(traffic));
  });
  return {
    system,
    store: (world) => stores(world).values,
    get,
    set,
    reset: (world) => set(world, start),
    keepBindings: (world) => {
      const s = stores(world);
      must(s.traffic.update((traffic) => ({ ...traffic, unsaved: true, changed: [...new Set([...traffic.changed, "bindings"])] })));
    },
  };
}
