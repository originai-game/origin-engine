import { og, defineEvent, defineSystem, str, type World } from "@origingame/engine";
import { Image, Show, Text, View, mount, t, useStore } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { PlatformerHud } from "./hud.tsx";
import "../content/strings/game.en.ts";

const UiAction = defineEvent("UiAction", { action: str(16), value: str(32) });

const MENU = ["menu"];
const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: MENU, mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: false },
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
  const hudFont = og.load.font(world, "base/fonts/hud");
  og.ui.configure(world, {
    unitScale: 0,
    ...(hudFont.ok ? { font: hudFont.value } : {}),
  });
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

/** The HUD and the menus; quitting to the menu restarts the cavern. */
export function mountUi(world: World, restart: (world: World) => void) {
  const stackStore = screens.stores(world).stack;
  const play = () => og.input.intent(world, UiAction, { action: "show", value: "playing" });
  const toTitle = () => restart(world);

  mount(
    world,
    () => (
      <Show when={useStore(stackStore)().at(-1) === "playing"}>
        <PlatformerHud />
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
        <View class="absolute inset-0 overflow-hidden pointer-events-none pixelated" focusGroup="wrap" focusMemory label="Emberwood Cavern">
          <Show when={view() === "title"}>
            <View class={`absolute inset-0 pointer-events-auto pixelated ${screens.transitionClass("title")}`} modal focusGroup="stop" focusMemory>
              <Image src="base/ui/key-art" class="absolute inset-0 w-full h-full object-cover pixelated" />
              {/* Subtle full-frame dusk tint so key art stays seamless with zero vertical seam */}
              <View class="absolute inset-0 bg-[#0c0815]/20" />
              <SafeFrame class="justify-center">
                <View class="flex-col items-start gap-y-5 max-w-lg ps-6">
                  <View class="flex-col items-start gap-y-3 bg-[#140e22]/96 border-2 border-t-[#ffe29a] border-l-[#ffe29a] border-b-[#8a4d16] border-r-[#8a4d16] corner-pixel rounded-xs px-6 py-5 shadow-[6px_6px_0_0_rgba(8,5,15,0.92)]">
                    <View class="px-2 py-0.5 bg-[#2a1f45] border border-[#e8a848]">
                      <Text class="text-[11px] tracking-[0.18em] uppercase text-[#ffd26a]">
                        16-BIT PIXEL ACTION PLATFORMER
                      </Text>
                    </View>
                    <Text role="heading" level={1} class="text-4xl leading-tight tracking-wider uppercase text-[#fff5df] text-shadow-lift">
                      Emberwood Cavern
                    </Text>
                    <Text class="text-sm leading-relaxed text-[#d7cde8]">
                      Dash through mossy ruins, cleave patrolling slimes, and gather the lost ember shards.
                    </Text>
                    <View class="pt-2">
                      <Button
                        variant="primary"
                        size="lg"
                        autofocus
                        onPress={play}
                        label={t("shell.newGame")}
                        class="bg-[#e89d38] hover:bg-[#f7b654] border-2 border-t-[#fff4cc] border-l-[#fff4cc] border-b-[#8c4912] border-r-[#8c4912] corner-pixel rounded-xs px-7 py-2.5 shadow-[3px_3px_0_0_rgba(10,6,18,0.92)]"
                      >
                        <Text class="text-sm font-bold tracking-[0.16em] uppercase text-[#1a1124] text-trim">
                          {t("shell.newGame")}
                        </Text>
                      </Button>
                    </View>
                  </View>
                </View>
              </SafeFrame>
            </View>
          </Show>

          <Show when={view() === "paused"}>
            <View
              class={`absolute inset-0 bg-[#0d0916]/88 pointer-events-auto pixelated ${screens.transitionClass("paused")}`}
              modal
              focusGroup="stop"
              focusMemory
              onAction={{ back: play, start: play }}
            >
              <SafeFrame class="items-center justify-center">
                <View class="flex-col items-center gap-y-5 bg-[#151024]/98 border-2 border-t-[#ffe29a] border-l-[#ffe29a] border-b-[#8a4d16] border-r-[#8a4d16] corner-pixel rounded-xs px-8 py-6 w-pane-xs shadow-[6px_6px_0_0_rgba(8,5,15,0.94)]">
                  <Text role="heading" level={1} class="text-3xl tracking-widest uppercase text-[#fff5df] text-shadow-lift">
                    {t("shell.paused")}
                  </Text>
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
