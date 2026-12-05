import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudBar } from "./bar";
import { HudCounter, HudLabel, HudPlate } from "./hud-plate";
import "./vitals-panel.en.strings.ts";

export interface VitalsPanelProps {
  /** rpg (the health figure inside the bar, the level as a crest on the portrait, the name hidden when compact) or shooter (the level as a label beside the name). Default rpg. */
  appearance?: "rpg" | "shooter" | undefined;
  /** The panel's accessible name. Default: the name, or Vitals when there is none. */
  label?: string | undefined;
  /** The character's name over the bars; empty is none. */
  name?: string | undefined;
  /** A head-and-shoulders texture; 0 or unset draws the person glyph. */
  portrait?: Texture | 0 | undefined;
  /** The level: a crest on the portrait (rpg) or a label beside the name (shooter); 0 or unset is none. */
  level?: number | undefined;
  /** The level as the game words it (Lv 12), in place of the level's own figure. */
  levelText?: string | undefined;
  /** Compact layout: a smaller portrait, a thinner health bar, no figure in it and no mana text; a compact docked HUD slot sets it too. */
  compact?: boolean | undefined;
  /** The character is down (on data-down, for the pack to style). */
  down?: boolean | undefined;
  /** Current health, in healthMax's units. */
  health: number;
  /** Full health; 0 or less draws an empty bar. */
  healthMax: number;
  /** What a screen reader calls the health bar. Default Health. */
  healthLabel?: string | undefined;
  /** The health figure in words, inside the bar (rpg, not compact) and for screen readers. Default: health / healthMax. */
  healthText?: string | undefined;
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
  /** What a screen reader calls the mana bar. Default Mana. */
  manaLabel?: string | undefined;
  /** The mana figure in words, after the bar when not compact; empty is none. Default: mana / manaMax. */
  manaText?: string | undefined;
  /** Current shield, in shieldMax's units. Default 0. */
  shield?: number | undefined;
  /** Full shield; 0 or less hides the shield bar. */
  shieldMax?: number | undefined;
  /** What a screen reader calls the shield bar. Default Shield. */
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
 * and the thinner shield and mana bars stepped under it. The numbers alone
 * draw it: it words the labels and figures itself unless the game gives its own.
 *
 * Also known as: unit frame, player frame, character frame, health panel, player status, hp panel.
 */
export function VitalsPanel(props: VitalsPanelProps) {
  const slot = useDockedHudSlot();
  const compact = () => slot?.().compact || props.compact === true;
  const appearance = () => props.appearance ?? "rpg";
  const levelText = () => props.levelText ?? ((props.level ?? 0) !== 0 ? formatNumber(props.level ?? 0) : "");
  const figure = (now: number, max: number) => t("component.vitals-panel.figure", { now: formatNumber(now), max: formatNumber(max) });
  const healthText = () => props.healthText ?? figure(props.health, props.healthMax);
  const manaText = () => props.manaText ?? figure(props.mana ?? 0, props.manaMax ?? 0);
  const barClass = () => `max-w-full ${packClass("Vitals", "bar")} ${packClass("Vitals", "bar", appearance())}`;
  return (
    <View
      class={`@container/vitals group/vitals relative w-full @Layout.text ${packClass("VitalsPanel", "root")} ${packClass("Vitals", "frame")} ${packClass("Vitals", "frame", appearance())} ${props.class ?? ""}`}
      role="group" label={props.label ?? (props.name || t("component.vitals-panel.name"))} data-compact={compact()} data-down={props.down} data-low={props.low}
    >
      <HudPlate variant="emblem" accent={props.low ? "glow" : "none"} tone="danger" compact={compact()} class="w-full py-2.5 gap-x-3 group-data-compact/vitals:py-1.5 group-data-compact/vitals:gap-x-2">
        <View class="relative @Layout.content flex-col items-center pb-2 group-data-compact/vitals:pb-0">
          <View class={`relative @Layout.content size-portrait @max-sm/vitals:size-control-sm group-data-compact/vitals:size-control-sm ${packClass("Vitals", "portrait")} ${packClass("Vitals", "portrait", appearance())}`}>
            <View class={`size-full overflow-hidden items-center justify-center ${packClass("VitalsPanel", "portrait")} ${packClass("Vitals", "face")} ${packClass("Vitals", "face", appearance())}`}>
              <Show when={(props.portrait ?? 0) !== 0} fallback={<Icon class={`size-1/2 ${packClass("VitalsPanel", "portrait-icon")}`} name="person" />}>
                <Image class="size-full object-cover object-top" src={props.portrait ?? 0} />
              </Show>
            </View>
          </View>
          <Show when={appearance() === "rpg" && levelText()}>
            <Text class={`absolute bottom-0 start-1/2 -translate-x-1/2 shadow-plate ${packClass("VitalsPanel", "level")} ${packClass("Chip", "frame")} ${packClass("Chip", "frame", "tight")} ${packClass("VitalsPanel", "level-shape")} text-2xs leading-tight px-1.5 py-0`}>{levelText()}</Text>
          </Show>
        </View>
        <View class="@Layout.fill min-w-0 flex-col gap-1.5 py-0.5">
          <Show when={(props.name && (!compact() || appearance() === "shooter")) || props.healthSummary || (appearance() === "shooter" && levelText())}>
            <View class="flex-row flex-wrap items-baseline gap-x-2">
              <Show when={props.name && (!compact() || appearance() === "shooter")}>
                <Text class={`@Layout.text ${packClass("VitalsPanel", "name")} truncate ${packClass("Vitals", "name")}`}>{props.name}</Text>
              </Show>
              <Show when={appearance() === "shooter" && levelText()}>
                <HudLabel class="@Layout.content">{levelText()}</HudLabel>
              </Show>
              <Show when={props.healthSummary}>
                <View class="ms-auto flex-row items-baseline gap-1 @Layout.content">
                  <HudCounter class={`${packClass("VitalsPanel", "health")} ${packClass("Vitals", "figure")}`}>{props.healthSummary}</HudCounter>
                  <Text class={packClass("VitalsPanel", "health-max")}>{props.healthMaximumText}</Text>
                </View>
              </Show>
            </View>
          </Show>
          <HudBar value={props.health} max={props.healthMax} ghost={props.ghost} low={props.low} name={props.healthLabel ?? t("component.vitals-panel.health")} valueText={healthText()} thick={!compact()} showValue={appearance() === "rpg" && !compact()} class={barClass()} />
          <Show when={(props.shieldMax ?? 0) > 0}>
            <HudBar value={props.shield ?? 0} max={props.shieldMax} kind="shield" segment={props.segment} name={props.shieldLabel ?? t("component.vitals-panel.shield")} class={`w-full ${barClass()}`} />
          </Show>
          <Show when={(props.manaMax ?? 0) > 0}>
            <View class="flex-row items-center w-full gap-x-2 pb-0.5">
              <HudBar value={props.mana ?? 0} max={props.manaMax} kind="mana" name={props.manaLabel ?? t("component.vitals-panel.mana")} valueText={manaText()} class={`w-auto flex-1 min-w-xl ${barClass()}`} />
              <Show when={!compact() && manaText()}>
                <Text class={`@Layout.content ${packClass("VitalsPanel", "mana")} whitespace-nowrap`}>{manaText()}</Text>
              </Show>
            </View>
          </Show>
        </View>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<VitalsPanelProps>> = {
  default: {"name":"Brenna","portrait":0,"level":12,"health":842,"healthMax":842,"mana":237,"manaMax":237},
  compact: {"name":"Idris","portrait":0,"level":11,"health":40,"healthMax":82,"mana":30,"manaMax":54,"compact":true},
  shooter: {"appearance":"shooter","name":"Vega","portrait":0,"levelText":"Lv 24","health":64,"healthMax":100,"healthSummary":"64","healthMaximumText":"/ 100","ghost":80,"shield":50,"shieldMax":100,"segment":25},
  low: {"appearance":"shooter","name":"Vega","portrait":0,"health":12,"healthMax":100,"healthSummary":"12","healthMaximumText":"/ 100","ghost":30,"low":true},
  down: {"name":"Brenna","portrait":0,"level":12,"health":0,"healthMax":842,"mana":0,"manaMax":237,"down":true},
};
