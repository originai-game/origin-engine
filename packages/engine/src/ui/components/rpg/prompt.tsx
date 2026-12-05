import { PromptRenderer } from "../world/prompt-renderer";
import "./rpg.en.strings.ts";

export interface RpgPromptProps {
  /** The input as the game names it (F, Hold E), on a key cap before the action; over three characters it sits on a wider cap; empty shows no cap. Hidden under a touch screen. */
  key: string;
  /** The action as the game words it (Open, Finisher: Sunder the guard). Empty hides the prompt contents. */
  text: string;
  /** The action cannot be done now: the prompt dims, the key cap greys and the reason shows under the action. */
  disabled: boolean;
  /** Why it cannot be done (Guard holds), shown only while disabled; empty is none. */
  reason: string;
  /** Classes after its own on the prompt's root (a placement). */
  class?: string;
}

/**
 * Tells the player which input does the action in front of them (talk, open,
 * a finisher) and, when it cannot be done now, why. A read-only HUD action
 * hint; touch input does not show the physical key cap.
 *
 * Also known as: interaction prompt, interact hint, button prompt, press to interact, action prompt, context prompt.
 */
export function RpgPrompt(props: RpgPromptProps) {
  return <PromptRenderer text={props.text} keyLabel={props.key} disabled={props.disabled} reason={props.reason}
    glyphClass="pointer-coarse:hidden" class={`self-center ${props.class ?? ""}`} />;
}

export const fixtures: Record<string, Partial<RpgPromptProps>> = {
  default: {"key":"F","text":"Finisher: Sunder the guard","disabled":false,"reason":""},
  disabled: {"key":"F","text":"Finisher: Sunder the guard","disabled":true,"reason":"Guard holds"},
  overflow: {"key":"Hold Left Trigger + Right Trigger","text":"Finisher: Sunder the guard of the Ashen Colossus, Warden of the Ninefold Gate","disabled":false,"reason":""},
};
