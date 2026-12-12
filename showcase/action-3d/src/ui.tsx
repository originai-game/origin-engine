import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t } from "@origingame/engine/ui";
import { MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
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
            class="justify-center"
            backdrop={() => (
              <>
                <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
                <View class="absolute inset-0 bg-gradient-to-r from-[#080605]/96 via-[#0c0807]/66 to-transparent" />
                <View class="absolute inset-0 bg-gradient-to-t from-[#070504]/90 via-transparent to-[#080605]/40" />
              </>
            )}
          >
            <View class="flex-col items-start gap-y-5 max-w-xl ps-6">
              <View class="flex-row items-center gap-x-3">
                <View class="w-10 h-px bg-gradient-to-r from-amber-400/90 to-red-700/30" />
                <Text class="font-title text-xs tracking-[0.28em] uppercase text-amber-400/95 text-shadow-sm">
                  {t("arena.foe.epithet")}
                </Text>
              </View>
              <Text
                role="heading"
                level={1}
                class="font-title text-6xl leading-none tracking-[0.14em] uppercase bg-gradient-to-b from-stone-50 via-stone-200 to-stone-400 bg-clip-text text-transparent text-shadow-lg"
              >
                {t("arena.title")}
              </Text>
              <MenuList class="w-52">
                <MenuEntry id="newgame" label={t("shell.newGame")} size="lg" autofocus onPress={start} class="font-title tracking-widest uppercase text-amber-200" />
              </MenuList>
            </View>
          </Screen>

          <Screen
            stack={screens}
            name="paused"
            class="justify-center"
            onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-[#080605]/95 via-[#080605]/65 to-[#080605]/25" />}
          >
            <View class="flex-col items-start gap-y-6 ms-6 w-pane-xs max-w-full">
              <View class="flex-col gap-y-2">
                <View class="w-10 h-px bg-amber-500/80" />
                <Text role="heading" level={1} class="font-title text-3xl tracking-[0.16em] uppercase text-stone-100 text-shadow-sm">
                  {t("shell.paused")}
                </Text>
              </View>
              <MenuList wrap label={t("shell.paused")} class="w-full">
                <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
                <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={toTitle} />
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
