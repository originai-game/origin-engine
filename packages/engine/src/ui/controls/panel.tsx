import { Icon, Scroll, Show, Text, View, packClass, type HostProps, type UiChild } from "@origingame/engine/ui";

export type PanelVariant = "default" | "tight" | "flush" | "plate";

export interface PanelProps {
  /** Its body's padding and its chrome: `"default"`, `"tight"` (a closer body), `"flush"` (a body to its edges, for content that brings its own), or `"plate"` (a card inside another window: no band, a plain heading). */
  variant?: PanelVariant | undefined;
  /** Its heading, on the header band (Settings, Inventory); empty: none. */
  title?: string | undefined;
  /** The small line under the heading: whose it is, where, which kind; empty: none. */
  subtitle?: string | undefined;
  /** The icon in the band's emblem, before the heading. */
  icon?: string | undefined;
  /** What sits at the band's end (currencies, a close button); content or a function returning it. */
  headerActions?: UiChild | (() => UiChild) | undefined;
  /** The row under the band (tabs, a sort, a filter); content or a function returning it. Absent: none. */
  strip?: UiChild | (() => UiChild) | undefined;
  /** The footer band (a meter at its start, input hints or actions at its end); content or a function returning it. Absent: none. */
  footer?: UiChild | (() => UiChild) | undefined;
  /** Make the panel body scrollable while keeping the bands pinned. Default false. */
  scroll?: boolean | undefined;
  /** Its name for assistive technology, when it has no heading. */
  label?: string | undefined;
  /** What it is to assistive technology (`"menu"`, `"dialog"`); default: a plain group. */
  role?: HostProps["role"];
  /** What its keyed actions do while focus is anywhere in it, bands included: `{ back, details, confirm }` by action name. */
  onAction?: HostProps["onAction"];
  /** The sound it makes when it appears. */
  sound?: HostProps["sound"];
  /** It is loading: assistive technology hears it is busy. */
  busy?: boolean | undefined;
  /** Classes of the document that uses it (a width, a placement), after its own. */
  class?: string | undefined;
  /** Extra classes on the body content container (or scroll `contentClass` when `scroll` is true). */
  bodyClass?: string | undefined;
  /** Its content, laid out in a column. */
  children?: any;
}

function renderSlot(slot: UiChild | (() => UiChild) | undefined): UiChild {
  return typeof slot === "function" ? slot() : slot;
}

/** A window: a header band with its emblem and heading, an optional strip, a body and an optional footer band. Every built-in panel stands in one. */
export function Panel(props: PanelProps): UiChild {
  const plate = () => props.variant === "plate";
  const hasHeader = () => Boolean(props.title || props.subtitle || props.icon || props.headerActions !== undefined);
  const part = (slot: "window" | "header" | "emblem" | "emblem-edge" | "emblem-well" | "emblem-icon") =>
    plate() ? packClass("Panel", slot, "plate") : packClass("Panel", slot);
  const body = () =>
    props.variant === "tight" || plate() ? packClass("Panel", "body", "tight") : props.variant === "flush" ? packClass("Panel", "body", "flush") : packClass("Panel", "body");
  return (
    <View class={`${part("window")} ${props.class ?? ""}`} role={props.role} label={props.label ?? props.title} busy={props.busy} sound={props.sound} onAction={props.onAction}>
      <Show when={hasHeader()}>
        <View class={`@Layout.content ${part("header")}`}>
          <Show when={props.icon}>
            <View class={`@Layout.content ${part("emblem")}`}>
              <View class={part("emblem-edge")} />
              <View class={part("emblem-well")} />
              <Icon name={props.icon!} class={part("emblem-icon")} />
            </View>
          </Show>
          <View class="flex-col @Layout.viewport min-w-0 gap-xs">
            <Show when={props.title}>
              <Text class={`${packClass("Panel", "title")} truncate`} role="heading" level={2}>
                {props.title}
              </Text>
            </Show>
            <Show when={props.subtitle}>
              <Text class={`${packClass("Panel", "subtitle")} truncate`}>{props.subtitle}</Text>
            </Show>
          </View>
          <Show when={props.headerActions !== undefined}>
            <View class="flex-row items-center gap-sm @Layout.content">{renderSlot(props.headerActions)}</View>
          </Show>
        </View>
      </Show>
      <Show when={props.strip !== undefined}>
        <View class={`@Layout.content ${packClass("Panel", "strip")}`}>{renderSlot(props.strip)}</View>
      </Show>
      <Show
        when={props.scroll}
        fallback={<View class={`@Layout.fill min-h-0 ${body()} ${props.bodyClass ?? ""}`}>{props.children}</View>}
      >
        <Scroll class="@Layout.fill min-h-0" contentClass={`${body()} ${props.bodyClass ?? ""}`}>
          {props.children}
        </Scroll>
      </Show>
      <Show when={props.footer !== undefined}>
        <View class={`@Layout.content ${packClass("Panel", "footer")}`}>{renderSlot(props.footer)}</View>
      </Show>
    </View>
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
