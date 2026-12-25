import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Effect, Text, View, mount, setSkin, t, useViewport } from "@origingame/engine/ui";
import { MenuEntry, MenuList, Opening, Plate, Screen, WorldAnchor } from "@origingame/engine/ui/controls";
import { screens } from "./screens.ts";
import { newGame } from "./checkpoint.ts";
import { CombatHud } from "./hud.tsx";
import { must } from "./must.ts";
import { Reckoning } from "./outcome.tsx";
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
  screens.start(world);
}

/** The world as it started, and the screen it is wanted for. */
const NewGame = defineEvent("NewGame", { to: str(16) });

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
    // Restore applies at tick end, including the saved title. Enter play only after it lands.
    for (const asked of world.events(NewGame)) {
      must(pending.set(asked.to === "playing"));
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

/** The title, in the courtyard itself: the keep's mark in the sky, and its orders on a war banner standing in the yard. */
function Title(props: { onStart: () => void }) {
  const viewport = useViewport();
  // The view is as tall in metres on every screen: a narrow one brings the banner to the middle.
  const narrow = () => viewport().width < viewport().height;
  return (
    <>
      <Plate part="mark" width={viewport().width * (narrow() ? 0.86 : 0.36)} height={viewport().height * (narrow() ? 0.3 : 0.5)}
        class={`absolute top-0 ${narrow() ? "self-center" : "start-[4%]"}`}>
        <Opening name="title" class="place-items-center"><Text part="mark-title" role="heading" level={1} class="w-full text-trim text-fit">{t("arena.title")}</Text></Opening>
      </Plate>
      <WorldAnchor target={narrow() ? [1.55, 1.0, 5.4] : [2.62, 1.45, 5.6]} worldSize={narrow() ? 1.3 : 1.6} worldNormal={narrow() ? [0, 0, 1] : [-0.42, 0, 1]}>
        <Plate part="banner" width={560}>
          <Opening name="orders" class="place-items-center">
            <View class="w-full items-center gap-y-6">
              <Text part="banner-line">{t("arena.foe.epithet")}</Text>
              <MenuList part="banner-order" class="w-full pointer-events-auto">
                <MenuEntry id="newgame" label={t("shell.newGame")} autofocus onPress={props.onStart} />
              </MenuList>
            </View>
          </Opening>
        </Plate>
      </WorldAnchor>
    </>
  );
}

export function mountUi(world: World) {
  setSkin(world, SKIN);
  const play = () => screens.request(world, "go", "playing");
  const start = () => og.input.intent(world, NewGame, { to: "playing" });
  // The title stands in the courtyard as it was before the duel.
  const toTitle = () => og.input.intent(world, NewGame, { to: "title" });
  const embers = () => must(og.load.emitter(world, ICON.embers));

  mount(
    world,
    () => <CombatHud />,
    {},
    { layer: "hud" },
  );

  mount(
    world,
    () => {
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label="Ashfall Keep">
          <Screen stack={screens} name="title" backdrop={() => <View part="title-sky" class="absolute inset-0" />}>
            <Title onStart={start} />
          </Screen>

          <Screen stack={screens} name="reckoning" backdrop={() => <View part="veil-deep" class="absolute inset-0" />}>
            <Reckoning onAgain={start} />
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
