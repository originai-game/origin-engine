import { og, defineSystem, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useResource, useStore, useViewport } from "@origingame/engine/ui";
import { Confirm, MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { Cutscene, setCutscenePaused } from "./cutscene.ts";
import { NarrativeHud } from "./hud.tsx";
import { savedCaseStore } from "./save.ts";
import { SettingsPage } from "./settings.tsx";
import { Investigation, StudyChoice, StudyRequest } from "./state.ts";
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
  { reads: [StudyRequest], writes: [StudyChoice, StudyRequest, og.AudioSource, og.AudioSnapshot, og.PointerLock, og.Timeline], access: { resources: [Investigation], resourcesWrite: [Cutscene] } },
  (_q, _t, world) => {
    const ui = narrativeUiStores(world);
    const playing = screens.top(world) === "playing";
    const settings = ui.scope.get(ui.settingsOpen);
    if (playing && !settings && og.input.isActionJustPressed(world, "journal")) {
      const open = !ui.scope.get(ui.drawerOpen);
      ui.drawerOpen.set(open);
      if (open) world.emit(StudyRequest, { action: "journal", value: "" });
    }
    // A pick closes the wheel even while its key is still held.
    const reading = ui.scope.get(ui.drawerOpen);
    if (!playing || reading || settings || !og.input.isActionDown(world, "wheel")) ui.wheelOpen.set(false);
    else if (og.input.isActionJustPressed(world, "wheel")) ui.wheelOpen.set(true);
    const overlay = reading || settings || ui.scope.get(ui.wheelOpen);
    // Keys share the same requests as visible controls; a covered reply cannot be picked.
    if (playing && !overlay) {
      for (const action of ["skip", "replay", "advance"]) {
        if (og.input.isActionJustPressed(world, action)) world.emit(StudyRequest, { action, value: "" });
      }
      if (og.input.isActionJustPressed(world, "choice1")) world.emit(StudyChoice, { index: 0 });
      else if (og.input.isActionJustPressed(world, "choice2")) world.emit(StudyChoice, { index: 1 });
    }
    for (const { action } of world.events(StudyRequest)) {
      if (action === "continue") screens.go(world, "playing");
    }
    setFlowPaused(world, overlay || screens.top(world) === "paused");
    setCutscenePaused(world, overlay || screens.top(world) !== "playing");
  },
);

/** The half-title and the bookmark share the same gilt rule and chapter imprint. */
function Imprint(props: { title: string; compact: boolean }) {
  return (
    <View class="flex-col items-start gap-y-3">
      <View class="flex-row items-center gap-x-3">
        <View class="size-2 rotate-45 border border-[#e3bc7c]" />
        <Text class="font-title text-xs tracking-[0.18em] uppercase text-[#e3bc7c] text-shadow-sm">{t("story.chapter.1")}</Text>
      </View>
      <Text role="heading" level={1} class={`font-title ${props.compact ? "text-4xl" : "text-6xl"} leading-[1.1] tracking-wide text-start text-shadow-lg text-[#fff1cf]`}>
        {props.title}
      </Text>
      <View class="w-64 flex-row items-center gap-x-2">
        <View class="w-10 h-px bg-[#d5ad70]" />
        <View class="size-1.5 rotate-45 bg-[#d5ad70]" />
        <View class="flex-1 h-px bg-gradient-to-r rtl:bg-gradient-to-l from-[#d5ad70] to-transparent" />
      </View>
    </View>
  );
}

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
      const investigation = useResource(Investigation);
      const viewport = useViewport();
      const compact = () => viewport().height < 550 || viewport().width < 900;
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label={t("study.title")}>
          <Screen
            stack={screens}
            name="title"
            class="justify-center items-start ps-[7%]"
            backdrop={() => (
              <>
                <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
                <View class="absolute inset-0 bg-gradient-to-r rtl:bg-gradient-to-l from-shade/90 via-shade/55 to-transparent" />
                <View class="absolute inset-0 bg-gradient-to-t from-shade/70 to-transparent" />
              </>
            )}
          >
            <View class="w-[62%] max-w-xl mb-6">
              <Imprint title={t("study.title")} compact={compact()} />
            </View>
            <MenuList wrap label={t("study.title")} class="flex-row w-full items-start gap-x-2" itemClass="font-serif ps-5">
              <MenuEntry id="new-investigation" label={t("shell.newGame")} class="w-52" size="md" autofocus onPress={play} />
              <Show when={saved() !== null}>
                <MenuEntry id="continue-case" label={t("shell.continue")} class="w-64" size="md" onPress={() => request(world, "continue")}
                  line={t("shell.continue.about", { clues: saved()?.clues ?? 0, node: t(`story.node.${(saved()?.node ?? "arrival").replace(/_.*$/, "")}`) })} />
              </Show>
              <MenuEntry id="title-settings" label={t("shell.settings")} class="w-32" size="md" onPress={() => ui.settingsOpen.set(true)} />
            </MenuList>
          </Screen>

          <Screen stack={screens} name="paused" class="flex-col justify-center items-start ps-[7%] gap-y-3" onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-gradient-to-r rtl:bg-gradient-to-l from-shade/95 via-shade/75 to-shade/20" />}>
            <Imprint title={t(`story.node.${(investigation()?.currentNode ?? "arrival").replace(/_.*$/, "")}`)} compact={compact()} />
            <MenuList wrap label={t("shell.paused")} itemClass="font-serif">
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
