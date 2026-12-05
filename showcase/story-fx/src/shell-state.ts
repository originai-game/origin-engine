// Navigation only. Bind gameplay systems to state: "session", value: "playing".
// UI callbacks record intents; only this system changes the screens/world.
// The world keeps running behind the title and the main menu (its sky, water
// and idle animation are what those screens stand on), so anything that must
// wait for play belongs in a system bound to "playing".
import { og, defineEvent, defineSystem, str, type World, type Result, type WireValue, type SavedInputBindings, type Sound } from "@origingame/engine";
import { defineScreenStack, type ScreenRule } from "@origingame/engine/ui/layout/screen-stack.ts";
import { beginFilm, Film, filmFlow, filmProgress } from "./film.ts";
import { shellConfig } from "./shell-config.ts";
import screenRoutes from "./shell-routes.tsx";

export const ShellAction = defineEvent("ShellAction", { action: str(32), value: str(4096) });
const builtinViews = ["title", "menu", "loading", "playing", "paused", "settings", "controls", "save", "load", "credits", "flowchart", "chapters", "gallery"];
// Menus run the menu map alone: shell.pause's Escape would mute the UI's back there.
const MENU_MAPS = ["menu"];
// What holds on each screen; one that leaves a field out (settings, a route of
// shell-routes.tsx) takes it from the screen it opened over. The world runs
// behind the title and the main menu and holds under what opens over play;
// the menu music plays at the front; a paused game's music and effects drop
// and muffle behind the pause menu.
const screenRules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU_MAPS, music: "menu", mix: null },
  menu: { world: "run", maps: MENU_MAPS, music: "menu", mix: null },
  loading: { world: "hold", maps: MENU_MAPS, music: "", mix: null },
  playing: { world: "run", above: "hold", maps: ["shell", "gameplay"], music: "", mix: null, lock: true },
  paused: { maps: MENU_MAPS, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};
/** The game's screens: the `session` world state is the one shown. */
export const screens = defineScreenStack<string>({
  id: "shell", state: "session", initial: "title",
  screens: Object.fromEntries([...builtinViews, ...Object.keys(screenRoutes)].map((name) => [name, screenRules[name] ?? { maps: MENU_MAPS }])),
});
export const shellStates = screens.states;
const defaults = () => ({ volume: 1, music: 1, effects: 1, textScale: 1, reducedMotion: false, language: shellConfig.lang[0]!, bindings: null as SavedInputBindings | null });
const emptyFlow = () => ({ dialogue: "", current: "", lastEnded: false, hasChapters: false, hasEndings: false, selectedNode: "", selectedChapter: "", selectedEnding: "", zoom: 1, panX: 0, panY: 0 });
const emptyFlowProgress = () => ({
  seen: [] as string[],
  links: [] as string[],
  checkpoints: {} as Record<string, string>,
  chapters: {} as Record<string, string>,
  endings: {} as Record<string, string>,
});
// Seconds the loading screen stays at least, so it reads instead of flashing.
const LOADING_HOLD = 0.8;
// The credits' roll, CSS px a second; a Faster press jumps a second ahead.
const CREDITS_SPEED = 40;

export function shellStores(world: World) {
  const scope = og.ui.scope(world, "shell");
  return {
    scope,
    // The screens open, bottom to top: the last is the one shown.
    stack: screens.stores(world).stack,
    saved: scope.writable("saved", false),
    settings: scope.writable("settings", defaults()),
    notice: scope.writable("notice", ""),
    pending: scope.writable("pending", { request: 0, kind: "" }),
    preferences: scope.writable("preferences", 0),
    peek: scope.writable("peek", 0),
    // Seconds in play: saved with the world, shown on pause and the save slot.
    played: scope.writable("played", 0),
    // The saved slot's meta, for Continue and the slot row.
    slot: scope.writable("slot", { played: 0 }),
    // The menus' key art and logo from the art slots (SHELL_ART; 0: none, the running scene and the pack's wordmark).
    art: scope.writable("art", { keyArt: 0, logo: 0 }),
    // The question the Confirm dialog asks ("" closed, "quit-to-menu").
    confirm: scope.writable("confirm", ""),
    // The loading screen: seconds shown and the bundle's progress, 0 to 1.
    loading: scope.writable("loading", { shown: 0, progress: 0, film: false }),
    // The controls screen's cell waiting for an input ("action:key" or "action:pad").
    listening: scope.writable("listening", ""),
    // How far the credits have rolled, CSS px.
    credits: scope.writable("credits", 0),
    // Active flow UI state (empty dialogue on non-flow games).
    flow: scope.writable("flow", emptyFlow()),
    // Persistent flow meta-progress (seen nodes, taken links, branch checkpoints, unlocked chapters/endings).
    flowProgress: scope.writable("flowProgress", emptyFlowProgress()),
  };
}

