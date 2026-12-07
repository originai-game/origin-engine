import { og, defineEvent, defineSystem, str, u32, type World } from "@origingame/engine";
import { defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { shellConfig } from "./shell-config.ts";
import screenRoutes from "./shell-routes.tsx";

export const ShellCmd = { Show: 0, Menu: 1, New: 2, Pause: 3, Resume: 4, Back: 5 } as const;
export type ShellCmdKind = (typeof ShellCmd)[keyof typeof ShellCmd];
export const ShellCommand = defineEvent("ShellCommand", { kind: u32(), screen: str(32) });

const MENU = ["menu"];
const builtinViews = ["title", "menu", "playing", "paused", "settings"];
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, music: "menu", mix: null },
  menu: { world: "run", maps: MENU, music: "menu", mix: null },
  playing: { world: "run", above: "hold", maps: ["shell", "gameplay"], music: "", mix: null, lock: false },
  paused: { maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};

export const screens = defineScreenStack<string>({
  id: "shell",
  state: "session",
  initial: "title",
  screens: Object.fromEntries([...builtinViews, ...Object.keys(screenRoutes)].map((n) => [n, rules[n] ?? { maps: MENU }])),
});

export const shellStates = screens.states;
export const defaultSettings = () => ({
  volume: 1,
  music: 1,
  effects: 1,
  textScale: 1,
  reducedMotion: false,
  language: shellConfig.lang[0] as string,
});

export function shellStores(world: World) {
  const scope = og.ui.scope(world, "shell");
  return {
    scope,
    stack: screens.stores(world).stack,
    settings: scope.writable("settings", defaultSettings()),
    confirm: scope.writable("confirm", ""),
  };
}

/** UI-session-only stores for the narrative drawer (simulation state stays in ECS). */
export function narrativeUiStores(world: World) {
  const scope = og.ui.scope(world, "narrative-ui");
  return {
    scope,
    drawerOpen: scope.writable("drawerOpen", false),
    activeTab: scope.writable("activeTab", "clues"),
    selectedEntry: scope.writable("selectedEntry", ""),
  };
}

export function shellReset(world: World, initial = "") {
  return og.ui.scope(world, "shell-reset").writable("initial", initial);
}

export function sendShell(world: World, kind: ShellCmdKind, screen = "") {
  og.input.intent(world, ShellCommand, { kind, screen });
}

export const shellCommands = {
  shell_show: (world: World, [view = ""]: readonly string[]) => {
    if (![...builtinViews, ...Object.keys(screenRoutes)].includes(view)) {
      throw new Error(`Unknown shell screen: ${view}`);
    }
    sendShell(world, ShellCmd.Show, view);
  },
};

export function applySettings(world: World, value: ReturnType<typeof defaultSettings>) {
  const audio = world.resource(og.Audio);
  if (audio.ok) Object.assign(audio.value, { master: value.volume, music: value.music, sfx: value.effects, ui: value.effects });
  og.ui.configure(world, { textScale: value.textScale, reducedMotion: value.reducedMotion });
  og.i18n.setLocale(world, value.language);
  shellStores(world).settings.set(value);
}

export function startShell(world: World) {
  og.ui.configure(world, { unitScale: 0 });
  og.i18n.setLocale(world, shellConfig.lang[0]);
  og.input.defineAction(world, { name: "shell.pause", kind: "button", actionMap: "shell", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] });
  screens.go(world, "title");
  const snap = world.snapshot();
  if (snap.ok) shellReset(world, snap.value);
}

export const Shell = defineSystem(
  "Shell",
  {
    reads: [ShellCommand, og.WorldRestored],
    access: { resourcesWrite: [og.Audio, og.PointerLock], write: [og.AudioSource, og.AudioSnapshot] },
  },
  (_q, _t, world) => {
    const s = shellStores(world);
    screens.sync(world);
    if (world.events(og.WorldRestored).length) {
      applySettings(world, s.scope.get(s.settings));
      screens.go(world, "playing");
    }
    if (screens.top(world) === "playing") {
      if (og.input.isActionJustPressed(world, "shell.pause")) screens.push(world, "paused");
      if (og.input.isActionJustPressed(world, "journal")) {
        const ui = narrativeUiStores(world);
        ui.drawerOpen.set(!ui.scope.get(ui.drawerOpen));
      }
      if (og.input.isActionJustPressed(world, "locale_cycle")) {
        const cur = s.scope.get(s.settings);
        const idx = shellConfig.lang.indexOf(cur.language as (typeof shellConfig.lang)[number]);
        const nextLang = shellConfig.lang[(idx + 1) % shellConfig.lang.length]!;
        applySettings(world, { ...cur, language: nextLang });
      }
    }
    for (const { kind, screen } of world.events(ShellCommand)) {
      if (kind === ShellCmd.Show) screens.push(world, screen);
      else if (kind === ShellCmd.Menu) screens.go(world, "menu");
      else if (kind === ShellCmd.New) {
        const snap = s.scope.get(shellReset(world));
        if (snap) world.restore(snap);
        screens.go(world, "playing");
      } else if (kind === ShellCmd.Pause) screens.push(world, "paused");
      else if (kind === ShellCmd.Resume) screens.go(world, "playing");
      else if (kind === ShellCmd.Back) screens.back(world, "menu");
    }
  },
);
