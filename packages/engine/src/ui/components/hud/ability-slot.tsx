import type { Texture } from "@origingame/engine";
import { For, Show, Text, View, formatDuration, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import "./ability-slot.en.strings.ts";
import { Pressable } from "../../controls/pressable";
import { SlotFaceContent } from "./slot-base";

export interface AbilitySlotProps {
  /** Extra classes on the root, after its own. */
  class?: string;
  /** An icon of the atlas, drawn large on a gradient. */
  icon: string;
  /** Optional texture artwork drawn instead of the atlas icon; 0 or absent uses the icon; hidden while locked. */
  image?: Texture | 0 | undefined;
  /** Slot sizing hierarchy: item (compact), skill, or ultimate (hero, with the charge ring). Absent: ultimate when `ultimate` is 0 or more, item when it has a count, no cost and at most one charge, else skill. */
  kind?: "item" | "skill" | "ultimate" | undefined;
  /** What a screen reader calls it (Fireball); never drawn. */
  name: string;
  /** The action whose glyph the hotkey cap shows on the device used last (it follows a rebinding); empty is none. */
  action: string;
  /** A label for the cap instead of the action's glyph (Q, LB); empty shows the action's. */
  hotkey: string;
  /** Seconds of cooldown left, over the face (one decimal under 10 s, a duration from 10 s); 0 is ready. */
  cooldown: number;
  /** The cooldown's whole length in seconds; the sweep shows cooldown over it; 0 or less draws a full sweep while cooling. Default 1. */
  cooldownMax?: number;
  /** Charges ready, tucked cleanly inside the slot's top-end corner when maxCharges is over 1 and it is not locked. */
  charges: number;
  /** Charges it holds: pips up to 4, a figure past that; 0 or 1 is none. */
  maxCharges: number;
  /** How many are left (a quick item: potions, scrolls), at the bottom's end; 0 shows none. */
  count: number;
  /** Its cost (40, or as the game words it) in the face's top-start corner while not cooling, locked or an ultimate; empty or 0 is none (a shortage drop still shows when unaffordable). */
  cost: string | number;
  /** Not enough resource: dimmed icon with crisp red cost/shortage indicator; it can still be pressed. Default false. */
  unaffordable?: boolean;
  /** The target is out of range: dimmed icon with red range wash; it can still be pressed. Default false. */
  outOfRange?: boolean;
  /** Toggled on or channelling: a breathing glow and a primary edge (a lit ring on an ultimate). Default false. */
  active?: boolean;
  /** Not learnt yet: dark art under a lock; it cannot be pressed. Default false. */
  locked?: boolean;
  /** Cannot be used now: the art washed out under a red slash; it cannot be pressed. Default false. */
  disabled?: boolean;
  /** An ultimate's charge, a 0..1 fraction: larger, a gold ring filling round it and a percent (Ready at 1); negative is no charge: a plain slot, or with kind ultimate the large slot alone, with no ring or percent (a lit ring while active). Default -1. */
  ultimate?: number;
  /** Ranks learnt (lit diamonds under its key cap), out of maxLevel. */
  level: number;
  /** It fills the place it is given (a strip's), rather than standing at the theme's ability size. Default false. */
  fit?: boolean;
  /** Ranks it has; 0 draws no pips. */
  maxLevel: number;
  /** Fires when it is pressed, unless locked or disabled (cooling, unaffordable and out of range still fire). */
  onUse?: (e: UiEvent) => void;
}

/**
 * One skill, item or ultimate the player can use, with its key, cooldown,
 * charges, cost, ranks and ultimate charge; reports a press. A unified
 * ability/item slot: differentiates sizing hierarchy
 * (`item < skill < ultimate`), keeps cooldown sweep translucent so icons stay
 * recognizable beneath the countdown number, uses crisp dimmed-icon + red cost
 * indicator for unaffordable skills, and tucks charge pips cleanly inside the
 * slot's top-end corner. Reports onUse; the game decides whether it fires.
 *
 * Also known as: skill slot, spell slot, hotbar slot, ability icon, item slot, skill button, ultimate.
 */
export function AbilitySlot(props: AbilitySlotProps) {
  const ult = () => (props.ultimate ?? -1) >= 0 || props.kind === "ultimate";
  const isItem = () => !ult() && (props.kind === "item" || (props.kind === undefined && props.count > 0 && !props.cost && props.maxCharges <= 1));
  const charged = () => (props.ultimate ?? -1) >= 0;
  const charge = () => Math.min(Math.max(props.ultimate ?? 0, 0), 1);
  const full = () => ult() && charge() >= 1;
  const cooling = () => props.cooldown > 0;
  const off = () => props.locked || props.disabled;
  const sizeClass = () => props.fit ? "" : ult() ? "size-ultimate" : isItem() ? "size-lg" : "size-ability";
  return (
    <View class={`max-w-full items-center gap-0.5 data-fit:w-full ${props.class ?? ""}`} data-fit={props.fit} data-ultimate={ult()}>
      <Pressable
        class={`relative p-0 flex-row items-center justify-center ${sizeClass()} ${packClass("Ability", "box")} ${ult() ? packClass("Ability", "box", "ultimate") : ""} ${ult() ? packClass("Ability", "frame", "ultimate") : packClass("Ability", "frame")} ${props.active && !ult() ? packClass("Ability", "frame", "ready") : ""} ${off() ? packClass("Ability", "frame", "disabled") : ""} data-fit:w-full data-fit:h-auto data-fit:aspect-square`}
        onPress={(e) => props.onUse?.(e)}
        label={props.name}
        valueText={props.locked ? t("component.ability-slot.locked") : props.disabled ? t("component.ability-slot.unavailable") : cooling() ? formatNumber(props.cooldown, { decimals: 1 }) : t("component.ability-slot.ready")}
        disabled={off()}
        data-fit={props.fit}
      >
        <Show when={ult() && (charged() || props.active)}>
          <View class={`absolute inset-0 pointer-events-none ${packClass("Ability", "ring")} ${full() || props.active ? packClass("Ability", "ring", "ready") : ""}`}>
            <Show when={charged()}>
              <View class={`absolute inset-0 ${packClass("Ability", "ring", "fill")}`} wipe={charge()} role="meter" valueMin={0} valueMax={100} valueNow={charge() * 100} />
            </Show>
          </View>
        </Show>
        <View class={`absolute items-center justify-center overflow-hidden ${packClass("Ability", "face")} ${ult() ? packClass("Ability", "face", "ultimate") : ""}`}>
          <SlotFaceContent
            image={props.locked ? 0 : (props.image ?? 0)}
            glyph={props.locked ? "lock" : props.icon}
            iconClass={`${packClass("Ability", "icon")} ${off() || props.unaffordable || props.outOfRange ? packClass("Ability", "icon", "disabled") : ""}`}
            cooling={cooling()}
            cooldownFraction={(props.cooldownMax ?? 1) > 0 ? props.cooldown / (props.cooldownMax ?? 1) : 1}
            cooldownText={cooling() ? (props.cooldown < 10 ? formatNumber(props.cooldown, { decimals: 1 }) : formatDuration(props.cooldown)) : undefined}
            sweepClass={`${packClass("Ability", "sweep")} ${ult() ? packClass("Ability", "sweep", "ultimate") : ""}`}
            cooldownTextClass={packClass("Ability", "count")}
            dimmed={off() || props.unaffordable || props.outOfRange}
            dangerWash={props.unaffordable || props.outOfRange}
            dangerWashClass={packClass("Ability", "tint")}
            slash={props.disabled && !props.locked}
            slashClass={packClass("Ability", "slash")}
            cost={props.cost ? String(props.cost) : ""}
            unaffordable={props.unaffordable}
            showCost={(Boolean(props.cost) || props.unaffordable === true) && !cooling() && !props.locked && !ult()}
            costChipClass={props.unaffordable ? packClass("Ability", "chip", "short") : packClass("Ability", "chip", "cost")}
            charges={props.charges}
            chargesMax={!props.locked && props.maxCharges > 1 ? props.maxCharges : 0}
            countText={props.count > 0 ? formatNumber(props.count) : undefined}
            chargesClass={packClass("Ability", "chip", "charges")}
            chargePipClass={packClass("Ability", "charge")}
            countClass={packClass("Ability", "chip", "count")}
          />
        </View>
        <Show when={ult() && charged() && !cooling() && !off()}>
          <View class="absolute inset-x-0 -top-2.5 flex-row justify-center pointer-events-none">
            <Show when={!full()} fallback={<Text class={`whitespace-nowrap ${packClass("Ability", "chip", "ready")}`}>{t("component.ability-slot.ready")}</Text>}>
              <Text class={`whitespace-nowrap ${packClass("Ability", "chip", "ult")}`}>{`${formatNumber(charge() * 100, { decimals: 0 })}%`}</Text>
            </Show>
          </View>
        </Show>
      </Pressable>
      <Show when={props.hotkey || props.action}>
        <Text class={`relative -mt-3 max-w-full whitespace-nowrap overflow-hidden ${packClass("Ability", "chip", "key")}`} glyph={props.hotkey ? undefined : props.action}>
          {props.hotkey}
        </Text>
      </Show>
      <Show when={props.maxLevel > 0}>
        <View class="flex-row gap-0.5" role="meter" valueMin={0} valueMax={props.maxLevel} valueNow={props.level}>
          <For each={Array.from({ length: props.maxLevel }, (_, i) => i)}>
            {(i) => <View class={`${packClass("Ability", "pip")} ${i() < props.level ? packClass("Ability", "pip", "on") : ""}`} />}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<AbilitySlotProps>> = {
  default: {"icon":"fire","name":"Fireball","action":"","hotkey":"Q","cooldown":4.2,"cooldownMax":8,"charges":2,"maxCharges":3,"count":0,"cost":"40","unaffordable":false,"outOfRange":false,"active":false,"locked":false,"disabled":false,"ultimate":-1,"level":2,"maxLevel":3},
  ultimate: {"icon":"star","name":"Overdrive","action":"","hotkey":"R","cooldown":0,"charges":0,"maxCharges":0,"count":0,"cost":"","ultimate":0.62,"level":0,"maxLevel":0},
  ready: {"icon":"star","name":"Overdrive","action":"","hotkey":"R","cooldown":0,"charges":0,"maxCharges":0,"count":0,"cost":"","ultimate":1,"level":0,"maxLevel":0},
};