// Declared AFTER the reset snapshot and registered by GameDesc.ui: restoring
// that snapshot supplies this added store's registered initial value.
export function shellReset(world: World, initial = "") {
  return og.ui.scope(world, "shell-reset").writable("initial", initial);
}

function must<T>(result: Result<T>): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/**
 * The shell's art slots: each a texture declared at its content path, which the
 * shell loads at start. Replace an image by replacing its file under assets/,
 * or point the declaration at another file. With no key art the title, the
 * main menu and the credits stand on the running scene, graded by the UI
 * pack (give them a view of their own with an og.VirtualCamera the game
 * raises while "session" is not "playing"); with no logo the game's name is
 * set as the pack's wordmark. `brief` is the art kind packages/knowledge's
 * artBrief takes for it.
 *
 *   keyArt  content/ui/key-art.ts  assets/ui/key-art.png  16:9 1920x1080 (9:16 1080x1920 for a phone)
 *   logo    content/ui/logo.ts     assets/ui/logo.png     transparent, about 1200x500
 */
export const SHELL_ART = {
  keyArt: { id: "base/ui/key-art", brief: "keyArt" },
  logo: { id: "base/ui/logo", brief: "logo" },
} as const;

/** A slot's texture, or 0 when the project declares none (literal IDs, so the build keeps exactly these). */
function shellArt(world: World) {
  const keyArt = og.load.texture(world, "base/ui/key-art"), logo = og.load.texture(world, "base/ui/logo");
  return { keyArt: keyArt.ok ? (keyArt.value as unknown as number) : 0, logo: logo.ok ? (logo.value as unknown as number) : 0 };
}

/**
 * The shell's audio slots: each a sound declared at its content path, which
 * the shell loads at start. A slot with no declaration is silent.
 *
 *   music  content/audio/menu-music.ts  assets/audio/menu-music.ogg  the loop under the title and the main menu
 */
export const SHELL_AUDIO = {
  music: { id: "base/audio/menu-music" },
} as const;

/** A slot's sound, or 0 when the project declares none (a literal ID, so the build keeps exactly it). */
function shellMusic(world: World): Sound | 0 {
  const music = og.load.sound(world, "base/audio/menu-music");
  return music.ok ? music.value : 0;
}

export function sendShell(world: World, action: string, value = "") {
  // Fixed-capacity event strings must never truncate JSON into invalid data.
  for (const [text, capacity] of [[action, 32], [value, 4096]] as const) {
    let bytes = 0;
    for (const char of text) {
      const point = char.codePointAt(0)!;
      bytes += point < 0x80 ? 1 : point < 0x800 ? 2 : point < 0x10000 ? 3 : 4;
    }
    if (bytes > capacity) throw new Error("shell action exceeds its event string capacity");
  }
  must(og.input.intent(world, ShellAction, { action, value }));
}

export const shellCommands = {
  shell_show: (world: World, args: readonly string[]) => {
    const view = args[0] ?? "";
    if (![...builtinViews, ...Object.keys(screenRoutes)].includes(view)) throw new Error(`Unknown shell screen: ${view}`);
    // Showing play starts the film, as New Game does, behind the loading
    // screen until its stage bundle is in (a web build fetches it).
    if (view === "playing") beginFilm(world);
    sendShell(world, "show", view === "playing" && filmFlow(world) === null ? "loading" : view);
  },
};

// A flow (a film, a dialogue) plays only in play.
function shown(world: World) {
  const flow = filmFlow(world);
  if (flow !== null) must(screens.top(world) === "playing" ? og.flow.play(world, flow) : og.flow.pause(world, flow));
}
/** Leaves every screen for `view`. */
function go(world: World, view: string) {
  screens.go(world, view);
  shown(world);
}
/** Opens `view` over the screen shown; Back returns to it. */
function open(world: World, view: string) {
  screens.push(world, view);
  shown(world);
}

