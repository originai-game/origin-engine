import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { HudCounter } from "../hud/hud-plate";
import "./rpg.en.strings.ts";

export interface RpgTurnEntry {
  /** The turn's key; a combatant acting twice needs two keys. */
  id: string;
  /** The combatant's name, read for its portrait. */
  name: string;
  /** A portrait texture (og.load.texture); 0 draws the icon tinted by side. */
  portrait: Texture | 0;
  /** Optional fallback atlas icon when portrait is 0 (defaults to shield for ally, skull for enemy, star for neutral). */
  icon?: string;
  /** ally, enemy or neutral (any other value): the portrait's rim and tint. */
  side: string;
  /** Its turn now: a larger portrait in a gold ring, lifted. */
  acting: boolean;
  /** Out of the fight: its portrait dims and greys. */
  down: boolean;
  /** Optional Action Value (AV) countdown to next turn (e.g. 0, 14, 38), under the portrait; absent hides it. */
  av?: number;
  /** Render a round-boundary divider (Next) after this turn entry. Default false. */
  roundDividerAfter?: boolean;
}

export interface RpgTurnOrderProps {
  /** Classes after its own on the root (a placement, a width). */
  class?: string;
  /** The round, on the plate under the portraits (Round 3). */
  round: number;
  /** Keyed rows in the order they act: side ally, enemy or neutral; acting the one whose turn it is; portrait a texture, 0 draws a role icon fallback; optional av (Action Value) & roundDividerAfter. */
  turns?: ReadonlyArray<RpgTurnEntry>;
}

function fallbackIcon(side: string, icon?: string): string {
  if (icon) return icon;
  if (side === "enemy") return "skull";
  if (side === "ally") return "shield";
  return "star";
}

/**
 * Who acts when in a turn-based battle: the combatants in acting order,
 * whose turn it is, who is down and the round. The initiative timeline:
 * portraits in acting order, the active combatant highlighted with a
 * crisp ring, flanked by real ornamental end rules, with optional Action
 * Value (AV) readouts and round boundary dividers. When portrait is 0,
 * draws a tinted faction icon so no hollow boxes appear. Read only.
 *
 * Also known as: initiative order, turn queue, turn timeline, action order, atb gauge, turn tracker.
 */
export function RpgTurnOrder(props: RpgTurnOrderProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-rpg-turn-order @Layout.content flex-col items-center gap-1 w-full px-2 py-1 ${packClass("RpgTurnOrder", "frame")} ${props.class ?? ""}`}
      label={t("rpg.turns.name")}
      data-compact={dock?.().compact}
    >
      <View class="flex-row items-center justify-center gap-1.5 w-full">
        {/* Decorative start end-rule */}
        <View class="@Layout.content flex-row items-center gap-1 pointer-events-none">
          <View class={`w-md h-line ${packClass("RpgTurnOrder", "rule")}`} />
          <View class="size-dot rotate-45 bg-gold shadow-glow-sm" />
        </View>
        <View class="flex-row items-center justify-center gap-2 py-0.5 px-1" role="list">
          <For each={props.turns ?? []} key={(u) => u.id}>
            {(u) => (
              <View class="flex-row items-center gap-1.5">
                <View
                  class={`group/turn flex-col items-center gap-1 @Layout.content ${packClass("RpgTurnOrder", "turn")}`}
                  role="listitem"
                  label={u().name}
                  data-acting={u().acting}
                  data-down={u().down}
                  data-foe={u().side === "enemy"}
                  current={u().acting}
                >
                  <View
                    class={`relative overflow-hidden flex items-center justify-center p-0.5 ${u().acting ? "size-xxl border-thick border-gold-hi shadow-glow" : "size-xl border-regular"} ${u().side === "enemy" ? "border-foe bg-danger-surface" : u().side === "ally" ? "border-ally bg-accent-surface" : "border-border-strong bg-stage-surface"} ${u().down ? "opacity-dim" : ""} ${packClass("RpgTurnOrder", "portrait-frame")}`}
                  >
                    <Show
                      when={u().portrait !== 0}
                      fallback={
                        <View class={`size-full rounded-full flex items-center justify-center ${u().acting ? "bg-transparent text-accent-fg" : u().side === "enemy" ? "bg-surface text-foe-ink" : u().side === "ally" ? "bg-surface text-ally-ink" : "bg-surface text-fg"}`}>
                          <Icon class={u().acting ? "size-icon-display" : "size-icon-xl"} name={fallbackIcon(u().side, u().icon)} />
                        </View>
                      }
                    >
                      <Image class={`size-full object-cover ${packClass("RpgTurnOrder", "portrait")}`} src={u().portrait} />
                    </Show>
                  </View>
                  <Show when={u().av !== undefined}>
                    <Text class={`text-sm font-bold tabular-nums leading-flat px-2 py-0.5 rounded-control bg-stage/90 text-shadow-lift ${u().acting ? "text-fx-gold" : "text-stage-fg"}`}>
                      {t("rpg.turns.av", { av: formatNumber(u().av ?? 0) })}
                    </Text>
                  </Show>
                </View>
                <Show when={u().roundDividerAfter}>
                  <View class="flex-col items-center justify-center gap-0.5 px-1 pointer-events-none" role="separator">
                    <View class="w-line h-sm bg-gold-border" />
                    <Text class="px-2 py-0.5 rounded-capsule bg-stage/85 text-xs font-bold uppercase text-fx-gold text-shadow-lift whitespace-nowrap">
                      {t("rpg.turns.nextRound")}
                    </Text>
                    <View class="w-line h-sm bg-gold-border" />
                  </View>
                </Show>
              </View>
            )}
          </For>
        </View>
        {/* Decorative end-rule */}
        <View class="@Layout.content flex-row items-center gap-1 pointer-events-none">
          <View class="size-dot rotate-45 bg-gold shadow-glow-sm" />
          <View class={`w-md h-line ${packClass("RpgTurnOrder", "rule-end")}`} />
        </View>
      </View>
      <View class="flex-row items-center w-full max-w-pane-sm gap-2">
        <View class={`@Layout.viewport h-line ${packClass("RpgTurnOrder", "rule")}`} role="separator" />
        <HudCounter class={`px-3 py-0.5 rounded-capsule bg-stage/85 font-display text-xl font-bold uppercase text-shadow-lift ${packClass("RpgTurnOrder", "round")} text-stage-fg`}>
          {t("rpg.turns.round", { round: props.round })}
        </HudCounter>
        <View class={`@Layout.viewport h-line ${packClass("RpgTurnOrder", "rule-end")}`} role="separator" />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgTurnOrderProps>> = {
  default: {"round":3,"turns":[{"id":"a","name":"Aerin","portrait":0,"icon":"sword","side":"ally","acting":true,"down":false,"av":0},{"id":"o","name":"Oarsman","portrait":0,"icon":"skull","side":"enemy","acting":false,"down":false,"av":18},{"id":"l","name":"Lyra","portrait":0,"icon":"star","side":"ally","acting":false,"down":false,"av":34,"roundDividerAfter":true},{"id":"w","name":"Warden","portrait":0,"icon":"shield","side":"enemy","acting":false,"down":false,"av":62}]},
};
