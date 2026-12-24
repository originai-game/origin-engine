import { og, type World } from "@origingame/engine";
import { Image, Show, Text, View, createEffect, createSignal, mount, setSkin, t, useViewport } from "@origingame/engine/ui";
import { Confirm, KeyHints, MenuEntry, MenuList, Opening, Plate, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { PlatformerHud } from "./hud.tsx";
import { pixel, skin } from "./skin.ts";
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
  setSkin(world, skin(pixel(og.ui.viewport(world))));
  const play = () => screens.request(world, "go", "playing");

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
      const quitting = createSignal(false);
      const viewport = useViewport();
      const px = () => pixel(viewport());
      createEffect(() => setSkin(world, skin(px())));
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none pixelated" focusGroup="wrap" focusMemory label="Emberwood Cavern">
          <Screen
            stack={screens}
            name="title"
            class="justify-between items-start ps-[6%] py-8"
            backdrop={() => (
              <>
                <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover pixelated" />
                <View class="absolute inset-0 bg-gradient-to-r from-[#0c0815]/90 via-[#0c0815]/35 to-transparent" />
              </>
            )}
          >
            <View class="flex-col items-start">
              <Text role="heading" level={1} part="title">{t("cavern.title")}</Text>
              <Text part="subtitle">{t("cavern.subtitle")}</Text>
            </View>
            <MenuList class={`w-[${94 * px()}px]`}>
              <MenuEntry id="newgame" label={t("shell.newGame")} autofocus onPress={play} />
            </MenuList>
          </Screen>

          <Screen
            stack={screens}
            name="paused"
            class="items-start justify-start"
            onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-[#0d0916]/80 via-[#0d0916]/55 to-[#0d0916]/30" />}
          >
            <Plate part="pause" width={125 * px()} class="absolute top-0 start-[6%]">
              <Opening name="title" class="place-items-center">
                <Text role="heading" level={1} part="pause-title">{t("shell.paused")}</Text>
              </Opening>
              <Opening name="glass">
                <View part="glass" class="items-center justify-center">
                  <MenuList wrap label={t("shell.paused")} class="items-stretch" style={{ width: `${92 * px()}px`, gap: `${4 * px()}px` }}>
                    <MenuEntry id="resume" label={t("shell.resume")} autofocus onPress={play} />
                    <MenuEntry id="quit" label={t("shell.mainMenu")} danger minor onPress={() => quitting.set(true)} />
                  </MenuList>
                </View>
              </Opening>
            </Plate>
            <KeyHints keyPart="cap" class="absolute bottom-6 end-[6%]"
              hints={["jump", "dash", "attack"].map((action) => ({ action, label: t(`cavern.hint.${action}`) }))} />
            <Confirm id="leave" open={quitting()} danger question={t("shell.quitToMenu")} detail={t("shell.quitToMenu.about")}
              confirmLabel={t("shell.quitToMenu.confirm")} cancelLabel={t("shell.cancel")}
              onCancel={() => quitting.set(false)} onConfirm={() => { quitting.set(false); restart(world); }} />
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
