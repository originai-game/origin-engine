// The screens: the title, the farm in play and the pause menu
// (defineScreenStack), the `show` command that moves between them, and
// the language (src/locale.ts). Back to
// the title starts the farm afresh (src/restart.ts).
import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Show, Text, View, mount, t, useStore } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { FarmHud } from "./hud.tsx";
import { must, type Command } from "./state.ts";

const UiAction = defineEvent("FarmUiAction", { action: str(16), value: str(32) });

const MENU = ["menu"];
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: false },
  paused: { maps: MENU, mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
};

const screens = defineScreenStack<string>({ id: "ui", state: "session", initial: "title", screens: rules });

/** The screen stack's state machine, for GameDesc.states. */
export const screenStates = screens.states;

export function startUi(world: World): void {
  og.input.defineAction(world, { name: "session.pause", kind: "button", actionMap: "session", locked: true, bindings: [{ control: "Escape" }, { control: "pad.start" }] });
  screens.go(world, "title");
}

export const uiCommands: Record<string, Command> = {
  show: {
    usage: "<title|playing|paused>",
    doc: "Show a screen.",
    run: (world, [view = "playing"]) => {
      if (!(view in rules)) throw new Error(`Unknown screen: ${view}`);
      og.input.intent(world, UiAction, { action: "show", value: view });
    },
  },
};

export const UiRouter = defineSystem(
  "UiRouter",
  { reads: [UiAction], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _t, world) => {
    screens.sync(world);
    if (screens.top(world) === "playing" && og.input.isActionJustPressed(world, "session.pause")) screens.push(world, "paused");
    for (const { action, value } of world.events(UiAction)) if (action === "show") screens.go(world, value);
  },
);

/** The HUD in play, and the title and pause menus. */
export function mountUi(world: World, restart: (world: World) => void): void {
  const stack = screens.stores(world).stack;
  const play = () => og.input.intent(world, UiAction, { action: "show", value: "playing" });
  mount(world, () => <Show when={useStore(stack)().at(-1) === "playing"}><FarmHud /></Show>, {}, { layer: "hud" });
  mount(
    world,
    () => {
      const view = () => useStore(stack)().at(-1) ?? "title";
      return (
        <View class="absolute inset-0 pointer-events-none" focusGroup="wrap" focusMemory label={t("farm.title")}>
          <Show when={view() === "title"}>
            <View class={`absolute inset-0 pointer-events-auto bg-[#0e0a16]/55 ${screens.transitionClass("title")}`} modal focusGroup="stop" focusMemory>
              <SafeFrame class="justify-end">
                <View class="flex-col items-start gap-y-3 max-w-lg ms-8 mb-10 bg-[#1b1424]/92 border-2 border-[#e8b45a] rounded-sm px-6 py-5">
                  <Text role="heading" level={1} class="text-4xl tracking-wide text-[#fff1d0]">{t("farm.title")}</Text>
                  <Text class="text-sm leading-relaxed text-[#d9cfe6]">{t("farm.premise")}</Text>
                  <Button variant="primary" size="lg" autofocus onPress={play} label={t("farm.play")}>{t("farm.play")}</Button>
                </View>
              </SafeFrame>
            </View>
          </Show>
          <Show when={view() === "paused"}>
            <View class={`absolute inset-0 bg-[#0d0916]/85 pointer-events-auto ${screens.transitionClass("paused")}`} modal focusGroup="stop" focusMemory onAction={{ back: play, start: play }}>
              <SafeFrame class="items-center justify-center">
                <View class="flex-col items-center gap-y-4 bg-[#1b1424]/96 border-2 border-[#e8b45a] rounded-sm px-8 py-6 w-pane-xs">
                  <Text role="heading" level={1} class="text-3xl text-[#fff1d0]">{t("farm.paused")}</Text>
                  <MenuList wrap label={t("farm.paused")} class="w-full">
                    <MenuEntry id="resume" label={t("farm.resume")} size="md" autofocus onPress={play} />
                    <MenuEntry id="title" label={t("farm.toTitle")} size="md" minor onPress={() => restart(world)} />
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
