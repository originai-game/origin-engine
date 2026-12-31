// A game's screens as a stack: the title, a menu, play, and what opens over
// them (a pause menu, settings, a results screen). The top screen is the one
// shown; each screen's rule says what the world, the input and the sound do
// while it is up, and a screen that leaves a field out takes it from the
// screens under it. The stack is a named store, saved and restored with the
// world, and a world state follows its top, which the game's systems bind to.
// The stack brings what moves it: a router system, the request a control or a
// command sends it, the `show` command and the pause key.
import {
  defineEvent,
  defineSystem,
  og,
  str,
  type CommandDesc,
  type CommandHandler,
  type EventType,
  type Result,
  type Sound,
  type System,
  type UiScope,
  type UiWritable,
  type World,
} from "@origingame/engine";

/** The input action that pauses (ScreenStackDesc.pause), in the action map `session`. */
export const PAUSE_ACTION = "session.pause";

/** How a request moves the stack: `go` leaves every screen for one, `push` opens one over the top, `replace` swaps the top, `back` closes the top, `restart` puts the world back as it started and goes to one. */
export type ScreenMove = "go" | "push" | "replace" | "back" | "restart";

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
  /** The HUD (`Hud`) is up on it. A play screen sets it true; a pause menu false; a wheel or a map over play leaves it out and keeps it. */
  hud?: boolean;
  /** The input action that opens it over the screen `from` and, pressed again, closes it: a bag, a map, a journal. `hold` keeps it up only while the action is down: a wheel, which closes too when the release is never seen (the window lost its focus, a save was loaded). Its own `maps`, if it sets any, must keep the action's map. The pause key closes it too. */
  open?: { action: string; from: string; hold?: boolean };
  /** The entity, by name, whose og.VirtualCamera frames the scene while the screen is up, over any other: a title in the courtyard, a loadout at the smith's bench. The view blends to it by its `blendTime` while the world runs, and cuts to it while the world is held. */
  camera?: string;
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
  /** While `from` is on top, `session.pause` (Escape, gamepad Start or `TouchPause` in that screen's HUD) opens `open` over it. Include `session` in `from`'s `maps`. The player cannot rebind this action. */
  pause?: { from: NoInfer<Name>; open: NoInfer<Name> };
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
  /** What the HUD does on a stack of screens: `hidden`, `live`, or `still`, up over a held world and taking no touches. */
  hud(stack: readonly string[]): "hidden" | "still" | "live";
  /** Tailwind enter/exit transition classes for `screen`'s configured `ScreenRule.transition`. */
  transitionClass(screen: Name): string;
  /** Leaves every screen and shows `screen` alone. `go`, `push`, `replace` and `back` are for `GameDesc.start` and tests: a system or a control asks with `request`, or it must declare every write of the router. */
  go(world: World, screen: Name, params?: Record<string, unknown>): void;
  /** Opens `screen` over the top one. */
  push(world: World, screen: Name, params?: Record<string, unknown>): void;
  /** Replaces the top screen without growing the stack. */
  replace(world: World, screen: Name, params?: Record<string, unknown>): void;
  /** Closes the top screen; at the bottom of the stack, goes to `home`. */
  back(world: World, home: Name): void;
  /** Speed for screens that run the world (0 to 10, initially 1). A hold stays paused even if slow motion ends under it. */
  setRunScale(world: World, scale: number): void;
  /** Gives a music slot its sound (og.load.sound); 0 empties it. */
  setMusic(world: World, slot: string, sound: Sound | 0): void;
  /** Holds the stack's sounds to its top: `router` does it every tick (a restored world gets them back). */
  sync(world: World): void;
  /** The system that moves the stack, for GameDesc.systems, before the game's own: each tick it holds the sounds to the top screen, opens and closes the screens whose keys were pressed and carries out the requests sent since the last tick. Named `<Id>ScreenRouter` (`UiScreenRouter` for the id `ui`). */
  readonly router: System;
  /** The event a request is sent as (`<Id>ScreenRequest`), for a system of the game's own that reads the requests or sends one (list it among its reads or writes). */
  readonly Request: EventType<{ move: string; screen: string }>;
  /** Asks for the stack to move at the next tick: what a control's handler and a command call, since the UI never moves the world itself (`onPress={() => screens.request(world, "go", "playing")}`). `back` closes the top screen, and at the bottom of the stack goes to `screen` (the initial screen, left out). `restart` is a new game: it restores the checkpoint `start`, which the game saves last in GameDesc.start (`world.saveCheckpoint("start")`), and shows `screen` once the world is back. An unknown screen throws. */
  request(world: World, move: ScreenMove, screen?: Name): void;
  /** The `show:<screen>` command, for GameDesc.commands (`commands: { ...screens.commands }`): a test or `og run --commands "show:playing"` goes to a screen. */
  readonly commands: Readonly<Record<"show", CommandHandler>>;
  /** That command's usage and sentence, for GameDesc.commandHelp. */
  readonly commandHelp: Readonly<Record<"show", Required<CommandDesc>>>;
  /** Defines the pause action and shows the initial screen: call it from GameDesc.start, once the world is built. */
  start(world: World): void;
}

