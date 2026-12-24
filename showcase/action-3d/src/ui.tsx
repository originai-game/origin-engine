import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Effect, Image, Show, Text, View, createSignal, mount, t, useViewport } from "@origingame/engine/ui";
import { Pressable, Screen, useScreen } from "@origingame/engine/ui/controls";
import { screens } from "./screens.ts";
import { newGame } from "./checkpoint.ts";
import { CombatHud } from "./hud.tsx";
import { must } from "./must.ts";
import { Divider, Plate, opening } from "./parts.tsx";
import { ART, GATE, LIGHT, MOTION, ORDER, ORDER_LIT, TYPE } from "./skin.ts";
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

/** An order on its iron plate: cold until the focus or the pointer is on it, then lit from within. */
function BattleOrder(props: { id: string; label: string; width: number; onPress: () => void; lit: () => string; light: (id: string) => void; primary?: boolean }) {
  return (
    <Pressable id={props.id} label={props.label} autofocus={props.primary} onPress={props.onPress} focusCursor
      onFocus={() => props.light(props.id)} onPointerMove={() => props.light(props.id)}
      frame={ORDER} data-lit={props.lit() === props.id}
      style={{ width: `${props.width}px` }}
      class={`group/order relative h-14 items-center justify-center ${MOTION.order}`}>
      <View frame={ORDER_LIT} class={`absolute inset-0 ${MOTION.lit}`} />
      <Text class={`relative text-trim whitespace-nowrap ${props.width < 280 ? "text-sm" : "text-base"} ${TYPE.order}`}>{props.label}</Text>
    </Pressable>
  );
}

/** The pause menu: the leaf of the keep's gate comes down over the held duel, its orders on the war banner. */
function PauseGate(props: { onResume: () => void; onQuit: () => void }) {
  const viewport = useViewport();
  const lit = createSignal("resume");
  // The whole leaf stands on a tall screen; on a short one it is larger than the screen and its arch runs off the top.
  const height = () => {
    const { width, height } = viewport();
    const tall = height < 500 ? height * 1.6 : height * 1.03;
    return Math.min(tall, (width * 0.96 * GATE.size[1]) / GATE.size[0]);
  };
  const width = () => (height() * GATE.size[0]) / GATE.size[1];
  const top = () => (viewport().height < 500 ? -0.2 * height() : 0);
  const banner = () => opening(GATE, GATE.open.banner, width());
  const orders = () => width() * 0.8;
  return (
    <View class={`absolute top-0 ${viewport().width < 600 ? "self-center" : "start-[5%]"} ${MOTION.gate}`} style={{ marginTop: `${top()}px` }}>
      <Plate art={GATE} width={width()}>
        <View focusGroup="wrap" class="absolute inset-x-0 items-center gap-y-3" style={{ top: banner().top }}>
          <Text class={`text-trim text-sm ${TYPE.place}`}>{t("arena.title")}</Text>
          <Divider width={width() * 0.5} />
          <Text role="heading" level={1} class={`text-trim leading-none ${width() < 360 ? "text-3xl" : "text-5xl"} ${TYPE.title}`}>
            {t("shell.paused")}
          </Text>
          <Divider width={width() * 0.5} />
          <View class="items-center gap-y-3 pt-2">
            <BattleOrder id="resume" label={t("shell.resume")} width={orders()} lit={lit} light={(id) => lit.set(id)} primary onPress={props.onResume} />
            <BattleOrder id="quit" label={t("shell.quitToMenu.confirm")} width={orders()} lit={lit} light={(id) => lit.set(id)} onPress={props.onQuit} />
          </View>
        </View>
      </Plate>
    </View>
  );
}

export function mountUi(world: World) {
  const play = () => screens.request(world, "go", "playing");
  const start = () => og.input.intent(world, NewGame, { from: "title" });
  const toTitle = () => screens.request(world, "go", "title");
  const embers = () => must(og.load.emitter(world, ART.embers));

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
              <BattleOrder id="newgame" label={t("shell.newGame")} width={300} lit={() => "newgame"} light={() => {}} primary onPress={start} />
            </View>
          </Screen>

          <Screen
            stack={screens}
            name="paused"
            onBack={play}
            backdrop={() => (
              <>
                <View class={`absolute inset-0 ${LIGHT.paused}`} />
                <View class={`absolute inset-0 ${LIGHT.pausedSide}`} />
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
