import { Show, Text, View, usePart, type UiChild } from "@origingame/engine/ui";

/** Width preset for `Panel`, by the theme's pane sizes. */
export type PanelSize = "xs" | "sm" | "md" | "lg";

const SIZE: Record<PanelSize, string> = {
  xs: "w-pane-xs",
  sm: "w-pane-sm",
  md: "w-pane-md",
  lg: "w-pane-lg",
};

export interface PanelProps {
  /** A heading over the content, also the panel's accessible label; none without it. */
  title?: string | undefined;
  /** The heading's level for screen readers: 1 on a screen whose only heading it is (a pause menu), 2 (the default) under a screen's own. */
  level?: number | undefined;
  /** Its width, by the theme's pane sizes (`xs` 320, `sm` 416, `md` 544, `lg` 768); as wide as its content without it. Never wider than the screen. */
  size?: PanelSize | undefined;
  /** The skin's part it is drawn with (default `panel`): its class and frame are the ground and the padding, its piece `title` the heading. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the panel (its padding and gap are `p-6 gap-y-4`). */
  class?: string | undefined;
  /** Child UI elements, stacked in a column. */
  children?: UiChild;
}

/**
 * A surface that groups content over the scene or a screen: the skin's
 * panel, with an optional heading.
 * It is the plate of a pause menu, a settings group, a results card, a shop.
 * Every panel looks as the skin's part `panel` says; one of another kind takes a
 * part of its own (`part="scroll"`).
 *
 * Also known as: panel, card, window, plate, menu panel, hud panel, frame, box, container, surface
 */
export function Panel(props: PanelProps): UiChild {
  const look = usePart("panel", () => props.part);
  return (
    <View
      role="group"
      label={props.title}
      frame={look().frame}
      feedback={look().feedback}
      class={`flex-col gap-y-4 max-w-full pointer-events-auto ${look().class} ${props.size ? SIZE[props.size] : ""} ${props.class ?? ""}`}
    >
      <Show when={props.title}>
        <Text role="heading" level={props.level ?? 2} class={look().piece("title")}>
          {props.title}
        </Text>
      </Show>
      {props.children}
    </View>
  );
}
