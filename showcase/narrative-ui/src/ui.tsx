import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useStore } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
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
        <NarrativeHud />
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
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label="The Archivist's Study">
          <Show when={view() === "title"}>
            <View class={`absolute inset-0 pointer-events-auto ${screens.transitionClass("title")}`} modal focusGroup="stop" focusMemory>
              <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
              <View class="absolute inset-0 bg-gradient-to-r from-[#090604]/96 via-[#0d0906]/72 to-[#0b0806]/20" />
              <View class="absolute inset-0 bg-gradient-to-t from-[#080504]/90 via-transparent to-[#090605]/45" />
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-5 max-w-xl ps-6">
                  <View class="flex-row items-center gap-x-3">
                    <View class="w-10 h-px bg-gradient-to-r from-amber-300/90 to-amber-500/20" />
                    <Text class="font-title text-xs tracking-[0.28em] uppercase text-amber-300/95 text-shadow-sm">
                      {t("story.chapter.1")}
                    </Text>
                  </View>
                  <Text
                    role="heading"
                    level={1}
                    class="font-title text-5xl leading-[1.1] tracking-[0.07em] uppercase bg-gradient-to-b from-[#fff9eb] via-[#f5dcab] to-[#c9974c] bg-clip-text text-transparent text-shadow-lg"
                  >
                    The Archivist's Study
                  </Text>
                  <Text class="font-serif text-base leading-relaxed text-amber-100/85 max-w-md text-shadow-sm">
                    An antique ledger, a broken crimson seal, and a midnight audit where every line of ink holds a confession.
                  </Text>
                  <View class="pt-3 flex-row items-center gap-x-4">
                    <Button
                      variant="primary"
                      size="lg"
                      autofocus
                      onPress={play}
                      label={t("shell.newGame")}
                      class="bg-gradient-to-b from-amber-500 to-amber-700 hover:from-amber-400 hover:to-amber-600 border border-amber-200/60 surface-rim surface-filigree px-9 py-3 rounded-sm shadow-raise hover:shadow-raise-hover"
                    >
                      <Text class="font-title text-sm font-bold tracking-[0.18em] uppercase text-[#140c05] text-trim">
                        {t("shell.newGame")}
                      </Text>
                    </Button>
                  </View>
                </View>
              </SafeFrame>
            </View>
          </Show>

          <Show when={view() === "paused"}>
            <View
              class={`absolute inset-0 bg-[#090604]/80 backdrop-blur-md backdrop-saturate-125 pointer-events-auto ${screens.transitionClass("paused")}`}
              modal
              focusGroup="stop"
              focusMemory
              onAction={{ back: play, start: play }}
            >
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-6 ms-6 p-6 w-pane-xs rounded-sm bg-[#120c08]/88 border border-amber-200/22 border-t-amber-300/45 surface-grain surface-filigree surface-rim shadow-float">
                  <View class="flex-col gap-y-2">
                    <View class="w-10 h-px bg-amber-400/75" />
                    <Text role="heading" level={1} class="font-title text-3xl tracking-[0.14em] uppercase text-amber-50 text-shadow-sm">
                      {t("shell.paused")}
                    </Text>
                  </View>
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
    },
    {},
    { layer: "menu" },
  );
}
