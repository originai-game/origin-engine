import {For, Icon, Show, Text, View, formatDuration, formatNumber, t, packClass} from "@origingame/engine/ui";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudCounter, HudDivider, HudLabel, HudPlate } from "../hud/hud-plate";
import "./puzzle.en.strings.ts";

export interface PuzzleGoalsProps {
  /** Classes after the plate's own (a placement, a width): it spans the width it is given by default. */
  class?: string;
  /** The level's goals in order, keyed rows of { id, icon, label, left, done }: left how many are still to clear, as the game counts them; done the goal is met (a check replaces the count). Empty or omitted says Reach the target score. */
  goals?: ReadonlyArray<{ id: string; icon: string; label: string; left: number; done: boolean }>;
  /** What limits the level: moves (a move count) or time (a countdown); any other word reads as moves. */
  counter: string;
  /** Moves left, a count, shown when counter is moves. */
  moves: number;
  /** Seconds left, shown as a duration when counter is time. */
  seconds: number;
  /** The game says the moves or time are running low: the counter warns, in words (Running low) as well as its dress; default false. */
  low?: boolean;
  /** The score so far, as the game counts it. */
  score: number;
  /** The score toward the level's top star, a 0..1 fraction (clamped), for the bar under it; negative hides the bar and its stars. Default -1. */
  progress?: number;
  /** The star marks on that bar, keyed rows of { id, at }: at where the star sits along the bar, a 0..1 fraction; a star at or under progress is lit. Default none. */
  stars?: ReadonlyArray<{ id: string; at: number }>;
}

/**
 * A puzzle level's goals and limits during play: the moves or time left, what
 * is still to clear of each goal, and the score toward the level's stars.
 * The in-level HUD: what limits the level (moves or time left) in a cut
 * well, amber with a tag in words when the game says it runs low; the goals
 * as big icon tiles with what is left of each on a counter at the corner
 * (popping as it falls), its name under it and a stamped check once met; and the score over a leaning bar with the game's star marks, lit up
 * to its progress. It draws what the game counts; it decides nothing. Where
 * it is given less than a phone's width (its own, not the screen's) the
 * moves and the score share the top line and the goals wrap under them.
 *
 * Also known as: level objectives, moves counter, match-3 hud, targets, collect goals, score bar.
 */
