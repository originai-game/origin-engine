import {For, Icon, Show, Text, View, formatDuration, formatNumber, t, packClass} from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import "./puzzle.en.strings.ts";

export interface PuzzleGoalsProps {
  class?: string;
  /** The level's goals in order, keyed rows of { id, icon, label, left, done }: left how many are still to clear, as the game counts them; done the goal is met (a check replaces the count). */
  goals?: ReadonlyArray<{ id: string; icon: string; label: string; left: number; done: boolean }>;
  /** What limits the level: moves (a move count) or time (a countdown). */
  counter: string;
  /** Moves left, when counter is moves. */
  moves: number;
  /** Seconds left, when counter is time. */
  seconds: number;
  /** The game says the moves or time are running low: the counter warns, in words as well as its dress. */
  low?: boolean;
  /** The score so far, as the game counts it. */
  score: number;
  /** The score toward the level's top star, 0 to 1, for the bar under it; negative hides the bar. Default -1. */
  progress?: number;
  /** The star marks on that bar, keyed rows of { id, at }: at where the star sits along the bar, 0 to 1; a star at or under progress is lit. */
  stars?: ReadonlyArray<{ id: string; at: number }>;
}

/**
 * The in-level HUD: what limits the level (moves or time left) in a cut
 * well, amber with a tag in words when the game says it runs low; the goals
 * as sockets with what is left of each, its name under it and a check once
 * met; and the score over a leaning bar with the game's star marks, lit up
 * to its progress. It draws what the game counts; it decides nothing. Where
 * it is given less than a phone's width (its own, not the screen's) the
 * moves and the score share the top line and the goals wrap under them.
 */
