import { Show, Text, View, type UiChild } from "@origingame/engine/ui";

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
  /** Additional Tailwind utility classes applied to the panel (its padding and gap are `p-6 gap-y-4`). */
  class?: string | undefined;
  /** Classes for the heading, in place of its look (`text-2xl font-semibold text-fg-strong`). */
  titleClass?: string | undefined;
  /** Child UI elements, stacked in a column. */
  children?: UiChild;
}

/**
 * A surface that groups content over the scene or a screen: the theme's
 * panel ground, border, corner radius and shadow, with an optional heading.
 * It is the plate of a pause menu, a settings group, a results card, a shop.
 * A game recolours every panel at once with the theme (`colors: { "layer-1": … }`,
 * `radius: { panel: … }`), not with classes on each.
 *
 * Also known as: panel, card, window, plate, menu panel, hud panel, frame, box, container, surface
 */
export function Panel(props: PanelProps): UiChild {
  return (
    <View
      role="group"
      label={props.title}
      class={`flex-col gap-y-4 p-6 max-w-full pointer-events-auto rounded-panel backdrop-blur-md bg-layer-1/90 border border-tint/15 surface-rim shadow-overlay ${props.size ? SIZE[props.size] : ""} ${props.class ?? ""}`}
    >
      <Show when={props.title}>
        <Text role="heading" level={props.level ?? 2} class={props.titleClass ?? "text-2xl font-semibold text-fg-strong"}>
          {props.title}
        </Text>
      </Show>
      {props.children}
    </View>
  );
}
