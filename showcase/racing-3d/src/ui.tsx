// The screens (a screen stack): the title over the idling car, with free
// driving, a race, the garage and the settings; the grid's car choice; the
// settings (rebinding and the language); play with its HUD; the pause menu
// that holds the world; the garage's picks; and the race's results. The UI's
// fonts and locale.
import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { For, Show, Text, View, mount, t, useStore, useViewport } from "@origingame/engine/ui";
import { BindingList, MenuEntry, MenuGroup, MenuList, MenuPage, Screen, Select, SettingRow, Standings, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { Hud, lapTime } from "./hud.tsx";
import { must } from "./must.ts";
import { Garage, GarageRequest } from "./garage.ts";
import { RaceFinished, RaceRequest } from "./race.ts";
import { Records } from "./records.ts";
import { saveControls } from "./controls.ts";
import { newGame } from "./session.ts";
import { carIds, tuning } from "./tuning.ts";
import "../content/strings/game.en.ts";
import "../content/strings/game.zh-CN.ts";

const UiAction = defineEvent("UiAction", { action: str(16), value: str(32) });

/** The screens: the title, play, the pause menu that holds the world on Escape or the gamepad's Start, the garage and the race's results. */
export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: {
    title: { world: "run", maps: ["menu"], mix: null },
    playing: { world: "run", above: "hold", maps: ["session", "vehicle"], mix: null },
    paused: { maps: ["menu"], mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
    results: { world: "run", maps: ["menu"], mix: null },
    garage: { world: "run", maps: ["menu"], mix: null },
    cars: { world: "run", maps: ["menu"], mix: null },
    settings: { world: "run", maps: ["menu"], mix: null },
  },
  pause: { from: "playing", open: "paused" },
});

/** The actions the controls panel rebinds (their first, keyboard binding). */
const REBINDABLE = ["throttle", "brake", "handbrake", "lights"] as const;
const LOCALES = ["en", "zh-CN"] as const;
const LANGUAGE_NAMES: Readonly<Record<string, string>> = { en: "English", "zh-CN": "中文" };

export const gameCommands = {
  ...screens.commands,
  /** `rebind:<action>:<control>`: the action's first binding (no control: its defaults). */
  rebind: (world: World, [action = "", control = ""]: readonly string[]) => {
    og.input.intent(world, UiAction, { action: `rebind.${action}`, value: control });
  },
};

const menu = (world: World) => og.ui.scope(world, "menu");
/** The menus' figures. The menus' components share the one set mountUi makes: a store is registered once. */
const stores = (world: World) => ({
  best: menu(world).writable("best", 0),
  bestCar: menu(world).writable("bestCar", ""),
  rank: menu(world).writable("rank", 0),
  place: menu(world).writable("place", 0),
  total: menu(world).writable("total", 0),
  rivalTotal: menu(world).writable("rivalTotal", 0),
  raceBest: menu(world).writable("raceBest", 0),
  locale: menu(world).writable("locale", "en"),
  keys: menu(world).writable<Record<string, string>>("keys", {}),
  cars: menu(world).writable<readonly { id: string; name: string }[]>("cars", []),
  garageCar: menu(world).writable("garageCar", ""),
  garageReady: menu(world).writable("garageReady", false),
});
type MenuStores = ReturnType<typeof stores>;

export function startUi(world: World): void {
  og.ui.configure(world, {
    font: must(og.load.font(world, "base/fonts/InstrumentSans-Regular")),
    monoFont: must(og.load.font(world, "base/fonts/PTMono-Regular")),
    // The paddock's skin: ivory inks on warm charcoal, for the HUD and every built-in control alike.
    theme: {
      colors: { "fg-strong": "#fbf8f0", fg: "#f4efe3", "fg-soft": "#e2dccd", "fg-muted": "#c4bdae", "fg-subtle": "#a8a294", "layer-1": "#17171c", shade: "#0b0d12", accent: "#f4efe3", "accent-hover": "#fbf8f0", "accent-active": "#e2dccd" },
      radius: { panel: 10 },
    },
  });
  og.i18n.setLocale(world, "en");
  screens.start(world);
}

