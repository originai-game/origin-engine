import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { newGame } from "./checkpoint.ts";
import { CombatHud } from "./hud.tsx";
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

/** The title's New Game, asked for by its button: the world as it started, then into play. */
const NewGame = defineEvent("NewGame", { from: str(16) });

export const NewGameStarter = defineSystem(
  "NewGameStarter",
  { reads: [NewGame], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _t, world) => {
    for (const _asked of world.events(NewGame)) {
      newGame(world);
      screens.go(world, "playing");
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
                Ashfall Keep
              </Text>
              <Text class="font-serif text-base leading-relaxed text-stone-300/90 max-w-md text-shadow-sm">
                Step into the cinder courtyard and duel the Ashbound Revenant beneath the burning gothic gate.
              </Text>
              <View class="pt-3">
                <Button
                  variant="primary"
                  size="lg"
                  autofocus
                  onPress={start}
                  label={t("shell.newGame")}
                  class="corner-cut bg-gradient-to-b from-[#9c281c] to-[#681610] hover:from-[#b53022] hover:to-[#7a1a13] border border-amber-300/55 surface-brushed surface-rim px-10 py-3 shadow-raise hover:shadow-raise-hover"
                >
                  <Text class="font-title text-sm font-bold tracking-[0.2em] uppercase text-amber-50 text-trim">
                    {t("shell.newGame")}
                  </Text>
                </Button>
              </View>
            </View>
          </Screen>

          <Screen
            stack={screens}
            name="paused"
            class="justify-center"
            onBack={play}
            backdrop={() => <View class="absolute inset-0 bg-[#080605]/82 backdrop-blur-md" />}
          >
            <View class="flex-col items-start gap-y-6 ms-6 p-6 w-pane-xs corner-cut bg-[#120d0b]/90 border border-stone-400/25 border-t-amber-300/40 surface-brushed surface-rim shadow-float">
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
