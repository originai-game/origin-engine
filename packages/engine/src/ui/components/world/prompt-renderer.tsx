import { Icon, Show, Text, View, packClass, t, useHudSlot, type HostProps } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { InputGlyph } from "../../controls/input-glyph";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudGround } from "../hud/hud-plate";
import "./world.en.strings.ts";

export interface PromptRendererProps {
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
  /** Host props spread on the root (an anchor, lift, clamp); its `onPress` becomes a press target over the whole prompt instead. */
  root?: HostProps | undefined;
  /** The verb (Open, Talk); empty draws nothing at all. */
  text: string;
  /** The object's name under the verb; empty omits it. */
  name?: string | undefined;
  /** The key cap's words; over 3 characters it is a wide cap. Empty uses action. */
  keyLabel?: string | undefined;
  /** The input action whose device glyph shows when keyLabel is empty. */
  action?: string | undefined;
  /** Draws a short key as a gamepad face button. Default false. */
  pad?: boolean | undefined;
  /** The key is held: the cap lights (as it does at progress 1). Default false. */
  pressed?: boolean | undefined;
  /** Hold progress, 0..1, as a ring round the cap; negative or omitted hides it. Presentation progress only, not Button's hold-to-confirm duration. */
  progress?: number | undefined;
  /** Unavailable: the cap greys, the reason shows and the press target is disabled. Default false. */
  disabled?: boolean | undefined;
  /** Why it is unavailable, shown while disabled; empty omits it. */
  reason?: string | undefined;
  /** It stands in the world: the reason carries a lock icon. Default false. */
  world?: boolean | undefined;
  /** Classes on the key cap's box. */
  glyphClass?: string | undefined;
}

/**
 * Shows the player which key or button does what to an object, from `text`,
 * the key or action, `name`, hold progress and a disabled reason, in the
 * world or docked in the HUD. One prompt geometry for world anchors and
 * docked HUDs. The game owns input, availability and hold progress.
 *
 * Also known as: button prompt, key prompt, input prompt, interact prompt, control hint.
 */
export function PromptRenderer(props: PromptRendererProps) {
  const dock = useDockedHudSlot();
  const fallback = useHudSlot("interaction");
  const slot = dock ?? fallback;
  const progress = () => Math.min(Math.max(props.progress ?? -1, 0), 1);
  const lit = () => props.pressed || (props.progress ?? -1) >= 1;
  const wideKey = () => (props.keyLabel?.trim().length ?? 0) > 3;
  return (
    <View {...props.root} onPress={undefined}
      class={`@container/prompt @Layout.content group/prompt relative flex-row items-center justify-center ${wideKey() ? "gap-2" : "gap-1"} min-w-0 max-w-full ${packClass("Prompt", "ink")} ${packClass("Prompt", "root")} ${props.root?.class ?? ""} ${props.class ?? ""}`}
      role="status" label={`${props.text}${props.name ? ` ${props.name}` : ""}`}
      disabled={props.disabled}
      description={props.disabled ? props.reason ?? "" : ""}
      data-world={props.world} data-pad={props.pad} data-pressed={lit()} data-disabled={props.disabled} data-compact={slot().compact}>
      <Show when={props.text !== ""}>
        <Show when={props.keyLabel || props.action || (props.progress ?? -1) >= 0}>
          <View class={`relative z-1 @Layout.content flex-row items-center justify-center overflow-hidden ${wideKey() ? "min-w-prompt-key max-w-3xl min-h-prompt-key" : "size-prompt-key -me-2.5"} ${props.glyphClass ?? ""}`}>
            <Show when={(props.progress ?? -1) >= 0}>
              <View class={`absolute inset-0 ${packClass("Prompt", "hold-track")}`} />
              <View class={`absolute inset-0 ${packClass("Prompt", "hold-fill")}`}
                wipe={progress()} role="meter" label={t("world.prompt.hold")} valueMin={0} valueMax={1} valueNow={progress()} />
            </Show>
            <Show
              when={wideKey()}
              fallback={
                <InputGlyph class="z-1 max-w-full" action={props.keyLabel ? undefined : props.action}
                  keyLabel={props.keyLabel} pad={props.pad} pressed={lit()} disabled={props.disabled} />
              }
            >
              <Text
                class={`z-1 min-w-glyph-lg max-w-full px-2 py-0.5 text-xs leading-tight text-center font-bold whitespace-nowrap truncate overflow-hidden ${packClass("InputGlyph", "key")} ${lit() ? "bg-none bg-accent text-accent-fg shadow-glow" : ""} ${props.disabled ? "grayscale brightness-75" : ""}`}
              >
                {props.keyLabel}
              </Text>
            </Show>
          </View>
        </Show>
        <View class={`relative @Layout.text flex-col items-start gap-0 ${packClass("Hud", "plate")} ${packClass("Hud", "plate", "ribbon")} ${packClass("Prompt", "body")} min-w-0 max-w-prompt overflow-hidden ${wideKey() ? "px-4" : "ps-5 pe-4"}`}>
          <HudGround variant="ribbon" side="center" />
          <Text class={`@Layout.text min-w-0 max-w-full whitespace-nowrap truncate overflow-hidden ${packClass("Prompt", "verb")}`}>{props.text}</Text>
          <Show when={props.name}><Text class={`@Layout.text min-w-0 max-w-full whitespace-nowrap truncate overflow-hidden ${packClass("Hud", "label")}`}>{props.name}</Text></Show>
          <Show when={props.disabled && props.reason}>
            <View class={`@Layout.text min-w-0 max-w-full flex-row items-center gap-1 ${packClass("Prompt", "reason")}`}>
              <Show when={props.world}><Icon class="@Layout.content size-icon-sm" name="lock" /></Show>
              <Text class="@Layout.text min-w-0 max-w-full whitespace-nowrap truncate overflow-hidden">{props.reason}</Text>
            </View>
          </Show>
        </View>
        <Show when={props.root?.onPress}>
          <Button variant="ghost" class={`absolute z-2 inset-0 size-full ${packClass("Prompt", "hit")}`}
            onPress={props.root?.onPress} disabled={props.disabled} label={`${props.text}${props.name ? ` ${props.name}` : ""}`}
            description={props.disabled ? props.reason : undefined} />
        </Show>
      </Show>
    </View>
  );
}
