// The screens (a screen stack): the title over the idling car, with free
// driving, the garage, a race in each car of the table, the records, the
// controls (rebinding) and the language; play with its HUD; the pause menu
// that holds the world; the garage's picks; and the race's results. The UI's
// fonts and locale.
import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { For, Show, Text, View, mount, t, useStore, useViewport } from "@origingame/engine/ui";
import { Button, KeybindCapture, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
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

const MENU = ["menu"];
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "vehicle"], mix: null },
  paused: { maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
  results: { world: "run", maps: MENU, mix: null },
  garage: { world: "run", maps: MENU, mix: null },
};

export const screens = defineScreenStack<string>({ id: "ui", state: "session", initial: "title", screens: rules });
export const gameStates = screens.states;

/** The actions the controls panel rebinds (their first, keyboard binding). */
const REBINDABLE = ["throttle", "brake", "handbrake", "lights"] as const;
const LOCALES = ["en", "zh-CN"] as const;

export const gameCommands = {
  /** `show:<screen>`: title, playing, paused or results. */
  show: (world: World, [view = "playing"]: readonly string[]) => {
    if (!(view in rules)) throw new Error(`Unknown screen: ${view}`);
    og.input.intent(world, UiAction, { action: "show", value: view });
  },
  /** `rebind:<action>:<control>`: the action's first binding (no control: its defaults). */
  rebind: (world: World, [action = "", control = ""]: readonly string[]) => {
    og.input.intent(world, UiAction, { action: `rebind.${action}`, value: control });
  },
};

const menu = (world: World) => og.ui.scope(world, "menu");
const stores = (world: World) => ({
  best: menu(world).writable("best", 0),
  bestCar: menu(world).writable("bestCar", ""),
  rank: menu(world).writable("rank", 0),
  place: menu(world).writable("place", 0),
  total: menu(world).writable("total", 0),
  raceBest: menu(world).writable("raceBest", 0),
  locale: menu(world).writable("locale", "en"),
  keys: menu(world).writable<Record<string, string>>("keys", {}),
  cars: menu(world).writable<readonly { id: string; name: string }[]>("cars", []),
  garageCar: menu(world).writable("garageCar", ""),
  garageReady: menu(world).writable("garageReady", false),
});

export function startUi(world: World): void {
  og.ui.configure(world, {
    font: must(og.load.font(world, "base/fonts/InstrumentSans-Regular")),
    monoFont: must(og.load.font(world, "base/fonts/PTMono-Regular")),
    // The paddock's skin: ivory inks on warm charcoal, for the HUD and every built-in control alike.
    theme: {
      colors: { "fg-strong": "#fbf8f0", fg: "#f4efe3", "fg-soft": "#e2dccd", "fg-muted": "#c4bdae", "fg-subtle": "#a8a294", "layer-1": "#17171c", accent: "#f4efe3", "accent-hover": "#fbf8f0", "accent-active": "#e2dccd" },
      radius: { panel: 10 },
    },
  });
  og.i18n.setLocale(world, "en");
  must(og.input.defineAction(world, { name: "session.pause", kind: "button", actionMap: "session", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] }));
  screens.go(world, "title");
}

/** The first control of each rebindable action, for the controls panel. */
function keys(world: World): Record<string, string> {
  const out: Record<string, string> = {};
  for (const info of og.input.actions(world)) if ((REBINDABLE as readonly string[]).includes(info.name)) out[info.name] = info.bindings[0]?.control ?? "";
  return out;
}