function syncFlow(world: World, s: ReturnType<typeof shellStores>) {
  const get = s.scope.get.bind(s.scope);
  const flow = filmFlow(world);
  if (flow === null) return null;
  const fv = og.flow.view(world, flow);
  if (!fv) return null;
  let meta = get(s.flow);
  let prog = get(s.flowProgress);
  let metaDirty = false;
  let progDirty = false;

  if (fv.dialogue !== "" && meta.dialogue !== fv.dialogue) {
    const chart = og.flow.chart(world, fv.dialogue);
    const hasChapters = chart.ok && chart.value.nodes.some((n) => n.chapter !== "");
    const hasEndings = chart.ok && chart.value.nodes.some((n) => n.ending !== "");
    meta = { ...meta, dialogue: fv.dialogue, hasChapters, hasEndings };
    metaDirty = true;
  }

  if (fv.node !== "" && fv.node !== meta.current) {
    const prevNode = meta.current;
    meta = { ...meta, current: fv.node };
    metaDirty = true;

    const seen = prog.seen.includes(fv.node) ? prog.seen : [...prog.seen, fv.node];
    const edge = prevNode !== "" ? `${prevNode}->${fv.node}` : "";
    const links = edge !== "" && !prog.links.includes(edge) ? [...prog.links, edge] : prog.links;
    let checkpoints = prog.checkpoints;
    const cp = og.flow.checkpoint(world, flow);
    if (cp.ok) checkpoints = { ...checkpoints, [fv.node]: JSON.stringify(cp.value.vars ?? null) };
    let chapters = prog.chapters;
    if (fv.chapter !== "" && chapters[fv.chapter] === undefined && meta.dialogue !== "") {
      const chart = og.flow.chart(world, meta.dialogue);
      const chNode = chart.ok ? chart.value.nodes.find((n) => n.node === fv.node && n.chapter !== "") : undefined;
      if (chNode) chapters = { ...chapters, [chNode.chapter]: chNode.node };
    }
    let endings = prog.endings;
    if (fv.ending !== "" && endings[fv.ending] === undefined) {
      endings = { ...endings, [fv.ending]: fv.node };
    }
    prog = { seen, links, checkpoints, chapters, endings };
    progDirty = true;
  }

  if (fv.ended && fv.ending !== "" && prog.endings[fv.ending] === undefined) {
    prog = { ...prog, endings: { ...prog.endings, [fv.ending]: fv.node } };
    progDirty = true;
  }

  const justEnded = fv.ended && !meta.lastEnded;
  if (fv.ended !== meta.lastEnded) {
    meta = { ...meta, lastEnded: fv.ended };
    metaDirty = true;
  }

  if (metaDirty) must(s.flow.set(meta));
  if (progDirty) must(s.flowProgress.set(prog));
  return { flow, fv, meta, prog, justEnded };
}

function jumpFlowNode(world: World, s: ReturnType<typeof shellStores>, node: string) {
  const flow = filmFlow(world);
  if (flow === null || node === "") return;
  const get = s.scope.get.bind(s.scope);
  const meta = get(s.flow);
  const savedVars = get(s.flowProgress).checkpoints[node];
  const vars: WireValue = savedVars !== undefined ? JSON.parse(savedVars) : null;
  // Clear current so syncFlow does not record a synthetic graph link for a jump.
  must(s.flow.set({ ...meta, current: "" }));
  const jumped = og.flow.jump(world, flow, { node, vars });
  if (jumped.ok) go(world, "playing");
  else must(s.notice.set("shell.failed"));
}

function applySettings(world: World, value: ReturnType<typeof defaults>) {
  if (value.bindings !== null) must(og.input.loadBindings(world, value.bindings));
  else must(og.input.resetBindings(world));
  const audio = must(world.resource(og.Audio));
  audio.master = value.volume;
  audio.music = value.music;
  audio.sfx = value.effects;
  audio.ui = value.effects;
  must(og.ui.configure(world, { textScale: value.textScale, reducedMotion: value.reducedMotion }));
  og.i18n.setLocale(world, value.language);
  must(shellStores(world).settings.set(value));
}

function enterLoading(world: World) {
  must(shellStores(world).loading.set({ shown: 0, progress: 0, film: false }));
  go(world, "loading");
}

export function startShell(world: World) {
  // The look/UI pack is applied by the project before start; do not replace it here.
  must(og.ui.configure(world, { unitScale: shellConfig.platform.startsWith("phone-") || shellConfig.input === "touch" ? 1 : 0 }));
  og.i18n.setLocale(world, shellConfig.lang[0]!);
  must(og.input.defineAction(world, { name: "shell.pause", kind: "button", actionMap: "shell", locked: true,
    bindings: shellConfig.input === "gamepad" ? [{ control: "pad.start" }, { control: "Escape" }] : [{ control: "Escape" }, { control: "pad.start" }] }));
  const s = shellStores(world);
  must(s.art.set(shellArt(world)));
  screens.setMusic(world, "menu", shellMusic(world));
  syncFlow(world, s);
  go(world, "title");
  shellReset(world, must(world.snapshot()));
  must(s.preferences.set(og.platform.loadSettings(world)));
  const peek = og.platform.loadSlot(world, { slot: "progress", metaOnly: true });
  if (peek.ok) must(s.peek.set(peek.value));
}

