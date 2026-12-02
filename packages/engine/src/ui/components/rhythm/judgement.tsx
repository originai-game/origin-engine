import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudPlate } from "../hud/hud-plate";

export interface RhythmJudgementProps {
  class?: string;
  /** The last hit's judgement as the game judged it: perfect, great, good, bad, miss, or none (nothing shown); on data-judgement for the pack, and always a word. Default "none". */
  judgement?: string;
  /** The judgement's word as the game names it (Critical, Marvelous); empty takes the kit's word for judgement. */
  label: string;
  /** early or late under the word (Early, Late); empty hides it. */
  timing: string;
  /** The hit's offset as the game words it (+4 ms, −12 ms), beside the timing; empty hides it. */
  offset: string;
  /** The hit's id: a new value draws the word afresh (each note judged), so the word and the combo pop again. */
  hit: number;
  /** The running combo as the game counts it; 0 hides it. */
  combo: number;
  /** The combo just broke: Combo broken shows in its place. */
  broken: boolean;
  /** The run is still on course for a mark: fullCombo (Full combo), allPerfect (All perfect), or empty for none; on data-mark. */
  mark: string;
}

/**
 * The play field's centre, on a frameless soft shade (HudPlate minimal,
 * always in the dark scheme): the running combo as the hero figure with its
 * word (Combo broken when it breaks, Full combo or All perfect while the
 * run holds one), and under it the last hit's judgement as a huge slanted
 * word in its own lit gradient, with Early or Late and the offset. A new
 * hit id pops the word and the count again. The game owns timing windows, judging and counting;
 * this only shows what it was told. Read only; not a live region.
 */
export function RhythmJudgement(props: RhythmJudgementProps) {
  const slot = useDockedHudSlot();
  const judgement = () => props.judgement ?? "none";
  return (
    <View
      class={`@container/judgement-body @Layout.content group/judgement scheme-dark flex-col items-center w-full max-w-full ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={t("rhythm.judge.name")}
    >
      <HudPlate variant="minimal" class="items-center max-w-full px-10">
      <Show when={props.combo > 0 || props.broken}>
        <View class="flex-col items-center max-w-full gap-1">
          <Show when={!props.broken}>
            <Show when={Math.max(props.hit, 1)} keyed>
              {() => (
              <Text class={`pe-2 font-display text-8xl @max-reflow/judgement-body:text-7xl group-data-compact/judgement:text-7xl leading-flat font-bold tabular-nums italic whitespace-nowrap text-fg bg-linear-to-b from-fg via-fg to-fg-muted bg-clip-text ${packClass("Hud", "text")} animate-beat`}>
                {formatNumber(props.combo)}
              </Text>
              )}
            </Show>
          </Show>
          <View class="flex-col items-center gap-1 @max-reflow/judgement-body:flex-row @max-reflow/judgement-body:flex-wrap @max-reflow/judgement-body:items-center @max-reflow/judgement-body:gap-2">
            <View class="scheme-dark px-2.5 py-0.5 rounded-capsule bg-stage/85 shadow-plate">
              <Text
                class="text-sm font-bold uppercase whitespace-nowrap text-stage-fg tracking-kicker @max-reflow/judgement-body:tracking-label data-broken:text-stage-muted data-broken:tracking-label"
                data-broken={props.broken}
              >
                {props.broken ? t("rhythm.judge.broken") : t("rhythm.judge.combo")}
              </Text>
            </View>
            <Show when={!props.broken && props.mark !== ""}>
              <Badge tone="gold" variant="solid">
                {props.mark === "allPerfect" ? t("rhythm.judge.allPerfect") : t("rhythm.judge.fullCombo")}
              </Badge>
            </Show>
          </View>
        </View>
      </Show>
      <Show when={judgement() !== "none" ? Math.max(props.hit, 1) : 0} keyed>
        {() => (
        <View class="flex-col items-center max-w-full mt-4 @max-reflow/judgement-body:mt-2 gap-1 animate-stamp">
          <Text
            class={`max-w-full @Layout.text pe-3 font-display text-8xl @max-reflow/judgement-body:text-5xl group-data-compact/judgement:text-5xl leading-flat font-bold italic tracking-wide uppercase text-center whitespace-nowrap text-ellipsis overflow-hidden text-gold bg-linear-to-b from-gold-hi via-gold to-warn bg-clip-text ${packClass("Hud", "text")} data-judgement-great:text-hud-accent-ink data-judgement-great:from-hud-accent-hi data-judgement-great:via-hud-accent-ink data-judgement-great:to-hud-accent data-judgement-good:text-boon-ink data-judgement-good:from-success-hi data-judgement-good:via-boon-ink data-judgement-good:to-boon data-judgement-bad:text-warn data-judgement-bad:from-warn-hi data-judgement-bad:via-warn data-judgement-bad:to-warn-lo data-judgement-miss:text-fg-muted data-judgement-miss:from-fg-muted data-judgement-miss:via-fg-muted data-judgement-miss:to-fg-subtle`}
            data-judgement-great={judgement() === "great"}
            data-judgement-good={judgement() === "good"}
            data-judgement-bad={judgement() === "bad"}
            data-judgement-miss={judgement() === "miss"}
          >
            {props.label !== "" ? props.label : (judgement() === "perfect" ? t("rhythm.judge.perfect") : (judgement() === "great" ? t("rhythm.judge.great") : (judgement() === "good" ? t("rhythm.judge.good") : (judgement() === "bad" ? t("rhythm.judge.bad") : t("rhythm.judge.miss")))))}
          </Text>
          <Show when={props.timing !== "" || props.offset !== ""}>
            <View class="scheme-dark flex-row items-baseline justify-center gap-1.5 px-2.5 py-0.5 rounded-capsule bg-stage/85 shadow-plate">
              <Show when={props.timing !== ""}>
                <Text
                  class="text-xs font-bold tracking-label uppercase whitespace-nowrap text-stage-fg data-timing-early:text-info data-timing-late:text-warn"
                  data-timing-early={props.timing === "early"}
                  data-timing-late={props.timing === "late"}
                >
                  {props.timing === "early" ? t("rhythm.judge.early") : t("rhythm.judge.late")}
                </Text>
              </Show>
              <Show when={props.offset !== ""}>
                <Text
                  class="text-sm font-bold tabular-nums whitespace-nowrap text-stage-fg data-timing-early:text-info data-timing-late:text-warn"
                  data-timing-early={props.timing === "early"}
                  data-timing-late={props.timing === "late"}
                >
                  {props.offset}
                </Text>
              </Show>
            </View>
          </Show>
        </View>
        )}
      </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmJudgementProps>> = {
  default: {"judgement":"perfect","label":"","timing":"late","offset":"+4 ms","hit":1,"combo":412,"broken":false,"mark":"fullCombo"},
  great: {"judgement":"great","label":"","timing":"early","offset":"−21 ms","hit":2,"combo":129,"broken":false,"mark":""},
  good: {"judgement":"good","label":"","timing":"late","offset":"+48 ms","hit":3,"combo":130,"broken":false,"mark":""},
  miss: {"judgement":"miss","label":"","timing":"","offset":"","hit":4,"combo":0,"broken":true,"mark":""},
  overflow: {"judgement":"perfect","label":"Transcendent Critical Perfect","timing":"late","offset":"+1 ms","hit":5,"combo":12345,"broken":false,"mark":"allPerfect"},
};
