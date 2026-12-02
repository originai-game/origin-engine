import { Icon, Show, Text, View, packClass, t, useHudSlot, type HostProps } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { InputGlyph } from "../../controls/input-glyph";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudGround } from "../hud/hud-plate";
import "./world.en.strings.ts";

export interface PromptRendererProps {
  class?: string | undefined;
  root?: HostProps | undefined;
  text: string;
  name?: string | undefined;
  keyLabel?: string | undefined;
  action?: string | undefined;
  pad?: boolean | undefined;
  pressed?: boolean | undefined;
  /** Presentation progress only, not Button's hold-to-confirm duration. */
  progress?: number | undefined;
  disabled?: boolean | undefined;
  reason?: string | undefined;
  world?: boolean | undefined;
  glyphClass?: string | undefined;
}

/** One prompt geometry for world anchors and docked HUDs. The game owns input, availability and hold progress. */
export function PromptRenderer(props: PromptRendererProps) {
  const dock = useDockedHudSlot();
  const fallback = useHudSlot("interaction");
  const slot = dock ?? fallback;
  const progress = () => Math.min(Math.max(props.progress ?? -1, 0), 1);
  const lit = () => props.pressed || (props.progress ?? -1) >= 1;
  return (
    <View {...props.root} onPress={undefined}
      class={`@container/prompt @Layout.content group/prompt relative flex-row items-center justify-center gap-1 max-w-full w-max text-fg data-disabled:opacity-dim ${packClass("Prompt", "root")} ${props.root?.class ?? ""} ${props.class ?? ""}`}
      role="status" label={`${props.text}${props.name ? ` ${props.name}` : ""}`}
      disabled={props.disabled}
      description={props.disabled ? props.reason ?? "" : ""}
      data-world={props.world} data-pad={props.pad} data-pressed={lit()} data-disabled={props.disabled} data-compact={slot().compact}>
      <Show when={props.text !== ""}>
        <Show when={props.keyLabel || props.action || (props.progress ?? -1) >= 0}>
          <View class={`relative z-1 @Layout.content items-center justify-center size-prompt-key -me-2.5 ${props.glyphClass ?? ""}`}>
            <Show when={(props.progress ?? -1) >= 0}>
              <View class="absolute inset-0 rounded-full bg-scrim" />
              <View class="absolute inset-0 nine-ring bg-hud-accent transition-layout duration-fast ease-out"
                wipe={progress()} role="meter" label={t("world.prompt.hold")} valueMin={0} valueMax={1} valueNow={progress()} />
            </Show>
            <InputGlyph class="z-1 max-w-full" action={props.keyLabel ? undefined : props.action}
              keyLabel={props.keyLabel} pad={props.pad} pressed={lit()} disabled={props.disabled} />
          </View>
        </Show>
        <View class={`relative @Layout.text flex-col items-start gap-0 max-w-prompt ps-5 pe-4 ${packClass("Hud", "plate")} ${packClass("Hud", "plate", "ribbon")} ${packClass("Prompt", "body")}`}>
          <HudGround variant="ribbon" side="center" />
          <Text class="@Layout.text text-reading font-bold tracking-wide whitespace-nowrap truncate @sm/prompt:text-base group-data-world/prompt:uppercase group-data-pressed/prompt:text-hud-accent-ink">{props.text}</Text>
          <Show when={props.name}><Text class={`@Layout.text whitespace-nowrap truncate ${packClass("Hud", "label")}`}>{props.name}</Text></Show>
          <Show when={props.disabled && props.reason}>
            <View class="@Layout.text flex-row items-center gap-1 text-xs font-semibold text-danger">
              <Show when={props.world}><Icon class="@Layout.content size-icon-sm" name="lock" /></Show>
              <Text class="@Layout.text whitespace-nowrap truncate">{props.reason}</Text>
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
