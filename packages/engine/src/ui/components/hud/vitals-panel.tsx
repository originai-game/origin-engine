import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, packClass } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudBar } from "./bar";
import { HudCounter, HudLabel, HudPlate } from "./hud-plate";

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

/**
 * Shared vitals composition on its own emblem plate (HudPlate emblem): the
 * portrait with its level crest at the start, a thick primary health bar,
 * and the thinner shield and mana bars stepped under it. Semantic adapters
 * supply values and translated copy only.
 */
export function VitalsPanel(props: VitalsPanelProps) {
  const slot = useDockedHudSlot();
  const compact = () => slot?.().compact || props.compact === true;
  const barClass = () => `${packClass("Vitals", "bar")} ${packClass("Vitals", "bar", props.appearance)}`;
  return (
    <View
      class={`@container/vitals group/vitals relative w-full @Layout.text ${packClass("VitalsPanel", "root")} ${packClass("Vitals", "frame")} ${packClass("Vitals", "frame", props.appearance)} ${props.class ?? ""}`}
      role="group" label={props.label} data-compact={compact()} data-down={props.down} data-low={props.low}
    >
      <HudPlate variant="emblem" accent={props.low ? "glow" : "none"} tone="danger" compact={compact()} class="w-full gap-x-2.5 group-data-compact/vitals:gap-x-2">
        <View class={`relative @Layout.content size-portrait @max-sm/vitals:size-control-sm group-data-compact/vitals:size-control-sm ${packClass("Vitals", "portrait")} ${packClass("Vitals", "portrait", props.appearance)}`}>
          <View class={`size-full overflow-hidden items-center justify-center ${packClass("VitalsPanel", "portrait")} ${packClass("Vitals", "face")} ${packClass("Vitals", "face", props.appearance)}`}>
            <Show when={(props.portrait ?? 0) !== 0} fallback={<Icon class={`size-1/2 ${packClass("VitalsPanel", "portrait-icon")}`} name="person" />}>
              <Image class="size-full object-cover object-top" src={props.portrait ?? 0} />
            </Show>
          </View>
          <Show when={props.appearance === "rpg" && props.levelText}>
            <Text class={`absolute start-0 bottom-0 ${packClass("VitalsPanel", "level")} ${packClass("Chip", "frame")} ${packClass("VitalsPanel", "level-shape")}`}>{props.levelText}</Text>
          </Show>
        </View>
        <View class="@Layout.fill flex-col gap-1">
          <Show when={(props.name && (!compact() || props.appearance === "shooter")) || props.healthSummary || (props.appearance === "shooter" && props.levelText)}>
            <View class="flex-row flex-wrap items-baseline gap-x-2">
              <Show when={props.name && (!compact() || props.appearance === "shooter")}>
                <Text class={`@Layout.text ${packClass("VitalsPanel", "name")} truncate ${packClass("Vitals", "name")}`}>{props.name}</Text>
              </Show>
              <Show when={props.appearance === "shooter" && props.levelText}>
                <HudLabel class="@Layout.content">{props.levelText}</HudLabel>
              </Show>
              <Show when={props.healthSummary}>
                <View class="ms-auto flex-row items-baseline gap-1 @Layout.content">
                  <HudCounter class={`${packClass("VitalsPanel", "health")} ${packClass("Vitals", "figure")}`}>{props.healthSummary}</HudCounter>
                  <Text class={packClass("VitalsPanel", "health-max")}>{props.healthMaximumText}</Text>
                </View>
              </Show>
            </View>
          </Show>
          <HudBar value={props.health} max={props.healthMax} ghost={props.ghost} low={props.low} name={props.healthLabel} valueText={props.healthText} thick={!compact()} showValue={props.appearance === "rpg" && !compact()} class={barClass()} />
          <Show when={(props.shieldMax ?? 0) > 0}>
            <HudBar value={props.shield ?? 0} max={props.shieldMax} kind="shield" segment={props.segment} name={props.shieldLabel} class={`w-11/12 ${barClass()}`} />
          </Show>
          <Show when={(props.manaMax ?? 0) !== 0}>
            <View class="flex-row items-center w-11/12 gap-x-1.5">
              <HudBar value={props.mana ?? 0} max={props.manaMax} kind="mana" name={props.manaLabel} valueText={props.manaText} class={`@Layout.fill ${barClass()}`} />
              <Show when={!compact() && props.manaText}>
                <Text class={`@Layout.content ${packClass("VitalsPanel", "mana")} whitespace-nowrap`}>{props.manaText}</Text>
              </Show>
            </View>
          </Show>
        </View>
      </HudPlate>
    </View>
  );
}
