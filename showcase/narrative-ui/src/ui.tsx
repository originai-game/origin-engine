import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Show, Text, View, mount, packClass, t, useStore } from "@origingame/engine/ui";
import { Button, HudStage, MenuEntry, MenuList, ScreenHold, ScreenStage, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { Wordmark } from "@origingame/engine/ui/game";
import { NarrativeHud } from "./hud.tsx";
import "../content/strings/game.en.ts";
import "../content/strings/game.ar.ts";
import "../content/strings/game.zh-CN.ts";

export const STUDY_LOCALES = ["en", "ar", "zh-CN"] as const;
const UiAction = defineEvent("UiAction", { action: str(16), value: str(32) });

const MENU = ["menu"];
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: false },
  paused: { maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};

export const screens = defineScreenStack<string>({ id: "ui", state: "session", initial: "title", screens: rules });
export const gameStates = screens.states;

/** UI-session-only stores for the narrative drawer & active locale. */
export function narrativeUiStores(world: World) {
  const scope = og.ui.scope(world, "narrative-ui");
  return {
    scope,
    drawerOpen: scope.writable("drawerOpen", false),
    activeTab: scope.writable("activeTab", "clues"),
    selectedEntry: scope.writable("selectedEntry", ""),
    language: scope.writable("language", "en"),
  };
}

export function setStudyLocale(world: World, lang: string) {
  if (!STUDY_LOCALES.includes(lang as (typeof STUDY_LOCALES)[number])) return;
  og.i18n.setLocale(world, lang);
  narrativeUiStores(world).language.set(lang);
}

export const gameCommands = {
  show: (world: World, [view = "playing"]: readonly string[]) => {
    if (!(view in rules)) throw new Error(`Unknown screen: ${view}`);
    og.input.intent(world, UiAction, { action: "show", value: view });
  },
};

export function startUi(world: World) {
  og.ui.configure(world, { unitScale: 0 });
  setStudyLocale(world, "en");
  og.input.defineAction(world, { name: "session.pause", kind: "button", actionMap: "session", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] });
  screens.go(world, "title");
}

export const UiRouter = defineSystem(
  "UiRouter",
  { reads: [UiAction], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _t, world) => {
    screens.sync(world);
    if (screens.top(world) === "playing") {
      if (og.input.isActionJustPressed(world, "session.pause")) screens.push(world, "paused");
      if (og.input.isActionJustPressed(world, "journal")) {
        const ui = narrativeUiStores(world);
        ui.drawerOpen.set(!ui.scope.get(ui.drawerOpen));
      }
      if (og.input.isActionJustPressed(world, "locale_cycle")) {
        const ui = narrativeUiStores(world);
        const cur = ui.scope.get(ui.language);
        const idx = STUDY_LOCALES.indexOf(cur as (typeof STUDY_LOCALES)[number]);
        setStudyLocale(world, STUDY_LOCALES[(idx + 1) % STUDY_LOCALES.length]!);
      }
    }
    for (const { action, value } of world.events(UiAction)) {
      if (action === "show") screens.go(world, value);
      else if (action === "resume") screens.go(world, "playing");
    }
  },
);

export function mountUi(world: World) {
  const stackStore = screens.stores(world).stack;
  const play = () => og.input.intent(world, UiAction, { action: "show", value: "playing" });
  const toTitle = () => og.input.intent(world, UiAction, { action: "show", value: "title" });
  mount(
    world,
    () => (
      <Show when={useStore(stackStore)().at(-1) === "playing"}>
        <HudStage>
          <NarrativeHud />
        </HudStage>
      </Show>
    ),
    {},
    { layer: "hud" },
  );
  mount(
    world,
    () => {
      const stack = useStore(stackStore);
      const view = () => stack().at(-1) ?? "title";
      return (
        <View class="absolute inset-0 overflow-hidden" focusGroup="wrap" focusMemory label="The Archivist's Study">
          <Show when={stack().includes("playing") && view() !== "playing"}>
            <ScreenHold />
          </Show>
          <Show when={view() === "title"}>
            <View class="absolute inset-0" modal focusGroup="stop" focusMemory>
              <ScreenStage screen="title" keyArt="scene" veil="side" mainClass="items-start justify-center gap-y-2xl">
                <Wordmark name="The Archivist's Study" tagline={t("story.chapter.1")} align="start" size="hero" />
                <Button variant="primary" size="lg" autofocus onPress={play} label={t("shell.newGame")}>
                  <Text>{t("shell.newGame")}</Text>
                </Button>
              </ScreenStage>
            </View>
          </Show>
          <Show when={view() === "paused"}>
            <View class="absolute inset-0" modal focusGroup="stop" focusMemory>
              <ScreenStage screen="paused" veil="side" mainClass="items-start justify-center gap-y-xl" onAction={{ back: play, start: play }}>
                <Text role="heading" level={1} class={`text-display-xl ${packClass("Screen", "heading")}`}>{t("shell.paused")}</Text>
                <MenuList wrap label={t("shell.paused")}>
                  <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
                  <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={toTitle} />
                </MenuList>
              </ScreenStage>
            </View>
          </Show>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
