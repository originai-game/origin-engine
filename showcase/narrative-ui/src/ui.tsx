import { og, defineSystem, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useStore } from "@origingame/engine/ui";
import { Button, Confirm, MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { Cutscene, setCutscenePaused } from "./cutscene.ts";
import { NarrativeHud } from "./hud.tsx";
import { savedCaseStore } from "./save.ts";
import { SettingsPage } from "./settings.tsx";
import { Investigation, StudyRequest } from "./state.ts";
import { setFlowPaused } from "./story.ts";

/** The screens: the title, the study, and the pause menu that holds the world on Escape or the gamepad's Start. */
export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: {
    title: { world: "run", maps: ["menu"], mix: null },
    playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: false },
    paused: { maps: ["menu"], mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
  },
  pause: { from: "playing", open: "paused" },
});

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

export function startUi(world: World): void {
  // The study's skin: the scrims take the room's dark, the panels its walnut.
  og.ui.configure(world, { unitScale: 0, theme: { radius: { panel: 2, control: 2 }, colors: { shade: "#090604", "layer-1": "#120c08", fg: "#fffbeb", "fg-strong": "#fffbeb", "fg-soft": "#fef3c7", "fg-muted": "#fde68a", "accent-ink": "#fcd34d" } } });
  screens.start(world);
}

/**
 * The study's own part in its screens, after the stack's router: the folio and the action
 * wheel from their keys, play on a continued case, and the flow and cutscene held while a
 * menu covers the study.
 */
export const StudyShell = defineSystem(
  "StudyShell",
  { reads: [StudyRequest], writes: [StudyRequest, og.AudioSource, og.AudioSnapshot, og.PointerLock, og.Timeline], access: { resources: [Investigation], resourcesWrite: [Cutscene] } },
  (_q, _t, world) => {
    const ui = narrativeUiStores(world);
    if (screens.top(world) === "playing") {
      if (og.input.isActionJustPressed(world, "journal")) {
        const open = !ui.scope.get(ui.drawerOpen);
        ui.drawerOpen.set(open);
        if (open) world.emit(StudyRequest, { action: "journal", value: "" });
      }
    }
    // A pick closes the wheel even while its key is still held.
    if (screens.top(world) !== "playing" || !og.input.isActionDown(world, "wheel")) ui.wheelOpen.set(false);
    else if (og.input.isActionJustPressed(world, "wheel")) ui.wheelOpen.set(true);
    for (const { action, value } of world.events(StudyRequest)) {
      if (action === "continue") screens.go(world, "playing");
    }
    const covered = screens.top(world) !== "playing";
    setFlowPaused(world, covered && screens.top(world) === "paused");
    setCutscenePaused(world, covered);
  },
);

export function mountUi(world: World): void {
  const ui = narrativeUiStores(world);
  const savedCase = savedCaseStore(world);
  const play = () => screens.request(world, "go", "playing");
  const toTitle = () => {
    ui.quitOpen.set(false);
    screens.request(world, "go", "title");
  };

  mount(
    world,
    () => {
      const screen = useScreen(screens);
      return (
        <Show when={screen() === "playing"}>
          <NarrativeHud ui={ui} />
        </Show>
      );
    },
    {},
    { layer: "hud" },
  );

  mount(
    world,
    () => {
      const saved = useStore(savedCase);
      const quitOpen = useStore(ui.quitOpen);
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label={t("study.title")}>
          <Screen
            stack={screens}
            name="title"
            class="justify-center"
            backdrop={() => (
              <>
                <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
                <View class="absolute inset-0 bg-gradient-to-r from-shade/96 via-shade/72 to-shade/20" />
                <View class="absolute inset-0 bg-gradient-to-t from-shade/90 via-transparent to-shade/45" />
              </>
            )}
          >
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
          </Screen>

          <Screen stack={screens} name="paused" scrim class="flex-col justify-center items-start ps-8 gap-y-7" onBack={play}>
            <Text role="heading" level={1} class="font-title text-4xl leading-none tracking-[0.14em] uppercase text-amber-50 text-shadow-lg">{t("shell.paused")}</Text>
            <MenuList wrap label={t("shell.paused")}>
              <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
              <MenuEntry id="settings" label={t("shell.settings")} size="md" onPress={() => ui.settingsOpen.set(true)} />
              <MenuEntry id="rewind" label={t("shell.rewind")} size="md" onPress={() => { request(world, "rewind"); play(); }} />
              <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={() => ui.quitOpen.set(true)} />
            </MenuList>
          </Screen>
          <Confirm
            id="quit-confirm"
            open={quitOpen()}
            question={t("shell.quitToMenu")}
            detail={t("shell.quitToMenu.about")}
            confirmLabel={t("shell.quitToMenu.confirm")}
            cancelLabel={t("shell.cancel")}
            danger
            onConfirm={toTitle}
            onCancel={() => ui.quitOpen.set(false)}
          />
          <SettingsPage ui={ui} />
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
