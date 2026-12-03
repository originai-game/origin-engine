import { For, Show, Text, View, t, packClass } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import "./bar.en.strings.ts";

export interface HudBarProps {
  value: number;
  /** Its most; zero draws an empty bar. Default 1. */
  max?: number | undefined;
  /** Fill role: health, mana, stamina, shield or xp. */
  kind?: string | undefined;
  ghost?: number | undefined;
  /** Value per cell; zero leaves the track whole. */
  segment?: number | undefined;
  /** Explicit danger treatment, chosen by the game or semantic adapter. */
  low?: boolean | undefined;
  /** An explicit Bar.tone variant (for example warn). */
  tone?: string | undefined;
  showValue?: boolean | undefined;
  /** Thick track without requiring an in-track figure. showValue also requests thickness. */
  thick?: boolean | undefined;
  valueText?: string | undefined;
  /** Value labels normally sit in the centre; StatBar puts them at the end. */
  valueAtEnd?: boolean | undefined;
  name?: string | undefined;
  /** Additional healing, shown past the fill. */
  heal?: number | undefined;
  /** Absolute recoverable value, behind the fill. */
  recoverable?: number | undefined;
  shield?: number | undefined;
  shieldMax?: number | undefined;
  /** Extra classes, last on the meter root. */
  class?: string | undefined;
}

/**
 * The single HUD value-track renderer: a slanted well of its own width
 * (`Bar.size`, a pane wide at most), the fill in
 * its kind's colour, a bright trailing chunk of what a hit just took that
 * holds and drains, segment notches, a shield after the fill and the figure
 * riding inside, popping as it changes.
 */
export function HudBar(props: HudBarProps) {
  const slot = useDockedHudSlot();
  const max = () => props.max ?? 1;
  const share = (value: number) => max() > 0 ? Math.min(Math.max(value / max(), 0), 1) : 0;
  const kind = () => props.kind ?? "health";
  const tone = () => props.low ? "low" : props.tone ?? (kind() !== "health" ? kind() : undefined);
  const text = () => props.valueText ?? t("hud.bar.figure", { now: props.value, max: max() });
  const cells = () => (props.segment ?? 0) > 0 && max() > 0 ? max() / (props.segment ?? 1) : 1;
  const name = () => props.name || (kind() === "mana" ? t("hud.bar.mana") : kind() === "stamina" ? t("hud.bar.stamina") : kind() === "shield" ? t("hud.bar.shield") : kind() === "xp" ? t("hud.bar.xp") : t("hud.bar.health"));

  // Split damage-drain trail vs instant heal: only lag the ghost when value decreases (or explicit ghost > value).
  let prevValue = props.value;
  let lastWasLoss = false;
  const isDraining = () => {
    const cur = props.value;
    if (cur < prevValue) lastWasLoss = true;
    else if (cur > prevValue) lastWasLoss = false;
    prevValue = cur;
    return lastWasLoss || (props.ghost !== undefined && props.ghost > cur);
  };
  const hpShare = () => share(props.value);
  const shieldShare = () => (props.shieldMax ?? 0) > 0 && (props.shield ?? 0) > 0
    ? Math.min(Math.max((props.shield ?? 0) / (props.shieldMax ?? 1), 0), 1)
    : 0;
  // Stack shield cleanly after HP fill; if HP + shield exceeds 100%, anchor at the right end so left HP stays readable.
  const shieldStart = () => Math.max(0, Math.min(hpShare(), 1 - shieldShare()));

  return (
    <View
      class={`group/bar relative @Layout.text ${packClass("Bar", "size")} ${packClass("Bar", "frame")} ${props.showValue || props.thick ? packClass("Bar", "frame", "thick") : ""} ${props.low ? packClass("Bar", "frame", "low") : ""} ${props.class ?? ""}`}
      role="meter" label={name()} valueMin={0} valueMax={Math.max(max(), 0)}
      valueNow={Math.min(Math.max(props.value, 0), Math.max(max(), 0))} valueText={text()}
      data-mana={kind() === "mana"} data-stamina={kind() === "stamina"}
      data-shield={kind() === "shield"} data-xp={kind() === "xp"}
      data-low={props.low} data-compact={slot?.().compact}
    >
      <Show when={(props.recoverable ?? 0) > props.value}>
        <View class={`absolute start-0 top-0 h-full ${packClass("Bar", "recoverable")}`} style={{ width: `${share(props.recoverable ?? 0) * 100}%` }} />
      </Show>
      <View
        class={`absolute start-0 top-0 h-full ${packClass("Bar", "ghost")} ${isDraining() ? packClass("Bar", "trail") : "transition-none"}`}
        style={{ width: `${share(Math.max(props.ghost ?? props.value, props.value)) * 100}%` }}
      />
      <Show when={(props.heal ?? 0) > 0}>
        <View class={`absolute start-0 top-0 h-full ${packClass("Bar", "heal")}`} style={{ width: `${share(props.value + (props.heal ?? 0)) * 100}%` }} />
      </Show>
      <View class={`absolute start-0 top-0 h-full ${packClass("Bar", "fill")} ${packClass("Bar", "tone")} ${tone() ? packClass("Bar", "tone", tone()) : ""}`} style={{ width: `${hpShare() * 100}%` }} />
      <Show when={shieldShare() > 0}>
        <View
          class={`absolute top-0 h-full border-y-regular border-ally ${packClass("Bar", "shield")}`}
          style={{ start: `${shieldStart() * 100}%`, width: `${shieldShare() * 100}%` }}
        />
      </Show>
      <For each={Array.from({ length: Math.max(Math.ceil(cells()) - 1, 0) }, (_, i) => i)}>
        {(i) => <View class={`absolute top-0 bottom-0 ${packClass("Bar", "tick")}`} style={{ start: `${((i() + 1) / cells()) * 100}%` }} />}
      </For>
      <Show when={props.showValue}>
        <View class={`absolute inset-0 flex-row items-center px-1 overflow-hidden pointer-events-none ${props.valueAtEnd ? "justify-end" : "justify-center"}`}>
          <Text class={`whitespace-nowrap ${packClass("Bar", "value")}`} cue="pop" cueKey={props.value}>{text()}</Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<HudBarProps>> = {
  default: { value: 2184, max: 3420, ghost: 2668, segment: 500, showValue: true },
  mana: { value: 72, max: 100, kind: "mana", segment: 25 },
  cells: { value: 5, max: 8, kind: "stamina", segment: 1 },
  shield: { value: 60, max: 100, kind: "shield", segment: 25 },
  figure: { value: 62, max: 72, showValue: true, ghost: 70, heal: 6 },
  low: { value: 42, max: 3420, ghost: 300, low: true },
  empty: { value: 0, max: 0 },
  overflow: { value: 999999, max: 10, kind: "xp", ghost: 2000000, segment: 3, name: "Experience towards the next level of the Ninefold Gate" },
};
