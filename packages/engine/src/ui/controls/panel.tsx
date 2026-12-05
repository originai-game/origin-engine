import { Icon, Scroll, Show, Text, View, packClass, type UiChild } from "@origingame/engine/ui";
import { Stack } from "../layout/flow";

export type PanelVariant = "default" | "tight" | "flush" | "plate";

export interface PanelProps {
  /** Surface density & chrome: `"default"` (the default, `Panel.frame`), `"tight"` (`Panel.frame.tight`), `"flush"` (`Panel.frame.flush`), or `"plate"` (`Panel.frame.plate`). */
  variant?: PanelVariant | undefined;
  /** Its heading (Settings, Inventory); empty: none. */
  title?: string | undefined;
  /** Supporting line under the heading; empty: none. */
  subtitle?: string | undefined;
  /** Optional leading atlas icon beside the heading. */
  icon?: string | undefined;
  /** Trailing action controls in the panel header (buttons, badges, filters); content or a function returning it. */
  headerActions?: UiChild | (() => UiChild) | undefined;
  /** Pinned footer row below the panel body, its controls at the end; content or a function returning it. Absent: none. */
  footer?: UiChild | (() => UiChild) | undefined;
  /** Make the panel body scrollable while keeping header and footer pinned. Default false. */
  scroll?: boolean | undefined;
  /** Classes of the document that uses it (a width, a placement), after its own. */
  class?: string | undefined;
  /** Extra classes on the body content container (or scroll `contentClass` when `scroll` is true). */
  bodyClass?: string | undefined;
  /** Its content, laid out in a column. */
  children?: any;
}

function frameSlot(variant: PanelVariant | undefined): string {
  switch (variant) {
    case "tight":
      return packClass("Panel", "frame", "tight");
    case "flush":
      return packClass("Panel", "frame", "flush");
    case "plate":
      return packClass("Panel", "frame", "plate");
    default:
      return packClass("Panel", "frame");
  }
}

function renderSlot(slot: UiChild | (() => UiChild) | undefined): UiChild {
  return typeof slot === "function" ? slot() : slot;
}

/**
 * Groups related content for the player on one surface (an inventory, settings, a quest) under an optional heading, with header actions and a pinned footer.
 * Panel v2: pack-dressed surface (`default`, `tight`, `flush`, `plate`) with
 * optional structured header (`icon`, `title`, `subtitle`, `headerActions`),
 * optional scrollable body (`scroll`), and optional pinned `footer`.
 *
 * Also known as: card, window, pane, box, container, frame, section.
 */
export function Panel(props: PanelProps): UiChild {
  const hasHeader = () => Boolean(props.title || props.subtitle || props.icon || props.headerActions !== undefined);
  return (
    <Stack class={`${frameSlot(props.variant)} ${packClass("Panel", "body")} ${props.class ?? ""}`}>
      <Show when={hasHeader()}>
        <View class={`flex-row items-start justify-between gap-md @Layout.content ${packClass("Panel", "header")}`}>
          <View class="flex-row items-center gap-sm @Layout.viewport min-w-0">
            <Show when={props.icon}>
              <Icon name={props.icon!} class="size-icon text-fg-muted @Layout.content" />
            </Show>
            <View class="flex-col @Layout.viewport min-w-0 gap-xxs">
              <Show when={props.title}>
                <Text class={`${packClass("Panel", "title")} leading-snug truncate`} role="heading" level={2}>
                  {props.title}
                </Text>
              </Show>
              <Show when={props.subtitle}>
                <Text class="text-sm text-fg-muted leading-snug truncate">{props.subtitle}</Text>
              </Show>
            </View>
          </View>
          <Show when={props.headerActions !== undefined}>
            <View class="flex-row items-center gap-sm @Layout.content">
              {renderSlot(props.headerActions)}
            </View>
          </Show>
        </View>
      </Show>
      <Show
        when={props.scroll}
        fallback={
          <View class={`flex-col gap-md @Layout.fill min-h-0 ${props.bodyClass ?? ""}`}>
            {props.children}
          </View>
        }
      >
        <Scroll class="@Layout.fill min-h-0" contentClass={`gap-md ${props.bodyClass ?? ""}`}>
          {props.children}
        </Scroll>
      </Show>
      <Show when={props.footer !== undefined}>
        <View class={`flex-row flex-wrap items-center justify-end gap-sm @Layout.content ${packClass("Panel", "footer")}`}>
          {renderSlot(props.footer)}
        </View>
      </Show>
    </Stack>
  );
}

export const fixtures: Record<string, Partial<PanelProps>> = {
  default: {
    title: "Inventory",
    subtitle: "12 of 24 slots used",
    icon: "bag",
    class: "w-pane-xs",
    children: () => <Text>Twelve slots, three of them filled.</Text>,
  },
  plate: {
    variant: "plate",
    title: "Daily Bounty",
    class: "w-pane-xs",
    children: () => <Text class="text-fg-muted">Defeat 10 shadow wolves in the Ash Wastes.</Text>,
  },
  tight: {
    variant: "tight",
    title: "Quick Stats",
    class: "w-pane-xs",
    children: () => <Text class="tabular-nums">Attack 42 · Defence 18</Text>,
  },
};
