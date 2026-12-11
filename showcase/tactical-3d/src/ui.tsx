import { defineEvent, defineSystem, og, str, type World } from "@origingame/engine";
import { Show, Text, View, mount, t, useResource, useStore } from "@origingame/engine/ui";
import { Button, KeyHints, MenuEntry, MenuList, SafeFrame, defineScreenStack, type ScreenRule } from "@origingame/engine/ui/controls";
import { OutpostAction, OutpostState, SQUAD_COUNT } from "./outpost.ts";
import "../content/strings/game.en.ts";

const UiAction = defineEvent("OutpostUiAction", { action: str(16), value: str(24) });

const rules: Record<string, ScreenRule> = {
  title: { world: "run", maps: ["menu"], mix: null },
  playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null },
  paused: { maps: ["menu"], mix: { fade: 0.25, volume: [1, 0.5, 0.4], lowpass: [0, 900, 700] } },
};

export const screens = defineScreenStack<string>({ id: "ui", state: "session", initial: "title", screens: rules });
export const gameStates = screens.states;

export const uiCommands = {
  show: (world: World, [view = "playing"]: readonly string[]) => {
    if (!(view in rules)) throw new Error(`Unknown screen: ${view}`);
    og.input.intent(world, UiAction, { action: "show", value: view });
  },
};

export function startUi(world: World): void {
  og.ui.configure(world, {
    theme: { radius: { panel: 10 } },
    font: (() => {
      const f = og.load.font(world, "base/fonts/InstrumentSans-Regular");
      if (!f.ok) throw new Error(f.reason);
      return f.value;
    })(),
    monoFont: (() => {
      const f = og.load.font(world, "base/fonts/PTMono-Regular");
      if (!f.ok) throw new Error(f.reason);
      return f.value;
    })(),
  });
  og.i18n.setLocale(world, "en");
  og.input.defineAction(world, { name: "session.pause", kind: "button", actionMap: "session", locked: true, bindings: [{ control: "Escape" }] });
  screens.go(world, "title");
}

export const UiRouter = defineSystem(
  "UiRouter",
  { reads: [UiAction], writes: [og.AudioSource, og.AudioSnapshot, og.PointerLock] },
  (_q, _t, world) => {
    screens.sync(world);
    if (screens.top(world) === "playing" && og.input.isActionJustPressed(world, "session.pause")) screens.push(world, "paused");
    for (const ev of world.events(UiAction)) {
      if (ev.action === "show") screens.go(world, ev.value);
    }
  },
);

function Hud(props: { world: World }) {
  const { world } = props;
  const st = useResource(OutpostState);
  const ask = (action: string, value = "") => og.input.intent(world, OutpostAction, { action, value });
  return (
    <View class="absolute inset-0 pointer-events-none">
      <SafeFrame class="justify-between">
        <View class="flex-row items-start justify-between p-5">
          <View class="flex-col gap-y-1 ps-3 border-s-2 border-s-cyan-300/90">
            <Text class="text-xs font-semibold tracking-[0.22em] uppercase text-cyan-300">{t("game.title")}</Text>
            <Text class="text-sm font-mono text-slate-100">{`${t("hud.camera")}: ${st()?.cameraMode === "fps" ? t("hud.fps") : t("hud.pan")}`}</Text>
            <Text class="text-xs font-mono text-cyan-100/85">{`${t("hud.squad")}: ${SQUAD_COUNT} units  ·  ${t("hud.formation")}: ${st()?.formation ?? "perimeter"}`}</Text>
          </View>
          <View class="flex-row gap-x-2 pointer-events-auto">
            <Button
              id="cam-pan"
              variant={st()?.cameraMode !== "fps" ? "primary" : "outline"}
              size="sm"
              label={t("hud.pan")}
              onPress={() => ask("cam", "pan")}
            >
              {t("hud.pan")}
            </Button>
            <Button
              id="cam-fps"
              variant={st()?.cameraMode === "fps" ? "primary" : "outline"}
              size="sm"
              label={t("hud.fps")}
              onPress={() => ask("cam", "fps")}
            >
              {t("hud.fps")}
            </Button>
          </View>
        </View>
        <View class="flex-row items-center justify-end gap-x-3 p-5">
          <KeyHints
            hints={[
              { action: "toggleCam", label: t("hud.camera") },
              { action: "rallySquad", label: t("hud.rally") },
              { action: "toggleVortex", label: t("hud.vortex") },
            ]}
          />
        </View>
      </SafeFrame>
    </View>
  );
}

export function mountUi(world: World): void {
  const stackStore = screens.stores(world).stack;
  const play = () => og.input.intent(world, UiAction, { action: "show", value: "playing" });

  mount(world, () => (
    <Show when={useStore(stackStore)().at(-1) === "playing"}>
      <Hud world={world} />
    </Show>
  ), {}, { layer: "hud" });

  mount(world, () => {
    const view = () => useStore(stackStore)().at(-1) ?? "title";
    return (
      <View class="absolute inset-0 pointer-events-none" focusGroup="wrap" focusMemory label={t("game.title")}>
        <Show when={view() === "title"}>
          <View class={`absolute inset-0 pointer-events-auto ${screens.transitionClass("title")}`} modal focusGroup="stop" focusMemory>
            <View class="absolute inset-0 bg-gradient-to-r from-[#07101c]/88 via-[#07101c]/42 to-transparent" />
            <SafeFrame class="justify-center">
              <View class="flex-col items-start gap-y-4 max-w-lg ps-8">
                <Text class="text-xs font-semibold tracking-[0.26em] uppercase text-cyan-300">{t("game.tagline")}</Text>
                <Text role="heading" level={1} class="text-6xl leading-none font-bold tracking-[0.04em] uppercase text-slate-50">{t("game.title")}</Text>
                <Text class="text-sm leading-relaxed text-slate-200">{t("game.premise")}</Text>
                <Button id="deploy-squad" variant="primary" size="lg" autofocus onPress={play} label={t("menu.deploy")}>{t("menu.deploy")}</Button>
              </View>
            </SafeFrame>
          </View>
        </Show>
        <Show when={view() === "paused"}>
          <View class={`absolute inset-0 bg-[#07101c]/82 pointer-events-auto ${screens.transitionClass("paused")}`} modal focusGroup="stop" focusMemory onAction={{ back: play, start: play }}>
            <SafeFrame class="items-center justify-center">
              <View class="flex-col items-center gap-y-4 bg-[#0d192b]/95 border border-cyan-400/35 rounded-panel p-6 w-pane-xs">
                <Text role="heading" level={1} class="text-3xl font-bold uppercase text-slate-50">{t("menu.paused")}</Text>
                <MenuList wrap label={t("menu.paused")} class="w-full">
                  <MenuEntry id="resume" label={t("menu.resume")} size="md" autofocus onPress={play} />
                </MenuList>
              </View>
            </SafeFrame>
          </View>
        </Show>
      </View>
    );
  }, {}, { layer: "menu" });
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "" };
}
