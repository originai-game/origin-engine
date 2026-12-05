import type { Texture } from "@origingame/engine";
import { For, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { AbilitySlot } from "./ability-slot";
import { Inline } from "../../layout/flow";
import "./ability-bar.en.strings.ts";

export interface AbilityBarSlot {
  /** The slot's key, handed back to `onUse`. */
  id: string;
  /** An icon of the atlas on its face. */
  icon: string;
  /** Texture artwork drawn instead of the icon; 0 or absent uses the icon. */
  image?: Texture | 0 | undefined;
  /** Its size in the strip: item (compact), skill or ultimate (largest). Absent: ultimate when `ultimate` is 0 or more, item when it has a count, no cost and at most one charge, else skill. */
  kind?: "item" | "skill" | "ultimate" | undefined;
  /** What a screen reader calls it (Fireball). */
  name: string;
  /** The og-input action whose glyph its key cap shows on the device used last; empty is none. */
  action: string;
  /** A label for the key cap instead of the action's glyph (Q, LB); empty shows the action's. */
  hotkey: string;
  /** Seconds of cooldown left; 0 is ready. */
  cooldown: number;
  /** The cooldown's whole length in seconds; the sweep shows cooldown over it; 0 or less draws a full sweep while cooling. */
  cooldownMax: number;
  /** Its cost (40), in the face's top-start corner while ready and not an ultimate; empty is none. */
  cost: string;
  /** Not enough resource: the icon dims and the cost turns to a shortage chip. */
  unaffordable: boolean;
  /** Not learnt yet: a lock over dark art; it cannot be used. */
  locked: boolean;
  /** Toggled on or channelling: a lit edge (a lit ring on an ultimate). */
  active: boolean;
  /** How many are left (potions, scrolls), in the bottom-end corner; 0 shows none. Default 0. */
  count?: number;
  /** Charges ready, shown when maxCharges is over 1. Default 0. */
  charges?: number;
  /** Charges it holds: pips up to 4, a figure past that; 0 or 1 shows none. Default 0. */
  maxCharges?: number;
  /** Ranks learnt, as lit pips under it. Default 0. */
  level?: number;
  /** Ranks it has; 0 draws no pips. Default 0. */
  maxLevel?: number;
  /** An ultimate's charge, a 0..1 fraction filling a ring round it with a percent; negative is none (a plain slot, or with kind ultimate the large slot alone). Default -1. */
  ultimate?: number;
  /** The target is out of range: the icon dims under a danger wash. Default false. */
  outOfRange?: boolean;
  /** Cannot be used now: the art washes out under a slash. Default false. */
  disabled?: boolean;
}

export interface AbilityBarProps {
  /** Extra classes on the strip, after its own. */
  class?: string;
  /** The slots, in order; each passes its AbilitySlot props straight through. */
  slots: ReadonlyArray<AbilityBarSlot>;
  /** The slots run top to bottom; false is a row. */
  column?: boolean;
  /** Fires when a slot is pressed (not while it is locked or disabled; cooling, unaffordable and out of range still fire), with the slot's `id`; the game decides whether it casts. */
  onUse?: (e: UiEvent, id: string) => void;
}

/**
 * The player's hotbar of skills, items and an ultimate, each with its key,
 * cooldown, charges, cost and ranks, from a list of slots; reports which one
 * the player uses. A strip of AbilitySlot blocks standing on the HUD's low
 * tray (Hud.tray): preserves the item < skill < ultimate sizing hierarchy
 * and passes every AbilitySlot prop (charges, maxCharges, level, maxLevel,
 * ultimate, outOfRange, disabled) straight through.
 *
 * Also known as: hotbar, action bar, skill bar, spell bar, quick slots, ability tray, moba skill bar.
 */
export function AbilityBar(props: AbilityBarProps) {
  return (
    <Inline class={`${packClass("Hud", "tray")} items-end justify-center gap-2 data-column:flex-col data-column:flex-nowrap data-column:items-center ${props.class ?? ""}`} role="toolbar" label={t("component.ability-bar.name")} data-column={props.column}>
      <For each={props.slots}>
        {(s) => {
          const isUlt = () => (s().ultimate ?? -1) >= 0 || s().kind === "ultimate";
          const isItem = () => !isUlt() && (s().kind === "item" || (s().kind === undefined && (s().count ?? 0) > 0 && !s().cost && (s().maxCharges ?? 0) <= 1));
          return (
            <View class={`${isUlt() ? "w-slot ms-1" : isItem() ? "w-lg" : "w-ability"} min-w-touch items-center gap-sm`}>
              <AbilitySlot
                icon={s().icon}
                image={s().image}
                kind={s().kind}
                name={s().name}
                action={s().action}
                hotkey={s().hotkey}
                cooldown={s().cooldown}
                cooldownMax={s().cooldownMax}
                charges={s().charges ?? 0}
                maxCharges={s().maxCharges ?? 0}
                count={s().count ?? 0}
                cost={s().cost}
                unaffordable={s().unaffordable}
                outOfRange={s().outOfRange ?? false}
                active={s().active}
                locked={s().locked}
                disabled={s().disabled ?? false}
                ultimate={s().ultimate ?? -1}
                level={s().level ?? 0}
                maxLevel={s().maxLevel ?? 0}
                fit={true}
                onUse={(e) => props.onUse?.(e, s().id)}
              />
            </View>
          );
        }}
      </For>
    </Inline>
  );
}

export const fixtures: Record<string, Partial<AbilityBarProps>> = {
  default: {"column":false,"slots":[{"id":"t","icon":"potion","kind":"item","name":"Elixir","action":"","hotkey":"1","cooldown":0,"cooldownMax":0,"cost":"","unaffordable":false,"locked":false,"active":false,"count":9},{"id":"q","icon":"sword","name":"Cleave","action":"","hotkey":"Q","cooldown":0,"cooldownMax":6,"cost":"20","unaffordable":false,"locked":false,"active":true,"level":3,"maxLevel":3},{"id":"w","icon":"shield","name":"Guard","action":"","hotkey":"W","cooldown":3.4,"cooldownMax":10,"cost":"30","unaffordable":false,"locked":false,"active":false,"charges":2,"maxCharges":3,"level":2,"maxLevel":3},{"id":"e","icon":"bolt","name":"Dash","action":"","hotkey":"E","cooldown":0,"cooldownMax":5,"cost":"60","unaffordable":true,"locked":false,"active":false,"level":1,"maxLevel":3},{"id":"r","icon":"fire","kind":"ultimate","name":"Inferno","action":"","hotkey":"R","cooldown":0,"cooldownMax":60,"cost":"","unaffordable":false,"locked":false,"active":false,"ultimate":0.78}]},
};
