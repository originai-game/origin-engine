import { Show, Text, View, usePart } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { RadialProgress } from "./radial-progress";

export interface PromptProps {
  /** The input action that answers the prompt; its glyph shows for the device last used. */
  action?: string | undefined;
  /** The cap's text without an `action`, and with one on a device the action has no binding on. */
  keyLabel?: string | undefined;
  /** What answering does, in the player's language (`t("prompt.open")`). */
  label: string;
  /** The share of a hold done, 0 to 1: a ring fills round the cap (`og.Interactor.progress / og.Interactable.holdTicks`). Without it the prompt is a press and draws no ring. */
  hold?: number | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** The skin's part it is drawn with (default `prompt`): its class and frame are the plate behind it, its piece `label` the words. The hold ring is the part `ring`. */
  part?: string | undefined;
}

/**
 * What the player can do to the thing they face: a key cap, its words and,
 * for a hold, a ring that fills. Show it while `og.Interactor.focus` is an
 * entity, on the screen or over the thing with a `WorldAnchor`.
 *
 * ```tsx
 * const who = useRecord("hero", og.Interactor);
 * <Show when={(who()?.focus ?? 0) !== 0}>
 *   <WorldAnchor target={who()!.focus} offset={[0, 1.2, 0]} clamp="edge">
 *     <Prompt action="use" label={t("prompt.open")} hold={who()!.progress / holdTicks()} />
 *   </WorldAnchor>
 * </Show>
 * ```
 *
 * Also known as: interaction prompt, interact prompt, use prompt, press to interact, hold to interact, press E, pickup prompt, talk prompt, continue prompt
 */
export function Prompt(props: PromptProps) {
  const look = usePart("prompt", () => props.part);
  const share = () => {
    const h = props.hold;
    return h !== undefined && Number.isFinite(h) ? Math.min(Math.max(h, 0), 1) : 0;
  };
  return (
    <View role="status" label={props.label} frame={look().frame} feedback={look().feedback} class={`flex-row items-center gap-x-2 pointer-events-none ${look().class} ${props.class ?? ""}`}>
      <Show when={props.hold !== undefined} fallback={<InputGlyph action={props.action} keyLabel={props.keyLabel} size="md" />}>
        <RadialProgress value={share()} max={1} size="sm" thickness={3} class="size-prompt-key">
          <InputGlyph action={props.action} keyLabel={props.keyLabel} size="sm" part="key-badge" pressed={share() > 0} />
        </RadialProgress>
      </Show>
      <Text class={look().piece("label")}>{props.label}</Text>
    </View>
  );
}
