// The screens: the title, the farm in play and the pause menu
// (defineScreenStack), the `show` command that moves between them, and
// the language (src/locale.ts). Back to
// the title starts the farm afresh (src/restart.ts).
import { og, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useRead, useResource } from "@origingame/engine/ui";
import { Currency, MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { Daylight } from "./daylight.ts";
import { farmerOf } from "./farmers.ts";
import { coins } from "./goods.ts";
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
  // The farm's skin: warm cedar-wood panels, lamp-gold accent, parchment cream text.
  og.ui.configure(world, {
    theme: {
      radius: { panel: 3, control: 3 },
      colors: {
        shade: "#1b110b", "layer-1": "#291a11", "layer-2": "#3b2618",
        fg: "#fff1d2", "fg-strong": "#fff8e8", "fg-soft": "#f2dfb8", "fg-muted": "#e5cfa8", "fg-subtle": "#bfa27a",
        accent: "#e8a848", "accent-hover": "#f5be66", "accent-active": "#cf8d2e", "accent-fg": "#1e1106", "accent-ink": "#ffd479",
      },
    },
  });
  screens.start(world);
}

export const uiCommands: Record<string, Command> = {
  show: { ...screens.commandHelp.show, run: screens.commands.show },
};

function FarmSign(props: { paused?: boolean }) {
  const day = useResource(Daylight);
  const purse = useRead((world) => {
    const f = farmerOf(world, must(world.resource(og.Lockstep)).localPlayer);
    return f === null || !world.has(f, og.Container) ? 0 : coins(world, f);
  });
  return (
    <View class="flex-col items-start gap-y-4">
      <Text role="heading" level={1} class="w-72 font-title text-5xl leading-none font-bold text-amber-100 text-shadow-lg">{props.paused ? t("farm.paused") : t("farm.title")}</Text>
      <View class="flex-row items-center gap-x-3 text-shadow-md">
        <Image src="base/ui/wheat_a" class="w-5 h-7 object-contain pixelated" />
        <Text class="text-base font-semibold text-fg text-trim">{t("farm.day", { day: day()?.day ?? 1 })}</Text>
        <View class="w-8 h-px bg-accent/60" />
        <Currency amount={purse() ?? 0} label={t("goods.coin")} />
      </View>
    </View>
  );
}

function harvestMarker() {
  return (
    <View class="absolute inset-0 justify-center">
      <Image src="base/ui/pumpkin" class="size-8 object-contain pixelated" />
      <View class="absolute start-11 bottom-0 end-0 h-px bg-gradient-to-r from-accent to-transparent" />
    </View>
  );
}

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
            class="flex-col justify-center items-start ps-10 gap-y-5"
            backdrop={() => (
              <View class="absolute inset-0">
                <Image src="base/ui/dusk" class="absolute inset-0 w-full h-full object-cover" />
                <View class="absolute inset-0 bg-gradient-to-r from-shade/65 via-shade/15 to-transparent" />
              </View>
            )}
          >
            <FarmSign />
            <MenuList label={t("farm.title")} class="w-52" marker={harvestMarker} itemClass="ps-11 font-bold">
              <MenuEntry id="play" label={t("farm.play")} autofocus onPress={play} />
            </MenuList>
          </Screen>
          <Screen stack={screens} name="paused" class="flex-col justify-center items-start ps-10 gap-y-5" onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade via-shade/55 to-shade/10" />}>
            <FarmSign paused />
            <MenuList wrap label={t("farm.paused")} class="w-56" marker={harvestMarker} itemClass="ps-11 font-bold">
              <MenuEntry id="resume" label={t("farm.resume")} autofocus onPress={play} />
              <MenuEntry id="title" label={t("farm.toTitle")} minor onPress={() => restart(world)} />
            </MenuList>
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
