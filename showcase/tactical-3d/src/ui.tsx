import { og, type World } from "@origingame/engine";
import { For, Image, Show, Text, View, mount, t, useResource } from "@origingame/engine/ui";
import { InputGlyph, Pressable, SafeFrame, Screen, TouchPause, WorldAnchor, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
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
const kicker = "font-mono text-xs tracking-[0.12em] uppercase text-accent-ink";
const command = "absolute bottom-4 flex-row items-center gap-x-2 bg-shade/80 hover:bg-layer-1 active:bg-accent/30 border-s-2 border-accent pe-3";
const deploy = "flex-row items-center gap-x-3 border-b-2 border-accent hover:bg-accent/15 active:bg-accent/30 pe-4";
const squad = Array.from({ length: SQUAD_COUNT }, (_, i) => i + 1);

function Formation() {
  const st = useResource(OutpostState);
  const wedge = () => st()?.formation === "wedge";
  return (
    <View class="flex-row gap-x-2 items-center">
      <View class="w-10 h-6">
        <For each={squad}>{(unit: () => number) => (
          <View class="absolute size-1 bg-accent" style={{
            left: wedge() ? (unit() - 1) * 5 : 18 + 16 * Math.cos(unit() * Math.PI / 4),
            top: wedge() ? Math.abs(unit() - 4.5) * 5 : 10 + 9 * Math.sin(unit() * Math.PI / 4),
          }} />
        )}</For>
      </View>
      <Text class={kicker}>{t(wedge() ? "formation.wedge" : "formation.perimeter")}</Text>
    </View>
  );
}

function Hud(props: { world: World }) {
  const { world } = props;
  const st = useResource(OutpostState);
  const ask = (action: string, value = "") => og.input.intent(world, OutpostAction, { action, value });
  const fps = () => st()?.cameraMode === "fps";
  const next = () => st()?.formation === "wedge" ? "perimeter" : "wedge";
  const point = () => st()?.pointUnit ?? 0;
  const units = squad.map(n => world.find(`commando-${n - 1}`));
  const pointLabel = () => point() ? t("hud.point", { unit: point() }) : t("hud.squad");
  const coolant = () => st()?.vortexOn ? t("hud.vortex") : t("hud.off");
  const confirmation = () => {
    switch (st()?.order) {
      case "rally": return t("hud.issued", { formation: t(`formation.${st()?.formation}`) });
      case "cam": return t("hud.link");
      case "point": return pointLabel();
      default: return coolant();
    }
  };
  return (
    <SafeFrame class="pointer-events-none">
      <For each={squad}>{(unit: () => number) => (
        <WorldAnchor target={units[unit() - 1]} offset={[0, 2, 0]} declutter="stack" clamp="edge"
          priority={point() === unit() ? 1 : 0} class="size-9 -translate-x-1/2 -translate-y-1/2">
          <Pressable id={`unit-${unit()}`} label={t("hud.point", { unit: unit() })} pressed={point() === unit()}
            onPress={() => ask("point", String(unit() === point() ? 0 : unit()))}
            class="size-9 items-center justify-center flex-col">
            <Text class={`font-mono text-xs px-1 ${unit() === point() ? "bg-[#ffca68] text-accent-fg" : "bg-shade/75 text-accent-ink hover:bg-accent hover:text-accent-fg"}`}>{`0${unit()}`}</Text>
            <View class={unit() === point() ? "w-1 h-2 bg-[#ffca68]" : "w-1 h-1 bg-accent"} />
          </Pressable>
        </WorldAnchor>
      )}</For>
      <View class="absolute start-4 top-4 flex-col items-start gap-y-1 border-s-2 border-accent bg-gradient-to-r from-shade/90 to-transparent ps-3 pe-10 py-1">
        <Formation />
        <Text class="font-bold text-sm text-fg text-shadow-lg">{pointLabel()}</Text>
      </View>
      <Show when={st()?.orderTicks}>
        <View class="absolute inset-x-0 top-6 items-center">
          <Text class={`${kicker} bg-shade/90 px-5 py-2 border-x-2 border-accent`}>{confirmation()}</Text>
        </View>
      </Show>
      <Pressable id="switch-view" label={t("hud.camera")} valueText={fps() ? t("hud.fps") : t("hud.pan")} onPress={() => ask("cam", fps() ? "pan" : "fps")}
        class="absolute top-5 end-5 flex-row items-center gap-x-3 bg-shade/85 hover:bg-layer-1 px-4 py-2">
        <View class="flex-col items-end">
          <Text class={kicker}>{fps() ? t("hud.fps") : t("hud.pan")}</Text>
          <Text class="text-xs text-fg">{t("hud.camera")}</Text>
        </View>
        <InputGlyph action="toggleCam" shortcut variant="badge" />
      </Pressable>
      <TouchPause class="absolute top-24 end-5" label={t("menu.paused")} />
      <Pressable id="rally" class={`${command} start-4`} label={t("hud.rally")} valueText={t(`formation.${next()}`)} onPress={() => ask("rally", next())}>
        <Image src="base/ui/icon-rally" class="size-12" />
        <View class="flex-col">
          <Text class={kicker}>{t("hud.rally")}</Text>
          <Text class="font-bold text-fg">{t(`formation.${next()}`)}</Text>
        </View>
        <InputGlyph action="rallySquad" shortcut variant="badge" />
      </Pressable>
      <Pressable id="coolant" class={`${command} end-4`} label={coolant()} pressed={!!st()?.vortexOn} onPress={() => ask("vortex")}>
        <Image src="base/ui/icon-coolant" class={`size-12 ${st()?.vortexOn ? "" : "opacity-40"}`} />
        <Text class="font-bold text-fg">{coolant()}</Text>
        <InputGlyph action="toggleVortex" shortcut variant="badge" />
      </Pressable>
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
        class="justify-center px-8"
        backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade via-shade/35 to-transparent" />}
      >
        <View class="flex-col items-start gap-y-6">
          <View class="flex-col items-start gap-y-2">
            <Text class={kicker}>{t("game.tagline")}</Text>
            <Text role="heading" level={1} class={`${heading} text-5xl leading-none w-60`}>{t("game.title")}</Text>
          </View>
          <Pressable id="deploy-squad" label={t("menu.deploy")} class={deploy} autofocus onPress={play}>
            <Image src="base/ui/icon-rally" class="size-12" />
            <Text class="uppercase font-mono tracking-wider text-accent-ink text-shadow-soft text-lg">{t("menu.deploy")}</Text>
          </Pressable>
        </View>
      </Screen>
      <Screen stack={screens} name="paused" backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade via-shade/60 to-shade/20" />} class="flex-col justify-center items-start" onBack={play}>
        <View class="flex-col items-start gap-y-4 p-8">
          <Text class={kicker}>{t("game.tagline")}</Text>
          <Text role="heading" level={1} class={`${heading} text-3xl`}>{t("menu.paused")}</Text>
          <Status />
          <Pressable id="resume" label={t("menu.resume")} class={deploy} autofocus onPress={play}>
            <Image src="base/ui/icon-rally" class="size-12" />
            <Text class="uppercase font-mono tracking-wider text-accent-ink text-shadow-soft">{t("menu.resume")}</Text>
          </Pressable>
        </View>
      </Screen>
    </View>
  ), {}, { layer: "menu" });
}

function Status() {
  const st = useResource(OutpostState);
  return (
    <View class="flex-col gap-y-2 border-s-2 border-accent ps-3">
      <Formation />
      <Show when={st()?.pointUnit}><Text class="font-mono text-fg text-sm">{t("hud.point", { unit: st()?.pointUnit ?? 0 })}</Text></Show>
      <Text class="font-mono text-fg text-sm">{t("hud.rallies", { count: st()?.rallyCount ?? 0 })}</Text>
      <Text class="font-mono text-fg text-sm">{st()?.vortexOn ? t("hud.vortex") : t("hud.off")}</Text>
    </View>
  );
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "" };
}
