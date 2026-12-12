import { Show, View, useViewport, type UiChild } from "@origingame/engine/ui";

export interface HudRailProps {
  /** Edge of the parent SafeFrame. */
  edge: "top" | "bottom";
  /** Persistent information, first claim on space. */
  children?: UiChild;
  /** Secondary content wraps in the space left over. */
  end?: () => UiChild;
  /** Omit secondary content below this viewport width, including its subscriptions. */
  endMinWidth?: number;
  /** Inset and alignment overrides. */
  class?: string;
}

/** HUD layout inside SafeFrame. Keep vitals and hints in one flow rather than pinning both corners independently.
 * ```tsx
 * <HudRail edge="bottom" end={() => <KeyHints hints={hints()} />}>
 *   <Progress class="w-44" value={hp()} max={100} label={t("health")} />
 * </HudRail>
 * ```
 * Also known as: HUD layout, HUD zones, HUD regions, HUD priority, safe area layout, HUD bar
 */
export function HudRail(props: HudRailProps) {
  const viewport = useViewport();
  return (
    <View class={`absolute inset-x-0 flex-row gap-x-4 p-5 pointer-events-none ${props.edge === "top" ? "top-0 items-start" : "bottom-0 items-end"} ${props.class ?? ""}`}>
      <View class="flex-none max-w-full items-start">{props.children}</View>
      <Show when={props.end && viewport().width >= (props.endMinWidth ?? 0)}>
        <View class="flex-1 min-w-0 items-end">{props.end?.()}</View>
      </Show>
    </View>
  );
}
