import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t } from "@origingame/engine/ui";
import { Pressable, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { newGame } from "./checkpoint.ts";
import { CombatHud } from "./hud.tsx";
import { must } from "./must.ts";
import "../content/strings/game.en.ts";
import "../content/strings/game.zh-CN.ts";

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

export const gameCommands = {
  ...screens.commands,
  newgame: (world: World) => newGame(world),
};

export const uiHelp = {
  ...screens.commandHelp,
  newgame: { usage: "", doc: "Start a new game: the world as it started, on the title." },
};

export function startUi(world: World) {
  og.ui.configure(world, { unitScale: 0 });
  og.i18n.setLocale(world, "en");
  screens.start(world);
}

/** Restore applies at tick end, including the saved title. Enter play only after it lands. */
const NewGame = defineEvent("NewGame", { from: str(16) });

export const NewGameStarter = defineSystem(
  "NewGameStarter",
  { reads: [NewGame, og.WorldRestored], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _t, world) => {
    const session = og.ui.scope(world, "saves", { session: true });
    const pending = session.writable("newGame", false);
    for (const _restored of world.events(og.WorldRestored)) {
      if (!session.get(pending)) continue;
      must(pending.set(false));
      screens.go(world, "playing");
    }
    for (const _asked of world.events(NewGame)) {
      must(pending.set(true));
      newGame(world);
    }
  },
);

function BattleOrder(props: { id: string; label: string; onPress: () => void; primary?: boolean }) {
  return (
    <Pressable id={props.id} label={props.label} autofocus={props.primary} onPress={props.onPress}
      class="group w-56 h-12 items-center justify-center border-y border-amber-200/20 bg-black/40 focus:bg-[#841e14] hover:bg-[#a72e17] active:bg-[#57110c] focus:border-amber-300 hover:border-amber-300 surface-brushed">
      <Text class="font-title text-base tracking-[0.2em] uppercase text-stone-300 group-focus:text-amber-100 group-hover:text-white text-shadow-md">{props.label}</Text>
    </Pressable>
  );
}

export function mountUi(world: World) {
  const play = () => screens.request(world, "go", "playing");
  const start = () => og.input.intent(world, NewGame, { from: "title" });
  const toTitle = () => screens.request(world, "go", "title");

  mount(
    world,
    () => {
      const screen = useScreen(screens);
      return (
        <Show when={screen() === "playing"}>
          <CombatHud />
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
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label="Ashfall Keep">
          <Screen
            stack={screens}
            name="title"
            class="justify-end items-center"
            backdrop={() => (
              <>
                <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
                <View class="absolute inset-0 bg-gradient-to-t from-[#070504] via-[#100503]/55 to-transparent" />
              </>
            )}
          >
            <View class="items-center gap-y-3 pb-10">
              <View class="flex-row items-center gap-x-3">
                <View class="w-16 h-px bg-gradient-to-r from-transparent to-amber-300" />
                <Text class="font-title text-xs tracking-[0.28em] uppercase text-amber-400/95 text-shadow-sm">
                  {t("arena.foe.epithet")}
                </Text>
                <View class="w-16 h-px bg-gradient-to-l from-transparent to-amber-300" />
              </View>
              <Text
                role="heading"
                level={1}
                class="font-title text-7xl leading-none tracking-[0.14em] uppercase bg-gradient-to-b from-stone-50 via-amber-100 to-amber-700 bg-clip-text text-transparent text-shadow-lg mb-4"
              >
                {t("arena.title")}
              </Text>
              <BattleOrder id="newgame" label={t("shell.newGame")} primary onPress={start} />
            </View>
          </Screen>

          <Screen
            stack={screens}
            name="paused"
            class="justify-center"
            onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-[#080505]/95 via-[#080505]/35 to-[#080505]/10" />}
          >
            <View focusGroup="wrap" class="ms-6 w-64 h-full items-center justify-center gap-y-3 bg-gradient-to-b from-[#480e09]/95 via-[#180907]/90 to-black/85 border-x border-amber-300/40">
              <Image src="base/ui/knight-portrait" class="size-20 object-cover rounded-full border-2 border-amber-300/65 shadow-plate" />
              <Text class="font-title text-xs tracking-[0.25em] uppercase text-amber-300">{t("arena.title")}</Text>
              <Text role="heading" level={1} class="font-title text-4xl tracking-[0.16em] uppercase text-stone-100 text-shadow-sm mb-3">
                {t("shell.paused")}
              </Text>
              <BattleOrder id="resume" label={t("shell.resume")} primary onPress={play} />
              <BattleOrder id="quit" label={t("shell.quitToMenu.confirm")} onPress={toTitle} />
            </View>
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
