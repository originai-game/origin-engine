import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { HudSlot } from "../hud/slot";
import "./rpg.en.strings.ts";

export interface RpgSkillSlot {
  id: string;
  name: string;
  icon: Texture | 0;
  glyph: string;
  key: string;
  kind: string;
  cooldown: number;
  time: string;
  count: number;
  cost?: string;
  ready: boolean;
  unaffordable: boolean;
  disabled?: boolean;
  reason: string;
  charges: number;
  chargesMax: number;
  charge: number;
}

export interface RpgSkillsProps {
  class?: string;
  /** The bar's slots in the game's order. */
  slots?: ReadonlyArray<RpgSkillSlot>;
  /** Optional activation callback when the player clicks/presses a slot. */
  onUse?: (e: UiEvent, id: string) => void;
}

/**
 * The RPG ability bar at the foot of the screen, built on unified HudSlot
 * blocks: compact consumables before skills, skills in the centre, and a
 * larger ultimate standing proud at the end. Supports optional `onUse`
 * interactivity.
 */
export function RpgSkills(props: RpgSkillsProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`group/dock-rpg-skills @container/skills-body @Layout.content flex-row flex-wrap items-end max-w-full gap-x-2 data-compact:gap-x-1.5 ${packClass("RpgSkills", "frame")} ${packClass("Hud", "tray")} ${props.class ?? ""}`} role="list" label={t("rpg.skills.name")} data-compact={dock?.().compact}>
      <For each={props.slots ?? []} key={(s) => s.id}>
        {(s, i) => (
          <View
            class={`flex-col items-center gap-y-1 @Layout.text data-after-items:ms-3 @max-reflow/skills-body:data-after-items:ms-0 group-data-compact/dock-rpg-skills:data-after-items:ms-0 data-kind-ultimate:ms-3 @max-reflow/skills-body:data-kind-ultimate:ms-0.5 group-data-compact/dock-rpg-skills:data-kind-ultimate:ms-0.5 @max-reflow/skills-body:data-kind-item:hidden group-data-compact/dock-rpg-skills:data-kind-item:hidden`}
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