/** The first control of each rebindable action, for the controls panel. */
function keys(world: World): Record<string, string> {
  const out: Record<string, string> = {};
  for (const info of og.input.actions(world)) if ((REBINDABLE as readonly string[]).includes(info.name)) out[info.name] = info.bindings[0]?.control ?? "";
  return out;
}

/**
 * What the menus ask of the game, after the stack's own router: a race, the garage, a new
 * game, the language, a rebinding; the results once a race ends; and the menus' figures.
 */
export const MenuActions = defineSystem(
  "MenuActions",
  { reads: [UiAction, RaceFinished, Records, Garage], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock, RaceRequest, GarageRequest] },
  (_q, _t, world) => {
    const s = stores(world);
    for (const { action, value } of world.events(UiAction)) {
      if (action === "race") {
        must(world.emit(RaceRequest, { action: "start", car: value, laps: 3 }));
        screens.go(world, "playing");
      } else if (action === "again") {
        must(world.emit(RaceRequest, { action: "again", car: "", laps: 0 }));
        screens.go(world, "playing");
      } else if (action === "garage") {
        must(world.emit(GarageRequest, { action: value, car: "" }));
        if (value === "enter") screens.go(world, "garage");
        if (value === "leave") screens.go(world, "title");
      } else if (action === "pick") must(world.emit(GarageRequest, { action: "pick", car: value }));
      else if (action === "newgame") newGame(world);
      else if (action === "locale") og.i18n.setLocale(world, value);
      else if (action.startsWith("rebind.")) {
        const name = action.slice("rebind.".length);
        if (value === "") must(og.input.resetBindings(world, name));
        else must(og.input.rebind(world, { action: name, slot: 0, binding: { control: value }, policy: "swap" }));
        saveControls(world);
        og.assert.reachable("the player rebinds a control", { action: name });
      }
    }
    for (const done of world.events(RaceFinished)) {
      s.place.set(done.place);
      s.total.set(done.total);
      s.rivalTotal.set(done.rivalTotal);
      s.raceBest.set(done.bestLap);
      screens.go(world, "results");
    }
    const records = must(world.resource(Records));
    s.best.set(records.bestLap);
    s.bestCar.set(records.car);
    s.rank.set(records.rank);
    s.keys.set(keys(world));
    if (menu(world).get(s.cars).length === 0) s.cars.set(carIds(world).map((id) => ({ id, name: tuning(world, id).name })));
    s.locale.set(og.i18n.locale(world).active);
    const garage = must(world.resource(Garage));
    s.garageCar.set(garage.car);
    s.garageReady.set(garage.phase === 3);
  },
);

const heading = "font-sans font-bold tracking-[0.06em] uppercase text-fg-strong text-shadow-lg";
const kicker = "font-sans text-xs font-semibold tracking-[0.26em] uppercase text-accent-ink";

function Title(props: { world: World; stores: MenuStores }) {
  const { world, stores: s } = props;
  const best = useStore(s.best);
  const bestCar = useStore(s.bestCar);
  const viewport = useViewport();
  // A phone on its side is too short for one column: the menu stands beside the title.
  const beside = () => viewport().breakpoint === "phoneLandscape";
  const ask = (action: string, value = "") => og.input.intent(world, UiAction, { action, value });
  return (
    <Screen stack={screens} name="title" class="justify-center" backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade/90 via-shade/50 to-transparent" />}>
      <View class={beside() ? "flex-row items-center gap-x-10 ps-8" : "flex-col items-start gap-y-7 max-w-xl ps-8"}>
        <View class="flex-col items-start gap-y-4">
          <Text class={kicker}>{t("game.tagline")}</Text>
          <Text role="heading" level={1} class={`${heading} ${beside() ? "text-4xl" : "text-6xl"} leading-none`}>
            {t("game.title")}
          </Text>
          <Text class="text-sm text-fg-muted">{best() > 0 ? t("menu.best", { time: lapTime(best()), car: t(`cars.${bestCar()}`) }) : t("menu.noBest")}</Text>
        </View>
        <MenuList wrap label={t("game.title")}>
          <MenuEntry id="race" label={t("menu.race")} size={beside() ? "md" : "lg"} autofocus onPress={() => screens.request(world, "push", "cars")} />
          <MenuEntry id="free-drive" label={t("menu.freeDrive")} size={beside() ? "md" : "lg"} onPress={() => screens.request(world, "go", "playing")} />
          <MenuEntry id="garage" label={t("menu.garage")} size={beside() ? "md" : "lg"} onPress={() => ask("garage", "enter")} />
          <MenuEntry id="settings" label={t("menu.settings")} size={beside() ? "md" : "lg"} minor onPress={() => screens.request(world, "push", "settings")} />
        </MenuList>
      </View>
    </Screen>
  );
}

