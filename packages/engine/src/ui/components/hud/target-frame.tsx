import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import { HudBar } from "./bar";
import "./rpg.en.strings.ts";

export interface TargetFrameProps {
  /** Classes after its own on the bar's root (a placement, a width). */
  class?: string;
  /** The enemy's name, beside its level; also the bar's label. */
  name: string;
  /** Its portrait (og.load.texture); 0 draws a foe emblem fallback (the icon). */
  portrait: Texture | 0;
  /** Optional fallback atlas icon when portrait is 0 (default "skull"). */
  icon?: string;
  /** Its level, worded beside the name. */
  level: number;
  /** Health now: the bar and the percent figure over it. */
  health: number;
  /** Most health; 0 reads 0%. */
  healthMax: number;
  /** Status effects and traits under the bar, each an icon and a word, keyed rows of { id, icon, label, tone }: icon an atlas icon; label as the game words it (Stunned (1), Fire Weak); tone harm (a debuff on it), boon (a buff), weak (vulnerable to) or strong (resistant to), any other plain. Empty hides the row. */
  effects?: ReadonlyArray<{ id: string; icon: string; label: string; tone: string }>;
}

/**
 * The enemy the player is fighting or targeting: its name, level, health,
 * and its status effects and weaknesses. A compact row straight over the
 * scene: its portrait (or crest) in a slot rimmed in the foe's colour, its
 * name in stage type with its level, its share of health as a figure, a
 * framed crimson meter, and its effects as an icon and a word in their
 * tone's colour. Read only.
 *
 * Also known as: target frame, target bar, enemy health bar, enemy nameplate, foe info, monster info.
 */
export function TargetFrame(props: TargetFrameProps) {
  const dock = useDockedHudSlot();
  const pct = () => props.healthMax > 0 ? Math.min(Math.max(props.health / props.healthMax, 0), 1) * 100 : 0;
  return (
    <View
      class={`group/dock-rpg-enemy-info @container/enemy-info-body @Layout.content relative flex-row items-center gap-x-3 w-full max-w-pane-sm ${props.class ?? ""}`}
      role="region"
      label={props.name}
      data-compact={dock?.().compact}
    >
      <View class={`relative @Layout.content size-lg overflow-hidden flex items-center justify-center ${packClass("TargetFrame", "portrait")}`}>
        <Show
          when={props.portrait !== 0}
          fallback={<Icon class={`size-icon-lg ${packClass("TargetFrame", "portrait-icon")}`} name={props.icon || "skull"} />}
        >
          <Image class="size-full object-cover" src={props.portrait} label="" />
        </Show>
      </View>
      <View class="@Layout.fill flex-col gap-y-1 min-w-0">
        <View class="flex-row items-baseline justify-between gap-x-2 min-w-0">
          <View class="flex-row items-baseline gap-x-2 min-w-0 @Layout.text">
            <Text class={`@Layout.text whitespace-nowrap truncate ${packClass("TargetFrame", "name")}`}>
              {props.name}
            </Text>
            <Text class={`@Layout.content whitespace-nowrap ${packClass("TargetFrame", "level")}`}>
              {t("rpg.party.level", { level: props.level })}
            </Text>
          </View>
          <Text class={`@Layout.content whitespace-nowrap ${packClass("TargetFrame", "figure")}`}>
            {`${formatNumber(pct(), { decimals: 0 })}%`}
          </Text>
        </View>
        <HudBar value={props.health} max={props.healthMax} tone="boss" showValue />
        <Show when={(props.effects ?? []).length}>
          <View class="flex-row flex-wrap items-center w-full gap-x-3 gap-y-1" role="list">
            <For each={props.effects ?? []} key={(e) => e.id}>
              {(e) => (
                <View
                  class="group/tone flex-row items-center gap-1 max-w-full"
                  role="listitem"
                  data-harm={e().tone === "harm"}
                  data-boon={e().tone === "boon"}
                  data-weak={e().tone === "weak"}
                  data-strong={e().tone === "strong"}
                >
                  <Icon class={`size-icon-xs @Layout.content ${packClass("TargetFrame", "effect-icon")}`} name={e().icon} />
                  <Text class={`@Layout.text whitespace-nowrap truncate ${packClass("TargetFrame", "effect-label")}`}>{e().label}</Text>
                </View>
              )}
            </For>
          </View>
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<TargetFrameProps>> = {
  default: {"name":"Cultist","portrait":0,"level":6,"health":72,"healthMax":120,"effects":[{"id":"stun","icon":"bolt","label":"Stunned (1)","tone":"harm"},{"id":"fire","icon":"fire","label":"Fire Weak","tone":"weak"}]},
};
