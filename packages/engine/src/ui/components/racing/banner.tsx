import { Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import "./racing.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudLabel, HudPlate } from "../hud/hud-plate";

export interface RacingBannerProps {
  class?: string;
  /** What the banner calls: countdown (the count), go, finalLap, finish, call (the game's own words, in text), or none (nothing shown, as for any other word). Default "none". */
  kind?: string;
  /** The countdown's figure (3, 2, 1); the game steps it. */
  figure: number;
  /** The call's words as the game words them for kind call (Final lap next, Sector best); empty shows nothing. */
  text: string;
  /** The call's id: a new value replays the entrance (each count, the go, the flag). */
  at: number;
  /** On the finish banner, the player's place as an ordinal (1st); 0 hides it. */
  place: number;
  /** A line under the call as the game words it (New lap record, Lap 3 of 3); empty hides it. */
  detail: string;
}

/** English ordinal (1st, 2nd, 23rd): formatOrdinal has no TSX surface. */
function ordinal(n: number): string {
  const s = ["th", "st", "nd", "rd"];
  const v = n % 100;
  return `${n}${s[(v - 20) % 10] || s[v] || s[0]}`;
}

/**
 * The race's calls at the top centre: a glass plate with a lit top edge in
 * the HUD's accent (HudPlate tactical; the countdown a frameless huge
 * slanted figure, HudPlate minimal), the call in widely set capitals (the
 * count, GO, the final lap, the finish with the player's place, or the
 * game's own words) and a line under it. The game steps the call and its
 * id (at); a new id plays the entrance again. Announced as a status.
 */
export function RacingBanner(props: RacingBannerProps) {
  const slot = useDockedHudSlot();
  const kind = () => props.kind ?? "none";
  // The plate's content, shared by the two entrances: the stamp for a
  // countdown, the rise for every other call.
  const plateInner = () => (
    <>
      <View class="flex-row items-baseline justify-center gap-x-2 max-w-full @Layout.text">
        <Text class={`@Layout.text pe-1 font-display text-display-sm leading-tight font-bold italic tabular-nums tracking-kicker uppercase whitespace-nowrap overflow-hidden text-fg text-shadow-tag @max-reflow/banner-body:text-xl group-data-compact/banner:text-xl group-data-kind-countdown/plate:text-8xl group-data-kind-countdown/plate:leading-none group-data-kind-countdown/plate:tracking-normal group-data-kind-countdown/plate:bg-linear-to-b group-data-kind-countdown/plate:from-fg group-data-kind-countdown/plate:to-hud-accent-ink group-data-kind-countdown/plate:bg-clip-text`}>
          {kind() === "countdown" ? formatNumber(props.figure) : kind() === "go" ? t("racing.banner.go") : kind() === "finalLap" ? t("racing.banner.finalLap") : kind() === "finish" ? t("racing.banner.finish") : props.text}
        </Text>
        <Show when={kind() === "finish" && props.place > 0}>
          <Text class={`@Layout.content pe-1 font-display text-display-sm font-bold italic tabular-nums whitespace-nowrap text-gold text-shadow-tag @max-reflow/banner-body:text-xl`}>{ordinal(props.place)}</Text>
        </Show>
      </View>
      <Show when={props.detail !== ""}>
        <HudLabel class="max-w-full @Layout.text overflow-hidden @max-reflow/banner-body:tracking-normal">{props.detail}</HudLabel>
      </Show>
    </>
  );
  return (
    <View class={`@container/banner-body @Layout.content group/banner pointer-events-none w-full max-w-full text-fg ${props.class ?? ""}`} role="status" label={t("racing.banner.name")} data-kind-countdown={kind() === "countdown"} data-compact={slot?.().compact}>
      <Show when={kind() === "countdown" || kind() === "go" || kind() === "finalLap" || kind() === "finish" || (kind() === "call" && props.text !== "")}>
        <Show when={props.at + 1} keyed>
          {() => (
            <Show
              when={kind() === "countdown"}
              fallback={
                <View
                  class={`group/plate flex-row justify-center max-w-full @Layout.text transition duration-base ease-out starting:opacity-0 starting:translate-y-sm`}
                  data-kind-countdown={false}
                >
                  <HudPlate variant="tactical" accent="top" class="items-center max-w-full px-6 gap-y-0.5">{plateInner()}</HudPlate>
                </View>
              }
            >
              <View
                class={`group/plate flex-row justify-center max-w-full @Layout.text animate-stamp`}
                data-kind-countdown={true}
                sound="countdown"
              >
                <HudPlate variant="minimal" class="items-center max-w-full px-12">{plateInner()}</HudPlate>
              </View>
            </Show>
          )}
        </Show>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RacingBannerProps>> = {
  default: { "kind": "call", "figure": 0, "text": "Final lap next", "at": 1, "place": 0, "detail": "" },
  countdown: { "kind": "countdown", "figure": 3, "text": "", "at": 2, "place": 0, "detail": "" },
  go: { "kind": "go", "figure": 0, "text": "", "at": 4, "place": 0, "detail": "" },
  finalLap: { "kind": "finalLap", "figure": 0, "text": "", "at": 5, "place": 0, "detail": "Lap 3 of 3" },
  finish: { "kind": "finish", "figure": 0, "text": "", "at": 6, "place": 2, "detail": "New lap record" },
  overflow: { "kind": "finish", "figure": 0, "text": "", "at": 7, "place": 23, "detail": "Disqualified for cutting the chicane at the Esses on the final lap" },
};
