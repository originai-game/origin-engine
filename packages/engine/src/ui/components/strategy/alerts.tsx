import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import { HudPlate } from "../hud/hud-plate";
import "./strategy.en.strings.ts";

export interface StrategyAlertsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The alerts and notices, newest first, keyed rows of { id, kind, text, key, faded }: kind danger (under attack; a fresh one shakes and plays the notify sound), done (research complete) or info, on data-kind, each with its own mark and edge; text the game's words; key the input that jumps to it as the game names it (Space), on a key cap, empty none, hidden under a touch screen; faded an older notice, set back (data-faded). Empty or absent shows nothing. */
  alerts?: ReadonlyArray<{ id: string; kind: string; text: string; key: string; faded: boolean }>;
}

/**
 * Tells the player what needs them: attacks, finished research and other
 * notices, newest first, each with the key that jumps to it, from `alerts`.
 * At the top left under the resources: one feed row
 * each, newest first, lit from the edge it hangs on, a mark and an edge in
 * danger, done or info, the game's words and the key that jumps to it; an
 * older notice set back. The game owns which alerts stand and for how
 * long; read only.
 *
 * Also known as: notifications, alert feed, event log, attack warning, notice feed, message log.
 */
export function StrategyAlerts(props: StrategyAlertsProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`group/dock-strategy-alerts @container/strategy-alerts group/alerts w-fit max-w-full @Layout.text flex-col items-start ${packClass("StrategyAlerts", "frame")} p-0 gap-y-1.25 data-compact:w-full data-compact:gap-y-0.75 ${props.class ?? ""}`} role="log" label={t("strategy.alerts.name")} data-compact={dock?.().compact}>
      <For each={props.alerts ?? []} key={(a) => a.id}>
        {(a) => (
        <View class={`group/alert flex-row max-w-full @Layout.text ${packClass("StrategyAlerts", "item")}`} label={a().kind === "danger" ? t("strategy.alerts.danger", { text: a().text }) : a().kind === "done" ? t("strategy.alerts.done", { text: a().text }) : a().text} data-danger={a().kind === "danger"} data-done={a().kind === "done"} data-info={a().kind === "info"} data-faded={a().faded} cue={a().kind === "danger" && !a().faded ? "shake" : undefined} sound={a().kind === "danger" && !a().faded ? "notify" : undefined}>
          <HudPlate variant="tactical" compact row accent={a().faded ? "none" : "start"} tone={a().kind === "danger" ? "danger" : a().kind === "done" ? "ally" : "accent"} class={`items-center gap-x-2 ps-3 pe-md group-data-compact/dock-strategy-alerts:gap-x-1.5`}>
          <View class={`${packClass("StrategyAlerts", "mark")} size-dot-lg`} />
          <Text class={`@Layout.text ${packClass("StrategyAlerts", "text")} whitespace-nowrap overflow-hidden`}>
            {a().text}
          </Text>
          <Show when={a().key}>
            <Text class={`min-w-icon max-w-2/5 ${packClass("StrategyAlerts", "key")} text-center whitespace-nowrap overflow-hidden pointer-coarse:hidden ${packClass("InputGlyph", "key")}`}>
              {a().key}
            </Text>
          </Show>
          </HudPlate>
        </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<StrategyAlertsProps>> = {
  default: {"alerts":[{"id":"a1","kind":"danger","text":"The east tower is under attack","key":"Space","faded":false},{"id":"a2","kind":"done","text":"Research complete: Steel arrowheads","key":"","faded":true}]},
  info: {"alerts":[{"id":"a1","kind":"info","text":"Your ally needs help at the ford","key":"F1","faded":false},{"id":"a2","kind":"done","text":"Barracks complete","key":"","faded":false},{"id":"a3","kind":"danger","text":"Villager killed","key":"","faded":true}]},
  overflow: {"alerts":[{"id":"a1","kind":"danger","text":"The Grand Cathedral of the Seventh Concord on the eastern isle is under attack by siege engines","key":"Left Shoulder + Space","faded":false},{"id":"a2","kind":"done","text":"Research complete: Masterwork Steel Arrowheads of the Royal Fletchers Guild","key":"","faded":true},{"id":"a3","kind":"info","text":"Market prices changed","key":"","faded":true},{"id":"a4","kind":"info","text":"A trade caravan arrived","key":"","faded":true}]},
};
