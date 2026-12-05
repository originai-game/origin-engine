import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

export interface JudgementProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The last hit's judgement as the game judged it: perfect, great, good, bad, miss, or none (nothing shown); on data-judgement for the pack, and always a word; any other word reads as Miss. Default "none". */
  judgement?: string;
  /** The judgement's word as the game names it (Critical, Marvelous); empty takes the kit's word for judgement. */
  label: string;
  /** early or late under the word (Early, Late); empty or any other word shows no timing tag. */
  timing: string;
  /** The hit's offset as the game words it (+4 ms, −12 ms), beside the timing; empty hides it. */
  offset: string;
  /** The hit's id: a new value draws the word afresh (each note judged), so the word and the combo pop again; every value is its own id, 0 included. */
  hit: number;
  /** The running combo as the game counts it, a count of notes; 0 or less hides it unless broken. */
  combo: number;
  /** The combo just broke: Combo broken shows in its place, and the mark hides. */
  broken: boolean;
  /** The run is still on course for a mark: fullCombo (Full combo) or allPerfect (All perfect); empty or any other word shows none. Shown only beside a running combo. */
  mark: string;
}

/**
 * How the player hit the last note and their running combo: the judgement
 * (perfect to miss), early or late with the offset, and a full-combo mark,
 * from `judgement` and `combo`. At the play field's centre, on a frameless soft shade (HudPlate minimal):
 * the running combo as the hero figure with its word (Combo broken when it
 * breaks, Full combo or All perfect while the run holds one), and under it the last hit's judgement as a huge slanted
 * word in its own lit gradient, with Early or Late and the offset. A new
 * hit id pops the word and the count again. The game owns timing windows, judging and counting;
 * this only shows what it was told. Read only; not a live region.
 *
 * Also known as: hit judgement, timing judgement, combo counter, note feedback, accuracy popup, perfect great miss.
 */
export function Judgement(props: JudgementProps) {
  const slot = useDockedHudSlot();
  const judgement = () => props.judgement ?? "none";
  /** The pop's key: the raw hit id as text, so 0 is an id of its own. */
  const hitKey = () => String(props.hit);
  const timing = () => (props.timing === "early" || props.timing === "late" ? props.timing : "");
  const mark = () => (props.mark === "fullCombo" || props.mark === "allPerfect" ? props.mark : "");
  return (
    <View
      class={`@container/judgement-body @Layout.content group/judgement flex-col items-center w-full max-w-full px-6 py-2 ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={t("rhythm.judge.name")}
    >
      <Show when={props.combo > 0 || props.broken}>
        <View class="flex-col items-center max-w-full gap-1">
          <Show when={!props.broken}>
            <Show when={hitKey()} keyed>
              {() => (
              <Text class={`px-3 rounded-capsule bg-stage/60 pe-3 text-shadow-soft ${packClass("Judgement", "combo")} whitespace-nowrap ${packClass("Hud", "text")} text-stage-fg`}>
                {formatNumber(props.combo)}
              </Text>
              )}
            </Show>
          </Show>
          <View class="flex-col items-center gap-1 @max-reflow/judgement-body:flex-row @max-reflow/judgement-body:flex-wrap @max-reflow/judgement-body:items-center @max-reflow/judgement-body:gap-2">
            <View class={`px-2.5 py-0.5 rounded-capsule ${packClass("Judgement", "pill")} bg-stage/85`}>
              <Text
                class={`text-shadow-lift ${packClass("Judgement", "combo-label")} whitespace-nowrap ${props.broken ? "text-stage-danger" : "text-stage-fg"}`}
                data-broken={props.broken}
              >
                {props.broken ? t("rhythm.judge.broken") : t("rhythm.judge.combo")}
              </Text>
            </View>
            <Show when={!props.broken && mark() !== ""}>
              <Badge tone="gold" variant="solid">
                {mark() === "allPerfect" ? t("rhythm.judge.allPerfect") : t("rhythm.judge.fullCombo")}
              </Badge>
            </Show>
          </View>
        </View>
      </Show>
      <Show when={judgement() !== "none" ? hitKey() : ""} keyed>
        {() => (
        <View class={`flex-col items-center max-w-full mt-3 @max-reflow/judgement-body:mt-2 gap-1 ${packClass("Judgement", "stamp")}`}>
          <Text
            class={`max-w-full @Layout.text px-3 rounded-capsule bg-stage/65 text-shadow-soft ${packClass("Judgement", "verdict")} text-center whitespace-nowrap text-ellipsis overflow-hidden ${packClass("Hud", "text")} ${packClass("Judgement", "verdict-grade")} ${judgement() === "miss" ? "text-stage-danger" : judgement() === "perfect" ? "text-fx-gold" : "text-stage-fg"}`}
            data-judgement-great={judgement() === "great"}
            data-judgement-good={judgement() === "good"}
            data-judgement-bad={judgement() === "bad"}
            data-judgement-miss={judgement() === "miss"}
          >
            {props.label !== "" ? props.label : (judgement() === "perfect" ? t("rhythm.judge.perfect") : (judgement() === "great" ? t("rhythm.judge.great") : (judgement() === "good" ? t("rhythm.judge.good") : (judgement() === "bad" ? t("rhythm.judge.bad") : t("rhythm.judge.miss")))))}
          </Text>
          <Show when={timing() !== "" || props.offset !== ""}>
            <View class={`flex-row items-baseline justify-center gap-1.5 px-2.5 py-0.5 rounded-capsule ${packClass("Judgement", "pill")} bg-stage/85`}>
              <Show when={timing() !== ""}>
                <Text
                  class={`text-shadow-lift ${packClass("Judgement", "timing")} text-stage-fg data-timing-early:text-fx-rare data-timing-late:text-fx-gold whitespace-nowrap`}
                  data-timing-early={timing() === "early"}
                  data-timing-late={timing() === "late"}
                >
                  {timing() === "early" ? t("rhythm.judge.early") : t("rhythm.judge.late")}
                </Text>
              </Show>
              <Show when={props.offset !== ""}>
                <Text
                  class={`text-shadow-lift ${packClass("Judgement", "offset")} text-stage-fg data-timing-early:text-stage-fg data-timing-late:text-stage-fg whitespace-nowrap`}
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
    </View>
  );
}

export const fixtures: Record<string, Partial<JudgementProps>> = {
  default: {"judgement":"perfect","label":"","timing":"late","offset":"+4 ms","hit":1,"combo":412,"broken":false,"mark":"fullCombo"},
  great: {"judgement":"great","label":"","timing":"early","offset":"−21 ms","hit":2,"combo":129,"broken":false,"mark":""},
  good: {"judgement":"good","label":"","timing":"late","offset":"+48 ms","hit":3,"combo":130,"broken":false,"mark":""},
  miss: {"judgement":"miss","label":"","timing":"","offset":"","hit":4,"combo":0,"broken":true,"mark":""},
  overflow: {"judgement":"perfect","label":"Transcendent Critical Perfect","timing":"late","offset":"+1 ms","hit":5,"combo":12345,"broken":false,"mark":"allPerfect"},
};
