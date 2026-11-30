import { formatNumber, t, type UiEvent } from "@origingame/engine/ui";
import { ResultsStage } from "../../layout/results-stage";
import "./rhythm.en.strings.ts";

export interface RhythmResultsProps {
  /** Classes after the shared results panel's own classes. */
  class?: string | undefined;
  /** The song's title as the heading; empty takes the kit's (Results). */
  song: string;
  /** The grade the game awarded (S, AA, C); empty hides it. */
  grade: string;
  /** The game's verdict: Cleared, or Failed (data-cleared). */
  cleared: boolean;
  /** The run's score as the game counts it, shown with grouping. */
  score: number;
  /** The player's best before this run (Best …); 0 hides it. */
  previous: number;
  /** The game says this run beat the best: New best shows by the score. */
  newBest: boolean;
  /** The longest combo of the run. */
  maxCombo: number;
  /** The accuracy as the game words it (97.42%); empty hides it. */
  accuracy: string;
  /** A run mark the game awarded: fullCombo (Full combo), allPerfect (All perfect), or empty for none; on data-mark. */
  mark: string;
  /** The judgement tally in the game's order, keyed rows of { id, judgement, label, count }: judgement the kind (perfect, great, good, bad, miss; on data-judgement), label its word as the game names it, count how many. */
  counts: ReadonlyArray<{ id: string; judgement: string; label: string; count: number }>;
  /** Retry is offered (false: disabled). */
  canRetry: boolean;
  /** Retry; silent when the game refuses it. */
  onRetry?: (e: UiEvent) => void;
  /** Next; also Escape and the back action (pad B). */
  onNext?: (e: UiEvent) => void;
}

/**
 * After the song: the grade, Cleared or Failed, the score with the old best
 * and New best, Full combo or All perfect, max combo and accuracy, and the
 * judgement tally. Retry (disabled when the game refuses it) and Next
 * (also Escape, pad B) report once. The game computes every figure, grade
 * and verdict.
 */
export function RhythmResults(props: RhythmResultsProps) {
  return (
    <ResultsStage class={props.class} title={props.song !== "" ? props.song : t("rhythm.results.title")}
      grade={props.grade} gradeLabel={t("rhythm.results.gradeName", { grade: props.grade })}
      attrs={{ "data-mark-fullcombo": props.mark === "fullCombo", "data-mark-allperfect": props.mark === "allPerfect", "data-cleared": props.cleared, "data-not-cleared": !props.cleared }}
      badges={[
        { text: props.cleared ? t("rhythm.results.cleared") : t("rhythm.results.failed"),
          attrs: { "data-tag-cleared": props.cleared, "data-tag-failed": !props.cleared, class: "text-hud-accent-fg bg-hud-accent data-tag-failed:text-critical-fg data-tag-failed:bg-critical" } },
        ...(props.mark !== "" ? [{ text: props.mark === "allPerfect" ? t("rhythm.results.allPerfect") : t("rhythm.results.fullCombo"),
          attrs: { "data-tag-fullcombo": props.mark === "fullCombo", "data-tag-allperfect": props.mark === "allPerfect", class: "text-gold-fg bg-gold" } }] : []),
      ]}
      metrics={[
        { id: "score", label: t("rhythm.results.score"), value: formatNumber(props.score),
          note: props.previous > 0 ? t("rhythm.results.previous", { score: props.previous }) : "",
          badge: props.newBest ? { text: t("rhythm.results.newBest"), attrs: { "data-tag-newbest": true, class: "text-gold-fg bg-gold" } } : undefined },
        { id: "combo", label: t("rhythm.results.maxCombo"), value: formatNumber(props.maxCombo) },
        ...(props.accuracy !== "" ? [{ id: "accuracy", label: t("rhythm.results.accuracy"), value: props.accuracy }] : []),
      ]}
      board={{
        label: t("rhythm.results.counts"), empty: t("rhythm.results.empty"),
        columns: [{ id: "judgement", label: t("rhythm.results.counts"), primary: true }, { id: "count", label: t("rhythm.results.counts") }],
        rows: (props.counts ?? []).map((count) => ({
          id: count.id, label: count.label,
          attrs: { "data-judgement-perfect": count.judgement === "perfect", "data-judgement-great": count.judgement === "great", "data-judgement-good": count.judgement === "good", "data-judgement-bad": count.judgement === "bad", "data-judgement-miss": count.judgement === "miss" },
          cells: [{ text: count.label }, { text: formatNumber(count.count) }],
        })),
      }}
      actions={[
        { id: "retry", text: t("rhythm.results.retry"), disabled: !props.canRetry, onPress: (e) => props.onRetry?.(e) },
        { id: "next", text: t("rhythm.results.next"), variant: "primary", hint: "back", onPress: (e) => props.onNext?.(e),
          onKey: (e) => { if (e.key === "Escape") props.onNext?.(e); }, onAction: { back: (e) => props.onNext?.(e) } },
      ]}
    />
  );
}

