import { For, Icon, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { InputGlyph } from "../../controls/input-glyph";
import "./rhythm.en.strings.ts";

export interface RhythmResultsProps {
  /** Caller classes, applied last to the root (after the screen's own). */
  class?: string | undefined;
  /** The song's title as the heading; empty takes the kit's (Results). */
  song: string;
  /** The grade the game awarded (S, AA, C), as the huge letter; empty hides it. */
  grade: string;
  /** The game's verdict: true reads Cleared with the reward sound, false Failed with the error sound (data-cleared). */
  cleared: boolean;
  /** The run's score as the game counts it, in points, rolling up to it with grouping. */
  score: number;
  /** The player's best score before this run, in points (Best …); 0 or less hides it. */
  previous: number;
  /** The game says this run beat the best: New best stamps by the score. */
  newBest: boolean;
  /** The longest combo of the run, a count of notes. */
  maxCombo: number;
  /** The accuracy as the game words it (97.42%); empty hides it. */
  accuracy: string;
  /** A run mark the game awarded: fullCombo (Full combo), allPerfect (All perfect), or empty for none; any other non-empty word reads Full combo; on data-mark. */
  mark: string;
  /** The judgement tally in the game's order, keyed rows of { id, judgement, label, count }: judgement the kind (perfect, great, good, bad, miss; colours its bar), label its word as the game names it, count how many (a negative count counts as 0). Each bar is drawn as the count's share of the tally. Empty reads No notes judged. */
  counts: ReadonlyArray<{ id: string; judgement: string; label: string; count: number }>;
  /** Retry is offered; false disables Retry. */
  canRetry: boolean;
  /** Fires with the event when Retry is pressed; silent when canRetry is false. */
  onRetry?: (e: UiEvent) => void;
  /** Fires with the event when Next is pressed, on Escape, or on the back action (pad B). */
  onNext?: (e: UiEvent) => void;
}

/**
 * The player's result for a song: the grade, cleared or failed, score
 * against their best, max combo, accuracy and the count of each judgement,
 * with Retry and Next. After the song, as a ceremony: the grade as a huge letter stamped into a
 * glowing ring (gold for a clear, red for a fail) with Cleared or Failed
 * and Full combo or All perfect under it; beside it the song, the score in
 * display figures rolling up to the run's total with New best stamped by
 * it and the old best under it, max combo and accuracy on big tiles, and
 * the judgement breakdown, one row after another, each a coloured bar of
 * its share with its count. Retry (steel, disabled when the game refuses
 * it) and Next (gold; also Escape and pad B) report once. The game
 * computes every figure, grade and verdict.
 *
 * Also known as: song results, results screen, score screen, grade screen, song clear, evaluation screen, stage clear.
 */
export function RhythmResults(props: RhythmResultsProps) {
  const total = () => (props.counts ?? []).reduce((n, c) => n + Math.max(c.count, 0), 0);
  const share = (n: number) => total() > 0 ? Math.max(n, 0) / total() : 0;
  return (
    <View
      class={`@container/rhythm-results group/results flex-row @max-reflow/rhythm-results:flex-col items-stretch size-full gap-8 @max-reflow/rhythm-results:gap-4 p-8 @max-reflow/rhythm-results:p-4 ${packClass("RhythmResults", "frame")} ${props.class ?? ""}`}
      role="region" label={props.song !== "" ? props.song : t("rhythm.results.title")}
      data-cleared={props.cleared} data-not-cleared={!props.cleared} data-mark-fullcombo={props.mark === "fullCombo"} data-mark-allperfect={props.mark === "allPerfect"}
      onKey={(e) => { if (e.key === "Escape") props.onNext?.(e); }}
      onAction={{ back: (e) => props.onNext?.(e) }}
      sound={props.cleared ? "reward" : "error"}
    >
      {/* Grade */}
      <View class="flex-col items-center justify-center gap-4 w-2/5 @max-reflow/rhythm-results:w-full @Layout.content">
        <Show when={props.grade !== ""}>
          <View class={`relative size-6xl @max-reflow/rhythm-results:size-4xl flex-row items-center justify-center ${packClass("RhythmResults", "grade-ring")}`} role="img" label={t("rhythm.results.gradeName", { grade: props.grade })}>
            <Text class={`whitespace-nowrap ${packClass("RhythmResults", "grade")}`} cue="stamp" cueKey={props.grade}>{props.grade}</Text>
          </View>
        </Show>
        <Text class={`whitespace-nowrap ${packClass("RhythmResults", "verdict")}`} role="status">
          {props.cleared ? t("rhythm.results.cleared") : t("rhythm.results.failed")}
        </Text>
        <Show when={props.mark !== ""}>
          <View class={`flex-row items-center gap-2 ${packClass("RhythmResults", "mark")}`}>
            <Icon class="size-icon-lg" name="crown" />
            <Text class="whitespace-nowrap">{props.mark === "allPerfect" ? t("rhythm.results.allPerfect") : t("rhythm.results.fullCombo")}</Text>
          </View>
        </Show>
      </View>
      {/* Figures */}
      <View class="flex-col @Layout.fill gap-5 @max-reflow/rhythm-results:gap-3 justify-center">
        <Text class={`max-w-full line-clamp-2 ${packClass("RhythmResults", "song")}`} role="heading" level={1}>
          {props.song !== "" ? props.song : t("rhythm.results.title")}
        </Text>
        <View class="flex-col gap-1">
          <Text class={packClass("RhythmResults", "label")}>{t("rhythm.results.score")}</Text>
          <View class="flex-row flex-wrap items-center gap-3">
            <Text class={`whitespace-nowrap ${packClass("RhythmResults", "score")} ${packClass("Count", "roll")}`}>{formatNumber(props.score)}</Text>
            <Show when={props.newBest}>
              <Text class={`whitespace-nowrap ${packClass("RhythmResults", "new-best")}`} cue="stamp" cueKey={props.score} sound="levelup">{t("rhythm.results.newBest")}</Text>
            </Show>
          </View>
          <Show when={props.previous > 0}>
            <Text class={packClass("RhythmResults", "previous")}>{t("rhythm.results.previous", { score: props.previous })}</Text>
          </Show>
        </View>
        <View class="flex-row items-stretch gap-3 w-full">
          <View class={`@Layout.fill flex-col gap-0.5 px-4 py-3 ${packClass("RhythmResults", "stat")}`} label={`${t("rhythm.results.maxCombo")} ${formatNumber(props.maxCombo)}`}>
            <Text class={packClass("RhythmResults", "label")}>{t("rhythm.results.maxCombo")}</Text>
            <Text class={`whitespace-nowrap ${packClass("RhythmResults", "stat-value")} ${packClass("Count", "roll")}`}>{formatNumber(props.maxCombo)}</Text>
          </View>
          <Show when={props.accuracy !== ""}>
            <View class={`@Layout.fill flex-col gap-0.5 px-4 py-3 ${packClass("RhythmResults", "stat")}`} label={`${t("rhythm.results.accuracy")} ${props.accuracy}`}>
              <Text class={packClass("RhythmResults", "label")}>{t("rhythm.results.accuracy")}</Text>
              <Text class={`whitespace-nowrap ${packClass("RhythmResults", "stat-value")}`}>{props.accuracy}</Text>
            </View>
          </Show>
        </View>
        <Show when={(props.counts ?? []).length} fallback={<Text class={packClass("RhythmResults", "label")}>{t("rhythm.results.empty")}</Text>}>
          <View class={`flex-col gap-2 w-full ${packClass("List", "cascade")}`} role="list" label={t("rhythm.results.counts")}>
            <For each={props.counts ?? []} key={(c) => c.id}>
              {(c) => (
                <View class={`group/count flex-row items-center gap-3 w-full ${packClass("List", "item")}`} role="listitem" label={`${c().label} ${formatNumber(c().count)}`}
                  data-judgement-perfect={c().judgement === "perfect"} data-judgement-great={c().judgement === "great"} data-judgement-good={c().judgement === "good"} data-judgement-bad={c().judgement === "bad"} data-judgement-miss={c().judgement === "miss"}>
                  <Text class={`w-4xl @max-reflow/rhythm-results:w-3xl @Layout.content whitespace-nowrap overflow-hidden text-ellipsis ${packClass("RhythmResults", "count-label")}`}>{c().label}</Text>
                  <View class={`relative @Layout.fill h-meter-thick overflow-hidden ${packClass("RhythmResults", "bar")}`}>
                    <View class={`absolute inset-y-0 start-0 ${packClass("RhythmResults", "bar-fill")}`} style={{ width: `${share(c().count) * 100}%` }} />
                  </View>
                  <Text class={`min-w-xl @Layout.content text-end whitespace-nowrap ${packClass("RhythmResults", "count")} ${packClass("Count", "roll")}`}>{formatNumber(c().count)}</Text>
                </View>
              )}
            </For>
          </View>
        </Show>
        <View class="flex-row flex-wrap items-stretch justify-end gap-3 w-full pt-2">
          <Button variant="neutral" class="min-w-action min-h-control-lg flex-row items-center justify-center gap-2" label={t("rhythm.results.retry")} disabled={!props.canRetry} onPress={(e) => props.onRetry?.(e)}>
            <Icon class="size-icon-lg" name="swap" />
            <Text class={packClass("RhythmResults", "action")}>{t("rhythm.results.retry")}</Text>
          </Button>
          <Button variant="primary" class="min-w-action min-h-control-lg flex-row items-center justify-center gap-2" label={t("rhythm.results.next")} onPress={(e) => props.onNext?.(e)}>
            <InputGlyph class="pointer-coarse:hidden" action="back" size="md" />
            <Text class={packClass("RhythmResults", "action")}>{t("rhythm.results.next")}</Text>
          </Button>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmResultsProps>> = {
  default: {"song":"Skyline Drive","grade":"S","cleared":true,"score":962410,"previous":948220,"newBest":true,"maxCombo":412,"accuracy":"97.42%","mark":"","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":388},{"id":"great","judgement":"great","label":"Great","count":21},{"id":"good","judgement":"good","label":"Good","count":3},{"id":"bad","judgement":"bad","label":"Bad","count":1},{"id":"miss","judgement":"miss","label":"Miss","count":2}],"canRetry":true},
  failed: {"song":"Static Bloom","grade":"D","cleared":false,"score":198400,"previous":0,"newBest":false,"maxCombo":57,"accuracy":"76.30%","mark":"","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":120},{"id":"great","judgement":"great","label":"Great","count":64},{"id":"good","judgement":"good","label":"Good","count":31},{"id":"miss","judgement":"miss","label":"Miss","count":88}],"canRetry":true},
  fullCombo: {"song":"Ember Waltz","grade":"SS","cleared":true,"score":991870,"previous":995120,"newBest":false,"maxCombo":356,"accuracy":"99.12%","mark":"fullCombo","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":340},{"id":"great","judgement":"great","label":"Great","count":16},{"id":"good","judgement":"good","label":"Good","count":0},{"id":"miss","judgement":"miss","label":"Miss","count":0}],"canRetry":true},
  allPerfect: {"song":"Ember Waltz","grade":"SSS","cleared":true,"score":1000000,"previous":991870,"newBest":true,"maxCombo":356,"accuracy":"100.00%","mark":"allPerfect","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":356},{"id":"miss","judgement":"miss","label":"Miss","count":0}],"canRetry":true},
  disabled: {"song":"Vault of Echoes","grade":"A","cleared":true,"score":901330,"previous":0,"newBest":false,"maxCombo":201,"accuracy":"93.80%","mark":"","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":240},{"id":"miss","judgement":"miss","label":"Miss","count":9}],"canRetry":false},
  empty: {"song":"","grade":"","cleared":false,"score":0,"previous":0,"newBest":false,"maxCombo":0,"accuracy":"","mark":"","counts":[],"canRetry":true},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Next"} as const;
