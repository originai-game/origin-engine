// The screens: the title, the farm in play and the pause menu
// (defineScreenStack), the `show` command that moves between them, and
// the language (src/locale.ts). Back to
// the title starts the farm afresh (src/restart.ts).
import { og, type World } from "@origingame/engine";
import { Show, Text, View, mount, t } from "@origingame/engine/ui";
import { MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { FarmHud } from "./hud.tsx";
import { must, type Command } from "./state.ts";

/** The screens: the title, play, and the pause menu that holds the world on Escape or the gamepad's Start. */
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

export function startUi(world: World): void {
  // The farm's skin: dusk purple grounds, lamp-gold accent, cream text.
  og.ui.configure(world, {
    theme: {
      radius: { panel: 3, control: 3 },
      colors: {
        shade: "#120c1c", "layer-1": "#1b1424", "layer-2": "#2a2038",
        fg: "#fff1d0", "fg-strong": "#fff7e6", "fg-soft": "#f0e2c4", "fg-muted": "#d9cfe6", "fg-subtle": "#a99bbd",
        accent: "#e8b45a", "accent-hover": "#f3c877", "accent-active": "#d39a3c", "accent-fg": "#1b1206", "accent-ink": "#ffd77a",
      },
    },
  });
  screens.start(world);
}

export const uiCommands: Record<string, Command> = {
  show: { ...screens.commandHelp.show, run: screens.commands.show },
};

/** The HUD in play, and the title and pause menus. */
export function mountUi(world: World, restart: (world: World) => void): void {
  const play = () => screens.request(world, "go", "playing");
  mount(
    world,
    () => {
      const screen = useScreen(screens);
      return (
        <Show when={screen() === "playing"}>
          <FarmHud />
        </Show>
      );
    },
    {},
    { layer: "hud" },
  );
  mount(
    world,
    () => {
      return (
        <View class="absolute inset-0 pointer-events-none" focusGroup="wrap" focusMemory label={t("farm.title")}>
          <Screen
            stack={screens}
            name="title"
            class="flex-col justify-end items-start px-14 pb-14 gap-y-6"
            backdrop={() => <View class="absolute inset-0 bg-gradient-to-t from-shade/95 via-shade/55 to-shade/10" />}
          >
            <View class="flex-col gap-y-3 max-w-lg">
              <Text role="heading" level={1} class="text-5xl font-semibold tracking-wide text-fg-strong text-shadow-lg">{t("farm.title")}</Text>
              <Text class="text-sm leading-relaxed text-fg-muted text-shadow-sm">{t("farm.premise")}</Text>
            </View>
            <MenuList wrap label={t("farm.title")}>
              <MenuEntry id="play" label={t("farm.play")} autofocus onPress={play} />
            </MenuList>
          </Screen>
          <Screen stack={screens} name="paused" scrim class="flex-col justify-center items-start px-14 gap-y-8" onBack={play}>
            <Text role="heading" level={1} class="text-4xl font-semibold tracking-wide text-fg-strong">{t("farm.paused")}</Text>
            <MenuList wrap label={t("farm.paused")}>
              <MenuEntry id="resume" label={t("farm.resume")} size="md" autofocus onPress={play} />
              <MenuEntry id="title" label={t("farm.toTitle")} size="md" minor onPress={() => restart(world)} />
            </MenuList>
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
