import { PromptRenderer } from "../world/prompt-renderer";
import "./shooter.en.strings.ts";

export interface ShooterPromptProps {
  /** The input as the game names it (E, Hold Left Trigger), on a key cap before the action; over three characters it sits on a wider cap; empty or absent shows no cap. */
  key?: string;
  /** The action as the game words it (Open supply bin). Empty hides the prompt contents. */
  text: string;
  /** The action cannot be done now: the prompt dims, the key cap greys and the reason shows under the action. Default false. */
  disabled?: boolean;
  /** Why it cannot be done (Needs a keycard), shown only while disabled; empty is none. */
  reason?: string;
  /** Classes after its own on the prompt's root (a placement). */
  class?: string;
}

/**
 * Tells the player which input does the action in front of them (open a
 * door, pick up a weapon) and, when it cannot be done now, why. A read-only
 * HUD interaction hint; the game owns when the action is available.
 *
 * Also known as: interaction prompt, interact hint, button prompt, press to interact, use prompt, context action.
 */
export function ShooterPrompt(props: ShooterPromptProps) {
  return <PromptRenderer text={props.text} keyLabel={props.key} disabled={props.disabled} reason={props.reason} class={props.class} />;
}

export const fixtures: Record<string, Partial<ShooterPromptProps>> = {
  default: {"key":"E","text":"Open supply bin","disabled":false,"reason":""},
  disabled: {"key":"E","text":"Open armory door","disabled":true,"reason":"Needs a keycard"},
  empty: {"key":"","text":"","disabled":false,"reason":""},
  overflow: {"key":"Hold Left Trigger","text":"Pick up the extended heavy magazine for the Northern Relay marksman rifle","disabled":false,"reason":""},
};
