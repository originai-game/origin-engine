import type { Texture } from "@origingame/engine";
import { For, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { AbilitySlot } from "./ability-slot";
import { Inline } from "../../layout/flow";
import "./ability-bar.en.strings.ts";

export interface AbilityBarSlot {
  id: string;
  icon: string;
  image?: Texture | 0 | undefined;
  kind?: "item" | "skill" | "ultimate" | undefined;
  name: string;
  action: string;
  hotkey: string;
  cooldown: number;
  cooldownMax: number;
  cost: string;
  unaffordable: boolean;
  locked: boolean;
  active: boolean;
  count?: number;
  charges?: number;
  maxCharges?: number;
  level?: number;
  maxLevel?: number;
  ultimate?: number;
  outOfRange?: boolean;
  disabled?: boolean;
}

export interface AbilityBarProps {
  class?: string;
  /** The slots, in order; passes full AbilitySlot props including charges, levels, ultimate charge, outOfRange, and disabled. */
  slots: ReadonlyArray<AbilityBarSlot>;
  /** The slots run top to bottom; false is a row. */
  column?: boolean;
  /** Use. */
  onUse?: (e: UiEvent, id: string) => void;
}

/**
 * A strip of AbilitySlot blocks standing on the HUD's low tray (Hud.tray):
 * preserves the item < skill < ultimate sizing hierarchy and passes every
 * AbilitySlot prop (charges, maxCharges, level, maxLevel, ultimate,
 * outOfRange, disabled) straight through.
 */
export function AbilityBar(props: AbilityBarProps) {
  return (
    <Inline class={`${packClass("Hud", "tray")} items-end justify-center gap-2 data-column:flex-col data-column:flex-nowrap data-column:items-center ${props.class ?? ""}`} role="toolbar" label={t("component.ability-bar.name")} data-column={props.column}>
      <For each={props.slots}>
        {(s) => {
          const isUlt = () => (s().ultimate ?? -1) >= 0 || s().kind === "ultimate";
          const isItem = () => !isUlt() && (s().kind === "item" || ((s().count ?? 0) > 0 && !s().cost && (s().maxCharges ?? 0) <= 1));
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
