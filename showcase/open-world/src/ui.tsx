import { og, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useRead } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, Panel, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { ExploreHud } from "./hud.tsx";
import { foundJournal } from "./journal.ts";
import { newJourney } from "./restart.ts";
import "../content/strings/game.en.ts";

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
  const afresh = () => newJourney(world);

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
              <Text class="font-sans text-base leading-relaxed text-sky-100/90 max-w-md text-shadow-sm">
                Chart the windswept coastal highlands, glide across the sea cliffs, and rekindle the three ancient wayshrines.
              </Text>
              <Show when={journal()}>
                <Text class="font-sans text-sm text-amber-200/95 text-shadow-sm">{t("world.journal", { kindled: journal()?.kindled ?? 0 })}</Text>
              </Show>
              <View class="pt-3">
                <Button variant="primary" size="lg" autofocus onPress={play} label={journal() ? t("shell.continue") : t("shell.newGame")} class="corner-cut surface-rim px-9">
                  <Text class="font-title text-sm font-bold tracking-[0.18em] uppercase text-accent-fg text-trim">{journal() ? t("shell.continue") : t("shell.newGame")}</Text>
                </Button>
              </View>
            </View>
          </Screen>

          <Screen stack={screens} name="paused" scrim class="justify-center" onBack={play}>
            <Panel title={t("shell.paused")} level={1} size="xs" class="items-start gap-y-6 ms-6" titleClass="font-title text-3xl tracking-[0.14em] uppercase text-fg-strong">
              <MenuList wrap label={t("shell.paused")} class="w-full">
                <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
                <MenuEntry id="new-journey" label={t("world.newJourney")} size="md" minor onPress={afresh} />
                <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={toTitle} />
              </MenuList>
            </Panel>
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
