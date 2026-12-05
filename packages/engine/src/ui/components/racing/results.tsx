import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Counter } from "../../controls/counter";
import { Toolbar } from "../../controls/toolbar";
import { EmptyState } from "../base/empty-state";
import "./racing.en.strings.ts";

export interface RacingResultRow {
  /** The driver's stable key. */
  id: string;
  /** The place as the game classifies it, from 1; places 1 to 3 of drivers who finished stand on the podium. */
  position: number;
  /** The driver's name. */
  name: string;
  /** The race time or gap as the game words it (24:31.207, +0.207, +1 lap); a dnf or dsq row shows its state instead. */
  time: string;
  /** Points as the game words them (25), read as 25 pts on the podium; empty hides them. */
  points: string;
  /** The driver set the fastest lap: a Fastest lap tag on the podium, a clock on a strip. */
  fastest: boolean;
  /** The local player's row: lit and tagged You. */
  player: boolean;
  /** finished, dnf or dsq (dnf and dsq are named in words, show a dash for the place and stand on no step); any other word counts as finished. */
  state: string;
  /** The driver's (or car's) portrait texture; 0 shows the icon. */
  portrait?: Texture | 0;
  /** An icon of the style's atlas shown while no portrait is set. Default flag. */
  icon?: string;
  /** The car's name; empty hides it. */
  car?: string;
}

export interface RacingReward {
  /** The reward's stable key. */
  id: string;
  /** What it is (Credits, XP). */
  name: string;
  /** The amount the game awards, a count in the reward's unit; it counts up from 0 over 0.9 seconds as the screen opens. */
  amount: number;
  /** An icon of the style's atlas. Default coin. */
  icon?: string;
  /** common, uncommon, rare, epic, legendary or mythic: its rim. Default common, as for any other word. */
  rarity?: string;
  /** Text before the figure (+). Default none. */
  prefix?: string;
}

export interface RacingResultsProps {
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
  /** The page's heading (the event's name); empty or absent takes the kit's (Results). */
  title?: string;
  /** The finishing order as the game classifies it; the strips keep this order. Empty shows No finishers. Default none. */
  rows?: ReadonlyArray<RacingResultRow>;
  /** The race's fastest lap time, formatted; empty hides the line. */
  bestLap: string;
  /** Who set the fastest lap; empty leaves the name out of the line. */
  bestBy: string;
  /** What the player earned, counted up as the screen opens; empty or absent hides the rewards. */
  rewards?: ReadonlyArray<RacingReward>;
  /** Retry is offered; false disables Retry and its action. */
  canRetry: boolean;
  /** Fires with the event when Retry is pressed or on the details action (X or pad Y), only while canRetry. */
  onRetry?: (e: UiEvent) => void;
  /** Fires with the event when Continue is pressed. */
  onContinue?: (e: UiEvent) => void;
}

/** English ordinal (1st, 2nd, 23rd): formatOrdinal has no TSX surface. */
function ordinal(n: number): string {
  const s = ["th", "st", "nd", "rd"];
  const v = n % 100;
  return `${n}${s[(v - 20) % 10] || s[v] || s[0]}`;
}

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);
const STEP: Record<number, "first" | "second" | "third"> = { 1: "first", 2: "second", 3: "third" };

function Portrait(props: { row: RacingResultRow; class: string; iconClass: string }) {
  return (
    <View class={`overflow-hidden flex-row items-center justify-center ${props.class}`}>
      <Show when={(props.row.portrait ?? 0) != 0} fallback={<Icon class={props.iconClass} name={props.row.icon || "flag"} />}>
        <Image class="size-full object-cover" src={props.row.portrait ?? 0} />
      </Show>
    </View>
  );
}

/**
 * The race's final classification for the player: each driver's place,
 * time and points, the fastest lap and the rewards they earned, from `rows`,
 * `bestLap` and `rewards`. A podium: the top three stand on
 * stepped plinths (second, first, third, the winner tallest and gold) with
 * their portrait, name, car, place and time, stamping in one after another
 * with a reward sound; the rest of the field follows as compact strips, a
 * retirement or disqualification named so; the player's entry is lit and
 * tagged You; the fastest lap is marked. What the player earned counts up
 * on rarity-rimmed tiles. Continue (gold) and Retry (also the details
 * action, X or pad Y). The game computes every place, time, point and
 * reward.
 *
 * Also known as: race results, podium, finishing order, classification, leaderboard, post-race screen, race summary.
 */