export const Shell = defineSystem("Shell", {
  reads: [ShellAction, og.WorldRestored, Film], writes: [og.Audio, og.AudioSource, og.AudioSnapshot, og.PointerLock],
}, (_q, time, world) => {
  const s = shellStores(world), get = s.scope.get.bind(s.scope);
  const view = () => screens.top(world);
  screens.sync(world);
  const request = (kind: string, answer: Result<number>) => {
    if (answer.ok) {
      must(s.pending.set({ request: answer.value, kind }));
      must(s.notice.set("shell.busy"));
    } else must(s.notice.set("shell.failed"));
  };
  if (world.events(og.WorldRestored).length) {
    // Requests belong to the host session, not to a world snapshot.
    must(s.pending.set({ request: 0, kind: "" }));
    must(s.preferences.set(og.platform.loadSettings(world)));
    const peek = og.platform.loadSlot(world, { slot: "progress", metaOnly: true });
    if (peek.ok) must(s.peek.set(peek.value));
    applySettings(world, get(s.settings));
    syncFlow(world, s);
    enterLoading(world);
  }
  const flowState = syncFlow(world, s);
  if (flowState?.justEnded && view() === "playing") {
    go(world, "menu");
    if (flowState.meta.hasEndings) open(world, "gallery");
  }
  const preferences = get(s.preferences);
  const loadedSettings = preferences ? og.platform.result(world, preferences) : null;
  if (loadedSettings) {
    must(s.preferences.set(0));
    const value = (loadedSettings.data as { value?: Partial<ReturnType<typeof defaults>> } | null)?.value;
    if (loadedSettings.ok && value) applySettings(world, { ...defaults(), ...value });
  }
  const peek = get(s.peek), peeked = peek ? og.platform.result(world, peek) : null;
  if (peeked) {
    must(s.peek.set(0));
    const meta = (peeked.data as { meta?: { played?: number } | null } | null)?.meta;
    must(s.saved.set(peeked.ok && meta != null));
    if (meta) must(s.slot.set({ played: meta.played ?? 0 }));
  }
  const pending = get(s.pending);
  const answer = pending.request ? og.platform.result(world, pending.request) : null;
  if (answer) {
    must(s.pending.set({ request: 0, kind: "" }));
    must(s.notice.set(answer.ok ? "" : "shell.failed"));
    if (answer.ok && pending.kind === "save") {
      must(s.saved.set(true));
      must(s.slot.set({ played: get(s.played) }));
      must(s.notice.set("shell.saved"));
    }
    if (answer.ok && pending.kind === "load") {
      const text = (answer.data as { text?: string } | null)?.text;
      if (text) {
        const restored = world.restore(text);
        if (!restored.ok) must(s.notice.set("shell.failed"));
      } else must(s.notice.set("shell.failed"));
    }
  }
  // Resume is the screen's confirm/back handler. A held Start must not
  // re-enter play when switching action maps gives it another press edge.
  if (view() === "playing") must(s.played.set(get(s.played) + time.scaledDt));
  if (view() === "loading") {
    // The game's own bundle and the film's stage bundle: a web build fetches
    // them; natively they are ready at once. Play waits for the film's flow.
    const bundle = og.load.defaultBundle(world);
    const progress = bundle.ok ? og.load.progress(world, bundle.value) : null;
    const shown = get(s.loading).shown + time.dt;
    const fraction = Math.min(progress?.ok ? progress.value.fraction : 1, filmProgress(world));
    must(s.loading.set({ shown, progress: fraction, film: filmFlow(world) !== null }));
    if (fraction >= 1 && filmFlow(world) !== null && shown >= LOADING_HOLD) go(world, "playing");
  }
  if (view() === "credits") must(s.credits.set(get(s.credits) + CREDITS_SPEED * time.dt));
  if (get(s.listening) !== "") {
    const capture = og.input.capture(world);
    if (capture.done) {
      const applied = og.input.applyCapture(world, "swap");
      if (!applied.ok) must(s.notice.set("shell.failed"));
      must(s.listening.set(""));
      applySettings(world, { ...get(s.settings), bindings: must(og.input.saveBindings(world)) });
    } else if (capture.cancelled) must(s.listening.set(""));
  }
  if (view() === "playing" && og.input.isActionJustPressed(world, "shell.pause")) open(world, "paused");
  for (const event of world.events(ShellAction)) {
    const { action, value } = event;
    if (get(s.pending).request) continue;
    must(s.notice.set(""));
    if (action === "show") open(world, value);
    else if (action === "menu") go(world, "menu");
    else if (action === "new") {
      // Taken after the game's setup: New game resets the world, not the player's settings or flow unlocks.
      const keepProgress = get(s.flowProgress);
      must(world.restore(get(shellReset(world))));
      must(s.flowProgress.set(keepProgress));
      enterLoading(world);
    } else if (action === "pause") open(world, "paused");
    else if (action === "ask") must(s.confirm.set(value));
    else if (action === "cancel") must(s.confirm.set(""));
    else if (action === "confirm") {
      const asked = get(s.confirm);
      must(s.confirm.set(""));
      if (asked === "quit-to-menu") go(world, "menu");
    }
    else if (action === "credits") {
      must(s.credits.set(0));
      open(world, "credits");
    }
    else if (action === "controls") open(world, "controls");
    else if (action === "flowchart" || action === "chapters" || action === "gallery") {
      const meta = get(s.flow);
      if (action === "flowchart") must(s.flow.set({ ...meta, selectedNode: meta.current || meta.selectedNode }));
      open(world, action);
    }
    else if (action === "flow-pick") {
      must(s.flow.set({ ...get(s.flow), selectedNode: value }));
    }
    else if (action === "flow-viewport") {
      const vp = JSON.parse(value) as { x: number; y: number; zoom: number };
      must(s.flow.set({ ...get(s.flow), panX: vp.x, panY: vp.y, zoom: vp.zoom }));
    }
    else if (action === "flow-play") {
      const target = value || get(s.flow).selectedNode;
      if (target !== "" && (get(s.flowProgress).seen.includes(target) || target === get(s.flow).current)) {
        jumpFlowNode(world, s, target);
      }
    }
    else if (action === "flow-chapter") {
      const node = get(s.flowProgress).chapters[value];
      if (node) {
        must(s.flow.set({ ...get(s.flow), selectedChapter: value }));
        jumpFlowNode(world, s, node);
      }
    }
    else if (action === "flow-ending") {
      const node = get(s.flowProgress).endings[value];
      if (node) {
        must(s.flow.set({ ...get(s.flow), selectedEnding: value }));
        jumpFlowNode(world, s, node);
      }
    }
    else if (action === "rebind") {
      const [name, device] = value.split(":") as [string, string];
      const info = og.input.actions(world).find((a) => a.name === name);
      if (info) {
        // The slot of the device's first binding; past the last adds one.
        const pad = (b: { control?: string }) => (b.control ?? "").startsWith("pad.");
        const at = info.bindings.findIndex((b) => (device === "pad") === pad(b));
        const started = og.input.startCapture(world, { action: name, slot: at < 0 ? info.bindings.length : at, accept: device === "pad" ? "gamepad" : "keyboardMouse" });
        if (started.ok) must(s.listening.set(value));
        else must(s.notice.set("shell.failed"));
      }
    }
    else if (action === "reset-bindings") applySettings(world, { ...get(s.settings), bindings: null });
    else if (action === "resume") go(world, "playing");
    else if (action === "back") {
      if (view() === "controls" && get(s.listening) !== "") {
        og.input.cancelCapture(world);
        must(s.listening.set(""));
        continue;
      }
      if (view() === "settings" || view() === "controls") request("settings", og.platform.saveSettings(world, get(s.settings) as unknown as WireValue));
      screens.back(world, "menu");
      shown(world);
    }
    else if (action === "settings" || action === "save-menu" || action === "load-menu") {
      open(world, action === "settings" ? "settings" : action === "save-menu" ? "save" : "load");
    } else if (action === "save") {
      const snapshot = world.snapshot();
      if (snapshot.ok) request("save", og.platform.saveSlot(world, { slot: "progress", text: snapshot.value, meta: { name: shellConfig.name, played: get(s.played) } }));
      else must(s.notice.set("shell.failed"));
    } else if (action === "load") request("load", og.platform.loadSlot(world, { slot: "progress" }));
    else if (action === "faster") must(s.credits.set(get(s.credits) + CREDITS_SPEED));
    else if (action === "setting" || action === "defaults") {
      let next = defaults();
      if (action === "setting") {
        const change = JSON.parse(value) as { id: string; value: boolean | number | string };
        next = { ...get(s.settings), [change.id]: change.value };
      }
      applySettings(world, next);
    }
  }
});