/** The grid's car: each car of the table starts a race in it. */
function Cars(props: { world: World; stores: MenuStores }) {
  const { world, stores: s } = props;
  const cars = useStore(s.cars);
  const best = useStore(s.best);
  const bestCar = useStore(s.bestCar);
  const back = () => screens.request(world, "back", "title");
  return (
    <Screen stack={screens} name="cars" scrim onBack={back}>
      <MenuPage title={t("menu.race")} kicker={t("game.title")} onClose={back}>
        <MenuList wrap label={t("menu.race")} class="w-full">
          <For each={cars()}>
            {(car: () => { id: string; name: string }) => (
              <MenuEntry
                id={`race-${car().id}`}
                label={t(car().name)}
                line={best() > 0 && bestCar() === car().id ? t("hud.best", { time: lapTime(best()) }) : undefined}
                onPress={() => og.input.intent(world, UiAction, { action: "race", value: car().id })}
              />
            )}
          </For>
        </MenuList>
      </MenuPage>
    </Screen>
  );
}

/** The settings: the driver's keys and the language. */
function Settings(props: { world: World; stores: MenuStores }) {
  const { world, stores: s } = props;
  const keyOf = useStore(s.keys);
  const locale = useStore(s.locale);
  const ask = (action: string, value = "") => og.input.intent(world, UiAction, { action, value });
  const back = () => screens.request(world, "back", "title");
  return (
    <Screen stack={screens} name="settings" scrim onBack={back}>
      <MenuPage title={t("menu.settings")} kicker={t("game.title")} onClose={back}>
        <MenuGroup label={t("menu.controls")}>
          <BindingList
            id="rebind"
            bindings={REBINDABLE.map((name) => ({ action: name, label: t(`controls.${name}`), control: keyOf()[name] ?? "" }))}
            listeningLabel={t("controls.listening")}
            onRebind={(action, control) => ask(`rebind.${action}`, control)}
            onReset={() => { for (const name of REBINDABLE) ask(`rebind.${name}`); }}
          />
        </MenuGroup>
        <MenuGroup label={t("menu.language")}>
          <SettingRow label={t("menu.language")}>
            <Select id="language" label={t("menu.language")} class="w-full" value={locale()} options={LOCALES.map((l) => ({ value: l, label: LANGUAGE_NAMES[l] }))} onValueChange={(l: string) => ask("locale", l)} />
          </SettingRow>
        </MenuGroup>
      </MenuPage>
    </Screen>
  );
}

