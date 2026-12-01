import { Portal, Scroll, Show, Text, View, apiEvent, createFocusTrap, definePrimitive, packClass, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import { IconButton } from "./icon-button";

export type DialogSize = "sm" | "md" | "lg" | "full";

const SIZE_CLASS: Record<DialogSize, string> = {
  sm: "w-pane-xs",
  md: "w-pane-sm",
  lg: "w-pane-md",
  full: "w-full max-w-pane-xl",
};

export interface DialogOptions {
  /** Shown or not. The game owns it: Escape, `back` or a press on the scrim reports `onClose`, and the game hides it. */
  open: boolean;
  /** A press on the scrim and `back` close it (default true); a dialog that must be answered sets false. */
  dismissible?: boolean | undefined;
  onClose?: ((e: UiEvent) => void) | undefined;
}

/**
 * The modal layer's primitive (ui-sdk's dialog and modal layer), which
 * `Dialog` and `Sheet` dress: `Root` (fills its parent, present while
 * `open`; a focus trap), `Scrim` (a press on it closes, dressed by
 * `Modal.scrim` / `Dialog.scrim`) and `Panel` (what it holds).
 */
export const ModalPrimitive = definePrimitive({
  name: "Modal",
  options: { open: "boolean", dismissible: "boolean", onClose: "callback" },
  state: (o: DialogOptions) => ({ open: o.open === true }),
  sync: (o) => ({ open: o.open === true }),
  api: (ctx) => {
    const dismiss = (e: UiEvent) => {
      if (ctx.options().dismissible !== false) ctx.options().onClose?.(e);
    };
    return { dismiss, ...createFocusTrap({ active: () => ctx.store().open, onBack: dismiss }), close: () => ctx.options().onClose?.(apiEvent(ctx.world, "close")) };
  },
  slots: (slot) => ({
    root: slot({ class: "@Layout.overlay flex-col pointer-events-auto", present: (s) => s.open, use: (api) => [api.trap] }),
    scrim: slot({
      class: `transition-opacity duration-fast ease-out starting:opacity-0 exit:opacity-0 exit:duration-instant ${packClass("Dialog", "scrim")}`,
      attrs: () => ({ tabIndex: -1 }),
      press: (e, c) => c.api.dismiss(e),
    }),
    panel: slot({ attrs: () => ({ sound: "open", exitSound: "close" }) }),
  }),
  agent: { actions: ["close"] },
});

export interface DialogProps extends DialogOptions {
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** Its heading, which screen readers name it by. */
  title?: string | undefined;
  /** What it says under the heading. */
  description?: string | undefined;
  /** Panel width preset: `sm`, `md` (default), `lg`, or `full`. */
  size?: DialogSize | undefined;
  /** Show top-end close IconButton (defaults true when `dismissible !== false`). */
  showClose?: boolean | undefined;
  /** Classes after the modal layer's own, on its root. */
  class?: string | undefined;
  /** Extra classes applied directly to the dialog panel (`Dialog.frame`). */
  panelClass?: string | undefined;
  /** An explicit alert dialog (for example Confirm). */
  role?: "dialog" | "alertdialog" | undefined;
  /** The buttons, in a row at its foot. */
  actions?: any;
  /** What it holds between its header and its buttons (scrolls independently of header/footer). */
  children?: any;
}

/**
 * A dialog over a translucent blurred scrim, mounted on the `modal` `<Portal>`
 * ONLY while open. Header (title, description, close button) and footer actions
 * stay pinned outside the scrollable body so headers never scroll away.
 */
export function Dialog(props: DialogProps): UiChild {
  const canClose = () => props.dismissible !== false && props.showClose !== false;
  const hasHeader = () => Boolean(props.title || props.description || canClose());
  return (
    <Show when={props.open}>
      <Portal layer="modal">
        <ModalPrimitive.Root open={props.open} dismissible={props.dismissible} onClose={props.onClose} id={props.id} class={`p-safe-4 ${props.class ?? ""}`}>
          <ModalPrimitive.Scrim />
          <ModalPrimitive.Panel
            role={props.role ?? (props.actions && !props.children ? "alertdialog" : "dialog")}
            label={props.title}
            description={props.description}
            class={`${packClass("Dialog", "frame")} ${packClass("Modal", "frame")} ${SIZE_CLASS[props.size ?? "md"]} @Layout.pane max-w-full max-h-full overflow-hidden ${props.panelClass ?? ""}`}
          >
            <Show when={hasHeader()}>
              <View class={`flex-row items-start justify-between gap-md @Layout.content ${packClass("Dialog", "header")}`}>
                <View class="flex-col @Layout.viewport min-w-0 gap-xs">
                  <Show when={props.title}>
                    <Text class={packClass("Dialog", "title")} role="heading" level={2}>{props.title}</Text>
                  </Show>
                  <Show when={props.description}>
                    <Text class={packClass("Dialog", "body")}>{props.description}</Text>
                  </Show>
                </View>
                <Show when={canClose()}>
                  <IconButton
                    variant="ghost-muted"
                    size="sm"
                    icon="close"
                    label="Close"
                    class={`@Layout.content ${packClass("Dialog", "close")}`}
                    onPress={(e) => props.onClose?.(e)}
                  />
                </Show>
              </View>
            </Show>
            <Show when={props.children !== undefined}>
              <Scroll class="@Layout.fill min-h-0 mask-scroll-y" contentClass="gap-md">
                {props.children}
              </Scroll>
            </Show>
            <Show when={props.actions !== undefined}>
              <View class={`${packClass("Dialog", "actions")} @Layout.content`}>{props.actions}</View>
            </Show>
          </ModalPrimitive.Panel>
        </ModalPrimitive.Root>
      </Portal>
    </Show>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<DialogProps>> = {
  default: {
    open: true,
    title: "Leave the match?",
    description: "Your team plays on without you, and the match counts as a loss.",
    onClose: press,
    actions: () => [
      <Button variant="ghost-muted" onPress={press}><Text>Stay</Text></Button>,
      <Button variant="danger" autofocus onPress={press}><Text>Leave</Text></Button>,
    ],
  },
  large: {
    open: true,
    size: "lg",
    title: "Patch Notes",
    description: "Highlights from version 2.4.",
    onClose: press,
    children: () => [
      <Text>Balanced elemental skill cooldowns and updated arena lighting.</Text>,
      <Text class="text-fg-muted">Added new tournament rewards and improved gamepad navigation.</Text>,
    ],
    actions: () => <Button variant="primary" autofocus onPress={press}><Text>Got it</Text></Button>,
  },
};
