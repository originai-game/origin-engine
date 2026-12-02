import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Show, Text, View, t } from "@origingame/engine/ui";
import { HudBar } from "../hud/bar";
import { HudPlate } from "../hud/hud-plate";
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
    <HudPlate variant="tactical" accent="top" tone="foe" class={`w-full ${props.class ?? ""}`} label={props.name}>
    <View
      class={`group/dock-rpg-enemy-info @container/enemy-info-body @Layout.content flex-col items-center w-full gap-y-1.5`}
      data-compact={dock?.().compact}
    >
      <Text role="heading" level={3} class={`whitespace-nowrap ${packClass("Hud", "label")} text-foe-ink`}>
        {t("rpg.enemy.name")}
      </Text>
      <Show when={props.portrait !== 0}>
        <View class={`w-23/50 max-w-art aspect-square overflow-hidden rounded-card ring ring-foe @max-reflow/enemy-info-body:hidden group-data-compact/dock-rpg-enemy-info:hidden`}>
          <Image class={`size-full`} src={props.portrait} label="" />
        </View>
      </Show>
      <View class="flex-row items-baseline justify-center gap-x-2 max-w-full @Layout.text">
        <Text class={`@Layout.text text-title font-display font-bold text-fg whitespace-nowrap truncate ${packClass("Hud", "text")}`}>{props.name}</Text>
        <Text class={`@Layout.content text-caption font-bold tabular-nums whitespace-nowrap ${packClass("Chip", "frame", "tight")}`}>{t("rpg.party.level", { level: props.level })}</Text>
      </View>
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
    </HudPlate>
  );
}

export const fixtures: Record<string, Partial<RpgEnemyInfoProps>> = {
  default: {"name":"Cultist","portrait":0,"level":6,"health":72,"healthMax":120,"effects":[{"id":"stun","icon":"bolt","label":"Stunned (1)","tone":"harm"},{"id":"fire","icon":"fire","label":"Vulnerable to Fire","tone":"weak"}]},
};
