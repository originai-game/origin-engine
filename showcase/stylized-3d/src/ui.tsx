import { og, type World } from "@origingame/engine";
import { For, Show, Text, View, mount, t, useResource } from "@origingame/engine/ui";
import { Button, KeyHints, MenuEntry, MenuList, Panel, SafeFrame, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { LOOKS, ShrineAction, ShrineState } from "./shrine.ts";
import "../content/strings/game.en.ts";

/** The screens: the title, play, and the pause menu that holds the world on Escape or the gamepad's Start. */
export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: {
    title: { world: "run", maps: ["menu"], mix: null },
    playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null },
    paused: { maps: ["menu"], mix: { fade: 0.25, volume: [1, 0.5, 0.4], lowpass: [0, 900, 700] } },
  },
  pause: { from: "playing", open: "paused" },
});

export function startUi(world: World): void {
  og.ui.configure(world, {
    // The skin: the scrim and the wells take the scene's dusk, the panels its plate.
    theme: { radius: { panel: 10 }, colors: { shade: "#180f24", "layer-1": "#1c132a" } },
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
  screens.start(world);
}

function Hud(props: { world: World }) {
  const { world } = props;
  const st = useResource(ShrineState);
  const ask = (action: string, value = "") => og.input.intent(world, ShrineAction, { action, value });
  return (
    <View class="absolute inset-0 pointer-events-none">
      <SafeFrame class="justify-between">
        <View class="flex-row items-start justify-between p-5">
          <View class="flex-col gap-y-1 ps-3 border-s-2 border-s-pink-200/90">
            <Text class="text-xs font-semibold tracking-[0.22em] uppercase text-pink-200">{t("game.title")}</Text>
            <Text class="text-sm font-mono text-stone-100">{`${t("hud.look")}: ${st()?.look ?? "anime"}`}</Text>
            <Text class="text-xs font-mono text-pink-100/85">
              {`${t("hud.blade")}: ${st()?.equipped ? t("hud.equipped") : t("hud.sheathed")} (+${st()?.attackPower ?? 25} ATK)`}
            </Text>
          </View>
          <View class="flex-row gap-x-2 pointer-events-auto">
            <For each={[...LOOKS]}>
              {(name: () => string) => (
                <Button
                  id={`look-${name()}`}
                  variant={st()?.look === name() ? "primary" : "outline"}
                  size="sm"
                  label={name()}
                  onPress={() => ask("look", name())}
                >
                  {name()}
                </Button>
              )}
            </For>
          </View>
        </View>
        <View class="flex-row items-center justify-end gap-x-3 p-5">
          <KeyHints
            hints={[
              { action: "dash", label: t("hud.dash") },
              { action: "toggleBlade", label: t("hud.blade") },
              { action: "toggleBeam", label: t("hud.beam") },
              { action: "cycleLook", label: t("hud.style") },
            ]}
          />
        </View>
      </SafeFrame>
    </View>
  );
}

export function mountUi(world: World): void {
  const play = () => screens.request(world, "go", "playing");

  mount(world, () => {
    const screen = useScreen(screens);
    return (
      <Show when={screen() === "playing"}>
        <Hud world={world} />
      </Show>
    );
  }, {}, { layer: "hud" });

  mount(world, () => (
    <View class="absolute inset-0 pointer-events-none" focusGroup="wrap" focusMemory label={t("game.title")}>
      <Screen
        stack={screens}
        name="title"
        class="justify-center"
        backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade/85 via-shade/40 to-transparent" />}
      >
        <View class="flex-col items-start gap-y-4 max-w-lg ps-8">
          <Text class="text-xs font-semibold tracking-[0.26em] uppercase text-pink-300">{t("game.tagline")}</Text>
          <Text role="heading" level={1} class="text-6xl leading-none font-bold tracking-[0.04em] uppercase text-stone-50">{t("game.title")}</Text>
          <Text class="text-sm leading-relaxed text-stone-200">{t("game.premise")}</Text>
          <Button id="enter-shrine" variant="primary" size="lg" autofocus onPress={play} label={t("menu.enter")}>{t("menu.enter")}</Button>
        </View>
      </Screen>
      <Screen stack={screens} name="paused" scrim class="items-center justify-center" onBack={play}>
        <Panel title={t("menu.paused")} level={1} size="xs" class="items-center" titleClass="text-3xl font-bold uppercase text-fg-strong">
          <MenuList wrap label={t("menu.paused")} class="w-full">
            <MenuEntry id="resume" label={t("menu.resume")} size="md" autofocus onPress={play} />
          </MenuList>
        </Panel>
      </Screen>
    </View>
  ), {}, { layer: "menu" });
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "" };
}
