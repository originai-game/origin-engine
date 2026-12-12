import { For, Show, Text, View, type UiChild } from "@origingame/engine/ui";

/** How a `Readout`'s figure is coloured. */
export type ReadoutTone = "neutral" | "accent" | "good" | "bad";

const TONE: Record<ReadoutTone, string> = {
  neutral: "text-fg-strong",
  accent: "text-accent-ink",
  good: "text-boon-ink",
  bad: "text-danger-soft",
};
const FIGURE = { sm: "text-lg", md: "text-3xl", lg: "text-5xl" };

/** Props accepted by `Readout`. */
export interface ReadoutProps {
  /** The figure: a place, a time, a score, a count (`"P1"`, `"1:05.42"`). */
  value: string | number;
  /** What the figure is, over it (`t("hud.lap", { lap, laps })`). */
  label?: string | undefined;
  /** What the figure is out of, small after it (`"/8"`). */
  of?: string | number | undefined;
  /** A line under the figure: a best, a split, a target. */
  note?: string | undefined;
  /** The note's colour: a split ahead is `good`, behind `bad` (default: muted). */
  noteTone?: ReadoutTone | undefined;
  /** The figure's colour (default `neutral`). */
  tone?: ReadoutTone | undefined;
  /** The figure's size token (`sm`, `md`, `lg`). */
  size?: "sm" | "md" | "lg" | undefined;
  /** The side its lines stand to (default `start`). */
  align?: "start" | "center" | "end" | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

/**
 * A HUD figure with its name: a small label, the figure in tabular digits
 * and an optional note under it, drawn straight over the scene with a text
 * shadow and no plate. It is a race's place and lap clock, a score, a wave
 * count, an altitude.
 *
 * ```tsx
 * <Readout label={t("hud.lap", { lap, laps })} value={lapTime(clock())} note={t("hud.best", { time })} />
 * ```
 *
 * Also known as: readout, hud stat, counter, score, timer, lap time, position, hud number, stat block
 */
export function Readout(props: ReadoutProps): UiChild {
  const align = () => (props.align === "end" ? "items-end" : props.align === "center" ? "items-center" : "items-start");
  return (
    <View role="status" class={`flex-none flex-col gap-y-1.5 pointer-events-none ${align()} ${props.class ?? ""}`}>
      <Show when={props.label}>
        <Text class="text-xs font-semibold tracking-[0.2em] uppercase text-trim text-fg-muted text-shadow-sm">{props.label}</Text>
      </Show>
      <View class="flex-row items-baseline gap-x-1">
        <Text class={`font-mono font-bold tabular-nums text-trim text-shadow ${FIGURE[props.size ?? "md"]} ${TONE[props.tone ?? "neutral"]}`}>{String(props.value)}</Text>
        <Show when={props.of !== undefined}>
          <Text class="font-mono text-sm font-semibold tabular-nums text-trim text-fg-muted text-shadow-sm">{String(props.of)}</Text>
        </Show>
      </View>
      <Show when={props.note}>
        <Text class={`font-mono text-sm tabular-nums text-trim text-shadow-sm ${props.noteTone ? TONE[props.noteTone] : "text-fg-muted"}`}>{props.note}</Text>
      </Show>
    </View>
  );
}

/** One row of `Standings`. */
export interface StandingsRow {
  /** Its place: 1 leads. */
  place: number;
  /** Who it is, in the player's language. */
  name: string;
  /** What it scored: a time, points. */
  value: string;
  /** A second figure: the gap to the leader, a best lap. */
  detail?: string | undefined;
  /** The player's own row: lit with the accent. */
  self?: boolean | undefined;
}

/** Props accepted by `Standings`. */
export interface StandingsProps {
  /** The rows, in the order shown. */
  rows: readonly StandingsRow[];
  /** Its name for screen readers and probes (`t("results.standings")`). */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the table (its width is `w-pane-sm`). */
  class?: string | undefined;
}

/**
 * A results table: each row a place, a name and what it scored, the
 * player's own row lit. It is a race's finishing order, a match's
 * scoreboard, a leaderboard's top rows.
 *
 * ```tsx
 * <Standings rows={[
 *   { place: 1, name: t("race.you"), value: lapTime(total), self: true },
 *   { place: 2, name: t("race.rival"), value: lapTime(rival), detail: `+${gap.toFixed(2)}` },
 * ]} />
 * ```
 *
 * Also known as: standings, results table, scoreboard, leaderboard, ranking, finishing order, podium list
 */
export function Standings(props: StandingsProps): UiChild {
  return (
    <View role="table" label={props.label} class={`flex-none flex-col w-pane-sm max-w-full ${props.class ?? ""}`}>
      <For each={props.rows} key={(r) => `${r.place}/${r.name}`}>
        {(r) => (
          <View
            role="row"
            class={`relative flex-row items-center gap-x-4 min-h-11 ps-4 pe-4 border-b border-tint/10 ${r().self ? "bg-accent/12" : ""}`}
          >
            <Show when={r().self}>
              <View class="absolute start-0 inset-y-2 w-0.5 rounded-full bg-accent" />
            </Show>
            <Text class={`flex-none w-7 font-mono text-lg font-bold tabular-nums text-trim ${r().place === 1 ? "text-accent-ink" : "text-fg-muted"}`}>{String(r().place)}</Text>
            <Text class={`flex-1 min-w-0 truncate text-base font-medium tracking-wide text-trim ${r().self ? "text-fg-strong" : "text-fg-soft"}`}>{r().name}</Text>
            <Show when={r().detail}>
              <Text class="flex-none font-mono text-sm tabular-nums text-trim text-fg-subtle">{r().detail}</Text>
            </Show>
            <Text class="flex-none font-mono text-base font-semibold tabular-nums text-trim text-fg-strong">{r().value}</Text>
          </View>
        )}
      </For>
    </View>
  );
}
