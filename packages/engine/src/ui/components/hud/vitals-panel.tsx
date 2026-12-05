import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, packClass } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudBar } from "./bar";
import { HudCounter, HudLabel, HudPlate } from "./hud-plate";

export interface VitalsPanelProps {
  /** rpg (the health figure inside the bar, the level as a crest on the portrait, the name hidden when compact) or shooter (the level as a label beside the name). */
  appearance: "rpg" | "shooter";
  /** The panel's accessible name. */
  label: string;
  /** The character's name over the bars; empty is none. */
  name?: string | undefined;
  /** A head-and-shoulders texture; 0 or unset draws the person glyph. */
  portrait?: Texture | 0 | undefined;
  /** The level as the game words it (Lv 12): a crest on the portrait (rpg) or a label beside the name (shooter); empty is none. */
  levelText?: string | undefined;
  /** Compact layout: a smaller portrait, a thinner health bar, no figure in it and no mana text; a compact docked HUD slot sets it too. */
  compact?: boolean | undefined;
  /** The character is down (on data-down, for the pack to style). */
  down?: boolean | undefined;
  /** Current health, in healthMax's units. */
  health: number;
  /** Full health; 0 or less draws an empty bar. */
  healthMax: number;
  /** What a screen reader calls the health bar. */
  healthLabel: string;
  /** The health figure in words, inside the bar (rpg, not compact) and for screen readers. */
  healthText: string;
  /** Shooter's external health figure; RPG uses in-track figures. Empty is none. */
  healthSummary?: string | undefined;
  /** The maximum written after healthSummary (/ 100); shown only with it. */
  healthMaximumText?: string | undefined;
  /** Health before the last hit, in health's units: the trailing chunk of the hit. */
  ghost?: number | undefined;
  /** Low health: the health bar takes its danger look and the plate glows. */
  low?: boolean | undefined;
  /** Current mana, in manaMax's units. Default 0. */
  mana?: number | undefined;
  /** Full mana; 0 or unset hides the mana bar. */
  manaMax?: number | undefined;
  /** What a screen reader calls the mana bar. */
  manaLabel?: string | undefined;
  /** The mana figure in words, after the bar when not compact; empty is none. */
  manaText?: string | undefined;
  /** Current shield, in shieldMax's units. Default 0. */
  shield?: number | undefined;
  /** Full shield; 0 or less hides the shield bar. */
  shieldMax?: number | undefined;
  /** What a screen reader calls the shield bar. */
  shieldLabel?: string | undefined;
  /** Shield per cell of the shield bar; zero leaves it whole. */
  segment?: number | undefined;
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
}

/**
 * A character's vitals: portrait, name and level, health with the trailing
 * chunk of a hit, and optional shield and mana bars. Shared vitals
 * composition on its own emblem plate (HudPlate emblem): the
 * portrait with its level crest at the start, a thick primary health bar,
 * and the thinner shield and mana bars stepped under it. Semantic adapters
 * supply values and translated copy only.
 *
 * Also known as: unit frame, player frame, character frame, health panel, player status, hp panel.
 */
export function VitalsPanel(props: VitalsPanelProps) {
  const slot = useDockedHudSlot();
  const compact = () => slot?.().compact || props.compact === true;
  const barClass = () => `max-w-full ${packClass("Vitals", "bar")} ${packClass("Vitals", "bar", props.appearance)}`;
  return (
    <View
      class={`@container/vitals group/vitals relative w-full @Layout.text ${packClass("VitalsPanel", "root")} ${packClass("Vitals", "frame")} ${packClass("Vitals", "frame", props.appearance)} ${props.class ?? ""}`}
      role="group" label={props.label} data-compact={compact()} data-down={props.down} data-low={props.low}
    >
      <HudPlate variant="emblem" accent={props.low ? "glow" : "none"} tone="danger" compact={compact()} class="w-full py-2.5 gap-x-3 group-data-compact/vitals:py-1.5 group-data-compact/vitals:gap-x-2">
        <View class="relative @Layout.content flex-col items-center pb-2 group-data-compact/vitals:pb-0">
          <View class={`relative @Layout.content size-portrait @max-sm/vitals:size-control-sm group-data-compact/vitals:size-control-sm ${packClass("Vitals", "portrait")} ${packClass("Vitals", "portrait", props.appearance)}`}>
            <View class={`size-full overflow-hidden items-center justify-center ${packClass("VitalsPanel", "portrait")} ${packClass("Vitals", "face")} ${packClass("Vitals", "face", props.appearance)}`}>
              <Show when={(props.portrait ?? 0) !== 0} fallback={<Icon class={`size-1/2 ${packClass("VitalsPanel", "portrait-icon")}`} name="person" />}>
                <Image class="size-full object-cover object-top" src={props.portrait ?? 0} />
              </Show>
            </View>
          </View>
          <Show when={props.appearance === "rpg" && props.levelText}>
            <Text class={`absolute bottom-0 start-1/2 -translate-x-1/2 shadow-plate ${packClass("VitalsPanel", "level")} ${packClass("Chip", "frame")} ${packClass("Chip", "frame", "tight")} ${packClass("VitalsPanel", "level-shape")} text-2xs leading-tight px-1.5 py-0`}>{props.levelText}</Text>
          </Show>
        </View>
        <View class="@Layout.fill min-w-0 flex-col gap-1.5 py-0.5">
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
            <HudBar value={props.shield ?? 0} max={props.shieldMax} kind="shield" segment={props.segment} name={props.shieldLabel} class={`w-full ${barClass()}`} />
          </Show>
          <Show when={(props.manaMax ?? 0) !== 0}>
            <View class="flex-row items-center w-full gap-x-2 pb-0.5">
              <HudBar value={props.mana ?? 0} max={props.manaMax} kind="mana" name={props.manaLabel} valueText={props.manaText} class={`w-auto flex-1 min-w-xl ${barClass()}`} />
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
