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
            <View class="absolute inset-0 pointer-events-auto" modal focusGroup="stop" focusMemory>
              <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
              <View class="absolute inset-0 bg-gradient-to-r from-[#0b0806]/95 via-[#0d0907]/70 to-[#0b0806]/25" />
              <View class="absolute inset-0 bg-gradient-to-t from-[#090605]/85 via-transparent to-[#090605]/40" />
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-5 max-w-xl ps-6">
                  <View class="flex-row items-center gap-x-3">
                    <View class="w-8 h-px bg-amber-400/75" />
                    <Text class="font-title text-xs tracking-[0.26em] uppercase text-amber-300/90">
                      {t("story.chapter.1")}
                    </Text>
                  </View>
                  <Text role="heading" level={1} class="font-title text-5xl leading-tight tracking-[0.08em] uppercase text-amber-50">
                    The Archivist's Study
                  </Text>
                  <Text class="font-serif text-base leading-relaxed text-amber-100/80 max-w-md">
                    An antique ledger, a broken crimson seal, and a midnight audit where every line of ink holds a confession.
                  </Text>
                  <View class="pt-3 flex-row items-center gap-x-4">
                    <Button
                      variant="primary"
                      size="lg"
                      autofocus
                      onPress={play}
                      label={t("shell.newGame")}
                      class="bg-amber-600/95 hover:bg-amber-500 border border-amber-300/50 text-[#120b05] font-title tracking-[0.16em] uppercase px-8 py-3 rounded-sm shadow-float"
                    >
                      <Text class="font-title text-sm font-bold tracking-[0.16em] uppercase text-[#120b05]">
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
              class="absolute inset-0 bg-[#0a0705]/78 backdrop-blur-md pointer-events-auto"
              modal
              focusGroup="stop"
              focusMemory
              onAction={{ back: play, start: play }}
            >
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-6 ps-6 w-pane-xs">
                  <View class="flex-col gap-y-2">
                    <View class="w-10 h-px bg-amber-400/70" />
                    <Text role="heading" level={1} class="font-title text-4xl tracking-[0.12em] uppercase text-amber-50">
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
