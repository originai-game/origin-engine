import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Scroll, Show, Text, View, mount, setSkin, t, useRead, useStore } from "@origingame/engine/ui";
import { Button, Hud, KeyHints, MenuEntry, MenuList, Screen, Select, SettingRow, Slider, Switch, defineScreenStack, type HudProps, type ScreenRule } from "@origingame/engine/ui/controls";
import { gameConfig } from "./game-config.ts";
import { LoadingCover } from "./loading-ui.tsx";
import { Heading, Neon, Paper } from "./paper.tsx";
import { Speaking } from "./player.ts";
import { resetSnapshot, runStore } from "./restart.ts";
import screenRoutes from "./screens.tsx";
import { SKIN } from "./skin.ts";
import "./locales.ts";
import { must } from "./must.ts";

/** What a menu asks of the game itself: `start` begins a new game. The screens move by `screens.request`. */
export const GameCommand = defineEvent("GameCommand", { action: str(16), value: str(64) });

const MENU = ["menu"];
const builtinScreens = ["title", "playing", "paused", "settings"] as const;
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, music: "night", mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay", "journal"], music: "night", mix: null, lock: true, hud: true },
  notebook: { world: "hold", maps: ["menu", "journal"], hud: false, music: "night", mix: null, open: { action: "notebook", from: "playing" } },
  accuse: { world: "hold", hud: false, maps: MENU, music: "night", mix: null },
  ending: { world: "run", hud: false, maps: MENU, music: "night", mix: null },
  paused: { hud: false, maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};

export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: Object.fromEntries([...builtinScreens, ...Object.keys(screenRoutes)].map((n) => [n, rules[n] ?? { maps: MENU }])),
  pause: { from: "playing", open: "paused" },
});

/** An empty `language` is the one the host asked for (the browser's, the platform's); the settings screen names another. */
const defaultSettings = () => ({ volume: 1, music: 1, effects: 1, textScale: 1, reducedMotion: false, language: "" });

function uiStores(world: World) {
  const scope = og.ui.scope(world, "ui");
  return {
    scope,
    settings: scope.writable("settings", defaultSettings()),
  };
}

/** Opens a screen over the top one (a route of screens.tsx, the settings); Back closes it. */
export function showScreen(world: World, view: string) {
  screens.request(world, "push", view);
}

export function sendCommand(world: World, action: string, value = "") {
  og.input.intent(world, GameCommand, { action, value });
}

function applySettings(world: World, value: ReturnType<typeof defaultSettings>) {
  const audio = world.resource(og.Audio);
  if (audio.ok) Object.assign(audio.value, { master: value.volume, music: value.music, sfx: value.effects, ui: value.effects });
  og.ui.configure(world, { textScale: value.textScale, reducedMotion: value.reducedMotion });
  if (value.language) og.i18n.setLocale(world, value.language);
  uiStores(world).settings.set(value);
}

export function startUi(world: World) {
  // His hand for everything he writes, a brush for names and headings.
  const hand = must(og.load.font(world, "base/fonts/hand")), brush = must(og.load.font(world, "base/fonts/brush"));
  og.ui.configure(world, { font: hand, monoFont: hand, displayFont: brush, titleFont: brush, unitScale: gameConfig.platform.startsWith("phone-") || gameConfig.input === "touch" ? 1 : 0 });
  screens.start(world);
  screens.setMusic(world, "night", must(og.load.sound(world, "base/audio/night.mp3")));
  must(og.input.defineAction(world, { name: "notebook", label: "Notebook", actionMap: "journal", bindings: [{ control: "KeyJ" }, { control: "pad.back" }] }));
}

