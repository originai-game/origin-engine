import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Show, Text, View, mount, t, useStore, type UiChild } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, SafeFrame, Select, Slider, Switch, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { gameConfig } from "./game-config.ts";
import screenRoutes from "./screens.tsx";
import "./locales.ts";

export const GameCommand = defineEvent("GameCommand", { action: str(16), value: str(64) });

const MENU = ["menu"];
const builtinScreens = ["title", "playing", "paused", "settings"] as const;
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: true },
  paused: { maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};

export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: Object.fromEntries([...builtinScreens, ...Object.keys(screenRoutes)].map((n) => [n, rules[n] ?? { maps: MENU }])),
});

export const gameStates = screens.states;

const defaultSettings = () => ({ volume: 1, music: 1, effects: 1, textScale: 1, reducedMotion: false, language: gameConfig.lang[0]! });

function uiStores(world: World) {
  const scope = og.ui.scope(world, "ui");
  return {
    scope,
    stack: screens.stores(world).stack,
    settings: scope.writable("settings", defaultSettings()),
  };
}

function resetSnapshot(world: World, initial = "") {
  return og.ui.scope(world, "reset", { session: true }).writable("initial", initial);
}

export function showScreen(world: World, view: string) {
  og.input.intent(world, GameCommand, { action: "show", value: view });
}

export function sendCommand(world: World, action: string, value = "") {
  og.input.intent(world, GameCommand, { action, value });
}

export const gameCommands = {
  show: (world: World, [view = "playing"]: readonly string[]) => {
    if (![...builtinScreens, ...Object.keys(screenRoutes)].includes(view)) throw new Error(`Unknown screen: ${view}`);
    showScreen(world, view);
  },
};

function applySettings(world: World, value: ReturnType<typeof defaultSettings>) {
  const audio = world.resource(og.Audio);
  if (audio.ok) Object.assign(audio.value, { master: value.volume, music: value.music, sfx: value.effects, ui: value.effects });
  og.ui.configure(world, { textScale: value.textScale, reducedMotion: value.reducedMotion });
  og.i18n.setLocale(world, value.language);
  uiStores(world).settings.set(value);
}

export function startUi(world: World) {
  og.ui.configure(world, { unitScale: gameConfig.platform.startsWith("phone-") || gameConfig.input === "touch" ? 1 : 0 });
  og.i18n.setLocale(world, gameConfig.lang[0]!);
  og.input.defineAction(world, { name: "session.pause", kind: "button", actionMap: "session", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] });
  screens.go(world, "title");
  const snap = world.snapshot();
  if (snap.ok) resetSnapshot(world, snap.value);
}

