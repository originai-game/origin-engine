import { For, Show, Text, View, formatNumber, t, packClass } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudLabel, HudPlate } from "../hud/hud-plate";

export interface RhythmTimingProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The judgement tally so far in the game's order, keyed rows of { id, judgement, label, count }: judgement the kind (perfect, great, good, bad, miss; its colour, on data-judgement), label its word as the game names it, count how many. Empty hides the tiles. */
  counts: ReadonlyArray<{ id: string; judgement: string; label: string; count: number }>;
  /** The latest hits on the timing scale, keyed rows of { id, judgement, offset, age }: offset a fraction from −1 (earliest the game judges) through 0 (on the beat) to 1 (latest), clamped; age a fraction from 0 (this hit) to 1 (about to drop), clamped, which fades it to a fifth. The game keeps the list short (eight or so). */
  hits: ReadonlyArray<{ id: string; judgement: string; offset: number; age: number }>;
}

/**
 * How the player is hitting the notes: the count of each judgement so far
 * and where their latest hits fell, early or late, on a timing scale. At a
 * corner of the field: the tally so far
 * as a tile per judgement, its count big in its colour, and under it the
 * timing scale from Early
 * to Late with the beat at its centre and the latest hits as ticks, the
 * newest brightest. The game judges and counts; read only.
 *
 * Also known as: timing meter, hit error bar, accuracy meter, judgement tally, offset meter, unstable rate bar.
 */
export function RhythmTiming(props: RhythmTimingProps) {
  const slot = useDockedHudSlot();
  return (
    <View
      class={`group/timing @Layout.content flex-col w-full max-w-pane-sm ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={t("rhythm.timing.name")}
    >
      <HudPlate variant="tactical" class="w-full gap-y-3">
      <Show when={(props.counts ?? []).length}>
        <View role="list" label={t("rhythm.results.counts")} class="flex-row items-stretch w-full gap-1.5">
          <For each={props.counts ?? []} key={(c) => c.id}>
            {(c) => (
              <View
                role="listitem"
                label={`${c().label} ${formatNumber(c().count)}`}
                class={`@Layout.fill min-w-0 flex-col items-center gap-0.5 px-1 py-1.5 ${packClass("RhythmTiming", "verdict")}`}
                data-judgement-perfect={c().judgement === "perfect"}
                data-judgement-great={c().judgement === "great"}
                data-judgement-good={c().judgement === "good"}
                data-judgement-bad={c().judgement === "bad"}
                data-judgement-miss={c().judgement === "miss"}
              >
                <Text class={`whitespace-nowrap ${packClass("RhythmTiming", "offset")}`} cue="beat" cueKey={c().count}>{formatNumber(c().count)}</Text>
                <Text class={`max-w-full whitespace-nowrap text-ellipsis overflow-hidden ${packClass("RhythmTiming", "word")}`}>{c().label}</Text>
              </View>
            )}
          </For>
        </View>
      </Show>
      <View class="flex-col gap-1">
        <HudLabel>{t("rhythm.timing.label")}</HudLabel>
        <View class="flex-row items-center w-full gap-2">
          <Text class={`whitespace-nowrap ${packClass("RhythmTiming", "side")}`}>{t("rhythm.judge.early")}</Text>
          <View class={`relative h-meter-lg group-data-compact/timing:h-meter @Layout.fill ${packClass("RhythmTiming", "track")}`}>
            <View class={`absolute start-1/2 -translate-x-1/2 -top-xxs -bottom-xxs w-line-thick ${packClass("RhythmTiming", "center")}`} />
            <For each={props.hits ?? []} key={(h) => h.id}>
              {(h) => (
                <View
                  class={`absolute -top-xxs -bottom-xxs -translate-x-1/2 w-line-thick ${packClass("RhythmTiming", "marker")}`}
                  style={{
                    left: `${(h().offset <= -1 ? 0 : h().offset >= 1 ? 1 : (h().offset + 1) / 2) * 100}%`,
                    opacity: 1 - (h().age <= 0 ? 0 : h().age >= 1 ? 1 : h().age) * 0.8,
                  }}
                  data-judgement-perfect={h().judgement === "perfect"}
                  data-judgement-great={h().judgement === "great"}
                  data-judgement-good={h().judgement === "good"}
                  data-judgement-bad={h().judgement === "bad"}
                  data-judgement-miss={h().judgement === "miss"}
                />
              )}
            </For>
          </View>
          <Text class={`whitespace-nowrap ${packClass("RhythmTiming", "side")}`}>{t("rhythm.judge.late")}</Text>
        </View>
      </View>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmTimingProps>> = {
  default: {"counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":380},{"id":"great","judgement":"great","label":"Great","count":30},{"id":"good","judgement":"good","label":"Good","count":2},{"id":"miss","judgement":"miss","label":"Miss","count":0}],"hits":[{"id":"h4","judgement":"perfect","offset":0.12,"age":0},{"id":"h3","judgement":"perfect","offset":0.04,"age":0.3},{"id":"h2","judgement":"great","offset":-0.24,"age":0.6},{"id":"h1","judgement":"perfect","offset":0.08,"age":0.85}]},
  early: {"counts":[{"id":"perfect","judgement":"perfect","label":"Perfect","count":12},{"id":"great","judgement":"great","label":"Great","count":9},{"id":"good","judgement":"good","label":"Good","count":5},{"id":"bad","judgement":"bad","label":"Bad","count":3},{"id":"miss","judgement":"miss","label":"Miss","count":4}],"hits":[{"id":"e3","judgement":"good","offset":-0.7,"age":0},{"id":"e2","judgement":"bad","offset":-0.92,"age":0.4},{"id":"e1","judgement":"great","offset":-0.4,"age":0.7}]},
  empty: {"counts":[],"hits":[]},
  overflow: {"counts":[{"id":"critical","judgement":"perfect","label":"Transcendent Critical Perfect","count":98765},{"id":"perfect","judgement":"perfect","label":"Perfect","count":12345},{"id":"great","judgement":"great","label":"Great","count":0},{"id":"good","judgement":"good","label":"Good","count":0},{"id":"bad","judgement":"bad","label":"Bad","count":0},{"id":"miss","judgement":"miss","label":"Miss","count":0}],"hits":[{"id":"o1","judgement":"miss","offset":1.6,"age":0}]},
};
