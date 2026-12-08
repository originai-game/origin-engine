import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useStore } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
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

export const screens = defineScreenStack<string>({ id: "ui", state: "session", initial: "title", screens: rules });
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
            <View class="absolute inset-0 pointer-events-auto" modal focusGroup="stop" focusMemory>
              <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover" />
              <View class="absolute inset-0 bg-gradient-to-r from-[#090706]/95 via-[#0b0807]/62 to-transparent" />
              <View class="absolute inset-0 bg-gradient-to-t from-[#080605]/88 via-transparent to-[#080605]/35" />
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-5 max-w-xl ps-6">
                  <View class="flex-row items-center gap-x-3">
                    <View class="w-10 h-px bg-amber-500/80" />
                    <Text class="font-title text-xs tracking-[0.28em] uppercase text-amber-400/90">
                      {t("arena.foe.epithet")}
                    </Text>
                  </View>
                  <Text role="heading" level={1} class="font-title text-6xl leading-none tracking-[0.14em] uppercase text-stone-100">
                    Ashfall Keep
                  </Text>
                  <Text class="font-serif text-base leading-relaxed text-stone-300/85 max-w-md">
                    Step into the cinder courtyard and duel the Ashbound Revenant beneath the burning gothic gate.
                  </Text>
                  <View class="pt-3">
                    <Button
                      variant="primary"
                      size="lg"
                      autofocus
                      onPress={play}
                      label={t("shell.newGame")}
                      class="bg-[#8f261b]/95 hover:bg-[#ad2e20] border border-amber-400/55 px-9 py-3 rounded-sm shadow-float"
                    >
                      <Text class="font-title text-sm font-bold tracking-[0.2em] uppercase text-amber-50">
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
              class="absolute inset-0 bg-[#090706]/80 backdrop-blur-md pointer-events-auto"
              modal
              focusGroup="stop"
              focusMemory
              onAction={{ back: play, start: play }}
            >
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-6 ps-6 w-pane-xs">
                  <View class="flex-col gap-y-2">
                    <View class="w-10 h-px bg-amber-500/75" />
                    <Text role="heading" level={1} class="font-title text-4xl tracking-[0.14em] uppercase text-stone-100">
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
