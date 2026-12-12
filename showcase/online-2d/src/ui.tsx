// The screens: the title, the farm in play and the pause menu
// (defineScreenStack), the `show` command that moves between them, and
// the language (src/locale.ts). Back to
// the title starts the farm afresh (src/restart.ts).
import { og, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useRead, useResource } from "@origingame/engine/ui";
import { Currency, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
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

function FarmSign(props: { paused?: boolean }) {
  const day = useResource(Daylight);
  const purse = useRead((world) => {
    const f = farmerOf(world, must(world.resource(og.Lockstep)).localPlayer);
    return f === null || !world.has(f, og.Container) ? 0 : coins(world, f);
  });
  return (
    <View class="flex-col items-start gap-y-3">
      <View class="flex-row items-center gap-x-2">
        <Image src="base/ui/sunflower" class="size-14 object-contain" />
        <Text role="heading" level={1} class="font-title text-4xl font-bold text-accent-ink text-shadow-lg">{props.paused ? t("farm.paused") : t("farm.title")}</Text>
      </View>
      <View class="flex-row items-center min-w-56 gap-x-4 ps-2 pe-4 py-1 border-2 border-[#aa7042] bg-[#412639] rounded-control">
        <Image src="base/ui/wheat_a" class="size-7 object-contain" />
        <Text class="flex-1 text-base font-semibold text-fg text-trim">{t("farm.day", { day: day()?.day ?? 1 })}</Text>
        <Currency amount={purse() ?? 0} label={t("goods.coin")} />
      </View>
    </View>
  );
}

function FarmAction(props: { id: string; label: string; onPress: () => void; primary?: boolean }) {
  return (
    <View role="button" agentId={props.id} label={props.label} tabIndex={0} autofocus={props.primary} onPress={props.onPress}
      class="group flex-row items-center w-56 min-h-12 px-3 gap-x-3 bg-[#543040] border-2 border-[#ad7650] rounded-control focus:bg-accent hover:bg-accent focus:border-[#ffe2a4] hover:border-[#ffe2a4] active:bg-accent-active">
      <Image src={props.primary ? "base/ui/pumpkin" : "base/ui/tomato"} class="size-8 object-contain" />
      <Text class="font-semibold text-base text-fg group-focus:text-accent-fg group-hover:text-accent-fg text-trim">{props.label}</Text>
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
            class="flex-col justify-end items-start p-8 gap-y-5"
            backdrop={() => <View class="absolute inset-0 bg-gradient-to-t from-shade/95 via-shade/40 to-transparent" />}
          >
            <FarmSign />
            <FarmAction id="play" label={t("farm.play")} primary onPress={play} />
          </Screen>
          <Screen stack={screens} name="paused" class="flex-col justify-center items-start ps-8 gap-y-5" onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade/95 via-shade/45 to-transparent" />}>
            <FarmSign paused />
            <View role="menu" focusGroup="wrap" class="flex-col gap-y-2">
              <FarmAction id="resume" label={t("farm.resume")} primary onPress={play} />
              <FarmAction id="title" label={t("farm.toTitle")} onPress={() => restart(world)} />
            </View>
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
