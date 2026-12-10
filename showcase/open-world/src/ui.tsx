import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useRead, useStore } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { ExploreHud } from "./hud.tsx";
import { foundJournal } from "./journal.ts";
import { newJourney } from "./restart.ts";
import "../content/strings/game.en.ts";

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
      else if (action === "resume") screens.go(world, "playing");
    }
  },
);

export function mountUi(world: World) {
  const stackStore = screens.stores(world).stack;
  const play = () => og.input.intent(world, UiAction, { action: "show", value: "playing" });
  const toTitle = () => og.input.intent(world, UiAction, { action: "show", value: "title" });
  const afresh = () => newJourney(world);

  mount(
    world,
    () => (
      <Show when={useStore(stackStore)().at(-1) === "playing"}>
        <ExploreHud />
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
      const journal = useRead(foundJournal);
      return (
        <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label="Vaelen Reach">
          <Show when={view() === "title"}>
            <View class={`absolute inset-0 pointer-events-auto ${screens.transitionClass("title")}`} modal focusGroup="stop" focusMemory>
              <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
              <View class="absolute inset-0 bg-gradient-to-r from-[#061018]/92 via-[#091620]/56 to-transparent" />
              <View class="absolute inset-0 bg-gradient-to-t from-[#050e15]/86 via-transparent to-[#061018]/32" />
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-5 max-w-xl ps-6">
                  <View class="flex-row items-center gap-x-3">
                    <View class="w-10 h-px bg-gradient-to-r from-cyan-300/95 to-teal-400/20" />
                    <Text class="font-sans text-xs font-semibold tracking-[0.26em] uppercase text-cyan-200/95 text-shadow-sm">
                      {t("world.quest.title")}
                    </Text>
                  </View>
                  <Text
                    role="heading"
                    level={1}
                    class="font-title text-6xl leading-none tracking-[0.14em] uppercase bg-gradient-to-b from-white via-sky-50 to-cyan-200 bg-clip-text text-transparent text-shadow-lg"
                  >
                    Vaelen Reach
                  </Text>
                  <Text class="font-sans text-base leading-relaxed text-sky-100/90 max-w-md text-shadow-sm">
                    Chart the windswept coastal highlands, glide across the sea cliffs, and rekindle the three ancient wayshrines.
                  </Text>
                  <Show when={journal()}>
                    <Text class="font-sans text-sm text-amber-200/95 text-shadow-sm">{t("world.journal", { kindled: journal()?.kindled ?? 0 })}</Text>
                  </Show>
                  <View class="pt-3">
                    <Button
                      variant="primary"
                      size="lg"
                      autofocus
                      onPress={play}
                      label={journal() ? t("shell.continue") : t("shell.newGame")}
                      class="corner-cut bg-gradient-to-b from-cyan-400/95 to-teal-600/95 hover:from-cyan-300 hover:to-teal-500 border border-cyan-100/65 surface-rim px-9 py-3 shadow-raise hover:shadow-raise-hover"
                    >
                      <Text class="font-title text-sm font-bold tracking-[0.18em] uppercase text-[#04141c] text-trim">
                        {journal() ? t("shell.continue") : t("shell.newGame")}
                      </Text>
                    </Button>
                  </View>
                </View>
              </SafeFrame>
            </View>
          </Show>

          <Show when={view() === "paused"}>
            <View
              class={`absolute inset-0 bg-[#061018]/78 backdrop-blur-md backdrop-saturate-150 pointer-events-auto ${screens.transitionClass("paused")}`}
              modal
              focusGroup="stop"
              focusMemory
              onAction={{ back: play, start: play }}
            >
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-6 ms-6 p-6 w-pane-xs rounded-lg bg-[#08141e]/84 border border-white/16 border-t-cyan-200/35 surface-rim shadow-float">
                  <View class="flex-col gap-y-2">
                    <View class="w-10 h-px bg-cyan-300/80" />
                    <Text role="heading" level={1} class="font-title text-3xl tracking-[0.14em] uppercase text-sky-50 text-shadow-sm">
                      {t("shell.paused")}
                    </Text>
                  </View>
                  <MenuList wrap label={t("shell.paused")} class="w-full">
                    <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={play} />
                    <MenuEntry id="new-journey" label={t("world.newJourney")} size="md" minor onPress={afresh} />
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
