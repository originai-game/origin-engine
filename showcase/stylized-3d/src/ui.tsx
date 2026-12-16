import { og, type World } from "@origingame/engine";
import { For, Image, Show, Text, View, mount, t, useResource } from "@origingame/engine/ui";
import { AbilitySlot, InputGlyph, Pressable, SafeFrame, Screen, TouchPause, useScreen } from "@origingame/engine/ui/controls";
import { screens } from "./screens.ts";
import { BEAM_DURATION_TICKS, DASH_COOLDOWN_TICKS, LOOKS, type LookName, SLASH_TICKS, ShrineAction, ShrineState } from "./shrine.ts";
import "../content/strings/game.en.ts";
import "../content/strings/game.zh-CN.ts";

const TICKS_PER_SECOND = 60;
export { screens };

export function startUi(world: World): void {
  og.ui.configure(world, {
    theme: {
      radius: { panel: 12 },
      colors: {
        accent: "#f9a8d4",
        "accent-hover": "#fbcfe8",
        "accent-active": "#f472b6",
        "accent-fg": "#2a0a1c",
        "accent-ink": "#fbcfe8",
        focus: "#f9a8d4",
        shade: "#161026",
        "layer-1": "#1c132a",
        "fg-strong": "#faf4e8",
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

const heading = "font-sans font-bold text-fg-strong text-shadow-lg";
const kicker = "font-sans text-xs font-semibold tracking-[0.26em] uppercase text-accent-ink";
const seal = "rounded-full border-2 border-accent overflow-hidden";
const ribbon = "flex-row items-center gap-x-4 border-b border-accent/55 hover:border-accent active:translate-y-px py-2 pe-5";

function formatTime(ticks: number): string {
  const totalSec = ticks / TICKS_PER_SECOND;
  const mins = Math.floor(totalSec / 60);
  const secs = (totalSec % 60).toFixed(1).padStart(4, "0");
  return `${mins}:${secs}`;
}

function BladeStatus() {
  const st = useResource(ShrineState);
  return (
    <View class="flex-row items-center gap-x-3 rounded-full bg-shade/78 border border-accent/35 px-3 py-1.5 pe-5 text-shadow-soft">
      <Image src="base/ui/icon-blade" class={`size-10 ${seal}`} />
      <View class="flex-col">
        <Text class="text-accent-ink text-xs uppercase tracking-widest">{st()?.equipped ? t("hud.equipped") : t("hud.sheathed")}</Text>
        <Text class={`${heading} text-base`}>{t("hud.attack", { power: st()?.attackPower ?? 25 })}</Text>
      </View>
    </View>
  );
}

function Hud(props: { world: World }) {
  const { world } = props;
  const st = useResource(ShrineState);
  const ask = (action: string, value = "") => og.input.intent(world, ShrineAction, { action, value });
  const look = () => (st()?.look ?? "anime") as LookName;
  const cycle = () => ask("look", LOOKS[(LOOKS.indexOf(look()) + 1) % LOOKS.length]);
  const cleansed = () => st()?.cleansed ?? 0;
  const mask = () => st()?.sealMask ?? 0;
  const open = () => (st()?.hondenOpen ?? 0) === 1;

  return (
    <SafeFrame class="pointer-events-none">
      <TouchPause class="absolute top-5 end-5" label={t("menu.paused")} />
      <View class="absolute inset-x-0 bottom-0 h-28 bg-gradient-to-t from-shade/82 to-transparent" />

      {/* Top-left: Spirit Lantern Seal objective tracker */}
      <View class="absolute top-5 start-5 flex-col gap-y-1.5 rounded-xl bg-shade/74 border border-amber-300/35 px-4 py-2.5 shadow-plate">
        <View class="flex-row items-center gap-x-3">
          <Text class="font-sans text-xs font-semibold tracking-[0.2em] uppercase text-amber-200">{t("hud.seals")}</Text>
          <View class="flex-row items-center gap-x-1.5">
            <For each={[0, 1, 2]}>{(idx: () => number) => {
              const lit = () => (mask() & (1 << idx())) !== 0;
              return (
                <View class={`size-3 rounded-full border ${lit() ? "bg-amber-300 border-amber-100" : "bg-purple-500/45 border-purple-300/70"}`} />
              );
            }}</For>
          </View>
          <Text class="font-mono text-xs font-bold tabular-nums text-fg-strong">{`${cleansed()} / 3`}</Text>
        </View>
        <Text class="font-sans text-sm text-fg-strong/95 text-shadow-soft">
          {open() ? t("hud.obj.enter") : t("hud.obj.cleanse")}
        </Text>
      </View>

      {/* Top-center compact banner for Look switch or Honden unsealing */}
      <Show when={(st()?.bannerTicks ?? 0) > 0}>
        <View class="absolute inset-x-0 top-4 items-center">
          <View class="items-center flex-col rounded-full bg-shade/80 border border-amber-300/45 px-7 py-2 shadow-plate">
            <Text class="font-sans text-[11px] font-semibold tracking-[0.24em] uppercase text-amber-200">{t("hud.unsealed.kicker")}</Text>
            <Text class={`${heading} text-xl`}>{t("hud.unsealed.title")}</Text>
          </View>
        </View>
      </Show>
      <Show when={(st()?.bannerTicks ?? 0) === 0 && (st()?.styleTicks ?? 0) > 0}>
        <View class="absolute inset-x-0 top-4 items-center">
          <View class="items-center flex-col rounded-full bg-shade/76 border border-accent/40 px-6 py-1.5 shadow-plate">
            <Text class="font-sans text-[10px] font-semibold tracking-[0.24em] uppercase text-accent-ink">{t("hud.awaken")}</Text>
            <Text class={`${heading} text-lg`}>{t(`look.${look()}`)}</Text>
          </View>
        </View>
      </Show>

      {/* Bottom-left: stylized rounded indigo-ink NPR look switcher */}
      <Pressable
        id="cycle-style"
        tabIndex={-1}
        label={t("hud.style")}
        valueText={t(`look.${look()}`)}
        onPress={cycle}
        class="absolute bottom-5 start-5 flex-row items-center gap-x-3 rounded-full bg-shade/78 border border-accent/40 hover:border-accent px-4 py-2 shadow-plate"
      >
        <View class="flex-col gap-y-1">
          <Text class={`${heading} text-base leading-tight`}>{t(`look.${look()}`)}</Text>
          <View class="flex-row items-center gap-x-1.5">
            <For each={[...LOOKS]}>{(name: () => string) => (
              <View class={`w-3.5 h-1.5 rounded-full -rotate-12 ${look() === name() ? "bg-accent" : "bg-tint/35"}`} />
            )}</For>
          </View>
        </View>
        <InputGlyph action="cycleLook" shortcut variant="badge" />
        <Text class="text-xs font-medium tracking-wider uppercase text-accent-ink">{t("hud.style")}</Text>
      </Pressable>

      {/* Transient Blade Equip readout */}
      <Show when={(st()?.bladeTicks ?? 0) > 0}>
        <View class="absolute bottom-32 end-6">
          <BladeStatus />
        </View>
      </Show>

      {/* Bottom-right: Spirit Blade sheathe pill + Dash / Slash / Beam ability arc */}
      <View class="absolute bottom-5 end-6 flex-row items-end gap-x-4">
        <Pressable
          id="blade"
          tabIndex={-1}
          pressed={!!st()?.equipped}
          label={t("hud.blade")}
          onPress={() => ask("equip")}
          class="mb-2 flex-row items-center gap-x-2 rounded-full bg-shade/78 border border-accent/35 hover:border-accent px-3 py-1.5 shadow-plate"
        >
          <InputGlyph action="toggleBlade" shortcut variant="badge" />
          <Text class="text-xs font-semibold tracking-wider uppercase text-fg-strong">
            {st()?.equipped ? t("hud.sheathe") : t("hud.draw")}
          </Text>
        </Pressable>
        <Pressable id="dash" tabIndex={-1} label={t("hud.dash")} onPress={() => ask("dash")} class="rounded-2xl">
          <AbilitySlot
            slotClass={seal}
            icon="base/ui/icon-dash"
            name={t("hud.dash")}
            action="dash"
            cooldown={(st()?.dashCooldown ?? 0) / TICKS_PER_SECOND}
            cooldownMax={DASH_COOLDOWN_TICKS / TICKS_PER_SECOND}
            showName
          />
        </Pressable>
        <Pressable id="slash" tabIndex={-1} pressed={!!st()?.equipped} label={t("hud.slash")} onPress={() => ask("slash")} class="mb-3 rounded-2xl">
          <AbilitySlot
            pressed={!!st()?.equipped}
            slotClass={`${seal} size-16`}
            icon="base/ui/icon-blade"
            name={t("hud.slash")}
            action="slash"
            cooldown={(st()?.slashTicks ?? 0) / TICKS_PER_SECOND}
            cooldownMax={SLASH_TICKS / TICKS_PER_SECOND}
            showName
          />
        </Pressable>
        <Pressable id="beam" tabIndex={-1} pressed={!!st()?.beamOn} label={t("hud.beam")} onPress={() => ask("beam")} class="rounded-2xl">
          <AbilitySlot
            pressed={!!st()?.beamOn}
            slotClass={seal}
            icon="base/ui/icon-beam"
            name={t("hud.beam")}
            action="toggleBeam"
            cooldown={(st()?.beamTicks ?? 0) / TICKS_PER_SECOND}
            cooldownMax={BEAM_DURATION_TICKS / TICKS_PER_SECOND}
            showName
          />
        </Pressable>
      </View>
    </SafeFrame>
  );
}

function ClearedCard(props: { world: World }) {
  const { world } = props;
  const st = useResource(ShrineState);
  const restart = () => og.input.intent(world, ShrineAction, { action: "restart", value: "" });
  return (
    <View class="flex-col items-center gap-y-5 rounded-2xl bg-shade/88 border border-amber-300/45 px-12 py-9 shadow-plate">
      <Text class="font-sans text-xs font-semibold tracking-[0.28em] uppercase text-amber-200">{t("cleared.kicker")}</Text>
      <Text role="heading" level={1} class={`${heading} text-4xl`}>{t("cleared.title")}</Text>
      <View class="w-40 h-px bg-amber-300/45" />
      <View class="flex-row items-center gap-x-8 py-1">
        <View class="flex-col items-center">
          <Text class="text-[11px] uppercase tracking-widest text-accent-ink">{t("cleared.seals")}</Text>
          <Text class={`${heading} font-mono text-xl tabular-nums`}>{`${st()?.cleansed ?? 3} / 3`}</Text>
        </View>
        <View class="flex-col items-center">
          <Text class="text-[11px] uppercase tracking-widest text-accent-ink">{t("cleared.time")}</Text>
          <Text class={`${heading} font-mono text-xl tabular-nums`}>{formatTime(st()?.elapsedTicks ?? 0)}</Text>
        </View>
        <View class="flex-col items-center">
          <Text class="text-[11px] uppercase tracking-widest text-accent-ink">{t("cleared.best")}</Text>
          <Text class={`${heading} font-mono text-xl tabular-nums`}>{formatTime(st()?.bestTicks ?? st()?.elapsedTicks ?? 0)}</Text>
        </View>
      </View>
      <Pressable id="again" label={t("cleared.again")} class={`${ribbon} mt-2`} autofocus onPress={restart}>
        <Image src="base/ui/icon-blade" class={`size-12 ${seal}`} />
        <Text class="font-bold text-base tracking-widest uppercase text-fg-strong text-shadow-soft">{t("cleared.again")}</Text>
      </Pressable>
    </View>
  );
}

export function mountUi(world: World): void {
  const play = () => screens.request(world, "go", "playing");
  const restart = () => og.input.intent(world, ShrineAction, { action: "restart", value: "" });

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
        class="justify-center items-start ps-14"
        backdrop={() => <View class="absolute inset-0 bg-gradient-to-r from-shade/82 via-shade/32 to-transparent" />}
      >
        <View class="flex-col items-start gap-y-4 w-96">
          <Text class={kicker}>{t("game.tagline")}</Text>
          <Text role="heading" level={1} class={`${heading} text-7xl leading-none`}>{t("game.title")}</Text>
          <View class="w-32 h-px bg-amber-300/60 my-1" />
          <Pressable id="enter-shrine" label={t("menu.enter")} class={`${ribbon} mt-4`} autofocus onPress={play}>
            <Image src="base/ui/icon-blade" class={`size-14 ${seal}`} />
            <Text class="font-bold text-lg tracking-widest uppercase text-fg-strong text-shadow-soft">{t("menu.enter")}</Text>
          </Pressable>
        </View>
      </Screen>
      <Screen stack={screens} name="paused" scrim class="flex-col justify-center items-center gap-y-6" onBack={play}>
        <Text role="heading" level={1} class={`${heading} text-4xl`}>{t("menu.paused")}</Text>
        <BladeStatus />
        <View class="flex-row items-center gap-x-6">
          <Pressable id="resume" label={t("menu.resume")} class={ribbon} autofocus onPress={play}>
            <Image src="base/ui/icon-dash" class={`size-12 ${seal}`} />
            <Text class="font-bold text-lg tracking-widest uppercase text-fg-strong text-shadow-soft">{t("menu.resume")}</Text>
          </Pressable>
          <Pressable id="pause-restart" label={t("menu.restart")} class={ribbon} onPress={restart}>
            <Image src="base/ui/icon-blade" class={`size-12 ${seal}`} />
            <Text class="font-bold text-lg tracking-widest uppercase text-fg-strong text-shadow-soft">{t("menu.restart")}</Text>
          </Pressable>
        </View>
      </Screen>
      <Screen stack={screens} name="cleared" scrim class="flex-col justify-center items-center">
        <ClearedCard world={world} />
      </Screen>
    </View>
  ), {}, { layer: "menu" });
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "" };
}