export function RacingResults(props: RacingResultsProps) {
  const heading = () => ((props.title ?? "") !== "" ? (props.title ?? "") : t("racing.results.title"));
  const rows = () => props.rows ?? [];
  const unplaced = (r: RacingResultRow) => r.state === "dnf" || r.state === "dsq";
  const podium = () => [2, 1, 3].map((p) => rows().find((r) => r.position === p && !unplaced(r))).filter((r): r is RacingResultRow => r !== undefined);
  const rest = () => rows().filter((r) => !podium().includes(r));
  const stateName = (r: RacingResultRow) => t(r.state === "dsq" ? "racing.results.dsq" : "racing.results.dnf");
  const retry = (e: UiEvent) => { if (props.canRetry) props.onRetry?.(e); };
  return (
    <View class={`@container/results-body w-full h-full max-w-full flex-col gap-y-4 ${packClass("RacingResults", "root")} ${props.class ?? ""}`} label={heading()}>
      <Text role="heading" level={2} class={`@Layout.content w-full text-center ${packClass("RacingResults", "heading")}`} cue="stamp" sound="open">{heading()}</Text>
      <Show when={rows().length} fallback={<EmptyState icon="flag" title={t("racing.results.empty")} />}>
        <View class="@Layout.fill flex-row items-stretch gap-6 min-h-0 w-full @max-reflow/results-body:flex-col @max-reflow/results-body:gap-3">
          <View class={`@Layout.fill flex-row items-end justify-center gap-3 min-w-0 ${packClass("List", "cascade")}`} role="list" label={heading()}>
            <For each={podium()} key={(r) => r.id}>
              {(r) => {
                const step = () => STEP[r().position] ?? "third";
                return (
                  <View class={`@Layout.fill max-w-6xl min-w-0 flex-col items-center gap-y-2 ${packClass("List", "item")}`} role="listitem" label={r().name} description={`${ordinal(r().position)} · ${r().time}`} current={r().player}>
                    <Portrait row={r()} class={`${r().position === 1 ? "size-3xl @max-reflow/results-body:size-xxl" : "size-xxl @max-reflow/results-body:size-xl"} ${packClass("RacingResults", "portrait", step())}`} iconClass="size-icon-display" />
                    <Text class={`w-full text-center truncate ${packClass("RacingResults", "podium-name")}`}>{r().name}</Text>
                    <Show when={(r().car ?? "") !== ""}>
                      <Text class={`w-full text-center truncate ${packClass("RacingResults", "car")}`}>{r().car}</Text>
                    </Show>
                    <Show when={r().player || r().fastest}>
                      <View class="flex-row flex-wrap justify-center gap-1">
                        <Show when={r().player}><Text class={packClass("RacingResults", "tag", "you")}>{t("racing.results.you")}</Text></Show>
                        <Show when={r().fastest}><Text class={packClass("RacingResults", "tag", "fastest")}>{t("racing.results.fastest")}</Text></Show>
                      </View>
                    </Show>
                    <View class={`w-full flex-col items-center justify-start gap-y-1 pt-3 ${packClass("RacingResults", "step", step())} ${r().player ? packClass("RacingResults", "step", "player") : ""}`} cue="stamp" sound={r().player ? "reward" : undefined}>
                      <Text class={packClass("RacingResults", "place", step())}>{formatNumber(r().position)}</Text>
                      <Text class={packClass("RacingResults", "podium-time")}>{r().time}</Text>
                      <Show when={r().points !== ""}>
                        <Text class={packClass("RacingResults", "points")}>{t("racing.results.pointsValue", { points: r().points })}</Text>
                      </Show>
                    </View>
                  </View>
                );
              }}
            </For>
          </View>
          <View class="@Layout.content w-pane-sm max-w-full flex-col gap-3 min-h-0 @max-reflow/results-body:w-full">
            <Show when={rest().length > 0}>
              <Scroll class={`@Layout.fill ${packClass("RacingResults", "list")}`} contentClass="w-full">
                <View class={`flex-col gap-1 ${packClass("List", "cascade")}`} role="list" label={heading()}>
                  <For each={rest()} key={(r) => r.id}>
                    {(r) => (
                      <View
                        class={`flex-row items-center gap-x-3 min-h-row ${packClass("RacingResults", "strip")} ${r().player ? packClass("RacingResults", "strip", "player") : unplaced(r()) ? packClass("RacingResults", "strip", "out") : ""} ${packClass("List", "item")}`}
                        role="listitem"
                        label={r().name}
                        description={unplaced(r()) ? t(r().state === "dsq" ? "racing.results.dsqName" : "racing.results.dnfName") : `${ordinal(r().position)} · ${r().time}`}
                        current={r().player}
                      >
                        <Text class={`min-w-lg text-center ${packClass("RacingResults", "strip-place")}`}>{unplaced(r()) ? t("racing.results.unplaced") : formatNumber(r().position)}</Text>
                        <View class="@Layout.fill flex-row items-center gap-x-2 min-w-0">
                          <Text class={`@Layout.text truncate ${packClass("RacingResults", "strip-name")}`}>{r().name}</Text>
                          <Show when={r().player}><Text class={packClass("RacingResults", "tag", "you")}>{t("racing.results.you")}</Text></Show>
                          <Show when={r().fastest}><Icon class={`size-icon-sm ${packClass("RacingResults", "fastest")}`} name="clock" /></Show>
                        </View>
                        <Text class={`whitespace-nowrap ${unplaced(r()) ? packClass("RacingResults", "unplaced") : packClass("RacingResults", "strip-time")}`}>{unplaced(r()) ? stateName(r()) : r().time}</Text>
                        <Show when={r().points !== ""}>
                          <Text class={`min-w-lg text-end ${packClass("RacingResults", "strip-points")}`}>{r().points}</Text>
                        </Show>
                      </View>
                    )}
                  </For>
                </View>
              </Scroll>
            </Show>
            <Show when={props.bestLap !== ""}>
              <View class={`@Layout.content flex-row items-center gap-x-2 ${packClass("RacingResults", "best")}`}>
                <Icon class={`size-icon-lg ${packClass("RacingResults", "fastest")}`} name="clock" />
                <Text class="@Layout.text">{props.bestBy !== "" ? t("racing.results.bestLap", { time: props.bestLap, name: props.bestBy }) : t("racing.results.bestLapTime", { time: props.bestLap })}</Text>
              </View>
            </Show>
            <Show when={(props.rewards ?? []).length > 0}>
              <Text class={packClass("RacingResults", "section")}>{t("racing.results.rewards")}</Text>
              <View class={`flex-row flex-wrap gap-2 ${packClass("List", "cascade")}`} role="list" label={t("racing.results.rewards")}>
                <For each={props.rewards ?? []} key={(w) => w.id}>
                  {(w) => (
                    <View class={`@Layout.fill min-w-3xl flex-col items-center gap-y-1 p-2 ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", RARITIES.has(w().rarity ?? "") ? w().rarity : "common")} ${packClass("List", "item")}`} role="listitem" label={w().name} sound="reward">
                      <Icon class={`size-icon-xxl ${packClass("RacingResults", "reward-icon")}`} name={w().icon || "coin"} />
                      <Counter value={w().amount} from={0} prefix={w().prefix ?? ""} duration={900} class={packClass("RacingResults", "reward-amount")} />
                      <Text class={`w-full text-center truncate ${packClass("RacingResults", "reward-name")}`}>{w().name}</Text>
                    </View>
                  )}
                </For>
              </View>
            </Show>
          </View>
        </View>
      </Show>
      <Toolbar class="@Layout.content self-end flex-row flex-wrap justify-end gap-3 max-w-full @max-reflow/results-body:self-stretch" label={heading()}>
        <Button size="lg" variant="neutral" class="min-w-5xl min-h-header @max-reflow/results-body:@Layout.action" label={t("racing.results.retry")} disabled={!props.canRetry} onPress={retry} onAction={{ details: retry }}>
          <Text glyph="details" class={`@Layout.content pointer-coarse:hidden ${packClass("RacingResults", "keycap")}`} />
          <Text>{t("racing.results.retry")}</Text>
        </Button>
        <Button size="lg" variant="primary" class="min-w-6xl min-h-header @max-reflow/results-body:@Layout.action" label={t("racing.results.continue")} onPress={(e) => props.onContinue?.(e)}>
          <Text>{t("racing.results.continue")}</Text>
        </Button>
      </Toolbar>
    </View>
  );
}

