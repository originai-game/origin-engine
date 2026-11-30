import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, packClass } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudBar } from "./bar";

export interface VitalsPanelProps {
  appearance: "rpg" | "shooter";
  label: string;
  name?: string | undefined;
  portrait?: Texture | 0 | undefined;
  levelText?: string | undefined;
  compact?: boolean | undefined;
  down?: boolean | undefined;
  health: number;
  healthMax: number;
  healthLabel: string;
  healthText: string;
  /** Shooter's external health figure; RPG uses in-track figures. */
  healthSummary?: string | undefined;
  healthMaximumText?: string | undefined;
  ghost?: number | undefined;
  low?: boolean | undefined;
  mana?: number | undefined;
  manaMax?: number | undefined;
  manaLabel?: string | undefined;
  manaText?: string | undefined;
  shield?: number | undefined;
  shieldMax?: number | undefined;
  shieldLabel?: string | undefined;
  segment?: number | undefined;
  class?: string | undefined;
}

/** Shared vitals composition; semantic adapters supply values and translated copy only. */
export function VitalsPanel(props: VitalsPanelProps) {
  const slot = useDockedHudSlot();
  const compact = () => slot?.().compact || props.compact === true;
  const caption = () => props.appearance === "shooter" ? `${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tag")}` : "";
  const barClass = () => `${packClass("Vitals", "bar")} ${packClass("Vitals", "bar", props.appearance)}`;
  return (
    <View
      class={`@container/vitals group/vitals relative w-full @Layout.text flex-row items-center gap-2.5 text-fg data-down:opacity-dim ${packClass("Vitals", "frame")} ${packClass("Vitals", "frame", props.appearance)} ${props.class ?? ""}`}
      role="group" label={props.label} data-compact={compact()} data-down={props.down} data-low={props.low}
    >
      <View class={`relative @Layout.content size-portrait @max-sm/vitals:size-control-sm group-data-compact/vitals:size-control-sm ${packClass("Vitals", "portrait")} ${packClass("Vitals", "portrait", props.appearance)}`}>
        <View class={`size-full overflow-hidden items-center justify-center bg-tile ${packClass("Vitals", "face")} ${packClass("Vitals", "face", props.appearance)}`}>
          <Show when={(props.portrait ?? 0) !== 0} fallback={<Icon class="size-1/2 text-fg-muted" name="person" />}>
            <Image class="size-full object-cover object-top" src={props.portrait ?? 0} />
          </Show>
        </View>
        <Show when={props.appearance === "rpg" && props.levelText}>
          <Text class={`absolute start-0 bottom-0 text-caption font-bold tabular-nums ${packClass("Chip", "frame")} rounded-capsule`}>{props.levelText}</Text>
        </Show>
      </View>
      <View class="@Layout.fill flex-col gap-1.5">
        <Show when={(props.name && (!compact() || props.appearance === "shooter")) || props.healthSummary || (props.appearance === "shooter" && props.levelText)}>
          <View class="flex-row flex-wrap items-baseline gap-2">
            <Show when={props.name && (!compact() || props.appearance === "shooter")}>
              <Text class={`@Layout.text text-sm font-bold ${caption()} ${packClass("Vitals", "name")}`}>{props.name}</Text>
            </Show>
            <Show when={props.appearance === "shooter" && props.levelText}>
              <Text class={`@Layout.content text-xs font-semibold ${caption()}`}>{props.levelText}</Text>
            </Show>
            <Show when={props.healthSummary}>
              <View class={`ms-auto flex-row items-baseline gap-1 @Layout.content ${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tight")}`}>
                <Text class={`text-title font-bold tabular-nums group-data-low/vitals:text-danger ${packClass("Vitals", "figure")}`}>{props.healthSummary}</Text>
                <Text class="text-caption tabular-nums text-fg-muted">{props.healthMaximumText}</Text>
              </View>
            </Show>
          </View>
        </Show>
        <Show when={(props.shieldMax ?? 0) > 0}>
          <HudBar value={props.shield ?? 0} max={props.shieldMax} kind="shield" segment={props.segment} name={props.shieldLabel} class={barClass()} />
        </Show>
        <HudBar value={props.health} max={props.healthMax} ghost={props.ghost} low={props.low} name={props.healthLabel} valueText={props.healthText} thick={!compact()} showValue={props.appearance === "rpg" && !compact()} class={barClass()} />
        <Show when={(props.manaMax ?? 0) !== 0}>
          <HudBar value={props.mana ?? 0} max={props.manaMax} kind="mana" name={props.manaLabel} valueText={props.manaText} showValue={!compact()} class={barClass()} />
        </Show>
      </View>
    </View>
  );
}
