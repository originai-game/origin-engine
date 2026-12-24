import { og, type World } from "@origingame/engine";
import { For, Image, Show, Text, View, mount, t, useResource } from "@origingame/engine/ui";
import { InputGlyph, Pressable, SafeFrame, Screen, TouchPause, WorldAnchor, useScreen } from "@origingame/engine/ui/controls";
import { DRONE_COUNT, OutpostAction, OutpostState, SQUAD_COUNT } from "./outpost.ts";
import { screens } from "./screens.ts";
import "../content/strings/game.en.ts";

export function startUi(world: World): void {
  og.ui.configure(world, {
    // The skin: the scrim and the wells take the scene's dusk, the panels its plate.
    theme: {
      radius: { panel: 10 },
      colors: {
        accent: "#67e8f9",
        "accent-hover": "#a5f3fc",
        "accent-active": "#22d3ee",
        "accent-fg": "#04202a",
        "accent-ink": "#a5f3fc",
        focus: "#67e8f9",
        shade: "#07101c",
        "layer-1": "#0d192b",
      },
    },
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
const drones = Array.from({ length: DRONE_COUNT }, (_, i) => i);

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
  const brain = useResource(og.CameraBrain);
  const panCamera = world.find("pan-vcam");
  const fpsCamera = world.find("fps-vcam");
  const linked = () => brain()?.blend === 1 && brain()?.live === (fps() ? fpsCamera : panCamera);
  const viewLabel = () => linked() ? t(fps() ? "hud.fps" : "hud.pan") : t("hud.switching");
  const next = () => st()?.formation === "wedge" ? "perimeter" : "wedge";
  const point = () => st()?.pointUnit ?? 0;
  const units = squad.map(n => world.find(`commando-${n - 1}`));
  const hostileEntities = drones.map(i => world.find(`drone-${i}`));
  const pointLabel = () => point() ? t("hud.point", { unit: point() }) : t("hud.squad");
  const coolant = () => st()?.vortexOn ? t("hud.vortex") : t("hud.off");
  const phase = () => st()?.phase ?? "contact";
  const engaged = () => (st()?.engaged ?? 0) !== 0;
  const dronesLeft = () => st()?.dronesLeft ?? DRONE_COUNT;
  const droneAlive = (idx: number) => (((st()?.droneMask ?? 0) & (1 << idx)) !== 0);
  const objectiveText = () => {
    if (phase() === "charging") {
      return t("hud.objective.charging", { pct: Math.min(100, Math.round((st()?.beaconProgress ?? 0) * 100)) });
    }
    if (phase() === "beacon") return t("hud.objective.beacon");
    return t("hud.objective.contact", { left: dronesLeft() });
  };
  const confirmation = () => {
    switch (st()?.order) {
      case "rally": return t("hud.issued", { formation: t(`formation.${st()?.formation}`) });
      case "cam": return t("hud.link");
      case "point": return pointLabel();
      case "engage": return t("hud.engagedOrder");
      case "beacon": return t("hud.beaconOrder");
      default: return coolant();
    }
  };
  return (
    <SafeFrame class="pointer-events-none">
      <For each={squad}>{(unit: () => number) => (
        <WorldAnchor target={units[unit() - 1]} offset={[0, 2, 0]} declutter="stack" clamp="edge"
          priority={point() === unit() ? 1 : 0} class="size-9 -translate-x-1/2 -translate-y-1/2">
          <Pressable id={`unit-${unit()}`} tabIndex={-1} label={t("hud.point", { unit: unit() })} pressed={point() === unit()}
            onPress={() => ask("point", String(unit() === point() ? 0 : unit()))}
            class="size-9 items-center justify-center flex-col">
            <Text class={`font-mono text-xs px-1 ${unit() === point() ? "bg-[#ffca68] text-accent-fg" : "bg-shade/75 text-accent-ink hover:bg-accent hover:text-accent-fg"}`}>{`0${unit()}`}</Text>
            <View class={unit() === point() ? "w-1 h-2 bg-[#ffca68]" : "w-1 h-1 bg-accent"} />
          </Pressable>
        </WorldAnchor>
      )}</For>
      <For each={drones}>{(idx: () => number) => (
        <Show when={droneAlive(idx())}>
          <WorldAnchor target={hostileEntities[idx()]} offset={[0, 1.15, 0]} declutter="stack"
            class="w-10 h-6 -translate-x-1/2 -translate-y-1/2">
            <View class="items-center flex-col">
              <Text class="font-mono text-[10px] px-1 bg-[#3a0a0e]/85 text-[#ff7078] border border-[#ff424e]/80">{`H-${idx() + 1}`}</Text>
              <View class="w-1 h-1 bg-[#ff424e]" />
            </View>
          </WorldAnchor>
        </Show>
      )}</For>
      <View class="absolute start-4 top-4 flex-col items-start gap-y-1 border-s-2 border-accent bg-gradient-to-r from-shade/90 to-transparent ps-3 pe-10 py-1.5">
        <Formation />
        <Text class="font-bold text-sm text-fg text-shadow-lg">{pointLabel()}</Text>
        <Text class={`font-mono text-xs tracking-[0.06em] uppercase ${phase() === "contact" ? "text-[#ff858d]" : "text-accent"}`}>{objectiveText()}</Text>
      </View>
      <Show when={st()?.orderTicks && (st()?.order !== "cam" || linked())}>
        <View class="absolute inset-x-0 top-6 items-center">
          <Text class={`${kicker} bg-shade/90 px-5 py-2 border-x-2 border-accent`}>{confirmation()}</Text>
        </View>
      </Show>
      <Pressable id="switch-view" tabIndex={-1} label={t("hud.camera")} valueText={viewLabel()} onPress={() => ask("cam", fps() ? "pan" : "fps")}
        class="absolute top-5 end-5 flex-row items-center gap-x-3 bg-shade/85 hover:bg-layer-1 px-4 py-2">
        <View class="flex-col items-end">
          <Text class={kicker}>{viewLabel()}</Text>
          <Text class="text-xs text-fg">{t("hud.camera")}</Text>
        </View>
        <InputGlyph action="toggleCam" shortcut part="key-badge" />
      </Pressable>
      <TouchPause class="absolute top-24 end-5" label={t("menu.paused")} />
      <Pressable id="rally" tabIndex={-1} class={`${command} start-4`} label={t("hud.rally")} valueText={t(`formation.${next()}`)} onPress={() => ask("rally", next())}>
        <Image src="base/ui/icon-rally" class="size-12" />
        <View class="flex-col">
          <Text class={kicker}>{t("hud.rally")}</Text>
          <Text class="font-bold text-fg">{t(`formation.${next()}`)}</Text>
        </View>
        <InputGlyph action="rallySquad" shortcut part="key-badge" />
      </Pressable>
      <Show when={phase() === "contact"}>
        <View class="absolute inset-x-0 bottom-4 items-center">
          <Pressable id="engage" tabIndex={-1} label={engaged() ? t("hud.engaging") : t("hud.engage")} pressed={engaged()}
            onPress={() => ask("engage", engaged() ? "off" : "on")}
            class={`flex-row items-center gap-x-3 px-4 py-2 border-b-2 ${engaged() ? "bg-[#3a0a0e]/85 border-[#ff4d57]" : "bg-shade/85 border-[#ff6b72] hover:bg-layer-1"}`}>
            <View class="flex-col">
              <Text class="font-mono text-[10px] tracking-[0.12em] uppercase text-[#ff858d]">{t("hud.hostiles", { left: dronesLeft() })}</Text>
              <Text class="font-bold text-sm text-fg">{engaged() ? t("hud.engaging") : t("hud.engage")}</Text>
            </View>
            <InputGlyph action="engageHostiles" shortcut part="key-badge" />
          </Pressable>
        </View>
      </Show>
      <Show when={phase() === "beacon" || phase() === "charging"}>
        <View class="absolute inset-x-0 bottom-4 items-center">
          <Pressable id="beacon" tabIndex={-1} label={phase() === "charging" ? t("hud.charging") : t("hud.beacon")}
            onPress={() => ask("beacon")}
            class="flex-row items-center gap-x-3 px-5 py-2.5 bg-shade/90 border-b-2 border-accent hover:bg-layer-1">
            <View class="flex-col">
              <Text class={kicker}>{phase() === "charging" ? t("hud.charging") : t("hud.beacon")}</Text>
              <Text class="font-bold text-sm text-fg">{objectiveText()}</Text>
            </View>
            <InputGlyph action="activateBeacon" shortcut part="key-badge" />
          </Pressable>
        </View>
      </Show>
      <Pressable id="coolant" tabIndex={-1} class={`${command} end-4`} label={coolant()} pressed={!!st()?.vortexOn} onPress={() => ask("vortex")}>
        <Image src="base/ui/icon-coolant" class={`size-12 ${st()?.vortexOn ? "" : "opacity-40"}`} />
        <Text class="font-bold text-fg">{coolant()}</Text>
        <InputGlyph action="toggleVortex" shortcut part="key-badge" />
      </Pressable>
    </SafeFrame>
  );
}

export function mountUi(world: World): void {
  const play = () => screens.request(world, "go", "playing");
  const restart = () => og.input.intent(world, OutpostAction, { action: "restart", value: "" });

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
      <Screen stack={screens} name="cleared" backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade/90 via-shade/55 to-transparent" />} class="flex-col justify-center items-start">
        <View class="flex-col items-start gap-y-5 p-10">
          <View class="flex-col items-start gap-y-1.5">
            <Text class={kicker}>{t("cleared.kicker")}</Text>
            <Text role="heading" level={1} class={`${heading} text-4xl`}>{t("cleared.title")}</Text>
          </View>
          <ClearedStats />
          <Pressable id="again" label={t("cleared.again")} class={deploy} autofocus onPress={restart}>
            <Image src="base/ui/icon-rally" class="size-12" />
            <Text class="uppercase font-mono tracking-wider text-accent-ink text-shadow-soft">{t("cleared.again")}</Text>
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

function ClearedStats() {
  const st = useResource(OutpostState);
  return (
    <View class="flex-col gap-y-1.5 border-s-2 border-accent ps-3">
      <Text class="font-mono text-fg text-sm">{t("cleared.drones")}</Text>
      <Text class="font-mono text-fg text-sm">{t("cleared.orders", { count: st()?.rallyCount ?? 0 })}</Text>
      <Text class="font-mono text-fg text-sm">{t("cleared.time", { secs: (st()?.elapsedOps ?? 0).toFixed(1) })}</Text>
    </View>
  );
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "" };
}
