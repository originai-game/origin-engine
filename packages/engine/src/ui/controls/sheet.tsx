import { Portal, Scroll, Show, Text, View, packClass, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import { ModalPrimitive } from "./dialog";
import { IconButton } from "./icon-button";
import { Toggle } from "./toggle";

export type SheetSide = "bottom" | "start" | "end";

export interface SheetProps {
  /** Shown or not. The game owns it: Escape, `back`, a press on the scrim or an edge swipe reports `onClose`. */
  open: boolean;
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** What screen readers call it (falls back to `title`). */
  label?: string | undefined;
  /** Optional pinned sheet heading; empty: none. */
  title?: string | undefined;
  /** Optional pinned description under the heading. */
  description?: string | undefined;
  /** Optional trailing controls in the pinned header; content or a function returning it. */
  headerActions?: UiChild | (() => UiChild) | undefined;
  /** Edge the sheet slides from: `"bottom"` (default) or side drawers `"start"` / `"end"`. */
  side?: SheetSide | undefined;
  /** The grab handle at the top of a bottom sheet (default true for `side="bottom"`). */
  grabber?: boolean | undefined;
  /** Show close IconButton in header (defaults true when `dismissible !== false` and it has a `title` or is a side drawer); never while `dismissible` is false. */
  showClose?: boolean | undefined;
  /** A press on the scrim, Escape, `back`, or a swipe toward its edge (down for a bottom sheet, left for `start`, right for `end`) closes it (default true). */
  dismissible?: boolean | undefined;
  /** Classes after the modal layer's own, on its root. */
  class?: string | undefined;
  /** Extra classes applied directly to the sheet panel. */
  panelClass?: string | undefined;
  /** The player asked to close it (Escape, `back`, the scrim, a swipe, its close button), with that event; the game sets `open` false. */
  onClose?: ((e: UiEvent) => void) | undefined;
  /** What sits pinned at its foot, under its scrollable content. */
  footer?: any;
  /** What it holds, in a scrolling column between its header and footer. */
  children?: any;
}

const ROOT_ALIGN: Record<SheetSide, string> = {
  bottom: "pt-safe",
  start: "items-start justify-stretch",
  end: "items-end justify-stretch",
};

const SWIPE_DISMISS: Record<SheetSide, string> = {
  bottom: "down",
  start: "left",
  end: "right",
};

/**
 * Shows the player a panel of choices or details (sort, filters) that slides in over the game from the bottom or a side while `open`.
 * A bottom sheet or side drawer over a scrim, mounted in a conditional `modal`
 * `<Portal>` only while open. Supports `side="bottom" | "start" | "end"`,
 * pinned header & footer, translucent grabber, and edge-swipe dismissal.
 *
 * Also known as: bottom sheet, drawer, side panel, slide over, action sheet, off canvas panel.
 */
export function Sheet(props: SheetProps): UiChild {
  const side = () => props.side ?? "bottom";
  const showGrabber = () => side() === "bottom" && props.grabber !== false;
  const canClose = () =>
    props.dismissible !== false &&
    (props.showClose ?? (Boolean(props.title) || side() !== "bottom"));
  const hasHeader = () => Boolean(props.title || props.description || props.headerActions !== undefined || canClose());
  const frameClass = () => {
    const s = side();
    if (s === "start") {
      return `${packClass("Sheet", "frame", "start")} transition duration-base ease-out starting:-translate-x-xl starting:opacity-0 exit:-translate-x-xl exit:opacity-0 exit:duration-fast exit:ease-exit`;
    }
    if (s === "end") {
      return `${packClass("Sheet", "frame", "end")} transition duration-base ease-out starting:translate-x-xl starting:opacity-0 exit:translate-x-xl exit:opacity-0 exit:duration-fast exit:ease-exit`;
    }
    return packClass("Sheet", "frame");
  };
  return (
    <Show when={props.open}>
      <Portal layer="modal">
        <ModalPrimitive.Root
          open={props.open}
          dismissible={props.dismissible}
          onClose={props.onClose}
          id={props.id}
          class={`${ROOT_ALIGN[side()]} ${props.class ?? ""}`}
        >
          <ModalPrimitive.Scrim />
          <ModalPrimitive.Panel
            role="dialog"
            label={props.label ?? props.title}
            description={props.description}
            class={`${frameClass()} @Layout.pane max-h-full overflow-hidden ${props.panelClass ?? ""}`}
            onSwipe={(e: UiEvent) => {
              if (e.key === SWIPE_DISMISS[side()] && props.dismissible !== false) props.onClose?.(e);
            }}
          >
            <Show when={showGrabber()}>
              <View class={`${packClass("Sheet", "grabber")} opacity-40 transition-opacity duration-instant hover:opacity-70 @Layout.content`} />
            </Show>
            <Show when={hasHeader()}>
              <View class={`flex-row items-start justify-between gap-md @Layout.content ${packClass("Sheet", "header")}`}>
                <View class="flex-col @Layout.viewport min-w-0 gap-xxs">
                  <Show when={props.title}>
                    <Text class="font-display text-title font-bold leading-snug text-fg truncate" role="heading" level={2}>
                      {props.title}
                    </Text>
                  </Show>
                  <Show when={props.description}>
                    <Text class="text-sm text-fg-muted">{props.description}</Text>
                  </Show>
                </View>
                <View class="flex-row items-center gap-sm @Layout.content">
                  <Show when={props.headerActions !== undefined}>
                    {typeof props.headerActions === "function" ? props.headerActions() : props.headerActions}
                  </Show>
                  <Show when={canClose()}>
                    <IconButton
                      variant="ghost-muted"
                      size="sm"
                      icon="close"
                      label="Close"
                      onPress={(e) => props.onClose?.(e)}
                    />
                  </Show>
                </View>
              </View>
            </Show>
            <Scroll class="@Layout.fill min-h-0 mask-scroll-y" contentClass="gap-md">{props.children}</Scroll>
            <Show when={props.footer !== undefined}>
              <View class="@Layout.content">{props.footer}</View>
            </Show>
          </ModalPrimitive.Panel>
        </ModalPrimitive.Root>
      </Portal>
    </Show>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<SheetProps>> = {
  default: {
    open: true,
    title: "Sort by",
    description: "Choose how items are ordered in your backpack.",
    onClose: press,
    children: () => [
      <Toggle class="justify-start" pressed onPressedChange={press}><Text>Rarity</Text></Toggle>,
      <Toggle class="justify-start" onPressedChange={press}><Text>Power</Text></Toggle>,
      <Toggle class="justify-start" onPressedChange={press}><Text>Newest</Text></Toggle>,
    ],
    footer: () => <Button variant="primary" onPress={press}><Text>Done</Text></Button>,
  },
  drawer: {
    open: true,
    side: "end",
    title: "Filters",
    onClose: press,
    children: () => [
      <Button variant="ghost" class="justify-start" onPress={press}><Text>Weapons</Text></Button>,
      <Button variant="ghost" class="justify-start" onPress={press}><Text>Armor</Text></Button>,
      <Button variant="ghost" class="justify-start" onPress={press}><Text>Consumables</Text></Button>,
    ],
  },
};