function GarageMenu(props: { world: World; stores: MenuStores }) {
  const { world, stores: s } = props;
  const cars = useStore(s.cars);
  const picked = useStore(s.garageCar);
  const ready = useStore(s.garageReady);
  const ask = (action: string, value: string) => og.input.intent(world, UiAction, { action, value });
  return (
    <Screen stack={screens} name="garage" class="justify-end" onBack={() => ask("garage", "leave")} backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade/85 via-shade/25 to-transparent" />}>
      <View class="flex-col items-start gap-y-5 ps-8 pb-8">
        <View class="flex-col items-start gap-y-3">
          <Text class={kicker}>{t("garage.title")}</Text>
          <Text role="heading" level={1} class={`${heading} text-5xl leading-none`}>{ready() ? t(`cars.${picked()}`) : t("garage.loading")}</Text>
        </View>
        <MenuList wrap label={t("garage.title")}>
          <Show when={ready()}>
            <For each={cars()}>
              {(car: () => { id: string; name: string }) => (
                <MenuEntry id={`pick-${car().id}`} label={t(car().name)} size="md" line={car().id === picked() ? t("garage.driving", { car: t(car().name) }) : undefined} minor={car().id !== picked()} autofocus={car().id === picked()} onPress={() => ask("pick", car().id)} />
              )}
            </For>
          </Show>
          <MenuEntry id="garage-back" label={t("garage.back")} size="md" minor autofocus={!ready()} onPress={() => ask("garage", "leave")} />
        </MenuList>
      </View>
    </Screen>
  );
}

function Results(props: { world: World; stores: MenuStores }) {
  const { world, stores: s } = props;
  const place = useStore(s.place);
  const total = useStore(s.total);
  const rivalTotal = useStore(s.rivalTotal);
  const raceBest = useStore(s.raceBest);
  const rank = useStore(s.rank);
  const ask = (action: string) => og.input.intent(world, UiAction, { action, value: "" });
  const result = () => place() === 1 ? t("results.won") : t("results.second");
  const order = () => {
    const you = { place: place(), name: t("results.you"), value: lapTime(total()), self: true };
    const rival = { place: place() === 1 ? 2 : 1, name: t("results.rival"), value: rivalTotal() > 0 ? lapTime(rivalTotal()) : t("results.dnf") };
    return place() === 1 ? [you, rival] : [rival, you];
  };
  return (
    <Screen stack={screens} name="results" class="justify-end" backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade/90 via-shade/40 to-transparent" />}>
      <View class="flex-col items-start gap-y-5 ps-8 pb-8">
        <View class="flex-col items-start gap-y-3">
          <Text class={kicker}>{t("results.total", { time: lapTime(total()) })}</Text>
          <Text role="heading" level={1} class={`${heading} text-5xl leading-none`}>{result()}</Text>
        </View>
        <Standings rows={order()} label={result()} />
        <View class="flex-row items-baseline gap-x-6 ps-4">
          <Text class="font-mono text-base text-fg">{t("results.bestLap", { time: lapTime(raceBest()) })}</Text>
          <Show when={rank() > 0}>
            <Text class="text-sm font-semibold text-accent-ink">{t("results.rank", { rank: rank() })}</Text>
          </Show>
        </View>
        <MenuList wrap label={result()}>
          <MenuEntry id="again" label={t("results.again")} size="md" autofocus onPress={() => ask("again")} />
          <MenuEntry id="title" label={t("results.toTitle")} size="md" minor onPress={() => ask("newgame")} />
        </MenuList>
      </View>
    </Screen>
  );
}

export function mountUi(world: World): void {
  const play = () => screens.request(world, "go", "playing");
  const toTitle = () => og.input.intent(world, UiAction, { action: "newgame", value: "" });
  const s = stores(world);

  mount(world, () => {
    const screen = useScreen(screens);
    return (
      <Show when={screen() === "playing"}>
        <Hud world={world} />
      </Show>
    );
  }, {}, { layer: "hud" });

  mount(world, () => (
    <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label={t("game.title")}>
      <Title world={world} stores={s} />
      <Results world={world} stores={s} />
      <GarageMenu world={world} stores={s} />
      <Cars world={world} stores={s} />
      <Settings world={world} stores={s} />
      <Screen stack={screens} name="paused" scrim class="flex-col justify-center items-start ps-8 gap-y-7" onBack={play}>
        <Text role="heading" level={1} class={`${heading} text-4xl leading-none`}>{t("shell.paused")}</Text>
        <MenuList wrap label={t("shell.paused")}>
          <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
          <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={toTitle} />
        </MenuList>
      </Screen>
    </View>
  ), {}, { layer: "menu" });
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "", locale: og.i18n.locale(world).active };
}