export function PuzzleGoals(props: PuzzleGoalsProps) {
  const slot = useDockedHudSlot();
  return (
    <HudPlate variant="ribbon" accent={props.low ? "start" : "none"} tone="warn" class={`@container/goals-body group/goals w-full max-w-full flex-wrap items-center justify-between gap-3 @max-reflow/goals-body:gap-1.5 py-1.5 px-3 ${packClass("PuzzleGoals", "root")} ${props.class ?? ""}`} label={t("puzzle.goals.name")}>
      <View
        class={`@Layout.content items-center justify-center px-2 gap-0 ${packClass("PuzzleGoals", "counter")}`}
        role={props.counter === 'time' ? 'timer' : 'status'}
        label={props.counter === 'time' ? t("puzzle.goals.timeLeft", { time: formatDuration(props.seconds) }) : t("puzzle.goals.movesLeft", { moves: props.moves })}
        data-low={props.low === true}
        cue={props.low ? "beat" : undefined}
        cueKey={props.low ? (props.counter === "time" ? props.seconds : props.moves) : 0}
      >
        <HudCounter class={`${packClass("PuzzleGoals", "count")}`}>
          {props.counter === 'time' ? formatDuration(props.seconds) : formatNumber(props.moves)}
        </HudCounter>
        <HudLabel>
          {props.counter === 'time' ? t("puzzle.goals.time") : t("puzzle.goals.moves")}
        </HudLabel>
        <Show when={props.low}>
          <Text class={`mt-0.5 whitespace-nowrap py-0 px-1 ${packClass("PuzzleGoals", "low")}`}>
            {t("puzzle.goals.low")}
          </Text>
        </Show>
      </View>
      <HudDivider class="@max-reflow/goals-body:hidden" />
      <View class={`flex-row flex-wrap @Layout.fill items-center justify-center gap-4 @max-reflow/goals-body:gap-2 @max-reflow/goals-body:@Layout.break ${packClass("List", "cascade")}`} role="list" label={t("puzzle.goals.name")} data-compact={slot?.().compact}>
        <Show when={(props.goals)?.length ?? 0} fallback={<Text class={`self-center text-center ${packClass("PuzzleGoals", "empty")}`}> {t("puzzle.goals.none")} </Text>}><For each={props.goals}>
          {(g) => (
          <View class={`group/goal relative @Layout.content flex-col items-center gap-1 w-art @max-reflow/goals-body:w-xl`} role="listitem" label={g().done ? t("puzzle.goals.done", { label: g().label }) : t("puzzle.goals.left", { label: g().label, left: g().left })} data-done={g().done}>
            <View class={`relative size-art @max-reflow/goals-body:size-xl flex items-center justify-center ${packClass("PuzzleGoals", "tile")}`} cue={g().done ? "stamp" : "pop"} cueKey={g().done ? "done" : g().left}>
              <Icon class={`size-icon-display @max-reflow/goals-body:size-icon-xxl ${packClass("PuzzleGoals", "art")}`} name={g().icon} />
              <Show when={g().done} fallback={
                <Text class={`absolute -bottom-xs -end-xs whitespace-nowrap ${packClass("PuzzleGoals", "left")}`}>{formatNumber(g().left)}</Text>
              }>
                <View class={`absolute -bottom-xs -end-xs flex items-center justify-center size-xl @max-reflow/goals-body:size-lg ${packClass("PuzzleGoals", "check")}`}>
                  <Icon class="size-icon-xl @max-reflow/goals-body:size-icon-lg" name="check" />
                </View>
              </Show>
            </View>
            <Text class={`max-w-full text-center whitespace-nowrap overflow-hidden text-ellipsis @max-reflow/goals-body:hidden ${packClass("PuzzleGoals", "goal-label")}`}>
              {g().label}
            </Text>
          </View>
          )}
        </For></Show>
      </View>
      <HudDivider class="@max-reflow/goals-body:hidden" />
      <View class={`@Layout.text max-w-full min-w-4xl justify-center py-0.5 px-1 gap-0.5 @max-reflow/goals-body:@Layout.fill`} role="status" label={t("puzzle.goals.scoreName", { score: formatNumber(props.score) })}>
        <View class="flex-row items-baseline gap-2">
          <HudLabel class="@Layout.fill">
            {t("puzzle.goals.score")}
          </HudLabel>
          <HudCounter class={`${packClass("PuzzleGoals", "score")} ${packClass("Count", "roll")}`}>
            {formatNumber(props.score)}
          </HudCounter>
        </View>
        <Show when={(props.progress ?? -1) >= 0}>
          <View class="relative w-full h-md">
            <View class={`absolute top-1/3 h-meter-lg inset-x-0 overflow-hidden ${packClass("PuzzleGoals", "track")}`}>
              <View class={`h-full ${packClass("PuzzleGoals", "fill")}`} style={{ width: `${(100 * Math.min(Math.max(props.progress ?? 0, 0), 1))}%` }} />
            </View>
            <For each={props.stars}>
              {(s) => (
              <View class={`absolute top-0 -translate-x-1/2 size-icon-xl ${packClass("PuzzleGoals", "star")}`} data-lit={(props.progress ?? -1) >= s().at} style={{ left: `${Math.min(Math.max(s().at, 0), 1) * 100}%` }}>
                <Icon class={`size-full ${packClass("PuzzleGoals", "star-art")}`} name="star" />
              </View>
              )}
            </For>
          </View>
        </Show>
      </View>
    </HudPlate>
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