export const fixtures: Record<string, Partial<RhythmResultsProps>> = {
  default: {"song":"Skyline Drive","grade":"S","cleared":true,"score":962410,"previous":948220,"newBest":true,"maxCombo":412,"accuracy":"97.42%","mark":"","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":388},{"id":"great","judgement":"great","label":"Great","count":21},{"id":"good","judgement":"good","label":"Good","count":3},{"id":"miss","judgement":"miss","label":"Miss","count":2}],"canRetry":true},
  failed: {"song":"Static Bloom","grade":"D","cleared":false,"score":198400,"previous":0,"newBest":false,"maxCombo":57,"accuracy":"76.30%","mark":"","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":120},{"id":"great","judgement":"great","label":"Great","count":64},{"id":"good","judgement":"good","label":"Good","count":31},{"id":"miss","judgement":"miss","label":"Miss","count":88}],"canRetry":true},
  fullCombo: {"song":"Ember Waltz","grade":"SS","cleared":true,"score":991870,"previous":995120,"newBest":false,"maxCombo":356,"accuracy":"99.12%","mark":"fullCombo","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":340},{"id":"great","judgement":"great","label":"Great","count":16},{"id":"good","judgement":"good","label":"Good","count":0},{"id":"miss","judgement":"miss","label":"Miss","count":0}],"canRetry":true},
  allPerfect: {"song":"Ember Waltz","grade":"SSS","cleared":true,"score":1000000,"previous":991870,"newBest":true,"maxCombo":356,"accuracy":"100.00%","mark":"allPerfect","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":356},{"id":"miss","judgement":"miss","label":"Miss","count":0}],"canRetry":true},
  disabled: {"song":"Vault of Echoes","grade":"A","cleared":true,"score":901330,"previous":0,"newBest":false,"maxCombo":201,"accuracy":"93.80%","mark":"","counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":240},{"id":"miss","judgement":"miss","label":"Miss","count":9}],"canRetry":false},
  empty: {"song":"","grade":"","cleared":false,"score":0,"previous":0,"newBest":false,"maxCombo":0,"accuracy":"","mark":"","counts":[],"canRetry":true},
  overflow: {"song":"The Unbearably Long Extended Twelve-Minute Midnight Orchestral Remix of a Song","grade":"SSS+","cleared":true,"score":123456789,"previous":123450000,"newBest":true,"maxCombo":98765,"accuracy":"99.9999%","mark":"allPerfect","counts":[{"id":"critical","judgement":"perfect","label":"Transcendent Critical Perfect","count":98765},{"id":"perfect","judgement":"perfect","label":"Perfect","count":0},{"id":"great","judgement":"great","label":"Great","count":0},{"id":"good","judgement":"good","label":"Good","count":0},{"id":"bad","judgement":"bad","label":"Bad","count":0},{"id":"miss","judgement":"miss","label":"Miss","count":0},{"id":"early","judgement":"great","label":"Early","count":0},{"id":"late","judgement":"great","label":"Late","count":0}],"canRetry":true},
};