/** A new game, after the stack's router: Start Game rewinds the world to its start and plays; a restored world gets its settings back. */
export const NewGame = defineSystem(
  "NewGame",
  { reads: [GameCommand, og.WorldRestored], writes: [og.Audio, og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _time, world) => {
    const stores = uiStores(world);
    if (world.events(og.WorldRestored).length) {
      applySettings(world, stores.scope.get(stores.settings));
      screens.go(world, "playing");
    }
    for (const { action } of world.events(GameCommand)) {
      if (action !== "start") continue;
      const snap = og.ui.scope(world, "reset").get(resetSnapshot(world));
      runStore(world).set(`${world.tick}`);
      if (snap) world.restore(snap);
      screens.go(world, "playing");
    }
  },
);

/** Mounts the HUD, `hud` in its places (`{ topStart: Vitals, actions: ACTIONS, move: "move" }`), and the menus. */
export function mountUi(world: World, hud: Omit<HudProps, "stack"> = {}) {
  setSkin(world, SKIN);
  const stores = uiStores(world);
  resetSnapshot(world);
  const back = () => screens.request(world, "back", "title");
  const resume = () => screens.request(world, "go", "playing");
  mount(
    world,
    () => {
      const touch = useRead((world) => og.input.device(world) === "touch");
      const speaking = useRead((world) => must(world.resource(Speaking)).who !== "");
      return (
        <Hud stack={screens} pause={t("game.pause")} {...hud} topStart={() => <View part="strip"><Text part="goal" class="text-xl short:text-base phone:text-base">{t("goal")}</Text></View>} topEnd={() => (
          <>
            <Show when={!touch() && !speaking()}><KeyHints keyPart="key-chalk" hints={[{ action: "notebook", label: t("notebook") }, { action: "session.pause", label: t("game.pause") }]} /></Show>
            {hud.topEnd?.()}
          </>
        )} />
      );
    },
    {},
    { layer: "hud" },
  );
  mount(
    world,
    () => {
      const settings = useStore(stores.settings);
      // The title waits under the cover until the street can be shown; a screen gone to by command (`show:playing`) does not.
      const shown = useRead((world) => screens.top(world) !== "title" || og.loading.status(world).done);
      const names = gameConfig.languageNames as Record<string, string>;
      return (
        <Show when={shown()} fallback={<LoadingCover />}>
          <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label={gameConfig.name}>
            {Object.entries(screenRoutes).map(([name, Route]) => (
              <Screen stack={screens} name={name} scrim={name === "notebook" || name === "credits"} onBack={back}>
                <Route />
              </Screen>
            ))}
            <Screen stack={screens} name="title" class="flex-col justify-center items-start px-14 gap-6 short:px-6 short:gap-3 phone:px-6">
              <Neon />
              <Paper part="slip" width={300} height={340} class="flex-col justify-center">
                <MenuList label={gameConfig.name} wrap>
                  <MenuEntry id="start" label={t("game.start")} autofocus onPress={() => sendCommand(world, "start")} />
                  <MenuEntry id="settings" label={t("game.settings")} onPress={() => showScreen(world, "settings")} />
                  <MenuEntry id="credits" label={t("game.credits")} minor onPress={() => showScreen(world, "credits")} />
                </MenuList>
              </Paper>
            </Screen>
            <Screen stack={screens} name="paused" class="flex-col justify-center items-start px-14 short:px-6 phone:px-6" onBack={resume}>
              <Paper part="slip" width={330} height={400} class="flex-col justify-center gap-6 short:gap-3">
                <Heading>{t("game.paused")}</Heading>
                <MenuList wrap label={t("game.paused")}>
                  <MenuEntry id="resume" label={t("game.resume")} autofocus onPress={resume} />
                  <MenuEntry id="settings" label={t("game.settings")} onPress={() => showScreen(world, "settings")} />
                  <MenuEntry id="quit" label={t("game.quit")} minor onPress={() => screens.request(world, "go", "title")} />
                </MenuList>
              </Paper>
            </Screen>
            <Screen stack={screens} name="settings" scrim class="flex-col justify-center items-center" onBack={back}>
              <Paper part="form" width={865} height={560} class="flex-col gap-3 short:gap-1">
                <Heading>{t("game.settings")}</Heading>
                <Scroll class="flex-1 min-h-0" contentClass="flex-col pe-3">
                  {(["volume", "music", "effects"] as const).map((id) => (
                    <SettingRow label={t(`game.${id}`)} description={t(`game.${id}.about`)}>
                      <Slider class="w-full" value={settings()[id]} min={0} max={1} step={0.05} label={t(`game.${id}`)} readout="inline" formatValue={(v) => `${Math.round(v * 100)}%`} onValueChange={(v) => applySettings(world, { ...settings(), [id]: v })} />
                    </SettingRow>
                  ))}
                  <SettingRow label={t("game.textScale")} description={t("game.textScale.about")}>
                    <Slider class="w-full" value={settings().textScale} min={1} max={1.3} step={0.05} label={t("game.textScale")} readout="inline" formatValue={(v) => `${Math.round(v * 100)}%`} onValueChange={(v) => applySettings(world, { ...settings(), textScale: v })} />
                  </SettingRow>
                  <SettingRow label={t("game.reducedMotion")} description={t("game.reducedMotion.about")}>
                    <Switch label={t("game.reducedMotion")} checked={settings().reducedMotion} onCheckedChange={(v) => applySettings(world, { ...settings(), reducedMotion: v })} />
                  </SettingRow>
                  <SettingRow label={t("game.language")} description={t("game.language.about")}>
                    <Select
                      class="w-full"
                      label={t("game.language")}
                      value={settings().language || og.i18n.locale(world).active}
                      options={gameConfig.lang.map((l) => ({ value: l, label: names[l] ?? l }))}
                      onValueChange={(v) => applySettings(world, { ...settings(), language: v })}
                    />
                  </SettingRow>
                </Scroll>
                <View class="flex-none flex-row justify-between">
                  <Button id="back" label={t("game.back")} onPress={back}>{t("game.back")}</Button>
                  <Button id="defaults" label={t("game.defaults")} onPress={() => applySettings(world, defaultSettings())}>{t("game.defaults")}</Button>
                </View>
              </Paper>
            </Screen>
          </View>
        </Show>
      );
    },
    {},
    { layer: "menu" },
  );
  return stores;
}
