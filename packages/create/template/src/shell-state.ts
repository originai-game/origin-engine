// Core session shell. Bind gameplay systems to state: "session", value: "playing".
// Read simulation state via useRecord / useResource; useStore holds UI session state only.
import { og, defineEvent, defineSystem, str, u32, type World } from "@origingame/engine";
import { defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { shellConfig } from "./shell-config.ts";
import screenRoutes from "./shell-routes.tsx";

export const ShellCmd = { Show: 0, Menu: 1, New: 2, Pause: 3, Resume: 4, Back: 5 } as const;
export type ShellCmdKind = (typeof ShellCmd)[keyof typeof ShellCmd];
export const ShellCommand = defineEvent("ShellCommand", { kind: u32(), screen: str(32) });
export const SHELL_ART = { keyArt: { id: "base/ui/key-art", brief: "keyArt" }, logo: { id: "base/ui/logo", brief: "logo" } } as const;
export const SHELL_AUDIO = { music: { id: "base/audio/menu-music" } } as const;

const MENU = ["menu"], builtinViews = ["title", "menu", "playing", "paused", "settings"];
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, music: "menu", mix: null },
  menu: { world: "run", maps: MENU, music: "menu", mix: null },
  playing: { world: "run", above: "hold", maps: ["shell", "gameplay"], music: "", mix: null, lock: true },
  paused: { maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};
export const screens = defineScreenStack<string>({ id: "shell", state: "session", initial: "title", screens: Object.fromEntries([...builtinViews, ...Object.keys(screenRoutes)].map((n) => [n, rules[n] ?? { maps: MENU }])) });
export const shellStates = screens.states, defaultSettings = () => ({ volume: 1, music: 1, effects: 1, textScale: 1, reducedMotion: false, language: shellConfig.lang[0]! });
export function shellStores(world: World) {
  const scope = og.ui.scope(world, "shell");
  return { scope, stack: screens.stores(world).stack, settings: scope.writable("settings", defaultSettings()), art: scope.writable("art", { keyArt: 0, logo: 0 }), confirm: scope.writable("confirm", "") };
}
export function shellReset(world: World, initial = "") { return og.ui.scope(world, "shell-reset").writable("initial", initial); }
export function sendShell(world: World, kind: ShellCmdKind, screen = "") { og.input.intent(world, ShellCommand, { kind, screen }); }
export const shellCommands = {
  shell_show: (world: World, [view = ""]: readonly string[]) => {
    if (![...builtinViews, ...Object.keys(screenRoutes)].includes(view)) throw new Error(`Unknown shell screen: ${view}`);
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
  og.ui.configure(world, { unitScale: shellConfig.platform.startsWith("phone-") || shellConfig.input === "touch" ? 1 : 0 });
  og.i18n.setLocale(world, shellConfig.lang[0]!);
  og.input.defineAction(world, { name: "shell.pause", kind: "button", actionMap: "shell", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] });
  const keyArt = og.load.texture(world, "base/ui/key-art"), logo = og.load.texture(world, "base/ui/logo"), music = og.load.sound(world, "base/audio/menu-music");
  shellStores(world).art.set({ keyArt: keyArt.ok ? (keyArt.value as unknown as number) : 0, logo: logo.ok ? (logo.value as unknown as number) : 0 });
  screens.setMusic(world, "menu", music.ok ? music.value : 0);
  screens.go(world, "title");
  const snap = world.snapshot();
  if (snap.ok) shellReset(world, snap.value);
}
export const Shell = defineSystem("Shell", { reads: [ShellCommand, og.WorldRestored], writes: [og.Audio, og.AudioSource, og.AudioSnapshot, og.PointerLock] }, (_q, _t, world) => {
  const s = shellStores(world);
  screens.sync(world);
  if (world.events(og.WorldRestored).length) { applySettings(world, s.scope.get(s.settings)); screens.go(world, "playing"); }
  if (screens.top(world) === "playing" && og.input.isActionJustPressed(world, "shell.pause")) screens.push(world, "paused");
  for (const { kind, screen } of world.events(ShellCommand)) {
    if (kind === ShellCmd.Show) screens.push(world, screen);
    else if (kind === ShellCmd.Menu) screens.go(world, "menu");
    else if (kind === ShellCmd.New) { const snap = s.scope.get(shellReset(world)); if (snap) world.restore(snap); screens.go(world, "playing"); }
    else if (kind === ShellCmd.Pause) screens.push(world, "paused");
    else if (kind === ShellCmd.Resume) screens.go(world, "playing");
    else if (kind === ShellCmd.Back) screens.back(world, "menu");
  }
});
