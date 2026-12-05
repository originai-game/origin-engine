import { t } from "@origingame/engine/ui";
import { ObjectiveList } from "../hud/objective-list";
import "./shooter.en.strings.ts";

export interface ShooterGoal {
  /** The objective's key. */
  id: string;
  /** The objective as the game words it (Secure the relay tower). */
  text: string;
  /** A short figure on a badge after the text, as the game words it (2 / 3, 0:45); empty hides it. */
  tag?: string;
  /** The game explicitly chooses the current objective: it is marked, and a compact HUD shows only the current ones. */
  current?: boolean;
}

export interface ShooterObjectivesProps {
  /** The heading over the list (hidden on a compact HUD); empty takes the kit's Objective. */
  label?: string;
  /** The objectives in the game's order; empty hides the whole list. */
  goals?: ReadonlyArray<ShooterGoal>;
  /** Classes after its own on the list's root (a placement, a width). */
  class?: string | undefined;
}

/**
 * The player's objectives in the match, with a figure or timer for each
 * and the one in play marked. Shooter objective adapter; tags and the
 * game's explicit current flags are preserved.
 *
 * Also known as: mission objectives, objective tracker, goals, tasks, mission tracker, match objectives.
 */
export function ShooterObjectives(props: ShooterObjectivesProps) {
  return <ObjectiveList appearance="shooter" heading={props.label || t("shooter.objective.label")} items={props.goals ?? []} class={props.class} />;
}

export const fixtures: Record<string, Partial<ShooterObjectivesProps>> = {
  default: {"label":"","goals":[{"id":"relay","text":"Secure the relay tower","tag":"2 / 3","current":true},{"id":"catwalk","text":"Hold the catwalk","tag":"0:45","current":false}]},
  one: {"label":"Contract","goals":[{"id":"extract","text":"Reach the extraction point","tag":"","current":true}]},
  empty: {"label":"","goals":[]},
  overflow: {"label":"Primary and secondary objectives of the operation","goals":[{"id":"long","text":"Secure the relay tower on the northern ridge before the storm wall closes in","tag":"12,345 / 99,999","current":true},{"id":"two","text":"Hold the catwalk above the old refinery until reinforcements arrive","tag":"1:02:45","current":false},{"id":"three","text":"Recover the black box","tag":"","current":false}]},
};
