import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Effect, Image, Show, Text, View, mount, setSkin, t, useViewport } from "@origingame/engine/ui";
import { MenuEntry, MenuList, Opening, Plate, Screen, useScreen } from "@origingame/engine/ui/controls";
import { screens } from "./screens.ts";
import { newGame } from "./checkpoint.ts";
import { CombatHud } from "./hud.tsx";
import { must } from "./must.ts";
import { ICON, SKIN } from "./skin.ts";
import "../content/strings/game.en.ts";
import "../content/strings/game.zh-CN.ts";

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

/** The pause menu: the leaf of the keep's gate comes down over the held duel, its orders on the war banner. */
function PauseGate(props: { onResume: () => void; onQuit: () => void }) {
  const viewport = useViewport();
  return (
    <Plate part="pause" width={viewport().width * 0.96} height={viewport().height * 1.03}
      class={`absolute top-0 ${viewport().width < 600 ? "self-center" : "start-[5%]"}`}>
      <Opening name="place" class="place-items-center"><Text part="pause-place" class="text-trim text-fit">{t("arena.title")}</Text></Opening>
      <Opening name="title" class="place-items-center"><Text part="pause-title" role="heading" level={1} class="text-trim text-fit">{t("shell.paused")}</Text></Opening>
      <Opening name="orders" class="items-start">
        <MenuList wrap part="order" class="w-full gap-3">
          <MenuEntry id="resume" label={t("shell.resume")} autofocus onPress={props.onResume} />
          <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} onPress={props.onQuit} />
        </MenuList>
      </Opening>
    </Plate>
  );
}

export function mountUi(world: World) {
  setSkin(world, SKIN);
  const play = () => screens.request(world, "go", "playing");
  const start = () => og.input.intent(world, NewGame, { from: "title" });
  const toTitle = () => screens.request(world, "go", "title");
  const embers = () => must(og.load.emitter(world, ICON.embers));

  mount(
    world,
    () => {
      const screen = useScreen(screens);
      return (
        <Show when={screen() === "playing"}>
          <CombatHud onAgain={start} />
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
              <MenuList part="order">
                <MenuEntry id="newgame" label={t("shell.newGame")} autofocus onPress={start} />
              </MenuList>
            </View>
          </Screen>

          <Screen
            stack={screens}
            name="paused"
            onBack={play}
            backdrop={() => (
              <>
                <View part="held" class="absolute inset-0" />
                <View part="held-side" class="absolute inset-0" />
                <Effect effect={embers()} class="absolute start-0 bottom-0 w-1/2 h-3/4" />
              </>
            )}
          >
            <PauseGate onResume={play} onQuit={toTitle} />
          </Screen>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
