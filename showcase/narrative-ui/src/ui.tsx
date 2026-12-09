import { og, defineSystem, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useStore } from "@origingame/engine/ui";
import { Button, Dialog, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { Cutscene, setCutscenePaused } from "./cutscene.ts";
import { NarrativeHud } from "./hud.tsx";
import { savedCaseStore } from "./save.ts";
import { SettingsDialog } from "./settings.tsx";
import { Investigation, StudyRequest } from "./state.ts";
import { setFlowPaused } from "./story.ts";

const MENU = ["menu"];
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: false },
  paused: { maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};

const screens = defineScreenStack<string>({ id: "ui", state: "session", initial: "title", screens: rules });
export const gameStates = screens.states;

/** UI-only state of the study's screens: the folio drawer, its tab and selection, open dialogs, the action wheel. */
export type NarrativeUiStores = ReturnType<typeof narrativeUiStores>;

export function narrativeUiStores(world: World) {
  const scope = og.ui.scope(world, "narrative-ui");
  return {
    scope,
    drawerOpen: scope.writable("drawerOpen", false),
    activeTab: scope.writable("activeTab", "clues"),
    selectedEntry: scope.writable("selectedEntry", { id: "", source: "" }),
    settingsOpen: scope.writable("settingsOpen", false),
    quitOpen: scope.writable("quitOpen", false),
    wheelOpen: scope.writable("wheelOpen", false),
  };
}

/** Sends a request to the world through the recorded input path. */
export function request(world: World, action: string, value = ""): void {
  og.input.intent(world, StudyRequest, { action, value });
}

export const gameCommands = {
  show: (world: World, [view = "playing"]: readonly string[]) => {
    if (!(view in rules)) throw new Error(`Unknown screen: ${view}`);
    request(world, "show", view);
  },
};

export function startUi(world: World): void {
  og.ui.configure(world, { unitScale: 0 });
  og.input.defineAction(world, { name: "session.pause", kind: "button", actionMap: "session", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] });
  screens.go(world, "title");
}

/**
 * Drives the screens: pause, the folio and the action wheel from their keys, the screens the
 * UI asks for, and the flow and cutscene held while a menu covers the study.
 */
export const UiRouter = defineSystem(
  "UiRouter",
  { reads: [StudyRequest], writes: [StudyRequest, og.AudioSource, og.AudioSnapshot, og.PointerLock, og.Timeline], access: { resources: [Investigation], resourcesWrite: [Cutscene] } },
  (_q, _t, world) => {
    screens.sync(world);
    const ui = narrativeUiStores(world);
    if (screens.top(world) === "playing") {
      if (og.input.isActionJustPressed(world, "session.pause")) screens.push(world, "paused");
      if (og.input.isActionJustPressed(world, "journal")) {
        const open = !ui.scope.get(ui.drawerOpen);
        ui.drawerOpen.set(open);
        if (open) world.emit(StudyRequest, { action: "journal", value: "" });
      }
      ui.wheelOpen.set(og.input.isActionDown(world, "wheel"));
    }
    for (const { action, value } of world.events(StudyRequest)) {
      if (action === "show" || action === "continue") screens.go(world, action === "show" ? value : "playing");
    }
    const covered = screens.top(world) !== "playing";
    setFlowPaused(world, covered && screens.top(world) === "paused");
    setCutscenePaused(world, covered);
  },
);

