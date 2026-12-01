import { Portal, Scroll, Show, Text, View, packClass, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import { ModalPrimitive } from "./dialog";

export interface SheetProps {
  /** Shown or not. The game owns it: Escape, `back`, a press on the scrim or a swipe down reports `onClose`. */
  open: boolean;
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** What screen readers call it. */
  label?: string | undefined;
  /** The handle at its top (default true). */
  grabber?: boolean | undefined;
  /** A press on the scrim, `back`, or a swipe down closes it (default true). */
  dismissible?: boolean | undefined;
  /** Classes after the modal layer's own, on its root. Restyle the panel through Sheet.frame. */
  class?: string | undefined;
  onClose?: ((e: UiEvent) => void) | undefined;
  /** What sits at its foot, under its content (the main action). */
  footer?: any;
  children?: any;
}

/**
 * A panel that rises from the bottom of the screen over a scrim (NSH
 * base's `Sheet`, the phone's form of a menu or a picker), the
 * `ModalPrimitive`'s modal layer with a swipe down that closes it. The
 * pack draws its panel (`Sheet.frame`, which slides in and out) and its
 * handle (`Sheet.grabber`). It fills its parent, so a game puts it on the
 * `modal` layer.
 */
export function Sheet(props: SheetProps): UiChild {
  return (
    <Portal layer="modal">
    <ModalPrimitive.Root open={props.open} dismissible={props.dismissible} onClose={props.onClose} id={props.id} class={`pt-safe ${props.class ?? ""}`}>
      <ModalPrimitive.Scrim />
      <ModalPrimitive.Panel
        role="dialog"
        label={props.label}
        class={`${packClass("Sheet", "frame")} @Layout.pane max-h-full overflow-hidden`}
        onSwipe={(e: UiEvent) => {
          if (e.key === "down" && props.dismissible !== false) props.onClose?.(e);
        }}
      >
        <Show when={props.grabber !== false}>
          <View class={`${packClass("Sheet", "grabber")} @Layout.content`} />
        </Show>
        <Scroll contentClass="gap-md">{props.children}</Scroll>
        <Show when={props.footer}>
          <View class="@Layout.content">{props.footer}</View>
        </Show>
      </ModalPrimitive.Panel>
    </ModalPrimitive.Root>
    </Portal>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<SheetProps>> = {
  default: {
    open: true,
    label: "Sort by",
    onClose: press,
    children: () => [
      <Text class="text-lg font-bold">Sort by</Text>,
      <Button variant="ghost" class="justify-start" onPress={press}><Text>Rarity</Text></Button>,
      <Button variant="ghost" class="justify-start" onPress={press}><Text>Power</Text></Button>,
      <Button variant="ghost" class="justify-start" onPress={press}><Text>Newest</Text></Button>,
    ],
    footer: () => <Button variant="primary" onPress={press}><Text>Done</Text></Button>,
  },
};
