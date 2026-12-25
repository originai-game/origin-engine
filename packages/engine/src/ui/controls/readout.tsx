import { For, Show, Text, View, usePart, type UiChild } from "@origingame/engine/ui";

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
  /** What the note tells, in the game's own word: the skin's piece `note-<kind>` colours it (the plain look has `good` and `bad`). */
  noteKind?: string | undefined;
  /** The figure's size token (`sm`, `md`, `lg`). */
  size?: "sm" | "md" | "lg" | undefined;
  /** The side its lines stand to (default `start`). */
  align?: "start" | "center" | "end" | undefined;
  /** The skin's part it is drawn with (default `readout`; the plain look has `readout-accent` too): its class and frame are its ground; its pieces are `label`, `value`, `of`, `note` and `note-<kind>`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

/**
 * A HUD figure with its name: a small label, the figure in tabular digits
 * and an optional note under it. It is a race's place and lap clock, a score, a wave
 * count, an altitude.
 *
 * ```tsx
 * <Readout label={t("hud.lap", { lap, laps })} value={lapTime(clock())} note={t("hud.best", { time })} />
 * ```
 *
 * Also known as: readout, hud stat, counter, score, timer, lap time, position, hud number, stat block
 */
export function Readout(props: ReadoutProps): UiChild {
  const look = usePart("readout", () => props.part);
  const align = () => (props.align === "end" ? "items-end" : props.align === "center" ? "items-center" : "items-start");
  return (
    <View role="status" frame={look().frame} feedback={look().feedback} class={`flex-none flex-col gap-y-2 pointer-events-none ${align()} ${look().class} ${props.class ?? ""}`}>
      <Show when={props.label}>
        <Text class={`text-trim ${look().piece("label")}`}>{props.label}</Text>
      </Show>
      <View class="flex-row items-baseline gap-x-1">
        <Text class={`text-trim ${FIGURE[props.size ?? "md"]} ${look().piece("value")}`}>{String(props.value)}</Text>
        <Show when={props.of !== undefined}>
          <Text class={`text-trim ${look().piece("of")}`}>{String(props.of)}</Text>
        </Show>
      </View>
      <Show when={props.note}>
        <Text class={`text-trim ${look().piece("note")} ${look().piece(`note-${props.noteKind ?? ""}`)}`}>{props.note}</Text>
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
  /** The skin's part it is drawn with (default `standings`): its class and frame are the table's ground; its pieces are `row` (`data-self:` is the player's), `mark` (on that row), `place`, `first` (over `place`, for the leader), `name`, `detail` and `value`. */
  part?: string | undefined;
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
  const look = usePart("standings", () => props.part);
  return (
    <View role="table" label={props.label} frame={look().frame} feedback={look().feedback} class={`flex-none flex-col w-pane-sm max-w-full ${look().class} ${props.class ?? ""}`}>
      <For each={props.rows} key={(r) => `${r.place}/${r.name}`}>
        {(r) => (
          <View
            role="row"
            class={`group/part relative flex-row items-center gap-x-4 min-h-11 ps-4 pe-4 ${look().piece("row")}`}
            data-self={r().self || undefined}
          >
            <Show when={r().self}>
              <View class={`absolute start-0 inset-y-2 ${look().piece("mark")}`} />
            </Show>
            <Text class={`flex-none w-7 text-trim ${look().piece("place")} ${r().place === 1 ? look().piece("first") : ""}`}>{String(r().place)}</Text>
            <Text class={`flex-1 min-w-0 truncate text-trim ${look().piece("name")}`}>{r().name}</Text>
            <Show when={r().detail}>
              <Text class={`flex-none text-trim ${look().piece("detail")}`}>{r().detail}</Text>
            </Show>
            <Text class={`flex-none text-trim ${look().piece("value")}`}>{r().value}</Text>
          </View>
        )}
      </For>
    </View>
  );
}
