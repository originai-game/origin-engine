import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { HudSlot } from "../hud/slot";
import "./rpg.en.strings.ts";

export interface RpgSkillSlot {
  /** The slot's key, reported back with use. */
  id: string;
  /** What a reader calls it (Ember slash), the slot's label. */
  name: string;
  /** Its art, a texture (og.load.texture); 0 draws the glyph in its place. */
  icon: Texture | 0;
  /** An icon of the atlas, drawn when there is no art; empty is none. */
  glyph: string;
  /** The input as the game names it (1, Q), on a key cap under the slot (hidden under a touch screen); empty is none. */
  key: string;
  /** skill, item (a smaller consumable with its count on a tag, set apart before the skills and hidden on a compact HUD) or ultimate (larger, inside a gold ring that fills with its charge, set apart); any other value draws as a skill. */
  kind: string;
  /** The share of its cooldown still to run, 0 to 1 (clamped): a translucent dark sweep; 0 is none. */
  cooldown: number;
  /** The cooldown left as the game words it (12), over the sweep; empty is none. */
  time: string;
  /** How many are left, on a tag at the slot's corner; 0 shows none. */
  count: number;
  /** Resource cost as the game words it (45), on a chip at the slot's top corner, red when unaffordable; empty or absent is none. */
  cost?: string;
  /** Ready and worth pressing now: a lit edge and a glow (an ultimate at full charge has them without it). */
  ready: boolean;
  /** It cannot be paid for: the icon dims with a danger wash and the cost chip turns red (a shortage mark when there is no cost). */
  unaffordable: boolean;
  /** Temporarily unusable: the icon dims and, with onUse, the slot cannot be pressed. Default false. */
  disabled?: boolean;
  /** Why it cannot be used (No mana), read with its name while unaffordable; empty is none. */
  reason: string;
  /** Charges held, a count, tucked inside the slot's top-end corner. */
  charges: number;
  /** Charges it holds at most; 0 draws no charge indicator. */
  chargesMax: number;
  /** An ultimate's charge, 0 to 1: its ring's lit arc and, under 1, the percent on it; unused for other kinds. */
  charge: number;
}

export interface RpgSkillsProps {
  /** Classes after its own on the bar (a placement). */
  class?: string;
  /** The bar's slots in the game's order. */
  slots?: ReadonlyArray<RpgSkillSlot>;
  /** Optional activation callback when the player clicks/presses a slot, with the slot's key; without it the slots are read only. */
  onUse?: (e: UiEvent, id: string) => void;
}

/**
 * The player's skills, consumables and ultimate on the action bar: each
 * one's cooldown, charges, cost and key; the player may use one. The RPG
 * ability bar at the foot of the screen, built on unified HudSlot
 * blocks: compact consumables before skills, skills in the centre, and a
 * larger ultimate standing proud at the end. Supports optional `onUse`
 * interactivity.
 *
 * Also known as: hotbar, action bar, skill bar, ability bar, spell bar, quickbar.
 */