const same = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((v, i) => v === b[i]);

function must<T>(result: Result<T>): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/**
 * A game's screens and how they follow each other: title, play, pause, settings, result. It holds the world under a menu, frees the pointer, mixes the sound down, pauses on Escape and on the gamepad's Start, and begins a new game. What each screen looks like is the game's own, drawn in a `Screen` with the parts of its `Skin`; the HUD is a `Hud`.
 *
 * ```tsx
 * export const screens = defineScreenStack({
 *   id: "ui", state: "session", initial: "title",
 *   screens: {
 *     title: { world: "run", maps: ["menu"] },
 *     playing: { world: "run", above: "hold", maps: ["session", "gameplay"], lock: true, hud: true },
 *     paused: { hud: false, maps: ["menu"] },
 *     settings: { hud: false, maps: ["menu"] },
 *   },
 *   pause: { from: "playing", open: "paused" },
 * });
 * export default og.game({
 *   states: screens.states, commands: screens.commands, commandHelp: screens.commandHelp,
 *   systems: [screens.router, settings.system],
 *   start(world) {
 *     buildWorld(world);
 *     screens.start(world);
 *     world.saveCheckpoint("start");
 *   },
 *   ui: mountUi,
 * });
 * // in the screens, `settings` being the game's defineSettings:
 * screens.request(world, "restart", "playing"); // a new game
 * screens.request(world, "push", "settings");
 * ```
 *
 * Also known as: new game, restart, pause menu, title screen, pause screen, game over screen, results screen, screen navigation, menu flow, show screen, screen transition
 */
