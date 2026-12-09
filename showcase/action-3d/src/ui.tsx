import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useStore } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { newGame } from "./checkpoint.ts";
import { CombatHud } from "./hud.tsx";
import "../content/strings/game.en.ts";
import "../content/strings/game.zh-CN.ts";

const UiAction = defineEvent("UiAction", { action: str(16), value: str(32) });

const MENU = ["menu"];
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: true },
  paused: { maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};

const screens = defineScreenStack<string>({ id: "ui", state: "session", initial: "title", screens: rules });
export const gameStates = screens.states;

export const gameCommands = {
  show: (world: World, [view = "playing"]: readonly string[]) => {
    if (!(view in rules)) throw new Error(`Unknown screen: ${view}`);
    og.input.intent(world, UiAction, { action: "show", value: view });
  },
  newgame: (world: World) => newGame(world),
};

export const uiHelp = {
  show: { usage: "<title|playing|paused>", doc: "Go to a screen." },
  newgame: { usage: "", doc: "Start a new game: the world as it started, on the title." },
};

export function startUi(world: World) {
  og.ui.configure(world, { unitScale: 0 });
  og.i18n.setLocale(world, "en");
  og.input.defineAction(world, { name: "session.pause", kind: "button", actionMap: "session", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] });
  screens.go(world, "title");
}

export const UiRouter = defineSystem(
  "UiRouter",
  { reads: [UiAction], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _t, world) => {
    screens.sync(world);
    if (screens.top(world) === "playing" && og.input.isActionJustPressed(world, "session.pause")) screens.push(world, "paused");
    for (const { action, value } of world.events(UiAction)) {
      if (action === "show") screens.go(world, value);
      else if (action === "start") {
        newGame(world);
        screens.go(world, "playing");
      }
      else if (action === "resume") screens.go(world, "playing");
    }
  },
);

export function mountUi(world: World) {
  const stackStore = screens.stores(world).stack;
  const play = () => og.input.intent(world, UiAction, { action: "show", value: "playing" });
  const start = () => og.input.intent(world, UiAction, { action: "start", value: "" });
  const toTitle = () => og.input.intent(world, UiAction, { action: "show", value: "title" });

  mount(
    world,
    () => (
      <Show when={useStore(stackStore)().at(-1) === "playing"}>
        <CombatHud />
      </Show>
    ),
    {},
    { layer: "hud" },
  );

  mount(
    world,
    () => {
      const stack = useStore(stackStore);
      const view = () => stack().at(-1) ?? "title";
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label="Ashfall Keep">
          <Show when={view() === "title"}>
            <View class={`absolute inset-0 pointer-events-auto ${screens.transitionClass("title")}`} modal focusGroup="stop" focusMemory>
              <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
              <View class="absolute inset-0 bg-gradient-to-r from-[#080605]/96 via-[#0c0807]/66 to-transparent" />
              <View class="absolute inset-0 bg-gradient-to-t from-[#070504]/90 via-transparent to-[#080605]/40" />
              <SafeFrame class="justify-center">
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
              </SafeFrame>
            </View>
          </Show>

          <Show when={view() === "paused"}>
            <View
              class={`absolute inset-0 bg-[#080605]/82 backdrop-blur-md pointer-events-auto ${screens.transitionClass("paused")}`}
              modal
              focusGroup="stop"
              focusMemory
              onAction={{ back: play, start: play }}
            >
              <SafeFrame class="justify-center">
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
              </SafeFrame>
            </View>
          </Show>
        </View>
      );
    },
    {},
    { layer: "menu" },
  );
}