export function RpgSkills(props: RpgSkillsProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`group/dock-rpg-skills @container/skills-body @Layout.content flex-row flex-wrap items-end max-w-full gap-x-2 data-compact:gap-x-1.5 ${packClass("RpgSkills", "frame")} ${packClass("Hud", "tray")} ${props.class ?? ""}`} role="list" label={t("rpg.skills.name")} data-compact={dock?.().compact}>
      <For each={props.slots ?? []} key={(s) => s.id}>
        {(s, i) => (
          <View
            class={`flex-col items-center gap-y-1 @Layout.text data-after-items:ms-3 group-data-compact/dock-rpg-skills:data-after-items:ms-0 data-kind-ultimate:ms-3 group-data-compact/dock-rpg-skills:data-kind-ultimate:ms-0.5 group-data-compact/dock-rpg-skills:data-kind-item:hidden`}
            role="listitem"
            data-kind-item={s().kind === "item"}
            data-kind-ultimate={s().kind === "ultimate"}
            data-after-items={i() > 0 && (props.slots ?? [])[i() - 1].kind === "item" && s().kind !== "item"}
          >
            <HudSlot
              name={s().name}
              icon={s().icon}
              glyph={s().glyph}
              key={s().key}
              kind={s().kind}
              cooldown={s().cooldown}
              time={s().time}
              count={s().count}
              cost={s().cost}
              ready={s().ready}
              unaffordable={s().unaffordable}
              disabled={s().disabled}
              reason={s().reason}
              charges={s().charges}
              chargesMax={s().chargesMax}
              charge={s().charge}
              onUse={props.onUse ? (e) => props.onUse?.(e, s().id) : undefined}
            />
          </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgSkillsProps>> = {
  default: {"slots":[{"id":"tonic","name":"Healing tonic","icon":0,"glyph":"potion","key":"Z","kind":"item","cooldown":0,"time":"","count":5,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"ether","name":"Ether","icon":0,"glyph":"drop","key":"X","kind":"item","cooldown":0,"time":"","count":2,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"slash","name":"Ember slash","icon":0,"glyph":"sword","key":"1","kind":"skill","cooldown":0,"time":"","count":0,"cost":"20","ready":true,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"frost","name":"Frost lance","icon":0,"glyph":"bolt","key":"2","kind":"skill","cooldown":0.65,"time":"8","count":0,"cost":"35","ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"arc","name":"Arc step","icon":0,"glyph":"star","key":"3","kind":"skill","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":false,"reason":"","charges":2,"chargesMax":3,"charge":0},{"id":"void","name":"Void rend","icon":0,"glyph":"skull","key":"4","kind":"skill","cooldown":0,"time":"","count":0,"cost":"60","ready":false,"unaffordable":true,"reason":"No mana","charges":0,"chargesMax":0,"charge":0},{"id":"gale","name":"Gale","icon":0,"glyph":"map","key":"Q","kind":"skill","cooldown":0.18,"time":"2","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"ult","name":"Cataclysm","icon":0,"glyph":"fire","key":"R","kind":"ultimate","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":1}]},
  cooling: {"slots":[{"id":"slash","name":"Ember slash","icon":0,"glyph":"sword","key":"1","kind":"skill","cooldown":1,"time":"12","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"arc","name":"Arc step","icon":0,"glyph":"star","key":"3","kind":"skill","cooldown":0.4,"time":"3","count":0,"ready":false,"unaffordable":false,"reason":"","charges":2,"chargesMax":3,"charge":0},{"id":"ult","name":"Cataclysm","icon":0,"glyph":"fire","key":"R","kind":"ultimate","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0.35}]},
  unaffordable: {"slots":[{"id":"void","name":"Void rend","icon":0,"glyph":"skull","key":"4","kind":"skill","cooldown":0,"time":"","count":0,"cost":"60","ready":false,"unaffordable":true,"reason":"No mana","charges":0,"chargesMax":0,"charge":0},{"id":"tonic","name":"Healing tonic","icon":0,"glyph":"potion","key":"Z","kind":"item","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":true,"reason":"","charges":0,"chargesMax":0,"charge":0}]},
  overflow: {"slots":[{"id":"a","name":"A","icon":0,"glyph":"potion","key":"Left Shoulder","kind":"item","cooldown":0,"time":"","count":12345,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"b","name":"B","icon":0,"glyph":"bolt","key":"Right Trigger","kind":"skill","cooldown":0.5,"time":"1:02:44","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"c","name":"C","icon":0,"glyph":"skull","key":"Dpad Up","kind":"skill","cooldown":0,"time":"","count":0,"cost":"400","ready":false,"unaffordable":true,"reason":"Not enough soul essence","charges":0,"chargesMax":0,"charge":0},{"id":"d","name":"D","icon":0,"glyph":"star","key":"Y","kind":"skill","cooldown":0,"time":"","count":0,"ready":true,"unaffordable":false,"reason":"","charges":7,"chargesMax":9,"charge":0},{"id":"e","name":"E","icon":0,"glyph":"map","key":"B","kind":"skill","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"f","name":"F","icon":0,"glyph":"gem","key":"X","kind":"skill","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},{"id":"u","name":"U","icon":0,"glyph":"fire","key":"Left Stick + Right Stick","kind":"ultimate","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0.999}]},
};
