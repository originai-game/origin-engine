import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Show, Text, View, mount, setSkin, t, useRead, useStore } from "@origingame/engine/ui";
import { Hud, MenuEntry, MenuList, MenuPage, Screen, Select, SettingRow, Slider, Switch, defineScreenStack, type HudProps, type ScreenRule } from "@origingame/engine/ui/controls";
import { gameConfig } from "./game-config.ts";
import { course } from "./course.ts";
import screenRoutes, { HeldClock, Logo, PausePanel } from "./screens.tsx";
import { SKIN } from "./skin.ts";
import "./locales.ts";

/** What a menu asks of the game itself: `start` begins a new game. The screens move by `screens.request`. */
export const GameCommand = defineEvent("GameCommand", { action: str(16), value: str(64) });

const MENU = ["menu"];
const builtinScreens = ["title", "playing", "paused", "settings"] as const;
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: true, hud: true },
  result: { hud: false, maps: MENU, mix: { fade: 0.4, volume: [1, 0.8, 0.5] } },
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

function resetSnapshot(world: World, initial = "") {
  return og.ui.scope(world, "reset", { session: true }).writable("initial", initial);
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
  const lettering = og.load.font(world, "base/fonts/gorge-display");
  if (lettering.ok) og.ui.configure(world, { displayFont: lettering.value, titleFont: lettering.value });
  og.ui.configure(world, { unitScale: gameConfig.platform.startsWith("phone-") || gameConfig.input === "touch" ? 1 : 0 });
  screens.start(world);
  const snap = world.snapshot();
  if (snap.ok) resetSnapshot(world, snap.value);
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
    () => <Hud stack={screens} pause={t("game.pause")} {...hud} />,
    {},
    { layer: "hud" },
  );
  mount(
    world,
    () => {
      const settings = useStore(stores.settings);
      const names = gameConfig.languageNames as Record<string, string>, length = useRead((w) => course(w).finish);
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label={gameConfig.name}>
          {Object.entries(screenRoutes).map(([name, Route]) => (
            <Screen stack={screens} name={name} onBack={back}>
              <Route />
            </Screen>
          ))}
          <Screen
            stack={screens}
            name="title"
            class="flex-col justify-between items-start ps-20 phone:ps-12 py-12 phone:py-4"
          >
            <View class="flex-col items-start gap-10 phone:gap-4">
              <Logo />
              <MenuList label={gameConfig.name} wrap class="-skew-x-12 ms-2">
                <MenuEntry id="start" label={t("game.start")} autofocus onPress={() => sendCommand(world, "start")} />
                <MenuEntry id="settings" label={t("game.settings")} onPress={() => showScreen(world, "settings")} />
              </MenuList>
            </View>
            <View part="strip-label" class="-skew-x-12 h-11 phone:h-6 px-4 flex-row items-center"><Text part="strip-label-text">{t("title.stage", { km: ((length() ?? 0) / 1000).toFixed(1) })}</Text></View>
          </Screen>
          <Screen stack={screens} name="paused" scrim backdrop={() => <PausePanel />} class="flex-col justify-between items-start ps-16 phone:ps-10 py-14 phone:py-4" onBack={resume}>
            <Text role="heading" level={1} part="pause-title" class="ms-14 phone:ms-6 -skew-x-12 whitespace-nowrap">{t("game.paused")}</Text>
            <MenuList wrap part="panel-entry" class="-skew-x-12 ms-6 phone:ms-2" label={t("game.paused")}>
              <MenuEntry id="resume" label={t("game.resume")} autofocus onPress={resume} />
              <MenuEntry id="settings" label={t("game.settings")} onPress={() => showScreen(world, "settings")} />
              <MenuEntry id="quit" label={t("game.quit")} minor onPress={() => screens.request(world, "go", "title")} />
            </MenuList>
            <HeldClock />
          </Screen>
          <Screen stack={screens} name="settings" scrim onBack={back}>
            <MenuPage title={t("game.settings")} kicker={gameConfig.name} onClose={back}>
              {(["volume", "music", "effects"] as const).map((id) => (
                <SettingRow label={t(`game.${id}`)} description={t(`game.${id}.about`)}>
                  <Slider class="w-full" value={settings()[id]} min={0} max={1} step={0.05} label={t(`game.${id}`)} readout="inline" formatValue={(v) => `${Math.round(v * 100)}%`} onValueChange={(v) => applySettings(world, { ...settings(), [id]: v })} />
                </SettingRow>
              ))}
              <SettingRow label={t("game.textScale")} description={t("game.textScale.about")}>
                <Slider class="w-full" value={settings().textScale} min={0.85} max={1.3} step={0.05} label={t("game.textScale")} readout="inline" formatValue={(v) => `${Math.round(v * 100)}%`} onValueChange={(v) => applySettings(world, { ...settings(), textScale: v })} />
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
              <MenuList class="w-full mt-3">
                <MenuEntry id="defaults" label={t("game.defaults")} minor onPress={() => applySettings(world, defaultSettings())} />
              </MenuList>
            </MenuPage>
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
  return stores;
}
