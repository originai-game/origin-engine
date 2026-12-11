// A game's screens as a stack: the title, a menu, play, and what opens over
// them (a pause menu, settings, a results screen). The top screen is the one
// shown; each screen's rule says what the world, the input and the sound do
// while it is up, and a screen that leaves a field out takes it from the
// screens under it. The stack is a named store, saved and restored with the
// world, and a world state follows its top, which the game's systems bind to.
import { og, type Result, type Sound, type UiScope, type UiWritable, type World } from "@origingame/engine";

/** The audio mix a screen holds while it is up (og.AudioSnapshot), by bus: master, music, sfx, ui. */
export interface ScreenMix {
  /** Seconds the mix takes to come in and go out. */
  fade: number;
  /** Each bus's gain. */
  volume: readonly number[];
  /** Each bus's low-pass cutoff, Hz; 0 leaves the bus open. */
  lowpass?: readonly number[];
}

/** Visual transition played when entering/leaving a screen. */
export type ScreenTransition = "none" | "fade" | "slide" | "scale";

/** What holds while a screen is the top of the stack. A field left out is the nearest screen's under it that sets one. */
export interface ScreenRule {
  /** The world's clock under the screen: `run` or `hold`. */
  world?: "run" | "hold";
  /** The world's clock under the screens over this one that set no `world`; left out, this screen's own `world`. A play screen runs and holds what opens over it. */
  above?: "run" | "hold";
  /** The input action maps live on the screen (og.input.setActionMaps). */
  maps?: readonly string[];
  /** The music slot playing on it (ScreenStack.setMusic), on the music bus; "" is silence. */
  music?: string;
  /** The mix held while it is up; null is none. */
  mix?: ScreenMix | null;
  /** The game may hold the pointer lock on it (mouse-look); never taken from under, so every other screen frees the pointer. */
  lock?: boolean;
  /** Screen enter/exit transition (default `"fade"`). */
  transition?: ScreenTransition;
}

export interface ScreenStackDesc<Name extends string> {
  /** The stores' scope (og.ui.scope) and the prefix of the stack's audio entities. */
  id: string;
  /** The world state that follows the top screen (GameDesc.states: `states`). */
  state: string;
  /** Every screen by name. */
  screens: Readonly<Record<Name, ScreenRule>>;
  /** The screen the game starts on. */
  initial: NoInfer<Name>;
  /** Seconds a music slot takes to come in and go out; 0.8 left out. */
  musicFade?: number;
}

export interface ScreenStack<Name extends string> {
  /** The world state following the top screen, for GameDesc.states. */
  readonly states: readonly [{ name: string; values: string[]; initial: string }];
  /** The stack's stores: the screens bottom to top (the last is the one shown), the top screen's route params, the per-screen params stack, and the loaded music slots. */
  stores(world: World): {
    scope: UiScope;
    stack: UiWritable<string[]>;
    params: UiWritable<Record<string, unknown>>;
    paramsStack: UiWritable<Record<string, unknown>[]>;
    music: UiWritable<Record<string, number>>;
  };
  /** The top screen. */
  top(world: World): Name;
  /** The route parameters attached to the top screen. */
  params<T extends Record<string, unknown> = Record<string, unknown>>(world: World): T;
  /** Rule declared for `screen`. */
  rule(screen: Name): ScreenRule;
  /** Tailwind enter/exit transition classes for `screen`'s configured `ScreenRule.transition`. */
  transitionClass(screen: Name): string;
  /** Leaves every screen and shows `screen` alone. */
  go(world: World, screen: Name, params?: Record<string, unknown>): void;
  /** Opens `screen` over the top one. */
  push(world: World, screen: Name, params?: Record<string, unknown>): void;
  /** Replaces the top screen without growing the stack. */
  replace(world: World, screen: Name, params?: Record<string, unknown>): void;
  /** Closes the top screen; at the bottom of the stack, goes to `home`. */
  back(world: World, home: Name): void;
  /** Gives a music slot its sound (og.load.sound); 0 empties it. */
  setMusic(world: World, slot: string, sound: Sound | 0): void;
  /** Holds the stack's sounds to its top: call every tick (a restored world gets them back). */
  sync(world: World): void;
}

const same = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((v, i) => v === b[i]);

function must<T>(result: Result<T>): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/**
 * A game's screen stack.
 *
 * Also known as: title screen, pause screen, game over screen, results screen, screen navigation, menu flow, show screen, screen transition
 */
