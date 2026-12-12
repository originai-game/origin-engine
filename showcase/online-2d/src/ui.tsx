// The screens: the title, the farm in play and the pause menu
// (defineScreenStack), the `show` command that moves between them, and
// the language (src/locale.ts). Back to
// the title starts the farm afresh (src/restart.ts).
import { og, type World } from "@origingame/engine";
import { Show, Text, View, mount, t } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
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
            class="justify-end"
            backdrop={() => <View class="absolute inset-0 bg-[#0e0a16]/55" />}
          >
            <View class="flex-col items-start gap-y-3 max-w-lg ms-8 mb-10 bg-[#1b1424]/92 border-2 border-[#e8b45a] rounded-sm px-6 py-5">
              <Text role="heading" level={1} class="text-4xl tracking-wide text-[#fff1d0]">{t("farm.title")}</Text>
              <Text class="text-sm leading-relaxed text-[#d9cfe6]">{t("farm.premise")}</Text>
              <Button variant="primary" size="lg" autofocus onPress={play} label={t("farm.play")}>{t("farm.play")}</Button>
            </View>
          </Screen>
          <Screen
            stack={screens}
            name="paused"
            class="items-center justify-center"
            onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-[#0d0916]/85" />}
          >
            <View class="flex-col items-center gap-y-4 bg-[#1b1424]/96 border-2 border-[#e8b45a] rounded-sm px-8 py-6 w-pane-xs">
              <Text role="heading" level={1} class="text-3xl text-[#fff1d0]">{t("farm.paused")}</Text>
              <MenuList wrap label={t("farm.paused")} class="w-full">
                <MenuEntry id="resume" label={t("farm.resume")} size="md" autofocus onPress={play} />
                <MenuEntry id="title" label={t("farm.toTitle")} size="md" minor onPress={() => restart(world)} />
              </MenuList>
            </View>
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
