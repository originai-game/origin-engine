import { og, type World } from "@origingame/engine";
import { For, Show, Text, View, mount, t, useResource } from "@origingame/engine/ui";
import { AbilitySlot, KeyHints, MenuEntry, MenuList, Readout, SafeFrame, Screen, Tab, Tabs, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { DASH_TICKS, LOOKS, ShrineAction, ShrineState } from "./shrine.ts";
import "../content/strings/game.en.ts";

const TICKS_PER_SECOND = 60;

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
    // The skin: blossom pink for what the player acts on, the scene's dusk for the scrim and the wells.
    theme: { radius: { panel: 10 }, colors: { accent: "#f9a8d4", "accent-hover": "#fbcfe8", "accent-active": "#f472b6", "accent-fg": "#2a0a1c", "accent-ink": "#fbcfe8", shade: "#180f24", "layer-1": "#1c132a" } },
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

const heading = "font-sans font-bold tracking-[0.04em] uppercase text-fg-strong text-shadow-lg";
const kicker = "font-sans text-xs font-semibold tracking-[0.26em] uppercase text-accent-ink";

function Hud(props: { world: World }) {
  const { world } = props;
  const st = useResource(ShrineState);
  const ask = (action: string, value = "") => og.input.intent(world, ShrineAction, { action, value });
  return (
    <SafeFrame class="pointer-events-none">
      {/* Top-start: what the blade strikes for */}
      <Readout
        class="absolute top-6 start-7"
        label={t("hud.blade")}
        value={`+${Math.round(st()?.attackPower ?? 25)}`}
        of={t("hud.attack")}
        note={st()?.equipped ? t("hud.equipped") : t("hud.sheathed")}
        tone={st()?.equipped ? "accent" : "neutral"}
      />
      {/* Top-end: the look the scene is drawn in */}
      <View class="absolute top-5 end-6 flex-col items-end gap-y-2 pointer-events-auto">
        <Text class={`${kicker} text-shadow-sm`}>{t("hud.look")}</Text>
        <Tabs label={t("hud.look")} value={st()?.look ?? "anime"} onValueChange={(look) => ask("look", look)} class="bg-gradient-to-l from-shade/65 to-transparent" tabClass="text-fg text-shadow-lift selected:text-accent-ink">
          <For each={[...LOOKS]}>{(name: () => string) => <Tab agentId={`look-${name()}`} value={name()}>{t(`look.${name()}`)}</Tab>}</For>
        </Tabs>
      </View>
      {/* Bottom-end: what the heroine can do, each on its key */}
      <View class="absolute bottom-6 end-6 flex-row items-end gap-x-3">
        <AbilitySlot icon="base/ui/icon-dash" name={t("hud.dash")} action="dash" cooldown={(st()?.dashTicks ?? 0) / TICKS_PER_SECOND} cooldownMax={DASH_TICKS / TICKS_PER_SECOND} showName />
        <AbilitySlot icon="base/ui/icon-blade" name={t("hud.blade")} action="toggleBlade" ready={(st()?.equipped ?? 1) !== 0} showName />
        <AbilitySlot icon="base/ui/icon-beam" name={t("hud.beam")} action="toggleBeam" ready={(st()?.beamOn ?? 1) !== 0} showName />
      </View>
      <KeyHints class="absolute bottom-7 start-7" hints={[{ action: "cycleLook", label: t("hud.style") }]} />
    </SafeFrame>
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
        <View class="flex-col items-start gap-y-7 max-w-lg ps-8">
          <View class="flex-col items-start gap-y-4">
            <Text class={kicker}>{t("game.tagline")}</Text>
            <Text role="heading" level={1} class={`${heading} text-6xl leading-none`}>{t("game.title")}</Text>
            <Text class="text-base leading-relaxed text-fg-soft text-shadow-sm">{t("game.premise")}</Text>
          </View>
          <MenuList wrap label={t("game.title")}>
            <MenuEntry id="enter-shrine" label={t("menu.enter")} size="lg" autofocus onPress={play} />
          </MenuList>
        </View>
      </Screen>
      <Screen stack={screens} name="paused" scrim class="flex-col justify-center items-start ps-8 gap-y-7" onBack={play}>
        <Text role="heading" level={1} class={`${heading} text-4xl leading-none`}>{t("menu.paused")}</Text>
        <MenuList wrap label={t("menu.paused")}>
          <MenuEntry id="resume" label={t("menu.resume")} size="md" autofocus onPress={play} />
        </MenuList>
      </Screen>
    </View>
  ), {}, { layer: "menu" });
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "" };
}