export function defineScreenStack<Name extends string>(desc: ScreenStackDesc<Name>): ScreenStack<Name> {
  const names = Object.keys(desc.screens) as Name[];
  const fade = desc.musicFade ?? 0.8;
  type StackStores = {
    scope: UiScope;
    stack: UiWritable<string[]>;
    params: UiWritable<Record<string, unknown>>;
    paramsStack: UiWritable<Record<string, unknown>[]>;
    music: UiWritable<Record<string, number>>;
  };
  const cache = new WeakMap<World, StackStores>();
  const stores = (world: World): StackStores => {
    const existing = cache.get(world);
    if (existing) return existing;
    const scope = og.ui.scope(world, desc.id);
    const created: StackStores = {
      scope,
      stack: scope.writable("stack", [desc.initial as string]),
      params: scope.writable("params", {} as Record<string, unknown>),
      paramsStack: scope.writable("paramsStack", [{}] as Record<string, unknown>[]),
      music: scope.writable("music", {} as Record<string, number>),
    };
    cache.set(world, created);
    return created;
  };
  const rule = (name: string): ScreenRule => {
    const r = desc.screens[name as Name];
    if (r === undefined) throw new Error(`screen stack ${desc.id}: no screen named "${name}"`);
    return r;
  };
  // The first value from the top down; a screen under the top answers `world` with its `above`.
  function held<K extends "maps" | "music" | "mix">(stack: readonly string[], key: K): ScreenRule[K] | undefined {
    for (let i = stack.length - 1; i >= 0; i--) {
      const v = rule(stack[i]!)[key];
      if (v !== undefined) return v;
    }
    return undefined;
  }
  const runs = (stack: readonly string[]) => {
    for (let i = stack.length - 1; i >= 0; i--) {
      const r = rule(stack[i]!);
      const v = i === stack.length - 1 ? r.world : (r.above ?? r.world);
      if (v !== undefined) return v === "run";
    }
    return false;
  };
  const sync = (world: World) => {
    const s = stores(world), stack = s.scope.get(s.stack);
    const playing = held(stack, "music") ?? "";
    for (const [slot, sound] of Object.entries(s.scope.get(s.music))) {
      const name = `${desc.id}/music/${slot}`, on = slot === playing && sound !== 0;
      const source = world.find(name);
      if (source === null) {
        if (!on) continue;
        const made = must(world.spawn({ name, bare: true }));
        must(world.insert(made, og.AudioSource, { sound: sound as unknown as Sound, bus: "music", loop: true, playing: true, fade, priority: 250 }));
      } else {
        const now = world.get(source, og.AudioSource);
        if (now.ok && now.value.playing !== on) must(world.set(source, og.AudioSource, { playing: on }));
      }
    }
    const mix = held(stack, "mix") ?? null;
    const name = `${desc.id}/mix`, entity = world.find(name);
    if (entity === null) {
      if (mix === null) return;
      const made = must(world.spawn({ name, bare: true }));
      must(world.insert(made, og.AudioSnapshot, { fade: mix.fade, volume: [...mix.volume], lowpass: [...(mix.lowpass ?? [])], active: true }));
    } else {
      const now = world.get(entity, og.AudioSnapshot);
      if (!now.ok) return;
      if (mix === null) {
        if (now.value.active) must(world.set(entity, og.AudioSnapshot, { active: false }));
      } else if (!now.value.active || now.value.fade !== mix.fade || !same(now.value.volume, mix.volume) || !same(now.value.lowpass, mix.lowpass ?? [])) {
        must(world.set(entity, og.AudioSnapshot, { fade: mix.fade, volume: [...mix.volume], lowpass: [...(mix.lowpass ?? [])], active: true }));
      }
    }
  };
  // The world follows the stack as it changes: its state, its clock, its input maps, the pointer and the sounds.
  const show = (world: World, stack: string[], nextParamsStack: Record<string, unknown>[]) => {
    const s = stores(world), top = stack.at(-1)!;
    const aligned = stack.map((_, i) => nextParamsStack[i] ?? {});
    must(s.stack.set(stack));
    must(s.paramsStack.set(aligned));
    must(s.params.set(aligned.at(-1) ?? {}));
    must(world.setState(desc.state, top));
    must(og.time.setScale(world, runs(stack) ? 1 : 0));
    const maps = held(stack, "maps");
    if (maps !== undefined) og.input.setActionMaps(world, maps);
    if (rule(top).lock !== true) {
      const lock = world.resource(og.PointerLock);
      if (lock.ok && lock.value.wanted) lock.value.wanted = false;
    }
    sync(world);
  };
  const current = (world: World) => {
    const s = stores(world);
    return s.scope.get(s.stack);
  };
  const currentParams = (world: World) => {
    const s = stores(world);
    return s.scope.get(s.paramsStack);
  };
  return {
    states: [{ name: desc.state, values: names, initial: desc.initial }],
    stores,
    top: (world) => (current(world).at(-1) ?? desc.initial) as Name,
    params: <T extends Record<string, unknown> = Record<string, unknown>>(world: World) => {
      const s = stores(world);
      const list = s.scope.get(s.paramsStack);
      return (list.at(-1) ?? s.scope.get(s.params) ?? {}) as T;
    },
    rule: (screen) => rule(screen),
    transitionClass: (screen) => {
      switch (rule(screen).transition ?? "fade") {
        case "none":
          return "";
        case "slide":
          return "transition duration-200 ease-out starting:opacity-0 starting:translate-y-4 exit:opacity-0 exit:translate-y-4";
        case "scale":
          return "transition duration-200 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:scale-95";
        case "fade":
        default:
          return "transition-opacity duration-200 ease-out starting:opacity-0 exit:opacity-0";
      }
    },
    go: (world, screen, params) => show(world, [screen], [params ?? {}]),
    push: (world, screen, params) => show(world, [...current(world), screen], [...currentParams(world), params ?? {}]),
    replace: (world, screen, params) => {
      const stack = current(world);
      const pStack = currentParams(world);
      show(
        world,
        stack.length > 0 ? [...stack.slice(0, -1), screen] : [screen],
        stack.length > 0 ? [...pStack.slice(0, stack.length - 1), params ?? {}] : [params ?? {}],
      );
    },
    back: (world, home) => {
      const stack = current(world);
      const pStack = currentParams(world);
      if (stack.length > 1) {
        show(world, stack.slice(0, -1), pStack.slice(0, stack.length - 1));
      } else {
        show(world, [home], [{}]);
      }
    },
    setMusic: (world, slot, sound) => {
      const s = stores(world);
      must(s.music.update((slots) => ({ ...slots, [slot]: sound as unknown as number })));
    },
    sync,
  };
}
