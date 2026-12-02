import { formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { ResultsStage, type ResultMetric } from "../../layout/results-stage";
import "./racing.en.strings.ts";

export interface RacingResultsProps {
  /** Classes after the shared results panel's own classes. */
  class?: string | undefined;
  /** The page's heading (the event's name); empty takes the kit's (Results). */
  title?: string;
  /** The finishing order as the game classifies it, keyed rows of { id, position, name, time, points, fastest, player, state }: time the race time or gap as the game words it; points as text (empty hides it); fastest marks the fastest lap; player the local player's row; state finished, dnf or dsq (dnf and dsq are named in words and show no place or time). */
  rows?: ReadonlyArray<{ id: string; position: number; name: string; time: string; points: string; fastest: boolean; player: boolean; state: string }>;
  /** The race's fastest lap time, formatted; empty hides the line under the table. */
  bestLap: string;
  /** Who set the fastest lap; empty leaves the name out of the line. */
  bestBy: string;
  /** Retry is offered (false: disabled). */
  canRetry: boolean;
  /** A row is the player's: the hero beside the tower shows its place, time and points; false hides it. */
  hasPlayer: boolean;
  /** Retry (also the details action, X or pad Y). */
  onRetry?: (e: UiEvent) => void;
  /** Continue. */
  onContinue?: (e: UiEvent) => void;
}

/** English ordinal (1st, 2nd, 23rd): formatOrdinal has no TSX surface. */
function ordinal(n: number): string {
  const s = ["th", "st", "nd", "rd"];
  const v = n % 100;
  return `${n}${s[(v - 20) % 10] || s[v] || s[0]}`;
}

/**
 * The classification after the flag: place, driver, time or gap, points
 * and the fastest-lap mark per row, the player's row marked You, cars
 * that did not finish or were disqualified named so. The game computes
 * every time and point. Continue and Retry (also the details action, X
 * or pad Y) report once; a Retry the game refuses is disabled.
 */
export function RacingResults(props: RacingResultsProps) {
  const heading = () => ((props.title ?? "") !== "" ? (props.title ?? "") : t("racing.results.title"));
  const rows = () => props.rows ?? [];
  const playerRow = () => props.hasPlayer ? rows().find((r) => r.player) : undefined;
  const unplaced = (state: string) => state === "dnf" || state === "dsq";
  const stateName = (state: string) => t(state === "dsq" ? "racing.results.dsq" : "racing.results.dnf");
  const metrics = (): ResultMetric[] => {
    const player = playerRow();
    if (!player) return [];
    return [
      { id: "position", label: t("racing.results.you"), value: unplaced(player.state) ? stateName(player.state) : ordinal(player.position) },
      ...(!unplaced(player.state) ? [{ id: "time", label: t("racing.results.time"), value: player.time }] : []),
      ...(player.points !== "" ? [{ id: "points", label: t("racing.results.points"), value: player.points }] : []),
    ];
  };
  return (
    <ResultsStage title={heading()} class={props.class} metrics={metrics()}
      board={{
        label: heading(), empty: t("racing.results.empty"),
        columns: [
          { id: "position", label: t("racing.results.position") },
          { id: "driver", label: t("racing.results.driver"), primary: true },
          { id: "time", label: t("racing.results.time") },
          { id: "points", label: t("racing.results.points") },
        ],
        rows: rows().map((row, index) => ({
          id: row.id, label: row.name,
          attrs: { current: row.player, "data-first": index === 0, "data-fastest": row.fastest, "data-player": row.player, "data-leader": row.position === 1 && row.state === "finished", "data-dnf": row.state === "dnf", "data-dsq": row.state === "dsq" },
          cells: [
            { text: unplaced(row.state) ? t("racing.results.unplaced") : formatNumber(row.position) },
            { text: row.name, badges: [
              ...(row.player ? [{ text: t("racing.results.you") }] : []),
              ...(row.fastest ? [{ text: t("racing.results.fastest"), attrs: { class: packClass("RacingResults", "fastest") } }] : []),
            ] },
            { text: unplaced(row.state) ? stateName(row.state) : row.time,
              attrs: unplaced(row.state) ? { label: t(row.state === "dsq" ? "racing.results.dsqName" : "racing.results.dnfName"), class: packClass("RacingResults", "unplaced") } : {} },
            { text: row.points },
          ],
        })),
        note: props.bestLap !== "" ? (props.bestBy !== "" ? t("racing.results.bestLap", { time: props.bestLap, name: props.bestBy }) : t("racing.results.bestLapTime", { time: props.bestLap })) : "",
      }}
      actions={[
        { id: "retry", text: t("racing.results.retry"), hint: "details", disabled: !props.canRetry,
          onPress: (e) => props.onRetry?.(e), onAction: { details: (e) => props.onRetry?.(e) } },
        { id: "continue", text: t("racing.results.continue"), variant: "primary", onPress: (e) => props.onContinue?.(e) },
      ]}
    />
  );
}

export const fixtures: Record<string, Partial<RacingResultsProps>> = {
  default: { "title": "", "rows": [{ "id": "marlow", "position": 1, "name": "Marlow", "time": "24:31.207", "points": "25", "fastest": false, "player": false, "state": "finished" }, { "id": "you", "position": 2, "name": "Rhea Vance", "time": "+0.207", "points": "18", "fastest": true, "player": true, "state": "finished" }, { "id": "okafor", "position": 3, "name": "Okafor", "time": "+2.940", "points": "15", "fastest": false, "player": false, "state": "finished" }, { "id": "sato", "position": 4, "name": "Sato", "time": "+1 lap", "points": "12", "fastest": false, "player": false, "state": "finished" }, { "id": "brandt", "position": 5, "name": "Brandt", "time": "", "points": "", "fastest": false, "player": false, "state": "dnf" }], "bestLap": "1:20.871", "bestBy": "Rhea Vance", "canRetry": true, "hasPlayer": true },
  empty: { "title": "", "rows": [], "bestLap": "", "bestBy": "", "canRetry": true, "hasPlayer": false },
  disabled: { "title": "Coastal Cup · Final", "rows": [{ "id": "you", "position": 1, "name": "Rhea Vance", "time": "8:02.114", "points": "", "fastest": true, "player": true, "state": "finished" }, { "id": "okafor", "position": 2, "name": "Okafor", "time": "", "points": "", "fastest": false, "player": false, "state": "dsq" }], "bestLap": "", "bestBy": "", "canRetry": false, "hasPlayer": true },
  overflow: { "title": "Grand Touring Championship · Round 11 · Nordschleife Endurance", "rows": [{ "id": "r1", "position": 1, "name": "Maximilian Vandenberghe-Okonkwo", "time": "2:01:31.207", "points": "25", "fastest": false, "player": false, "state": "finished" }, { "id": "r2", "position": 2, "name": "Okafor", "time": "+0.884", "points": "18", "fastest": false, "player": false, "state": "finished" }, { "id": "r3", "position": 3, "name": "Lindqvist", "time": "+1.020", "points": "15", "fastest": true, "player": false, "state": "finished" }, { "id": "r4", "position": 4, "name": "Sato", "time": "+2.310", "points": "12", "fastest": false, "player": false, "state": "finished" }, { "id": "r5", "position": 5, "name": "Brandt", "time": "+3.007", "points": "10", "fastest": false, "player": false, "state": "finished" }, { "id": "r6", "position": 6, "name": "Duarte", "time": "+4.551", "points": "8", "fastest": false, "player": false, "state": "finished" }, { "id": "r7", "position": 7, "name": "Nakamura", "time": "+5.902", "points": "6", "fastest": false, "player": false, "state": "finished" }, { "id": "r8", "position": 8, "name": "Haddad", "time": "+7.118", "points": "4", "fastest": false, "player": false, "state": "finished" }, { "id": "r9", "position": 9, "name": "Rhea Vance", "time": "+8.640", "points": "2", "fastest": false, "player": true, "state": "finished" }, { "id": "r10", "position": 10, "name": "Moreau", "time": "+9.215", "points": "1", "fastest": false, "player": false, "state": "finished" }, { "id": "r11", "position": 11, "name": "Ferreira", "time": "+1 lap", "points": "", "fastest": false, "player": false, "state": "finished" }, { "id": "r12", "position": 12, "name": "Abernathy-Whitcombe", "time": "+2 laps", "points": "", "fastest": false, "player": false, "state": "finished" }, { "id": "r13", "position": 13, "name": "Petrov", "time": "", "points": "", "fastest": false, "player": false, "state": "dnf" }, { "id": "r14", "position": 14, "name": "Laurent", "time": "", "points": "", "fastest": false, "player": false, "state": "dsq" }], "bestLap": "8:14.390", "bestBy": "Lindqvist", "canRetry": true, "hasPlayer": true },
};
