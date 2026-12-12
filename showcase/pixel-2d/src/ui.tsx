import { og, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t } from "@origingame/engine/ui";
import { InputGlyph, MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { PlatformerHud } from "./hud.tsx";
import "../content/strings/game.en.ts";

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

export function startUi(world: World) {
  const hudFont = og.load.font(world, "base/fonts/hud");
  og.ui.configure(world, {
    unitScale: 0,
    ...(hudFont.ok ? { font: hudFont.value } : {}),
  });
  og.i18n.setLocale(world, "en");
  screens.start(world);
}

/** The HUD and the menus; quitting to the menu restarts the cavern. */
export function mountUi(world: World, restart: (world: World) => void) {
  const play = () => screens.request(world, "go", "playing");
  const toTitle = () => restart(world);

  mount(
    world,
    () => {
      const screen = useScreen(screens);
      return (
        <Show when={screen() === "playing"}>
          <PlatformerHud />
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
        <View class="absolute inset-0 overflow-hidden pointer-events-none pixelated" focusGroup="wrap" focusMemory label="Emberwood Cavern">
          <Screen
            stack={screens}
            name="title"
            class="justify-center"
            backdrop={() => (
              <>
                <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover pixelated" />
                <View class="absolute inset-0 bg-gradient-to-r from-[#0c0815]/90 via-[#0c0815]/35 to-transparent" />
              </>
            )}
          >
            <View class="flex-col items-start gap-y-5 ps-6">
              <Text role="heading" level={1} class="text-5xl leading-tight tracking-wider uppercase text-[#fff5df] text-shadow-lift">
                {"Emberwood\nCavern"}
              </Text>
              <MenuList class="w-48">
                <MenuEntry id="newgame" label={t("shell.newGame")} autofocus onPress={play} class="uppercase text-[#ffd26a]" />
              </MenuList>
            </View>
          </Screen>

          <Screen
            stack={screens}
            name="paused"
            class="items-center justify-center"
            onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-[#0d0916]/70" />}
          >
            <View class="flex-col items-start gap-y-5 w-pane-xs max-w-full px-6">
              <Text role="heading" level={1} class="text-3xl tracking-widest uppercase text-[#fff5df] text-shadow-lift">
                {t("shell.paused")}
              </Text>
              <MenuList wrap label={t("shell.paused")} class="w-full">
                <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
                <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={toTitle} />
              </MenuList>
              <View class="flex-row flex-wrap gap-3">
                {["jump", "dash", "attack"].map((action) => (
                  <View class="flex-row items-center gap-x-1">
                    <InputGlyph action={action} size="sm" variant="badge" capClass="font-sans rounded-none" />
                    <Text class="text-xs uppercase text-[#fff5df]">{t(`cavern.hint.${action}`)}</Text>
                  </View>
                ))}
              </View>
            </View>
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