const FIELD: RacingResultRow[] = [
  { id: "marlow", position: 1, name: "Marlow", car: "Vanta LMP", icon: "crown", time: "24:31.207", points: "25", fastest: false, player: false, state: "finished" },
  { id: "you", position: 2, name: "Rhea Vance", car: "Corsa GT", icon: "flag", time: "+0.207", points: "18", fastest: true, player: true, state: "finished" },
  { id: "okafor", position: 3, name: "Okafor", car: "Talon Rally", icon: "bolt", time: "+2.940", points: "15", fastest: false, player: false, state: "finished" },
  { id: "sato", position: 4, name: "Sato", time: "+5.112", points: "12", fastest: false, player: false, state: "finished" },
  { id: "duarte", position: 5, name: "Duarte", time: "+9.804", points: "10", fastest: false, player: false, state: "finished" },
  { id: "haddad", position: 6, name: "Haddad", time: "+1 lap", points: "8", fastest: false, player: false, state: "finished" },
  { id: "brandt", position: 7, name: "Brandt", time: "", points: "", fastest: false, player: false, state: "dnf" },
];
const REWARDS: RacingReward[] = [
  { id: "cr", name: "Credits", amount: 4250, icon: "coin", rarity: "legendary", prefix: "+" },
  { id: "xp", name: "XP", amount: 1180, icon: "star", rarity: "epic", prefix: "+" },
  { id: "rep", name: "Reputation", amount: 35, icon: "trophy", rarity: "rare", prefix: "+" },
];

