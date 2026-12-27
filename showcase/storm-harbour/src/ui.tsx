import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Show, Text, View, mount, setSkin, t, useRead, useStore, useViewport } from "@origingame/engine/ui";
import { Hud, KeyHints, MenuEntry, MenuList, MenuPage, Opening, Plate, Screen, Select, SettingRow, Slider, Switch, defineScreenStack, type HudProps, type ScreenRule } from "@origingame/engine/ui/controls";
import { gameConfig } from "./game-config.ts";
import screenRoutes from "./screens.tsx";
import { Men, RadioBelow, Rings, hudPlaces } from "./hud.tsx";
import { Mission } from "./mission-state.ts";
import { must } from "./must.ts";
import { SKIN } from "./skin.ts";
import "./locales.ts";

/** What a menu asks of the game itself: `start` begins a new night, `title` leaves this one. The screens move by `screens.request`. */
export const GameCommand = defineEvent("GameCommand", { action: str(16), value: str(64) });

const MENU = ["menu"];
const builtinScreens = ["title", "playing", "paused", "settings", "won", "lost"] as const;
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null, camera: "cam/title" },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: true, hud: true },
  won: { world: "run", hud: false, maps: MENU, mix: { fade: 2, volume: [1, 1, 0.4], lowpass: [0, 0, 0] } },
  lost: { world: "run", hud: false, maps: MENU, mix: { fade: 1.5, volume: [1, 0.7, 0.3], lowpass: [0, 1200, 700] } },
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

/** The boat's lettering: stencils for names and orders, a plain narrow face for sentences. */
const font = (world: World, name: string) => must(og.load.font(world, `base/fonts/boat/${name}`));

export function startUi(world: World) {
  const stencil = font(world, "BigShouldersStencil-ExtraBold");
  og.ui.configure(world, { font: font(world, "BarlowCondensed-SemiBold"), displayFont: stencil, titleFont: stencil, fallbackFonts: [must(og.load.font(world, "base/fonts/chinese-simplified/NotoSansSC-Regular")), font(world, "ZCOOLQingKeHuangYou-Regular")] });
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
      if (action !== "start" && action !== "title") continue;
      const snap = og.ui.scope(world, "reset").get(resetSnapshot(world));
      if (snap) world.restore(snap);
      screens.go(world, action === "start" ? "playing" : "title");
    }
  },
);

/** Mounts the HUD, `hud` in its places (`{ topStart: Vitals, actions: ACTIONS, move: "move" }`), and the menus. */
export function mountUi(world: World, hud: Omit<HudProps, "stack"> = hudPlaces()) {
  setSkin(world, SKIN);
  const stores = uiStores(world);
  resetSnapshot(world);
  const back = () => screens.request(world, "back", "title");
  const resume = () => screens.request(world, "go", "playing");
  mount(
    world,
    () => {
      const touch = useRead((world) => og.input.device(world) === "touch");
      return (
        <Hud stack={screens} pause={t("game.pause")} {...hud} topEnd={() => (
          <>
            <Show when={!touch()}><KeyHints hints={[{ action: "session.pause", label: t("game.pause") }]} /></Show>
            {hud.topEnd?.()}
          </>
        )}>
          <Men />
          <RadioBelow />
        </Hud>
      );
    },
    {},
    { layer: "hud" },
  );
  mount(
    world,
    () => {
      const settings = useStore(stores.settings);
      const night = useRead((world) => {
        const m = must(world.resource(Mission));
        return { ending: m.ending, aboard: m.aboard, hull: Math.round(m.hull), time: `${Math.floor(m.clock / 60)}:${String(Math.floor(m.clock % 60)).padStart(2, "0")}` };
      });
      const viewport = useViewport();
      const chinese = useRead((world) => og.i18n.locale(world).active.startsWith("zh"));
      const small = () => viewport().height < 500;
      const names = gameConfig.languageNames as Record<string, string>;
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
            class={`flex-col items-start ${small() ? "justify-center gap-4" : "pt-12 gap-7"}`}
            backdrop={() => <View part="title-ground" class="absolute inset-0" />}
          >
            <View role="heading" level={1} label={gameConfig.name} class="flex-col items-start gap-3">
              <Plate part={chinese() ? "logo-zh" : "logo"} width={small() ? 260 : 460} class="ms-12" />
              <Plate part="band" width={small() ? 400 : 580} class={small() ? "-ms-12" : ""} />
            </View>
            <MenuList label={gameConfig.name} wrap part="order" class="ms-10 w-80 gap-3">
              <MenuEntry id="start" label={t("game.start")} autofocus onPress={() => sendCommand(world, "start")} />
              <MenuEntry id="settings" label={t("game.settings")} onPress={() => showScreen(world, "settings")} />
            </MenuList>
          </Screen>
          <Screen stack={screens} name="paused" class="items-start" onBack={resume} backdrop={() => <View part="pause-ground" class="absolute inset-0" />}>
            <Plate part="door" height={viewport().height} class={small() ? "-ms-12" : ""}>
              <Opening name="title" class="place-items-start content-center"><Text role="heading" level={1} part="door-title" class={small() ? "text-7xl" : "text-8xl"}>{t("game.paused")}</Text></Opening>
              <Opening name="orders">
                <MenuList wrap label={t("game.paused")} part="door-order" class={small() ? "w-full" : "w-full gap-2"}>
                  <MenuEntry id="resume" class={small() ? "h-13" : ""} label={t("game.resume")} autofocus onPress={resume} />
                  <MenuEntry id="settings" class={small() ? "h-13" : ""} label={t("game.settings")} onPress={() => showScreen(world, "settings")} />
                  <MenuEntry id="quit" class={small() ? "h-13" : ""} label={t("game.quit")} onPress={() => sendCommand(world, "title")} />
                </MenuList>
              </Opening>
            </Plate>
          </Screen>
          {(["won", "lost"] as const).map((name) => (
            <Screen
              stack={screens}
              name={name}
              class={`flex-col items-start ${small() ? "justify-center px-8 gap-2" : "pt-10 px-10 gap-5"}`}
              backdrop={() => <View part="end-ground" class="absolute inset-0" />}
            >
              <View part={name}>
                <Text role="heading" level={1} part="end-title" class={small() ? "text-7xl" : "text-8xl"}>{t(`game.${name}`)}</Text>
                <View part="tape" class="w-full" />
              </View>
              <Text part="end-line" class="max-w-xl">{t(`game.end.${night()?.ending || "home"}`)}</Text>
              <View part="tally">
                <Rings aboard={night()?.aboard ?? 0} width={48} />
                <View part="tally-rule" />
                <Text part="tally-words">{t("game.atSea", { time: night()?.time ?? "" })}</Text>
                <View part="tally-rule" />
                <Text part="tally-words">{t("game.hullLeft", { hull: night()?.hull ?? 0 })}</Text>
              </View>
              <MenuList wrap label={t(`game.${name}`)} part="order" class={small() ? "w-full flex-row gap-3" : "w-80 gap-3"}>
                <MenuEntry id="again" label={t("game.again")} autofocus onPress={() => sendCommand(world, "start")} />
                <MenuEntry id="quit" label={t("game.quit")} onPress={() => sendCommand(world, "title")} />
              </MenuList>
            </Screen>
          ))}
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
