import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { StarBar } from "../hud/star-bar";
import "./puzzle.en.strings.ts";

export interface PuzzleSummaryProps {
  /** Classes after the panel's own (a placement, a width): a pane at most the small pane width by default. */
  class?: string;
  /** How the level ended: win (Level complete) or lose (Level failed); any other word is worded Level failed without the lose dress. */
  result: string;
  /** The level's name as the game words it (Level 12); empty hides it. */
  level: string;
  /** The final score, as the game counts it, shown as a grouped number on the star bar, which it fills toward scoreMax. */
  score: number;
  /** The score of the star bar's end (its last threshold). Default 1. */
  scoreMax?: number;
  /** The star bar's thresholds, keyed rows of { id, at }: at a fraction of scoreMax (0 to 1), as the game's star rules place them; each also puts a star over the bar, the first `stars` of them lit. Empty or omitted hides those stars. */
  thresholds?: ReadonlyArray<{ id: string; at: number }>;
  /** Stars the game awarded (0 to maxStars): spoken and written beside the bar. */
  stars: number;
  /** Stars the level can award. Default 3. */
  maxStars?: number;
  /** The game says the score is a new best: a badge with its word (New best); default false. */
  record?: boolean;
  /** The score breakdown, keyed rows of { id, label, value }: value already worded by the game (+2,400, ×3). Empty or omitted hides the breakdown, its total row included. */
  rows?: ReadonlyArray<{ id: string; label: string; value: string }>;
  /** The breakdown's total as the game words it; empty hides the total row. */
  total: string;
  /** Next is offered (a won level with a next one) as the main button; otherwise Retry is. Default false. */
  canNext?: boolean;
  /** Fires when the player presses Map, or Back (Escape, pad B) with focus in the summary; no key. */
  onMenu?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Next (shown while canNext); no key. */
  onNext?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry; no key. */
  onRetry?: (e: UiEvent, key?: string) => void;
}

/**
 * Tells the player how a puzzle level ended: won or failed, the score against
 * the star thresholds, the stars earned and the breakdown, with retry and next.
 * The end of a level: won or failed, the level's name, the stars on the
 * shared StarBar with the stars the game awarded in words, a new-best badge,
 * the score breakdown the game words, and the next steps. Reports next
 * (only when canNext), retry and menu (also Escape or pad B). The game
 * computes the score, the stars and what comes next.
 *
 * Also known as: level complete, level failed, results screen, victory screen, game over, score screen.
 */