export const fixtures: Record<string, Partial<RacingResultsProps>> = {
  default: { title: "Coastal Cup · Round 3", rows: FIELD, bestLap: "1:20.871", bestBy: "Rhea Vance", rewards: REWARDS, canRetry: true },
  win: { title: "Coastal Cup · Final", rows: FIELD.map((r) => r.id === "you" ? { ...r, position: 1, time: "24:31.000" } : r.id === "marlow" ? { ...r, position: 2, time: "+0.207" } : r), bestLap: "1:20.871", bestBy: "Rhea Vance", rewards: [...REWARDS, { id: "car", name: "Nimbus EV", amount: 1, icon: "flag", rarity: "mythic" }], canRetry: true },
  midfield: { title: "", rows: FIELD.map((r) => r.id === "you" ? { ...r, position: 5, time: "+9.804", points: "10" } : r.id === "duarte" ? { ...r, position: 2, time: "+0.207", points: "18" } : r), bestLap: "", bestBy: "", rewards: REWARDS.slice(0, 2), canRetry: true },
  disabled: { title: "Coastal Cup · Final", rows: [{ id: "you", position: 1, name: "Rhea Vance", icon: "flag", time: "8:02.114", points: "", fastest: true, player: true, state: "finished" }, { id: "okafor", position: 2, name: "Okafor", time: "", points: "", fastest: false, player: false, state: "dsq" }], bestLap: "", bestBy: "", canRetry: false },
  empty: { title: "", rows: [], bestLap: "", bestBy: "", canRetry: true },
  overflow: { title: "Grand Touring Championship · Round 11 · Nordschleife Endurance", rows: [
    { id: "r1", position: 1, name: "Maximilian Vandenberghe-Okonkwo", car: "Meridian Hyperion Twin-Turbo Competizione", icon: "crown", time: "2:01:31.207", points: "25", fastest: false, player: false, state: "finished" },
    { id: "r2", position: 2, name: "Okafor", icon: "bolt", time: "+0.884", points: "18", fastest: false, player: false, state: "finished" },
    { id: "r3", position: 3, name: "Lindqvist", icon: "star", time: "+1.020", points: "15", fastest: true, player: false, state: "finished" },
    ...["Sato", "Brandt", "Duarte", "Nakamura", "Haddad"].map((name, i) => ({ id: `r${i + 4}`, position: i + 4, name, time: `+${2 + i}.310`, points: String(12 - i * 2), fastest: false, player: false, state: "finished" })),
    { id: "r9", position: 9, name: "Rhea Vance", time: "+8.640", points: "2", fastest: false, player: true, state: "finished" },
    { id: "r10", position: 10, name: "Moreau", time: "+9.215", points: "1", fastest: false, player: false, state: "finished" },
    { id: "r11", position: 11, name: "Abernathy-Whitcombe", time: "+2 laps", points: "", fastest: false, player: false, state: "finished" },
    { id: "r12", position: 12, name: "Petrov", time: "", points: "", fastest: false, player: false, state: "dnf" },
    { id: "r13", position: 13, name: "Laurent", time: "", points: "", fastest: false, player: false, state: "dsq" },
  ], bestLap: "8:14.390", bestBy: "Lindqvist", rewards: [{ id: "cr", name: "Credits", amount: 1234567, icon: "coin", rarity: "legendary", prefix: "+" }], canRetry: true },
};