export function defineScreenStack<Name extends string>(desc: ScreenStackDesc<Name>): ScreenStack<Name> {
  const names = Object.keys(desc.screens) as Name[];
  const fade = desc.musicFade ?? 0.8;
  const pause = desc.pause;
  if (pause !== undefined && !(desc.screens[pause.from]?.maps ?? []).includes("session")) {
    throw new Error(`screen stack ${desc.id}: the pause action is in the action map "session"; list it in the maps of "${pause.from}"`);
  }
  for (const name of names) {
    const from = desc.screens[name].open?.from;
    if (from !== undefined && !(from in desc.screens)) throw new Error(`screen stack ${desc.id}: "${name}" opens over "${from}", and no screen has that name`);
  }
  const pascal = desc.id
    .split(/[^A-Za-z0-9]+/)
    .filter((word) => word !== "")
    .map((word) => word[0]!.toUpperCase() + word.slice(1))
    .join("");
  const Request = defineEvent(`${pascal}ScreenRequest`, { move: str(8), screen: str(32) });
  type StackStores = {
    scope: UiScope;
    runScale: UiWritable<number>;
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
      runScale: scope.writable("runScale", 1),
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
  function held<K extends "maps" | "music" | "mix" | "hud" | "camera">(stack: readonly string[], key: K): ScreenRule[K] | undefined {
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
    must(og.time.setScale(world, runs(stack) ? s.scope.get(s.runScale) : 0));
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
  const cameras = names.flatMap((name) => desc.screens[name].camera ?? []);
  // Each tick, so a restored world and a camera made after the stack are framed too.
  const frame = (world: World) => {
    const stack = current(world), name = held(stack, "camera"), brain = must(world.resource(og.CameraBrain));
    if (name === undefined) {
      if (cameras.some((c) => world.find(c) === brain.solo)) brain.solo = 0 as typeof brain.solo;
      return;
    }
    const camera = world.find(name);
    if (camera === null) throw new Error(`screen stack ${desc.id}: no entity named "${name}" for the camera of "${stack.at(-1)}"`);
    if (brain.solo === camera) return;
    brain.solo = camera;
    // The brain's blends stand still with the world.
    brain.soloBlend = runs(stack) ? -1 : 0;
  };
  const currentParams = (world: World) => {
    const s = stores(world);
    return s.scope.get(s.paramsStack);
  };
  const go = (world: World, screen: Name, params?: Record<string, unknown>) => show(world, [screen], [params ?? {}]);
  const push = (world: World, screen: Name, params?: Record<string, unknown>) =>
    show(world, [...current(world), screen], [...currentParams(world), params ?? {}]);
  const replace = (world: World, screen: Name, params?: Record<string, unknown>) => {
    const stack = current(world);
    const pStack = currentParams(world);
    show(
      world,
      stack.length > 0 ? [...stack.slice(0, -1), screen] : [screen],
      stack.length > 0 ? [...pStack.slice(0, stack.length - 1), params ?? {}] : [params ?? {}],
    );
  };
  const back = (world: World, home: Name) => {
    const stack = current(world);
    const pStack = currentParams(world);
    if (stack.length > 1) {
      show(world, stack.slice(0, -1), pStack.slice(0, stack.length - 1));
    } else {
      show(world, [home], [{}]);
    }
  };
  const known = (screen: string): Name => {
    if (!(screen in desc.screens)) throw new Error(`screen stack ${desc.id}: no screen named "${screen}" (${names.join(", ")})`);
    return screen as Name;
  };
  const request = (world: World, move: ScreenMove, screen?: Name) => {
    must(og.input.intent(world, Request, { move, screen: known(screen ?? desc.initial) }));
  };
  const router = defineSystem(
    `${pascal}ScreenRouter`,
    { reads: [Request, og.WorldRestored], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock, ...(cameras.length > 0 ? [og.CameraBrain] : [])] },
    (_query, _time, world) => {
      // A restore lands at the tick's end with the screens the save had, so the screen a restart asked for comes after it.
      const session = og.ui.scope(world, `${desc.id}.restart`, { session: true }), wanted = session.writable("screen", "");
      if (world.events(og.WorldRestored).length > 0 && session.get(wanted) !== "") {
        go(world, known(session.get(wanted)));
        must(wanted.set(""));
      }
      sync(world);
      const top = current(world).at(-1);
      const pressed = names.find((name) => {
        const open = desc.screens[name].open;
        return open !== undefined && (open.from === top || (name === top && open.hold !== true)) && og.input.isActionJustPressed(world, open.action);
      });
      const holding = top === undefined ? undefined : rule(top).open;
      const pausing = pause !== undefined && og.input.isActionJustPressed(world, PAUSE_ACTION);
      if (pausing && top === pause.from) push(world, pause.open);
      // Escape reaches the pause action, never the screen's own `onBack`, while `session` is among its maps.
      else if (pausing && holding !== undefined && current(world).length > 1) back(world, desc.initial);
      else if (holding?.hold === true && current(world).length > 1 && !og.input.isActionDown(world, holding.action)) back(world, desc.initial);
      else if (pressed !== undefined && pressed === top) back(world, desc.initial);
      else if (pressed !== undefined) push(world, pressed);
      for (const { move, screen } of world.events(Request)) {
        const name = known(screen);
        if (move === "go") go(world, name);
        else if (move === "push") push(world, name);
        else if (move === "replace") replace(world, name);
        else if (move === "back") back(world, name);
        else if (move === "restart") {
          must(world.restoreCheckpoint("start"));
          must(wanted.set(name));
        }
      }
      if (cameras.length > 0) frame(world);
    },
  );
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
    hud: (stack) => (held(stack, "hud") !== true ? "hidden" : runs(stack) ? "live" : "still"),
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
    go,
    push,
    replace,
    back,
    setRunScale: (world, scale) => {
      if (!(scale >= 0 && scale <= 10)) throw new RangeError("setRunScale expects a speed from 0 to 10");
      const s = stores(world);
      if (s.scope.get(s.runScale) === scale) return;
      must(s.runScale.set(scale));
      if (runs(s.scope.get(s.stack))) must(og.time.setScale(world, scale));
    },
    setMusic: (world, slot, sound) => {
      const s = stores(world);
      must(s.music.update((slots) => ({ ...slots, [slot]: sound as unknown as number })));
    },
    sync,
    router,
    Request,
    request,
    commands: {
      show: (world, [screen = ""]) => request(world, "go", known(screen)),
    },
    commandHelp: { show: { usage: `<${names.join("|")}>`, doc: "Go to a screen." } },
    start: (world) => {
      if (pause !== undefined) {
        must(og.input.defineAction(world, { name: PAUSE_ACTION, kind: "button", actionMap: "session", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] }));
      }
      go(world, desc.initial);
    },
  };
}
