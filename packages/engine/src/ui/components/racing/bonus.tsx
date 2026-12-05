import { Show, Text, View, t, packClass } from "@origingame/engine/ui";
import "./racing.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudLabel, HudPlate } from "../hud/hud-plate";

export interface RacingBonusProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** A meter's name as the game words it (Slipstream, Drafting), over a bar in the HUD's accent; empty hides the meter. */
  meter: string;
  /** The meter's fill as a 0..1 fraction; values outside are clamped. */
  value: number;
  /** The points being earned now as the game words them (+2,450), large and slanted; empty hides them. */
  points: string;
  /** What earns them as the game words it (Drift · Near miss ×3), in gold under the points; empty hides it. */
  detail: string;
  /** The chain's id: a new value replays the points' entrance; -1 hides the points. */
  at: number;
}

/**
 * The bonus the player is earning: a named meter such as the slipstream,
 * filled from `value`, and the points a drift or a chain earns now with what
 * earns them. Above the road at the top centre: the meter as a word over a
 * bar in the HUD's accent, the points large and slanted, their reason in
 * gold under them. The game decides the meter and every figure; read only.
 *
 * Also known as: drift score, combo points, style points, slipstream meter, draft meter, trick score.
 */
export function RacingBonus(props: RacingBonusProps) {
  const slot = useDockedHudSlot();
  const share = () => Math.min(Math.max(props.value, 0), 1);
  return (
    <View class={`@container/bonus-body @Layout.content group/bonus flex-col items-center gap-y-3 w-full max-w-pane-sm ${packClass("RacingBonus", "root")} data-compact:flex-row data-compact:flex-wrap data-compact:justify-center data-compact:gap-3 ${props.class ?? ""}`} role="group" label={t("racing.bonus.name")} data-compact={slot?.().compact}>
      <Show when={props.meter !== ""}>
        <View class={`flex-row justify-center max-w-full @Layout.text`} role="meter" label={props.meter} valueMin={0} valueMax={100} valueNow={share() * 100}>
          <HudPlate variant="ribbon" compact row={false} class="items-center gap-y-1 max-w-full">
            <HudLabel class={`max-w-full @Layout.text overflow-hidden ${packClass("RacingBonus", "meter")}`}>{props.meter}</HudLabel>
            <View class={`relative w-5xl max-w-full h-meter-lg overflow-hidden ${packClass("RacingBonus", "track")} group-data-compact/bonus:h-meter`}>
              <View class={`absolute left-0 top-0 h-full ${packClass("RacingBonus", "fill")}`} style={{ width: `${share() * 100}%` }} />
            </View>
          </HudPlate>
        </View>
      </Show>
      <Show when={props.points !== ""}>
        <Show when={props.at + 1} keyed>
          {() => (
            <View class={`flex-col items-center gap-y-0.5 max-w-full @Layout.text ${packClass("RacingBonus", "award")}`} role="status">
              <Text class={`ps-1 pe-2 ${packClass("RacingBonus", "points")} whitespace-nowrap ${packClass("Hud", "text")} ${packClass("RacingBonus", "points-fill")} `}>{props.points}</Text>
              <Show when={props.detail !== ""}>
                <HudLabel class={`max-w-full @Layout.text overflow-hidden ${packClass("RacingBonus", "detail")}`}>{props.detail}</HudLabel>
              </Show>
            </View>
          )}
        </Show>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RacingBonusProps>> = {
  default: { "meter": "Slipstream", "value": 0.72, "points": "+2,450", "detail": "Drift · Near miss ×3", "at": 1 },
  meter: { "meter": "Slipstream", "value": 0.3, "points": "", "detail": "", "at": 0 },
  points: { "meter": "", "value": 0, "points": "+800", "detail": "Clean overtake", "at": 2 },
  overflow: { "meter": "Slipstream from the car ahead at full draft", "value": 4, "points": "+1,234,567,890", "detail": "Drift · Near miss ×3 · Airtime · Burnout · Clean section · Perfect landing", "at": 3 },
};
