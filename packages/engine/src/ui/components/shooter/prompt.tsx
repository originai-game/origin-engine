import { PromptRenderer } from "../world/prompt-renderer";
import "./shooter.en.strings.ts";

export interface ShooterPromptProps {
  key?: string;
  /** Empty hides the prompt contents. */
  text: string;
  disabled?: boolean;
  reason?: string;
  class?: string;
}

/** A read-only HUD interaction hint; the game owns when the action is available. */
export function ShooterPrompt(props: ShooterPromptProps) {
  return <PromptRenderer text={props.text} keyLabel={props.key} disabled={props.disabled} reason={props.reason} class={props.class} />;
}

export const fixtures: Record<string, Partial<ShooterPromptProps>> = {
  default: {"key":"E","text":"Open supply bin","disabled":false,"reason":""},
  disabled: {"key":"E","text":"Open armory door","disabled":true,"reason":"Needs a keycard"},
  empty: {"key":"","text":"","disabled":false,"reason":""},
  overflow: {"key":"Hold Left Trigger","text":"Pick up the extended heavy magazine for the Northern Relay marksman rifle","disabled":false,"reason":""},
};
