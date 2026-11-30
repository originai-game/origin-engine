import { t } from "@origingame/engine/ui";
import { ObjectiveList } from "../hud/objective-list";
import "./shooter.en.strings.ts";

export interface ShooterGoal {
  id: string;
  text: string;
  tag?: string;
  /** The game explicitly chooses the current objective. */
  current?: boolean;
}

export interface ShooterObjectivesProps {
  label?: string;
  goals?: ReadonlyArray<ShooterGoal>;
  class?: string | undefined;
}

/** Shooter objective adapter; tags and the game's explicit current flags are preserved. */
export function ShooterObjectives(props: ShooterObjectivesProps) {
  return <ObjectiveList appearance="shooter" heading={props.label || t("shooter.objective.label")} items={props.goals ?? []} class={props.class} />;
}

export const fixtures: Record<string, Partial<ShooterObjectivesProps>> = {
  default: {"label":"","goals":[{"id":"relay","text":"Secure the relay tower","tag":"2 / 3","current":true},{"id":"catwalk","text":"Hold the catwalk","tag":"0:45","current":false}]},
  one: {"label":"Contract","goals":[{"id":"extract","text":"Reach the extraction point","tag":"","current":true}]},
  empty: {"label":"","goals":[]},
  overflow: {"label":"Primary and secondary objectives of the operation","goals":[{"id":"long","text":"Secure the relay tower on the northern ridge before the storm wall closes in","tag":"12,345 / 99,999","current":true},{"id":"two","text":"Hold the catwalk above the old refinery until reinforcements arrive","tag":"1:02:45","current":false},{"id":"three","text":"Recover the black box","tag":"","current":false}]},
};
