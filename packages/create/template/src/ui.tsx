import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Show, Text, View, mount, packClass, t, useStore, type UiChild } from "@origingame/engine/ui";
import { Button, HudDock, HudStage, MenuEntry, MenuList, ScreenHold, ScreenStage, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { SettingsPanel, Wordmark } from "@origingame/engine/ui/game";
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
  return og.ui.scope(world, "reset").writable("initial", initial);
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
        <HudStage touch={playingTouch}>
          <HudDock slot="pause" fallbackZone="top-end" order={-10}>
            <Button class="hidden pointer-coarse:flex" onPress={() => sendCommand(world, "pause")} label={t("game.paused")}>
              <Text>{t("game.paused")}</Text>
            </Button>
          </HudDock>
          {playingHud?.()}
        </HudStage>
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
      const tagOf = (label: string) => gameConfig.lang.find((l) => names[l] === label) ?? label;
      const resume = () => sendCommand(world, "resume");
      return (
        <View class="absolute inset-0 overflow-hidden" focusGroup="wrap" focusMemory label={gameConfig.name}>
          <Show when={stack().includes("playing") && view() !== "playing"}>
            <ScreenHold />
          </Show>
          {Object.entries(screenRoutes).map(([name, Screen]) => (
            <Show when={open(name)}>
              <View class={layer(name)} modal focusGroup="stop" focusMemory onAction={{ back: () => sendCommand(world, "back") }}>
                <Screen />
              </View>
            </Show>
          ))}
          <Show when={open("title")}>
            <View class={layer("title")} modal focusGroup="stop" focusMemory>
              <ScreenStage stageClass="@container/stage" screen="title" keyArt="scene" veil="side" mainClass="items-start justify-center gap-y-2xl">
                <Wordmark name={gameConfig.name} align="start" size="hero" />
                <MenuList label={gameConfig.name} wrap>
                  <MenuEntry id="start" label={t("game.start")} autofocus onPress={() => sendCommand(world, "start")} />
                  <MenuEntry id="settings" label={t("game.settings")} onPress={() => showScreen(world, "settings")} />
                </MenuList>
              </ScreenStage>
            </View>
          </Show>
          <Show when={open("paused")}>
            <View class={layer("paused")} modal focusGroup="stop" focusMemory>
              <ScreenStage stageClass="@container/stage" screen="paused" veil="side" mainClass="items-start justify-center gap-y-xl" onAction={{ back: resume, start: resume }}>
                <Text role="heading" level={1} class={`text-display-xl ${packClass("Screen", "heading")}`}>{t("game.paused")}</Text>
                <MenuList wrap label={t("game.paused")}>
                  <MenuEntry id="resume" label={t("game.resume")} size="md" autofocus onPress={resume} />
                  <MenuEntry id="settings" label={t("game.settings")} size="md" onPress={() => showScreen(world, "settings")} />
                  <MenuEntry id="quit" label={t("game.quit")} size="md" danger minor onPress={() => screens.go(world, "title")} />
                </MenuList>
              </ScreenStage>
            </View>
          </Show>
          <Show when={open("settings")}>
            <View class={layer("settings")} modal focusGroup="stop" focusMemory>
              <SettingsPanel
                note=""
                pages={[{ id: "general", name: t("game.general") }]}
                page="general"
                pending={false}
                entries={[
                  ...(["volume", "music", "effects"] as const).map((id) => ({
                    id,
                    page: "general",
                    name: t(`game.${id}`),
                    description: t(`game.${id}.about`),
                    kind: "range" as const,
                    value: settings()[id],
                    min: 0,
                    max: 1,
                    step: 0.05,
                  })),
                  { id: "textScale", page: "general", name: t("game.textScale"), description: t("game.textScale.about"), kind: "range", value: settings().textScale, min: 1, max: 1.5, step: 0.1, format: (v) => `${Math.round(v * 100)}%` },
                  { id: "reducedMotion", page: "general", name: t("game.reducedMotion"), description: t("game.reducedMotion.about"), kind: "toggle", value: settings().reducedMotion },
                  { id: "language", page: "general", name: t("game.language"), description: t("game.language.about"), kind: "select", value: names[settings().language] ?? settings().language, options: gameConfig.lang.map((l) => names[l] ?? l) },
                ]}
                onChange={(_, id, val) => applySettings(world, { ...settings(), [id]: id === "language" ? tagOf(String(val)) : val })}
                onDefaults={() => applySettings(world, defaultSettings())}
                onBack={() => sendCommand(world, "back")}
              />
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
