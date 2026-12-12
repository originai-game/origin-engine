import { og, type World } from "@origingame/engine";
import { Image, Path, Show, Text, View, createSignal, mount, t, useRead, useResource } from "@origingame/engine/ui";
import { Confirm, MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { ExploreHud } from "./hud.tsx";
import { Keeping, foundJournal, startJournal } from "./journal.ts";
import { newJourney } from "./restart.ts";
import { Expedition } from "./shrines.ts";
import "../content/strings/game.en.ts";

function windRose() {
  return <Path d="M 10 0 L 12 8 L 20 10 L 12 12 L 10 20 L 8 12 L 0 10 L 8 8 Z M 10 4 L 10 10 L 16 10 L 10 10 L 10 16 L 10 10 L 4 10 L 10 10 Z" viewBox={[20, 20]} class="size-5 fill-amber-100 stroke-cyan-200 stroke-[0.6]" />;
}

/** The screens: the title, play, and the pause menu that holds the world on Escape or the gamepad's Start. */
export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: {
    title: { world: "run", maps: ["menu"], mix: null },
    playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: true },
    paused: { maps: ["menu"], mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
  },
  pause: { from: "playing", open: "paused" },
});

export function startUi(world: World) {
  // The reach's skin: sea-glass cyan for what the player acts on, the deep water for scrims and panels.
  og.ui.configure(world, {
    unitScale: 0,
    theme: { colors: { accent: "#67e8f9", "accent-hover": "#a5f3fc", "accent-active": "#22d3ee", "accent-fg": "#04202a", "accent-ink": "#a5f3fc", shade: "#061018", "layer-1": "#0a1924" } },
  });
  og.i18n.setLocale(world, "en");
  screens.start(world);
}

export function mountUi(world: World) {
  const play = () => screens.request(world, "go", "playing");
  const toTitle = () => screens.request(world, "go", "title");

  mount(
    world,
    () => {
      const screen = useScreen(screens);
      return (
        <Show when={screen() === "playing"}>
          <ExploreHud />
        </Show>
      );
    },
    {},
    { layer: "hud" },
  );

  mount(
    world,
    () => {
      const journal = useRead(foundJournal);
      const keeping = useResource(Keeping);
      const replacing = createSignal(false);
      const expedition = useResource(Expedition);
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label="Vaelen Reach">
          <Screen
            stack={screens}
            name="title"
            class="justify-center"
            backdrop={() => (
              <>
                <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
                <View class="absolute inset-0 bg-gradient-to-r from-shade/92 via-shade/56 to-transparent" />
                <View class="absolute inset-0 bg-gradient-to-t from-shade/86 via-transparent to-shade/32" />
              </>
            )}
          >
            <View class="flex-col items-start gap-y-5 max-w-xl ps-6">
              <View class="flex-row items-center gap-x-3">
                <View class="w-10 h-px bg-gradient-to-r from-cyan-300/95 to-teal-400/20" />
                <Text class="font-sans text-xs font-semibold tracking-[0.26em] uppercase text-cyan-200/95 text-shadow-sm">
                  {t("world.quest.title")}
                </Text>
              </View>
              <Text
                role="heading"
                level={1}
                class="font-title text-6xl leading-none tracking-[0.14em] uppercase bg-gradient-to-b from-white via-sky-50 to-cyan-200 bg-clip-text text-transparent text-shadow-lg"
              >
                Vaelen Reach
              </Text>
              <Show when={journal()}>
                <Text class="font-sans text-sm text-amber-200/95 text-shadow-sm">{t("world.journal", { kindled: journal()?.kindled ?? 0 })}</Text>
              </Show>
              <Show when={keeping()?.readFailed}>
                <Text class="text-sm text-amber-100 text-shadow-md">{t("world.readFailed")}</Text>
              </Show>
              <MenuList label={t("world.title")} class="w-64" marker={windRose}>
                <MenuEntry id="embark" autofocus disabled={!keeping()?.looked && !keeping()?.readFailed}
                  onPress={() => keeping()?.readFailed ? startJournal(world) : play()}
                  label={keeping()?.readFailed ? t("world.retry") : !keeping()?.looked ? t("world.reading") : journal() ? t("shell.continue") : t("shell.newGame")} />
              </MenuList>
            </View>
          </Screen>

          <Screen stack={screens} name="paused" scrim class="flex-col justify-center items-start ps-8 gap-y-7" onBack={play}>
            <View class={replacing() ? "gap-y-2 opacity-0" : "gap-y-2"}>
              <Text class="text-xs tracking-widest uppercase text-cyan-200">{t("shell.paused")}</Text>
              <Text role="heading" level={1} class="font-title text-4xl leading-none tracking-[0.14em] uppercase text-fg-strong text-shadow-lg">{t("world.title")}</Text>
              <Text class="font-title text-amber-100">{t("world.journal", { kindled: expedition()?.kindledCount ?? 0 })}</Text>
            </View>
            <MenuList wrap label={t("shell.paused")} marker={windRose} class={replacing() ? "opacity-0" : ""}>
              <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
              <MenuEntry id="new-journey" label={t("world.newJourney")} size="md" minor disabled={!keeping()?.looked} onPress={() => replacing.set(true)} />
              <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={toTitle} />
            </MenuList>
            <Confirm id="replace-journal" open={replacing()} danger question={t("world.replace")} detail={t("world.replaceDetail")}
              confirmLabel={t("world.newJourney")} cancelLabel={t("shell.cancel")}
              onCancel={() => replacing.set(false)} onConfirm={() => { replacing.set(false); newJourney(world); }} />
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