export function PuzzleGoals(props: PuzzleGoalsProps) {
  const slot = useDockedHudSlot();
  return (
    <View class={`@container/goals-body group/goals @Layout.content w-full max-w-full h-auto gap-2 disabled:text-fg-subtle ${packClass("Plate", "frame")} ${props.class ?? ""}`} label={t("puzzle.goals.name")} data-low={props.low === true} data-compact={slot?.().compact}>
      <View class="flex-row flex-wrap p-1 gap-3 @max-reflow/goals-body:gap-1">
        <View class={`@Layout.text max-w-full items-center justify-center gap-0 data-low:inset-ring-regular data-low:inset-ring-warn ${packClass("Plate", "frame", "tight")}`} role={props.counter === 'time' ? 'timer' : 'status'} label={props.counter === 'time' ? t("puzzle.goals.timeLeft", { time: formatDuration(props.seconds) }) : t("puzzle.goals.movesLeft", { moves: props.moves })} data-low={props.low === true}>
          <Text class={`tabular-nums whitespace-nowrap text-display-lg font-bold data-low:text-warn @max-reflow/goals-body:text-4xl group-data-compact/goals:text-4xl`} data-low={props.low === true}>
            {props.counter === 'time' ? formatDuration(props.seconds) : formatNumber(props.moves)}
          </Text>
          <Text class={`tracking-label uppercase opacity-quiet whitespace-nowrap text-xs font-semibold text-shadow-tag`}>
            {props.counter === 'time' ? t("puzzle.goals.time") : t("puzzle.goals.moves")}
          </Text>
          <Show when={props.low}>
            <Text class={`mt-0.5 whitespace-nowrap text-xs font-semibold tracking-label uppercase text-warn-fg bg-warn rounded-control text-shadow-tag py-0 px-1`}>
              {t("puzzle.goals.low")}
            </Text>
          </Show>
        </View>
        <View class={`flex-row flex-wrap @Layout.fill justify-center gap-1 @max-reflow/goals-body:@Layout.break`} role="list" label={t("puzzle.goals.name")}>
          <Show when={(props.goals)?.length ?? 0} fallback={<Text class={`tracking-xs text-fg-muted self-center text-center text-shadow-tag`}> {t("puzzle.goals.none")} </Text>}><For each={props.goals}>
            {(g) => (
            <View class={`relative @Layout.text items-center max-w-4xl gap-0 @max-reflow/goals-body:@Layout.fill ${packClass("Chip", "frame")}`} role="listitem" label={g().done ? t("puzzle.goals.done", { label: g().label }) : t("puzzle.goals.left", { label: g().label, left: g().left })} data-done={g().done}>
              <View class={`group/socket @Layout.content justify-center items-center gap-2 size-icon-art @max-reflow/goals-body:size-icon-xl group-data-compact/goals:size-icon-xl`}>
                <Icon class="text-shadow-tag size-full" name={g().icon} />
              </View>
              <Show when={g().done}>
                <Icon class={`absolute top-xxs end-xxs bg-success shadow-glow-sm shadow-success size-icon-sm rounded-control text-success-fg`} name="check" />
              </Show>
              <Text class={`whitespace-nowrap text-xl font-bold tabular-nums text-fg text-shadow-tag data-done:text-success`} data-done={g().done}>
                {formatNumber(g().left)}
              </Text>
              <Text class={`text-fg-muted max-w-full whitespace-nowrap text-ellipsis text-xs font-semibold overflow-hidden`}>
                {g().label}
              </Text>
            </View>
            )}
          </For></Show>
        </View>
        <View class={`@Layout.text max-w-full justify-center py-1 px-2 gap-0.5 @max-reflow/goals-body:@Layout.fill`} role="status" label={t("puzzle.goals.scoreName", { score: formatNumber(props.score) })}>
          <View class="flex-row items-baseline gap-1">
            <Text class={`@Layout.fill tracking-label uppercase text-fg-muted whitespace-nowrap text-xs font-semibold text-shadow-tag`}>
              {t("puzzle.goals.score")}
            </Text>
            <Text class={`tabular-nums text-fg whitespace-nowrap text-title font-bold `}>
              {formatNumber(props.score)}
            </Text>
          </View>
          <Show when={(props.progress ?? -1) >= 0}>
            <View class="relative w-full h-xs">
              <View class={`bg-track shadow-sunk absolute top-3/10 h-meter inset-x-0 rounded-capsule overflow-hidden`}>
                <View class={`bg-gold h-full rounded-capsule`} style={{ width: `${(100 * Math.min(Math.max(props.progress ?? 0, 0), 1))}%` }} />
              </View>
              <For each={props.stars}>
                {(s) => (
                <View class={`absolute top-0 -translate-x-1/2 text-fg-muted size-icon-xs data-lit:text-gold`} data-lit={(props.progress ?? -1) >= s().at} style={{ left: `${Math.min(Math.max(s().at, 0), 1) * 100}%` }}>
                  <Icon class="text-shadow-tag size-full" name="star" />
                </View>
                )}
              </For>
            </View>
          </Show>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<PuzzleGoalsProps>> = {
  default: {"progress":0.62,"stars":[{"id":"s1","at":0.4},{"id":"s2","at":0.7},{"id":"s3","at":1}],"counter":"moves","moves":18,"seconds":0,"low":false,"score":12450,"goals":[{"id":"red","icon":"apple","label":"Red sweets","left":12,"done":false},{"id":"jelly","icon":"drop","label":"Jelly","left":4,"done":false},{"id":"leaf","icon":"leaf","label":"Leaves","left":0,"done":true}]},
  time: {"progress":0.2,"stars":[{"id":"s1","at":0.4},{"id":"s2","at":0.7},{"id":"s3","at":1}],"counter":"time","moves":0,"seconds":74,"low":false,"score":3200,"goals":[{"id":"gem","icon":"gem","label":"Gems","left":20,"done":false}]},
  low: {"progress":0.45,"stars":[{"id":"s1","at":0.4},{"id":"s2","at":0.7},{"id":"s3","at":1}],"counter":"moves","moves":3,"seconds":0,"low":true,"score":8800,"goals":[{"id":"red","icon":"apple","label":"Red sweets","left":5,"done":false},{"id":"leaf","icon":"leaf","label":"Leaves","left":0,"done":true}]},
  lowTime: {"progress":0.75,"stars":[{"id":"s1","at":0.4},{"id":"s2","at":0.7},{"id":"s3","at":1}],"counter":"time","moves":0,"seconds":7,"low":true,"score":15000,"goals":[{"id":"gem","icon":"gem","label":"Gems","left":2,"done":false}]},
  done: {"progress":1,"stars":[{"id":"s1","at":0.4},{"id":"s2","at":0.7},{"id":"s3","at":1}],"counter":"moves","moves":6,"seconds":0,"low":false,"score":24300,"goals":[{"id":"red","icon":"apple","label":"Red sweets","left":0,"done":true},{"id":"jelly","icon":"drop","label":"Jelly","left":0,"done":true}]},
  empty: {"progress":-1,"stars":[],"counter":"moves","moves":25,"seconds":0,"low":false,"score":0,"goals":[]},
  overflow: {"progress":1,"stars":[{"id":"s1","at":0.4},{"id":"s2","at":0.7},{"id":"s3","at":1}],"counter":"moves","moves":1250,"seconds":0,"low":false,"score":123456789,"goals":[{"id":"a","icon":"apple","label":"Red sweets","left":1250,"done":false},{"id":"b","icon":"drop","label":"Jelly","left":99,"done":false},{"id":"c","icon":"leaf","label":"Leaves","left":0,"done":true},{"id":"d","icon":"gem","label":"Gems","left":340,"done":false},{"id":"e","icon":"star","label":"Stars","left":7,"done":false},{"id":"f","icon":"key","label":"Keys","left":3,"done":false}]},
};
