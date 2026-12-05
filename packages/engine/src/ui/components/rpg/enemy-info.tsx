import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import { HudBar } from "../hud/bar";
import "./rpg.en.strings.ts";

export interface RpgEnemyInfoProps {
  /** Classes after its own on the bar's root (a placement, a width). */
  class?: string;
  /** The enemy's name, beside its level; also the bar's label. */
  name: string;
  /** Its portrait (og.load.texture); 0 draws a foe emblem fallback (the icon). */
  portrait: Texture | 0;
  /** Optional fallback atlas icon when portrait is 0 (default "skull"). */
  icon?: string;
  /** Its level: on a badge at the portrait's corner and as Level n beside the name. */
  level: number;
  /** Health now: the bar and the percent figure over it. */
  health: number;
  /** Most health; 0 reads 0%. */
  healthMax: number;
  /** Status effects and traits as chips under the bar, keyed rows of { id, icon, label, tone }: icon an atlas icon; label as the game words it (Stunned (1), Fire Weak); tone harm (a debuff on it), boon (a buff), weak (vulnerable to) or strong (resistant to), any other a plain chip. Empty hides the row. */
  effects?: ReadonlyArray<{ id: string; icon: string; label: string; tone: string }>;
}

function effectToneClass(tone: string): string {
  if (tone === "harm") return "bg-surface border-danger-border text-danger";
  if (tone === "boon") return "bg-surface border-success-border text-success";
  if (tone === "weak") return "bg-surface border-gold-border text-warn";
  if (tone === "strong") return "bg-surface border-info-border text-info";
  return "bg-surface border-border text-fg";
}

/**
 * The enemy the player is fighting or targeting: its name, level, health,
 * and its status effects and weaknesses. A compact horizontal top target
 * bar: portrait/crest with level badge on the left, target name + crimson
 * HP bar with its percent + inline colour-coded trait/status chips on the
 * right. Replaces the tall vertical prose card so gameplay stays
 * unobstructed. Read only.
 *
 * Also known as: target frame, target bar, enemy health bar, enemy nameplate, foe info, monster info.
 */
export function RpgEnemyInfo(props: RpgEnemyInfoProps) {
  const dock = useDockedHudSlot();
  const pct = () => props.healthMax > 0 ? Math.min(Math.max(props.health / props.healthMax, 0), 1) * 100 : 0;
  return (
    <View
      class={`group/dock-rpg-enemy-info @container/enemy-info-body @Layout.content relative flex-row items-center gap-x-2.5 w-full max-w-pane-md py-1.5 px-2.5 rounded-card bg-gradient-to-r from-stage/90 via-stage/85 to-stage/75 border-hairline border-danger-border/60 shadow-plate ${props.class ?? ""}`}
      role="region"
      label={props.name}
      data-compact={dock?.().compact}
    >
      {/* Top danger accent line */}
      <View class="absolute inset-x-sm top-0 h-indicator bg-foe rounded-capsule pointer-events-none" />
      {/* Compact portrait / enemy crest with level badge */}
      <View class={`relative @Layout.content size-lg rounded-control overflow-hidden flex items-center justify-center bg-danger-surface border-hairline border-danger-border ${packClass("RpgEnemyInfo", "portrait")}`}>
        <Show
          when={props.portrait !== 0}
          fallback={<Icon class="size-icon-lg text-stage-danger" name={props.icon || "skull"} />}
        >
          <Image class="size-full object-cover" src={props.portrait} label="" />
        </Show>
        <Text class={`absolute start-0 bottom-0 px-1 ${packClass("RpgEnemyInfo", "level")} bg-stage text-stage-fg text-2xs font-bold tabular-nums leading-flat`}>
          {formatNumber(props.level)}
        </Text>
      </View>
      {/* Name, HP bar, and compact horizontal status chips */}
      <View class="@Layout.fill flex-col gap-y-1 min-w-0">
        <View class="flex-row items-baseline justify-between gap-x-2 min-w-0">
          <View class="flex-row items-baseline gap-x-1.5 min-w-0 @Layout.text">
            <Text class={`@Layout.text text-sm font-bold leading-flat text-shadow-lift ${packClass("RpgEnemyInfo", "name")} whitespace-nowrap truncate ${packClass("Hud", "text")} text-stage-fg`}>
              {props.name}
            </Text>
            <Text class={`@Layout.content text-2xs font-semibold text-stage-muted whitespace-nowrap`}>
              {t("rpg.party.level", { level: props.level })}
            </Text>
          </View>
          <Text class="text-xs font-bold tabular-nums text-stage-fg text-shadow-lift whitespace-nowrap">
            {`${formatNumber(pct(), { decimals: 0 })}%`}
          </Text>
        </View>
        <HudBar value={props.health} max={props.healthMax} tone="boss" showValue />
        <Show when={(props.effects ?? []).length}>
          <View class="flex-row flex-wrap items-center w-full gap-1" role="list">
            <For each={props.effects ?? []} key={(e) => e.id}>
              {(e) => (
                <View
                  class={`group/tone flex-row items-center gap-1 px-1.5 py-0.5 rounded-capsule border-hairline max-w-full ${effectToneClass(e().tone)}`}
                  role="listitem"
                  data-harm={e().tone === "harm"}
                  data-boon={e().tone === "boon"}
                  data-weak={e().tone === "weak"}
                  data-strong={e().tone === "strong"}
                >
                  <Icon
                    class={`size-icon-xs @Layout.content ${packClass("RpgEnemyInfo", "effect-icon")}`}
                    name={e().icon}
                  />
                  <Text
                    class={`@Layout.text text-2xs font-semibold leading-flat whitespace-nowrap truncate ${packClass("RpgEnemyInfo", "effect-label")}`}
                  >
                    {e().label}
                  </Text>
                </View>
              )}
            </For>
          </View>
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgEnemyInfoProps>> = {
  default: {"name":"Cultist","portrait":0,"level":6,"health":72,"healthMax":120,"effects":[{"id":"stun","icon":"bolt","label":"Stunned (1)","tone":"harm"},{"id":"fire","icon":"fire","label":"Fire Weak","tone":"weak"}]},
};
