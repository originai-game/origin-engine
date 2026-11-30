import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Show, Text, View, t } from "@origingame/engine/ui";
import { HudBar } from "../hud/bar";
import "./rpg.en.strings.ts";

export interface RpgEnemyInfoProps {
  class?: string;
  /** The enemy's name. */
  name: string;
  /** Its portrait (og.load.texture); 0 is none. */
  portrait: Texture | 0;
  /** Its level. */
  level: number;
  /** Health now. */
  health: number;
  /** Most health. */
  healthMax: number;
  /** Status effects and traits, keyed rows of { id, icon, label, tone }: tone harm (a debuff on it), boon (a buff), weak (vulnerable to) or strong (resistant to). */
  effects?: ReadonlyArray<{ id: string; icon: string; label: string; tone: string }>;
}

/**
 * The targeted enemy: name, portrait, level, a health bar with its
 * figure and its status effects. Read only.
 */

export function RpgEnemyInfo(props: RpgEnemyInfoProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-rpg-enemy-info @container/enemy-info-body @Layout.content flex-col items-center w-full text-stroke-3 text-stroke-bg gap-y-2 ${packClass("Plate", "frame")} ${props.class ?? ""}`}
      label={props.name} data-compact={dock?.().compact}
    >
      <View class={`flex-row items-center justify-center w-full @Layout.content min-h-control-sm py-0.5 px-3 inset-shadow-underline inset-shadow-rim-soft`}>
        <Text
          role="heading"
          level={3}
          class={`text-sm font-bold whitespace-nowrap text-stroke-3 text-stroke-bg`}
        >
          {t("rpg.enemy.name")}
        </Text>
      </View>
      <Text class={`text-sm font-semibold text-center`}>{props.name}</Text>
      <Show when={props.portrait !== 0}>
        <View class={`w-23/50 max-w-art aspect-square overflow-hidden @max-reflow/enemy-info-body:hidden group-data-compact/dock-rpg-enemy-info:hidden`}>
          <Image class={`size-full`} src={props.portrait} label="" />
        </View>
      </Show>
      <Text class={`text-caption opacity-quiet text-center`}>{t("rpg.party.level", { level: props.level })}</Text>
      <View class="relative self-stretch mx-1">
        <HudBar value={props.health} max={props.healthMax} showValue />
      </View>
      <Show when={(props.effects ?? []).length}>
        <View class={`flex-row flex-wrap items-start w-full gap-1`} role="list">
          <For each={props.effects ?? []} key={(e) => e.id}>
            {(e) => (
            <View
              class={`group/tone flex-row items-center gap-2 w-full @max-reflow/enemy-info-body:w-fit group-data-compact/dock-rpg-enemy-info:w-fit`}
              role="listitem"
              data-harm={e().tone === "harm"}
              data-boon={e().tone === "boon"}
              data-weak={e().tone === "weak"}
              data-strong={e().tone === "strong"}
            >
              <Icon
                class={`size-icon-lg @Layout.content group-data-harm/tone:text-danger group-data-boon/tone:text-success group-data-weak/tone:text-warn group-data-strong/tone:text-info`}
                name={e().icon}
              />
              <Text
                class={`@Layout.text text-caption whitespace-nowrap overflow-hidden text-ellipsis group-data-harm/tone:text-danger group-data-boon/tone:text-success group-data-weak/tone:text-warn group-data-strong/tone:text-info`}
              >
                {e().label}
              </Text>
            </View>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgEnemyInfoProps>> = {
  default: {"name":"Cultist","portrait":0,"level":6,"health":72,"healthMax":120,"effects":[{"id":"stun","icon":"bolt","label":"Stunned (1)","tone":"harm"},{"id":"fire","icon":"fire","label":"Vulnerable to Fire","tone":"weak"}]},
};
