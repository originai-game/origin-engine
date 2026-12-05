import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./rpg.en.strings.ts";

export interface TurnOrderEntry {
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

export interface TurnOrderProps {
  /** Classes after its own on the root (a placement, a width). */
  class?: string;
  /** The round, between rules under the portraits (Round 3). */
  round: number;
  /** Keyed rows in the order they act: side ally, enemy or neutral; acting the one whose turn it is; portrait a texture, 0 draws a role icon fallback; optional av (Action Value) & roundDividerAfter. */
  turns?: ReadonlyArray<TurnOrderEntry>;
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
export function TurnOrder(props: TurnOrderProps) {
  const dock = useDockedHudSlot();
  return (
    <View
      class={`group/dock-rpg-turn-order @Layout.content flex-col items-center gap-1 w-full px-2 py-1 ${packClass("TurnOrder", "frame")} ${props.class ?? ""}`}
      label={t("rpg.turns.name")}
      data-compact={dock?.().compact}
    >
      <View class="flex-row items-center justify-center gap-1.5 w-full">
        <View class="@Layout.content flex-row items-center gap-1 pointer-events-none">
          <View class={`w-md h-line ${packClass("TurnOrder", "rule")}`} />
          <View class={`size-dot ${packClass("TurnOrder", "mark")}`} />
        </View>
        <View class="flex-row items-center justify-center gap-2 py-0.5 px-1" role="list">
          <For each={props.turns ?? []} key={(u) => u.id}>
            {(u) => (
              <View class="flex-row items-center gap-1.5">
                <View
                  class={`group/turn flex-col items-center gap-1 @Layout.content ${packClass("TurnOrder", "turn")}`}
                  role="listitem"
                  label={u().name}
                  data-acting={u().acting}
                  data-down={u().down}
                  data-foe={u().side === "enemy"}
                  data-ally={u().side === "ally"}
                  current={u().acting}
                >
                  <View class={`relative overflow-hidden flex items-center justify-center ${packClass("TurnOrder", "portrait-frame")}`}>
                    <Show
                      when={u().portrait !== 0}
                      fallback={
                        <View class={`size-full flex items-center justify-center ${packClass("TurnOrder", "portrait-well")}`}>
                          <Icon class={`${u().acting ? "size-icon-display" : "size-icon-xl"} ${packClass("TurnOrder", "icon")}`} name={fallbackIcon(u().side, u().icon)} />
                        </View>
                      }
                    >
                      <Image class={`size-full object-cover ${packClass("TurnOrder", "portrait")}`} src={u().portrait} />
                    </Show>
                  </View>
                  <Show when={u().av !== undefined}>
                    <Text class={`whitespace-nowrap ${packClass("TurnOrder", "av")}`}>
                      {t("rpg.turns.av", { av: formatNumber(u().av ?? 0) })}
                    </Text>
                  </Show>
                </View>
                <Show when={u().roundDividerAfter}>
                  <View class="flex-col items-center justify-center gap-0.5 px-1 pointer-events-none" role="separator">
                    <View class={`w-line h-sm ${packClass("TurnOrder", "next-line")}`} />
                    <Text class={`whitespace-nowrap ${packClass("TurnOrder", "next")}`}>
                      {t("rpg.turns.nextRound")}
                    </Text>
                    <View class={`w-line h-sm ${packClass("TurnOrder", "next-line")}`} />
                  </View>
                </Show>
              </View>
            )}
          </For>
        </View>
        <View class="@Layout.content flex-row items-center gap-1 pointer-events-none">
          <View class={`size-dot ${packClass("TurnOrder", "mark")}`} />
          <View class={`w-md h-line ${packClass("TurnOrder", "rule-end")}`} />
        </View>
      </View>
      <View class="flex-row items-center w-full max-w-pane-sm gap-2">
        <View class={`@Layout.viewport h-line ${packClass("TurnOrder", "rule")}`} role="separator" />
        <Text class={`whitespace-nowrap ${packClass("TurnOrder", "round")}`}>
          {t("rpg.turns.round", { round: props.round })}
        </Text>
        <View class={`@Layout.viewport h-line ${packClass("TurnOrder", "rule-end")}`} role="separator" />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<TurnOrderProps>> = {
  default: {"round":3,"turns":[{"id":"a","name":"Aerin","portrait":0,"icon":"sword","side":"ally","acting":true,"down":false,"av":0},{"id":"o","name":"Oarsman","portrait":0,"icon":"skull","side":"enemy","acting":false,"down":false,"av":18},{"id":"l","name":"Lyra","portrait":0,"icon":"star","side":"ally","acting":false,"down":false,"av":34,"roundDividerAfter":true},{"id":"w","name":"Warden","portrait":0,"icon":"shield","side":"enemy","acting":false,"down":false,"av":62}]},
};