export function mountUi(world: World): void {
  const stackStore = screens.stores(world).stack;
  const ui = narrativeUiStores(world);
  const savedCase = savedCaseStore(world);
  const play = () => request(world, "show", "playing");
  const toTitle = () => {
    ui.quitOpen.set(false);
    request(world, "show", "title");
  };

  mount(
    world,
    () => (
      <Show when={useStore(stackStore)().at(-1) === "playing"}>
        <NarrativeHud ui={ui} />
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
      const saved = useStore(savedCase);
      const quitOpen = useStore(ui.quitOpen);
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label={t("study.title")}>
          <Show when={view() === "title"}>
            <View class={`absolute inset-0 pointer-events-auto ${screens.transitionClass("title")}`} modal focusGroup="stop" focusMemory>
              <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
              <View class="absolute inset-0 bg-gradient-to-r from-[#090604]/96 via-[#0d0906]/72 to-[#0b0806]/20" />
              <View class="absolute inset-0 bg-gradient-to-t from-[#080504]/90 via-transparent to-[#090605]/45" />
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-5 max-w-xl ps-6">
                  <View class="flex-row items-center gap-x-3">
                    <View class="w-10 h-px bg-gradient-to-r from-amber-300/90 to-amber-500/20" />
                    <Text class="font-title text-xs tracking-[0.28em] uppercase text-amber-300/95 text-shadow-sm">{t("story.chapter.1")}</Text>
                  </View>
                  <Text
                    role="heading"
                    level={1}
                    class="font-title text-5xl leading-[1.1] tracking-[0.07em] uppercase bg-gradient-to-b from-[#fff9eb] via-[#f5dcab] to-[#c9974c] bg-clip-text text-transparent text-shadow-lg text-start"
                  >
                    {t("study.title")}
                  </Text>
                  <Text class="font-serif text-base leading-relaxed text-amber-100/85 max-w-md text-shadow-sm text-start">{t("study.tagline")}</Text>
                  <View class="pt-3 flex-row items-center gap-x-4">
                    <Button
                      id="new-investigation"
                      variant="primary"
                      size="lg"
                      autofocus
                      onPress={play}
                      label={t("shell.newGame")}
                      class="bg-gradient-to-b from-amber-500 to-amber-700 hover:from-amber-400 hover:to-amber-600 border border-amber-200/60 surface-rim surface-filigree px-9 py-3 rounded-sm shadow-raise hover:shadow-raise-hover"
                    >
                      <Text class="font-title text-sm font-bold tracking-[0.18em] uppercase text-[#140c05] text-trim">{t("shell.newGame")}</Text>
                    </Button>
                    <Show when={saved() !== null}>
                      <Button id="continue-case" variant="neutral" size="lg" onPress={() => request(world, "continue")} label={t("shell.continue")} class="bg-[#221810]/92 border border-amber-300/45 px-7 py-3 rounded-sm">
                        <View class="flex-col items-start">
                          <Text class="font-title text-sm tracking-[0.16em] uppercase text-amber-100 text-trim">{t("shell.continue")}</Text>
                          <Text class="font-sans text-[11px] text-amber-200/75">
                            {t("shell.continue.about", { clues: saved()?.clues ?? 0, node: t(`story.node.${(saved()?.node ?? "arrival").replace(/_.*$/, "")}`) })}
                          </Text>
                        </View>
                      </Button>
                    </Show>
                    <Button id="title-settings" variant="ghost" size="lg" onPress={() => ui.settingsOpen.set(true)} label={t("shell.settings")}>
                      <Text class="font-title text-sm tracking-[0.16em] uppercase text-amber-100/90 text-trim">{t("shell.settings")}</Text>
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
                    <Text role="heading" level={1} class="font-title text-3xl tracking-[0.14em] uppercase text-amber-50 text-shadow-sm">{t("shell.paused")}</Text>
                  </View>
                  <MenuList wrap label={t("shell.paused")} class="w-full">
                    <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
                    <MenuEntry id="settings" label={t("shell.settings")} size="md" onPress={() => ui.settingsOpen.set(true)} />
                    <MenuEntry id="rewind" label={t("shell.rewind")} size="md" onPress={() => { request(world, "rewind"); play(); }} />
                    <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={() => ui.quitOpen.set(true)} />
                  </MenuList>
                </View>
              </SafeFrame>
              <Dialog
                id="quit-dialog"
                open={quitOpen()}
                onClose={() => ui.quitOpen.set(false)}
                title={t("shell.quitToMenu")}
                description={t("shell.quitToMenu.about")}
                role="alertdialog"
                size="sm"
                confirmLabel={t("shell.quitToMenu.confirm")}
                confirmVariant="danger"
                onConfirm={toTitle}
              />
            </View>
          </Show>
          <SettingsDialog ui={ui} />
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
