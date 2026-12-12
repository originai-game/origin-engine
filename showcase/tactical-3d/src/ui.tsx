import { og, type World } from "@origingame/engine";
import { Show, Text, View, mount, t, useResource } from "@origingame/engine/ui";
import { AbilitySlot, InputGlyph, MenuEntry, MenuList, Readout, SafeFrame, Screen, Tab, Tabs, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { OutpostAction, OutpostState, SQUAD_COUNT } from "./outpost.ts";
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
    theme: { radius: { panel: 10 }, colors: { accent: "#67e8f9", "accent-hover": "#a5f3fc", "accent-active": "#22d3ee", "accent-fg": "#04202a", "accent-ink": "#a5f3fc", shade: "#07101c", "layer-1": "#0d192b" } },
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
  const st = useResource(OutpostState);
  const ask = (action: string, value = "") => og.input.intent(world, OutpostAction, { action, value });
  return (
    <SafeFrame class="pointer-events-none">
      {/* Top-start: the squad and how it stands */}
      <View class="absolute top-6 start-7 flex-row items-start gap-x-8">
        <Readout label={t("hud.squad")} value={SQUAD_COUNT} of={t("hud.units")} />
        <Readout label={t("hud.formation")} value={t(`formation.${st()?.formation ?? "perimeter"}`)} tone="accent" note={t("hud.rallies", { count: st()?.rallyCount ?? 0 })} />
      </View>
      {/* Top-end: the view the commander looks through */}
      <View class="absolute top-5 end-6 flex-col items-end gap-y-2 pointer-events-auto">
        <View class="flex-row items-center gap-x-2">
          <Text class={`${kicker} text-shadow-sm`}>{t("hud.camera")}</Text>
          <InputGlyph action="toggleCam" size="sm" variant="badge" />
        </View>
        <Tabs label={t("hud.camera")} value={st()?.cameraMode === "fps" ? "fps" : "pan"} onValueChange={(mode) => ask("cam", mode)} class="bg-gradient-to-l from-shade/65 to-transparent" tabClass="text-fg text-shadow-lift selected:text-accent-ink">
          <Tab agentId="cam-pan" value="pan">{t("hud.pan")}</Tab>
          <Tab agentId="cam-fps" value="fps">{t("hud.fps")}</Tab>
        </Tabs>
      </View>
      {/* Bottom-end: the squad's orders, each on its key */}
      <View class="absolute bottom-6 end-6 flex-row items-end gap-x-3">
        <AbilitySlot icon="base/ui/icon-rally" name={t("hud.rally")} action="rallySquad" showName />
        <AbilitySlot icon="base/ui/icon-coolant" name={t("hud.vortex")} action="toggleVortex" ready={(st()?.vortexOn ?? 1) !== 0} showName />
      </View>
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
        <View class="flex-col items-start gap-y-7 max-w-xl ps-8">
          <View class="flex-col items-start gap-y-4">
            <Text class={kicker}>{t("game.tagline")}</Text>
            <Text role="heading" level={1} class={`${heading} text-6xl leading-none`}>{t("game.title")}</Text>
            <Text class="text-base leading-relaxed text-fg-soft text-shadow-sm">{t("game.premise")}</Text>
          </View>
          <MenuList wrap label={t("game.title")}>
            <MenuEntry id="deploy-squad" label={t("menu.deploy")} size="lg" autofocus onPress={play} />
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
