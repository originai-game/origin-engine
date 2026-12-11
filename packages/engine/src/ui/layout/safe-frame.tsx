import { View, type HostProps, type UiChild } from "@origingame/engine/ui";

/** Props accepted by `SafeFrame`. */
export interface SafeFrameProps extends HostProps {
  /** Extra Tailwind classes merged onto the inner safe-area container (e.g. `flex-col justify-between p-6`). */
  class?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: UiChild;
}

/**
 * Full-screen overlay container that respects device safe-area insets
 * (`p-safe`) on its outer shell while keeping caller classes (`p-*`, `flex-*`,
 * `absolute` corner children) on an inner `relative size-full` container so
 * caller padding stacks inside the safe area instead of clobbering `p-safe`.
 *
 * Also known as: safe area, notch inset, screen margin, hud frame, title safe
 */
export function SafeFrame(props: SafeFrameProps): UiChild {
  return (
    <View class="absolute inset-0 pointer-events-none p-safe">
      <View
        {...props}
        class={`relative size-full pointer-events-none ${props.class ?? ""}`}
      >
        {props.children}
      </View>
    </View>
  );
}