export const UiRouter = defineSystem(
  "UiRouter",
  { reads: [UiAction, RaceFinished, Records, Garage], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock, RaceRequest, GarageRequest] },
  (_q, _t, world) => {
    screens.sync(world);
    if (screens.top(world) === "playing" && og.input.isActionJustPressed(world, "session.pause")) screens.push(world, "paused");
    const s = stores(world);
    for (const { action, value } of world.events(UiAction)) {
      if (action === "show") screens.go(world, value);
      else if (action === "race") {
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

function Title(props: { world: World }) {
  const { world } = props;
  const s = stores(world);
  const best = useStore(s.best);
  const bestCar = useStore(s.bestCar);
  const keyOf = useStore(s.keys);
  const locale = useStore(s.locale);
  const cars = useStore(s.cars);
  const viewport = useViewport();
  // A phone on its side is too short for one column: the race and the controls stand beside the rest.
  const beside = () => viewport().breakpoint === "phoneLandscape";
  const ask = (action: string, value = "") => og.input.intent(world, UiAction, { action, value });
  return (
    <View class={`absolute inset-0 pointer-events-auto ${screens.transitionClass("title")}`} modal focusGroup="stop" focusMemory>
      <View class="absolute inset-0 bg-gradient-to-r from-[#0b0d12]/90 via-[#0b0d12]/50 to-transparent" />
      <SafeFrame class="justify-center">
        <View class={beside() ? "flex-row items-center gap-x-8 ps-6" : "flex-col items-start gap-y-4 max-w-xl ps-6"}>
          <View class={beside() ? "flex-col items-start gap-y-3 w-60" : "flex-col items-start gap-y-4"}>
            <Text class="font-sans text-xs font-semibold tracking-[0.26em] uppercase text-amber-300/95">{t("game.tagline")}</Text>
            <Text role="heading" level={1} class={`font-sans ${beside() ? "text-4xl" : "text-6xl"} leading-none font-bold tracking-[0.06em] uppercase text-stone-50 text-shadow-lg`}>
              {t("game.title")}
            </Text>
            <Text class="text-sm text-stone-300">{best() > 0 ? t("menu.best", { time: lapTime(best()), car: t(`cars.${bestCar()}`) }) : t("menu.noBest")}</Text>
            <View class="pt-2">
              <Button id="free-drive" variant="primary" size="lg" autofocus onPress={() => ask("show", "playing")} label={t("menu.freeDrive")}>{t("menu.freeDrive")}</Button>
            </View>
            <Button id="garage" variant="ghost" size="md" onPress={() => ask("garage", "enter")} label={t("menu.garage")}>{t("menu.garage")}</Button>
          </View>
          <View class={beside() ? "flex-col items-start gap-y-3" : "flex-col items-start gap-y-4"}>
            <Text class="text-xs font-semibold tracking-[0.2em] uppercase text-stone-400 pt-2">{t("menu.race")}</Text>
            <View class="flex-row gap-x-3">
              <For each={cars()}>
                {(car: () => { id: string; name: string }) => <Button id={`race-${car().id}`} variant="outline" size={beside() ? "sm" : "md"} onPress={() => ask("race", car().id)} label={t(car().name)}>{t(car().name)}</Button>}
              </For>
            </View>
            <Text class="text-xs font-semibold tracking-[0.2em] uppercase text-stone-400 pt-2">{t("menu.controls")}</Text>
            <View class="flex-col gap-y-2 w-pane-xs">
              <For each={[...REBINDABLE]}>
                {(name: () => string) => (
                  <View class="flex-row items-center justify-between gap-x-3 w-full">
                    <Text class="text-sm text-stone-200">{t(`controls.${name()}`)}</Text>
                    <KeybindCapture id={`rebind-${name()}`} label={t(`controls.${name()}`)} action={name()} value={keyOf()[name()]} listeningLabel={t("controls.listening")} onCapture={(key: string) => ask(`rebind.${name()}`, key)} />
                  </View>
                )}
              </For>
            </View>
            <Button id="language" variant="ghost" size="sm" onPress={() => ask("locale", locale() === LOCALES[0] ? LOCALES[1] : LOCALES[0])} label={t("menu.language")}>{t("menu.language")}</Button>
          </View>
        </View>
      </SafeFrame>
    </View>
  );
}

function GarageMenu(props: { world: World }) {
  const { world } = props;
  const s = stores(world);
  const cars = useStore(s.cars);
  const picked = useStore(s.garageCar);
  const ready = useStore(s.garageReady);
  const ask = (action: string, value: string) => og.input.intent(world, UiAction, { action, value });
  return (
    <View class={`absolute inset-0 pointer-events-auto ${screens.transitionClass("garage")}`} modal focusGroup="stop" focusMemory onAction={{ back: () => ask("garage", "leave") }}>
      <SafeFrame class="justify-end">
        <View class="flex-col items-start gap-y-3 ms-6 mb-6 p-6 w-pane-sm bg-layer-1/90 rounded-panel border border-border">
          <Text role="heading" level={1} class="text-3xl font-bold tracking-[0.1em] uppercase text-fg">{t("garage.title")}</Text>
          <Show when={ready()} fallback={<Text class="text-sm text-fg-muted">{t("garage.loading")}</Text>}>
            <Text class="text-sm text-fg-muted">{t("garage.driving", { car: t(`cars.${picked()}`) })}</Text>
            <View class="flex-row gap-x-3">
              <For each={cars()}>
                {(car: () => { id: string; name: string }) => <Button id={`pick-${car().id}`} variant={car().id === picked() ? "primary" : "outline"} size="md" onPress={() => ask("pick", car().id)} label={t(car().name)}>{t(car().name)}</Button>}
              </For>
            </View>
          </Show>
          <Button id="garage-back" variant="ghost" size="md" autofocus onPress={() => ask("garage", "leave")} label={t("garage.back")}>{t("garage.back")}</Button>
        </View>
      </SafeFrame>
    </View>
  );
}

function Results(props: { world: World }) {
  const { world } = props;
  const s = stores(world);
  const place = useStore(s.place);
  const total = useStore(s.total);
  const raceBest = useStore(s.raceBest);
  const rank = useStore(s.rank);
  const ask = (action: string) => og.input.intent(world, UiAction, { action, value: "" });
  return (
    <View class={`absolute inset-0 pointer-events-auto ${screens.transitionClass("results")}`} modal focusGroup="stop" focusMemory>
      <SafeFrame class="justify-end">
        <View class="flex-col items-start gap-y-3 ms-6 mb-6 p-6 w-pane-sm bg-layer-1/90 rounded-panel border border-border">
          <Text role="heading" level={1} class="text-4xl font-bold tracking-[0.1em] uppercase text-fg">{place() === 1 ? t("results.won") : t("results.second")}</Text>
          <Text class="text-lg font-mono text-fg">{t("results.total", { time: lapTime(total()) })}</Text>
          <Text class="text-lg font-mono text-fg">{t("results.bestLap", { time: lapTime(raceBest()) })}</Text>
          <Show when={rank() > 0}>
            <Text class="text-sm text-amber-200">{t("results.rank", { rank: rank() })}</Text>
          </Show>
          <MenuList wrap label={t("results.won")} class="w-full pt-2">
            <MenuEntry id="again" label={t("results.again")} size="md" autofocus onPress={() => ask("again")} />
            <MenuEntry id="title" label={t("results.toTitle")} size="md" minor onPress={() => ask("newgame")} />
          </MenuList>
        </View>
      </SafeFrame>
    </View>
  );
}

export function mountUi(world: World): void {
  const stackStore = screens.stores(world).stack;
  const play = () => og.input.intent(world, UiAction, { action: "show", value: "playing" });
  const toTitle = () => og.input.intent(world, UiAction, { action: "newgame", value: "" });

  mount(world, () => (
    <Show when={useStore(stackStore)().at(-1) === "playing"}>
      <Hud world={world} />
    </Show>
  ), {}, { layer: "hud" });

  mount(world, () => {
    const stack = useStore(stackStore);
    const view = () => stack().at(-1) ?? "title";
    return (
      <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label={t("game.title")}>
        <Show when={view() === "title"}>
          <Title world={world} />
        </Show>
        <Show when={view() === "results"}>
          <Results world={world} />
        </Show>
        <Show when={view() === "garage"}>
          <GarageMenu world={world} />
        </Show>
        <Show when={view() === "paused"}>
          <View class={`absolute inset-0 bg-[#0b0d12]/80 backdrop-blur-md pointer-events-auto ${screens.transitionClass("paused")}`} modal focusGroup="stop" focusMemory onAction={{ back: play, start: play }}>
            <SafeFrame class="justify-center">
              <View class="flex-col items-start gap-y-6 ms-6 p-6 w-pane-xs bg-layer-1 rounded-panel border border-border">
                <Text role="heading" level={1} class="text-3xl font-bold tracking-[0.12em] uppercase text-fg">{t("shell.paused")}</Text>
                <MenuList wrap label={t("shell.paused")} class="w-full">
                  <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
                  <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={toTitle} />
                </MenuList>
              </View>
            </SafeFrame>
          </View>
        </Show>
      </View>
    );
  }, {}, { layer: "menu" });
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "", locale: og.i18n.locale(world).active };
}