export function PuzzleSummary(props: PuzzleSummaryProps) {
  return (
    <View class={`@container/summary-body @Layout.pane ${packClass("PuzzleSummary", "root")} w-full max-w-pane-sm gap-3 ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.result === 'win' ? t("puzzle.summary.win") : t("puzzle.summary.lose")} onAction={{ back: (e) => props.onMenu?.(e) }} data-result-lose={(props.result) === 'lose'}>
      <View class={`group/band items-center p-0 gap-0.5`} data-result-lose={(props.result) === 'lose'}>
        <Text class={`text-center ${packClass("PuzzleSummary", "result")}`}>
          {props.result === 'win' ? t("puzzle.summary.win") : t("puzzle.summary.lose")}
        </Text>
        <Show when={props.level}>
          <Text class={`self-stretch text-center line-clamp-2 ${packClass("PuzzleSummary", "level")}`}>
            {props.level}
          </Text>
        </Show>
      </View>
      <View class={`items-center gap-1`} data-result-lose={(props.result) === 'lose'}>
        <Show when={(props.thresholds ?? []).length}>
          <View class="flex-row items-end justify-center gap-2">
            <For each={props.thresholds}>
              {(th, i) => (
              <Icon class={`size-xl data-centre:mb-3 data-centre:size-xxl @max-reflow/summary-body:size-lg @max-reflow/summary-body:data-centre:mb-2 @max-reflow/summary-body:data-centre:size-xl ${packClass("PuzzleSummary", "star")}`} name="star" data-lit={i() < props.stars} data-centre={i() === 1 && (props.thresholds ?? []).length === 3} />
              )}
            </For>
          </View>
        </Show>
        <StarBar value={props.score} max={(props.scoreMax ?? 1)} stars={props.thresholds ?? []} label="" valueText="" />
        <Text class={`whitespace-nowrap ${packClass("PuzzleSummary", "stars")}`}>
          {t("puzzle.summary.stars", { stars: props.stars, max: (props.maxStars ?? 3) })}
        </Text>
        <Show when={props.record}>
          <Text class={`whitespace-nowrap py-0 px-2 ${packClass("PuzzleSummary", "record")}`}>
            {t("puzzle.summary.record")}
          </Text>
        </Show>
      </View>
      <Show when={(props.rows ?? []).length}>
        <View class={`@Layout.viewport gap-2 ${packClass("PuzzleSummary", "breakdown")}`}>
          <Scroll contentClass="py-1 px-3 gap-2" role="table" label={t("puzzle.summary.breakdown")}>
            <For each={props.rows}>
              {(r) => (
              <View class={`flex-row items-baseline py-1 px-0 gap-3 @max-reflow/summary-body:gap-1 ${packClass("PuzzleSummary", "row")}`} role="row">
                <Text class={`@Layout.fill text-start ${packClass("PuzzleSummary", "row-label")}`} role="rowheader">
                  {r().label}
                </Text>
                <Text class={`text-end whitespace-nowrap ${packClass("PuzzleSummary", "row-value")}`} role="cell">
                  {r().value}
                </Text>
              </View>
              )}
            </For>
            <Show when={props.total}>
              <View class={`flex-row items-baseline mt-1 py-1 px-0 gap-3 @max-reflow/summary-body:gap-1 ${packClass("PuzzleSummary", "total")}`} role="row">
                <Text class={`@Layout.fill text-start ${packClass("PuzzleSummary", "total-label")}`} role="rowheader">
                  {t("puzzle.summary.total")}
                </Text>
                <Text class={`text-end whitespace-nowrap ${packClass("PuzzleSummary", "total-value")}`} role="cell">
                  {props.total}
                </Text>
              </View>
            </Show>
          </Scroll>
        </View>
      </Show>
      <Toolbar class="@Layout.content flex-row flex-wrap items-center justify-center gap-sm" label={props.result === 'win' ? t("puzzle.summary.win") : t("puzzle.summary.lose")}>
        <Button class={`@Layout.action`} label={t("puzzle.summary.menu")} onPress={(e) => props.onMenu?.(e)}>
          <Text>{t("puzzle.summary.menu")}</Text>
        </Button>
        <Button variant={props.canNext ? undefined : "primary"} class={`@Layout.action`} label={t("puzzle.summary.retry")} onPress={(e) => props.onRetry?.(e)}>
          <Text>{t("puzzle.summary.retry")}</Text>
        </Button>
        <Show when={props.canNext}>
          <Button variant="primary" class={`@Layout.action`} label={t("puzzle.summary.next")} onPress={(e) => props.onNext?.(e)}>
            <Text>{t("puzzle.summary.next")}</Text>
          </Button>
        </Show>
      </Toolbar>
    </View>
  );
}

export const fixtures: Record<string, Partial<PuzzleSummaryProps>> = {
  default: {"result":"win","level":"Level 12","score":24300,"scoreMax":30000,"thresholds":[{"id":"1","at":0.3333},{"id":"2","at":0.6667},{"id":"3","at":1}],"stars":2,"maxStars":3,"record":false,"rows":[{"id":"clear","label":"Goals cleared","value":"18,300"},{"id":"moves","label":"Moves left × 6","value":"+6,000"}],"total":"24,300","canNext":true},
  full: {"result":"win","level":"Level 12","score":31500,"scoreMax":30000,"thresholds":[{"id":"1","at":0.3333},{"id":"2","at":0.6667},{"id":"3","at":1}],"stars":3,"maxStars":3,"record":true,"rows":[{"id":"clear","label":"Goals cleared","value":"21,000"},{"id":"moves","label":"Moves left × 7","value":"+7,000"},{"id":"combo","label":"Best combo","value":"+3,500"}],"total":"31,500","canNext":true},
  lose: {"result":"lose","level":"Level 12","score":6400,"scoreMax":30000,"thresholds":[{"id":"1","at":0.3333},{"id":"2","at":0.6667},{"id":"3","at":1}],"stars":0,"maxStars":3,"record":false,"rows":[{"id":"clear","label":"Goals cleared","value":"6,400"}],"total":"","canNext":false},
  empty: {"result":"win","level":"","score":0,"scoreMax":30000,"thresholds":[],"stars":0,"maxStars":3,"record":false,"rows":[],"total":"","canNext":false},
  overflow: {"result":"win","level":"Level 1016: The Very Long Caramel Causeway Beyond the Whispering Lemonade Falls","score":123456789,"scoreMax":150000000,"thresholds":[{"id":"1","at":0.3333},{"id":"2","at":0.6667},{"id":"3","at":1}],"stars":2,"maxStars":3,"record":true,"rows":[{"id":"a","label":"Goals cleared across every layer of frosting and caramel","value":"98,000,000"},{"id":"b","label":"Moves left × 12","value":"+12,000,000"},{"id":"c","label":"Best combo","value":"+8,456,789"},{"id":"d","label":"Special sweets","value":"+3,000,000"},{"id":"e","label":"Jelly bonus","value":"+1,500,000"},{"id":"f","label":"Daily streak","value":"+500,000"}],"total":"123,456,789","canNext":true},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Map"} as const;
