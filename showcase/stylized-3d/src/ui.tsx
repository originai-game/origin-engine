import { og, type World } from "@origingame/engine";
import { For, Image, Show, Text, View, mount, t, useResource } from "@origingame/engine/ui";
import { AbilitySlot, InputGlyph, Pressable, SafeFrame, Screen, defineScreenStack, useScreen } from "@origingame/engine/ui/controls";
import { DASH_TICKS, LOOKS, type LookName, ShrineAction, ShrineState } from "./shrine.ts";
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

const heading = "font-sans font-bold text-fg-strong text-shadow-lg";
const kicker = "font-sans text-xs font-semibold tracking-[0.26em] uppercase text-accent-ink";
const seal = "rounded-full border-2 border-accent overflow-hidden";
const ribbon = "flex-row items-center gap-x-4 border-b border-accent/50 hover:border-accent active:translate-y-px py-2 pe-4";

function BladeStatus() {
  const st = useResource(ShrineState);
  return (
    <View class="flex-row items-center gap-x-3 text-shadow-soft p-1 pe-5">
      <Image src="base/ui/icon-blade" class={`size-12 ${seal}`} />
      <View class="flex-col">
        <Text class="text-accent-ink text-sm">{st()?.equipped ? t("hud.equipped") : t("hud.sheathed")}</Text>
        <Text class={heading}>{t("hud.attack", { power: st()?.attackPower ?? 25 })}</Text>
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
  return (
    <SafeFrame class="pointer-events-none">
      <View class="absolute inset-x-0 bottom-0 h-36 bg-gradient-to-t from-shade/90 to-transparent" />
      <Pressable id="cycle-style" label={t("hud.style")} valueText={t(`look.${look()}`)} onPress={cycle}
        class="absolute bottom-5 start-5 flex-row items-center gap-x-3 pointer-events-auto hover:text-accent py-3">
        <View class="flex-col gap-y-1">
          <Text class={`${heading} text-xl`}>{t(`look.${look()}`)}</Text>
          <View class="flex-row items-center gap-x-2">
            <For each={[...LOOKS]}>{(name: () => string) => <View class={`w-4 h-2 rounded-full -rotate-12 ${look() === name() ? "bg-accent" : "bg-tint/35"}`} />}</For>
          </View>
        </View>
        <InputGlyph action="cycleLook" variant="badge" />
        <Text class="text-sm text-accent-ink">{t("hud.style")}</Text>
      </Pressable>
      <Show when={st()?.styleTicks}>
        <View class="absolute inset-x-0 top-8 items-center">
          <View class="items-center flex-col px-10 py-3">
            <Text class={kicker}>{t("hud.awaken")}</Text>
            <Text class={`${heading} text-3xl`}>{t(`look.${look()}`)}</Text>
          </View>
        </View>
      </Show>
      <Show when={st()?.bladeTicks}><View class="absolute bottom-32 end-8"><BladeStatus /></View></Show>
      <View class="absolute bottom-5 end-6 flex-row items-end gap-x-5 pointer-events-auto">
        <Pressable id="dash" label={t("hud.dash")} onPress={() => ask("dash")}>
          <AbilitySlot slotClass={seal} icon="base/ui/icon-dash" name={t("hud.dash")} action="dash" cooldown={(st()?.dashTicks ?? 0) / TICKS_PER_SECOND} cooldownMax={DASH_TICKS / TICKS_PER_SECOND} showName />
        </Pressable>
        <Pressable id="blade" label={t("hud.blade")} pressed={!!st()?.equipped} onPress={() => ask("equip")} class="mb-3">
          <AbilitySlot slotClass={`${seal} size-16`} icon="base/ui/icon-blade" name={st()?.equipped ? t("hud.blade") : t("hud.sheathed")} action="toggleBlade" ready={!!st()?.equipped} showName />
        </Pressable>
        <Pressable id="beam" label={t("hud.beam")} pressed={!!st()?.beamOn} onPress={() => ask("beam")}>
          <AbilitySlot slotClass={seal} icon="base/ui/icon-beam" name={st()?.beamOn ? t("hud.beam") : t("hud.dark")} action="toggleBeam" ready={!!st()?.beamOn} showName />
        </Pressable>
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
        <View class="flex-col items-center gap-y-4 w-96">
          <View class="absolute top-0 size-52 bg-accent/20 rounded-full border border-accent/50" />
          <Text role="heading" level={1} class={`${heading} text-7xl leading-none text-center w-80`}>{t("game.title")}</Text>
          <Text class={kicker}>{t("game.tagline")}</Text>
          <Pressable id="enter-shrine" label={t("menu.enter")} class={`${ribbon} mt-8`} autofocus onPress={play}>
            <Image src="base/ui/icon-blade" class={`size-14 ${seal}`} />
            <Text class="font-bold text-lg tracking-widest uppercase text-fg-strong text-shadow-soft">{t("menu.enter")}</Text>
          </Pressable>
        </View>
      </Screen>
      <Screen stack={screens} name="paused" scrim class="flex-col justify-center items-center gap-y-6" onBack={play}>
        <Text role="heading" level={1} class={`${heading} text-4xl`}>{t("menu.paused")}</Text>
        <BladeStatus />
        <Pressable id="resume" label={t("menu.resume")} class={ribbon} autofocus onPress={play}>
          <Image src="base/ui/icon-dash" class={`size-12 ${seal}`} />
          <Text class="font-bold text-lg tracking-widest uppercase text-fg-strong text-shadow-soft">{t("menu.resume")}</Text>
        </Pressable>
      </Screen>
    </View>
  ), {}, { layer: "menu" });
}

export function uiFacts(world: World) {
  return { screen: screens.top(world) ?? "" };
}
