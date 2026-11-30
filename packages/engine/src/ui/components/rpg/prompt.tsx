import { PromptRenderer } from "../world/prompt-renderer";
import "./rpg.en.strings.ts";

export interface RpgPromptProps {
  key: string;
  /** Empty hides the prompt contents. */
  text: string;
  disabled: boolean;
  reason: string;
  class?: string;
}

/** A read-only HUD action hint; touch input does not show the physical key cap. */
export function RpgPrompt(props: RpgPromptProps) {
  return <PromptRenderer text={props.text} keyLabel={props.key} disabled={props.disabled} reason={props.reason}
    glyphClass="pointer-coarse:hidden" class={`self-center ${props.class ?? ""}`} />;
}

export const fixtures: Record<string, Partial<RpgPromptProps>> = {
  default: {"key":"F","text":"Finisher: Sunder the guard","disabled":false,"reason":""},
  disabled: {"key":"F","text":"Finisher: Sunder the guard","disabled":true,"reason":"Guard holds"},
  overflow: {"key":"Hold Left Trigger + Right Trigger","text":"Finisher: Sunder the guard of the Ashen Colossus, Warden of the Ninefold Gate","disabled":false,"reason":""},
};
