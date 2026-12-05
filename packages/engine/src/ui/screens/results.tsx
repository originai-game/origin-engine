import type { Texture } from "@origingame/engine";
import { t, type UiEvent } from "@origingame/engine/ui";
import { ResultsStage, type ResultsStageProps } from "../layout/results-stage";
import { ScreenStage } from "../layout/screen-stage";
import "./results.en.strings.ts";

export interface ResultsScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The player won: the victory mood and reward sound; default false (the defeat mood and error sound). */
  won?: boolean;
  /** The grade (S, A, B …; empty: none). */
  grade: string;
  /** The result's line (Victory, Stage clear). */
  title: string;
  /** The stats on the summary tab: { id, name, value, best (bool: a Best badge), format (number or percent, a percent's value a 0..1 fraction; defaults to number), count (bool), decimals }. A stat with count counts up from 0 as the screen opens, written whole or with decimals digits after the point; the others show their value as it is, fractions kept. */
  stats: ReadonlyArray<{ best: boolean; count?: boolean; id: string; name: string; value: number; format?: string; decimals?: number }>;
  /** The level after the match; absent, no level, XP or progress is drawn (a game without levels). */
  level?: number;
  /** Progress to the next level after the match, a 0..1 fraction; default 0. */
  xp?: number;
  /** XP gained in the match, beside the level. */
  gained?: number;
  /** The rewards on the summary tab: { id, name, amount, texture (0: `icon`), icon?, rarity? (common, uncommon, rare, epic, legendary, mythic; default rare) }; empty: none. */
  rewards: ReadonlyArray<{ amount: number; id: string; name: string; texture: Texture | 0; icon?: string; rarity?: string }>;
  /** The page shown: summary (stats and rewards), graphs (`graph`) or board (`scores`). */
  tab: string;
  /** Content above the tabs, after the verdict and progression; absent: none. */
  celebration?: (() => JSX.Element) | undefined;
  /** The page shown when `tab` is graphs; absent: an empty page. */
  graph?: (() => JSX.Element) | undefined;
  /** The page shown when `tab` is board (a scoreboard); absent: an empty page. */
  scores?: (() => JSX.Element) | undefined;
  /** Fires on Play again; the key is never given. Absent: no button. */
  onAgain?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Continue, the main action, or the `confirm` action; the key is never given. Absent: no button. */
  onContinue?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Replay (watch the match back); the key is never given. Absent: no button. */
  onReplay?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires when a tab is picked, with its value (summary, graphs or board). Without it no tab row is drawn, and the page shows `tab`. */
  onTab?: (e: UiEvent, value: string) => void;
}

/**
 * Shows the player how a match or stage went and lets them continue, play
 * again or replay: given the verdict, grade, stats, level progress and rewards.
 * Full-screen host for the canonical results panel: verdict, grade,
 * optional progression, celebration, summary stats/rewards or the game's
 * graph and scoreboard. The document scrolls above pinned actions.
 *
 * Also known as: victory screen, end of match, match summary, stage clear, score screen, debrief, after action report, round results.
 */
export function ResultsScreen(props: ResultsScreenProps) {
  const actions = (): ResultsStageProps["actions"] => [
    ...(props.onReplay ? [{ id: "replay", text: t("screen.results.replay"), onPress: (e: UiEvent) => props.onReplay?.(e) }] : []),
    ...(props.onAgain ? [{ id: "again", text: t("screen.results.again"), onPress: (e: UiEvent) => props.onAgain?.(e) }] : []),
    ...(props.onContinue ? [{ id: "continue", name: "Continue", text: t("screen.results.continue"), hint: "confirm", variant: "primary" as const,
      onPress: (e: UiEvent) => props.onContinue?.(e), onAction: { confirm: (e: UiEvent) => props.onContinue?.(e) } }] : []),
  ];
  return (
    <ScreenStage
      screen="results"
      measure="xl"
      veil="full"
      mood={props.won ? "victory" : "defeat"}
      class={props.class}
      sound={props.won ? "reward" : "error"}
      mainClass="@Layout.fill max-h-full w-full items-center justify-center"
    >
      <ResultsStage title={props.title} grade={props.grade} gradeLabel={t("screen.results.grade")}
        attrs={{ "data-outcome-lost": !props.won, "data-outcome-won": props.won }}
        progression={props.level === undefined ? undefined : { level: props.level,
          label: t("screen.results.LevelValue", { level: props.level }), gained: t("screen.results.Gained", { gained: props.gained }), value: (props.xp ?? 0) * 100 }}
        celebration={props.celebration} tab={props.tab} onTab={props.onTab}
        tabs={[{ value: "summary", label: t("screen.results.tabSummary") }, { value: "graphs", label: t("screen.results.tabGraphs") }, { value: "board", label: t("screen.results.tabBoard") }]}
        detail={() => props.tab === "graphs" ? props.graph?.() : props.tab === "board" ? props.scores?.() : undefined}
        metrics={props.stats.map((stat) => ({
          id: stat.id, label: stat.name,
          value: t("screen.results.StatValue", { format: stat.format, value: stat.format === "percent" ? stat.value * 100 : stat.value }),
          attrs: { "data-best": stat.best },
          badge: stat.best ? { text: t("screen.results.best"), tone: "gold" as const } : undefined,
          count: stat.count ? { value: stat.value, format: stat.format === "percent" ? "percent" : "grouped", decimals: stat.decimals } : undefined,
        }))}
        rewards={props.rewards} rewardsLabel={t("screen.results.rewards")} rewardAmount={(amount) => t("screen.results.Amount", { r_amount: amount })}
        actions={actions()}
      />
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<ResultsScreenProps>> = {
  default: {"gained":1240,"grade":"S","level":18,"rewards":[{"amount":320,"id":"gold","name":"Gold","texture":0,"icon":"coin","rarity":"uncommon"},{"amount":1,"id":"crate","name":"Relic crate","texture":0,"icon":"crate","rarity":"epic"},{"amount":1,"id":"shard","name":"Sun shard","texture":0,"icon":"gem","rarity":"legendary"},{"amount":3,"id":"key","name":"Vault key","texture":0,"icon":"key","rarity":"rare"}],"stats":[{"best":true,"count":true,"id":"score","name":"Score","value":48210},{"best":false,"count":true,"id":"kills","name":"Enemies defeated","value":142},{"best":false,"count":true,"format":"percent","decimals":0,"id":"acc","name":"Accuracy","value":0.86}],"tab":"summary","title":"Victory","won":true,"xp":0.45,"onReplay":press,"onAgain":press,"onContinue":press},
  defeat: {"grade":"C","rewards":[{"amount":40,"id":"gold","name":"Gold","texture":0,"icon":"coin","rarity":"common"}],"stats":[{"best":false,"count":true,"id":"score","name":"Score","value":9120},{"best":false,"id":"wave","name":"Wave reached","value":7}],"tab":"summary","title":"Defeat","won":false,"onAgain":press,"onContinue":press},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Continue"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"results","layer":"menu","focus":"Panel/Footer/Continue","under":"hide","input":"menu","pause":false,"capture":true,"remember":true,"back":"none"} as const;
