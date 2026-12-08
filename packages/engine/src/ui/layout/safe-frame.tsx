import { View, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface SafeFrameProps extends HostProps {
  /** Extra Tailwind classes merged onto the safe-area container (e.g. `flex-col justify-between p-6`). */
  class?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: UiChild;
}

/**
 * Full-screen overlay container that respects device safe-area insets
 * (`safe-top`, `safe-right`, `safe-bottom`, `safe-left`) and defaults to
 * `pointer-events-none` so clicks pass through empty regions to the game world.
 * Arrange HUD corners and overlays directly inside with standard Tailwind `flex`/`grid`.
 */
export function SafeFrame(props: SafeFrameProps): UiChild {
  const { class: cls, children, ...rest } = props;
  return (
    <View
      {...rest}
      class={`absolute inset-0 pointer-events-none pt-safe-top pe-safe-right pb-safe-bottom ps-safe-left ${cls ?? ""}`}
    >
      {children}
    </View>
  );
}