export const UiRouter = defineSystem(
  "UiRouter",
  { reads: [GameCommand, og.WorldRestored], writes: [og.Audio, og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _time, world) => {
    const stores = uiStores(world);
    screens.sync(world);
    if (world.events(og.WorldRestored).length) {
      applySettings(world, stores.scope.get(stores.settings));
      screens.go(world, "playing");
    }
    if (screens.top(world) === "playing" && og.input.isActionJustPressed(world, "session.pause")) screens.push(world, "paused");
    for (const { action, value } of world.events(GameCommand)) {
      if (action === "show") screens.push(world, value);
      else if (action === "start") {
        const snap = og.ui.scope(world, "reset").get(resetSnapshot(world));
        if (snap) world.restore(snap);
        screens.go(world, "playing");
      } else if (action === "pause") screens.push(world, "paused");
      else if (action === "resume") screens.go(world, "playing");
      else if (action === "back") screens.back(world, "title");
    }
  },
);

export function mountUi(world: World, playingHud?: () => UiChild, playingTouch?: () => UiChild) {
  const stores = uiStores(world);
  resetSnapshot(world);
  mount(
    world,
    () => (
      <Show when={useStore(stores.stack)().at(-1) === "playing"}>
        <SafeFrame class="flex-col justify-between p-5">
          <View class="flex-row justify-end">
            <Button class="hidden pointer-coarse:flex pointer-events-auto" onPress={() => sendCommand(world, "pause")} label={t("game.paused")}>
              <Text>{t("game.paused")}</Text>
            </Button>
          </View>
          {playingHud?.()}
          {playingTouch?.()}
        </SafeFrame>
      </Show>
    ),
    {},
    { layer: "hud" },
  );
  mount(
    world,
    () => {
      const stack = useStore(stores.stack);
      const settings = useStore(stores.settings);
      const view = () => stack().at(-1)!;
      const open = (name: string) => stack().includes(name);
      const layer = (name: string) => (view() === name ? "absolute inset-0" : "hidden");
      const names = gameConfig.languageNames as Record<string, string>;
      const resume = () => sendCommand(world, "resume");
      return (
        <View class="absolute inset-0 overflow-hidden" focusGroup="wrap" focusMemory label={gameConfig.name}>
          {Object.entries(screenRoutes).map(([name, Screen]) => (
            <Show when={open(name)}>
              <View class={layer(name)} modal focusGroup="stop" focusMemory onAction={{ back: () => sendCommand(world, "back") }}>
                <Screen />
              </View>
            </Show>
          ))}
          <Show when={open("title")}>
            <View class={`${layer("title")} flex-col justify-center items-start px-14 gap-8 bg-linear-to-r from-shade/75 via-shade/40 to-transparent`} modal focusGroup="stop" focusMemory>
              <Text role="heading" level={1} class="font-display text-5xl font-bold tracking-wider text-fg-strong">{gameConfig.name}</Text>
              <MenuList label={gameConfig.name} wrap>
                <MenuEntry id="start" label={t("game.start")} autofocus onPress={() => sendCommand(world, "start")} />
                <MenuEntry id="settings" label={t("game.settings")} onPress={() => showScreen(world, "settings")} />
              </MenuList>
            </View>
          </Show>
          <Show when={open("paused")}>
            <View class={`${layer("paused")} flex-col justify-center items-start px-14 gap-8 backdrop-blur-md bg-shade/60`} modal focusGroup="stop" focusMemory onAction={{ back: resume, start: resume }}>
              <Text role="heading" level={1} class="font-display text-4xl font-bold tracking-wider text-fg-strong">{t("game.paused")}</Text>
              <MenuList wrap label={t("game.paused")}>
                <MenuEntry id="resume" label={t("game.resume")} size="md" autofocus onPress={resume} />
                <MenuEntry id="settings" label={t("game.settings")} size="md" onPress={() => showScreen(world, "settings")} />
                <MenuEntry id="quit" label={t("game.quit")} size="md" danger minor onPress={() => screens.go(world, "title")} />
              </MenuList>
            </View>
          </Show>
          <Show when={open("settings")}>
            <View class={`${layer("settings")} flex-col items-center justify-center p-8 backdrop-blur-md bg-shade/65`} modal focusGroup="stop" focusMemory onAction={{ back: () => sendCommand(world, "back") }}>
              <View class="w-full max-w-[520px] flex-col gap-5 p-6 rounded-panel backdrop-blur-md bg-layer-1/90 border border-tint/15 shadow-overlay">
                <Text role="heading" level={1} class="font-display text-2xl font-semibold text-fg-strong">{t("game.settings")}</Text>
                <View class="flex-col gap-3">
                  {(["volume", "music", "effects"] as const).map((id) => (
                    <View class="flex-col gap-1">
                      <Text class="text-sm text-fg-muted">{t(`game.${id}`)}</Text>
                      <Slider value={settings()[id]} min={0} max={1} step={0.05} label={t(`game.${id}`)} formatValue={(v) => `${Math.round(v * 100)}%`} onValueChange={(v) => applySettings(world, { ...settings(), [id]: v })} />
                    </View>
                  ))}
                  <Switch checked={settings().reducedMotion} onCheckedChange={(v) => applySettings(world, { ...settings(), reducedMotion: v })}>{t("game.reducedMotion")}</Switch>
                  <View class="flex-row items-center justify-between gap-4">
                    <Text class="text-sm text-fg-muted">{t("game.language")}</Text>
                    <Select
                      class="w-48"
                      value={settings().language}
                      options={gameConfig.lang.map((l) => ({ value: l, label: names[l] ?? l }))}
                      onValueChange={(v) => applySettings(world, { ...settings(), language: v })}
                    />
                  </View>
                </View>
                <View class="flex-row items-center justify-between pt-2 border-t border-tint/10">
                  <Button variant="ghost-muted" onPress={() => applySettings(world, defaultSettings())}>{t("game.defaults")}</Button>
                  <Button variant="primary" onPress={() => sendCommand(world, "back")}>{t("game.back")}</Button>
                </View>
              </View>
            </View>
          </Show>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
  return stores;
}
