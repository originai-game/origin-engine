import { Portal, Scroll, Show, Text, View, apiEvent, createFocusTrap, definePrimitive, packClass, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";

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
 * `open`; a focus trap, so Tab, the arrows and the d-pad stay inside, screen
 * readers see only it, and `back` reaches `onClose`; traps nest, and the
 * focus returns where it was when it goes), `Scrim` (a press on it closes,
 * dressed by `Modal.scrim`) and `Panel` (what it holds, dressed by the
 * component's own frame: `Dialog.frame` with `Modal.frame`'s pop, or
 * `Sheet.frame`).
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
    root: slot({ class: "@Layout.overlay flex-col", present: (s) => s.open, use: (api) => [api.trap] }),
    scrim: slot({ attrs: () => ({ tabIndex: -1 }), press: (e, c) => c.api.dismiss(e) }),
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
  /** Classes after the modal layer's own, on its root. Restyle the panel through Dialog.frame. */
  class?: string | undefined;
  /** An explicit alert dialog (for example Confirm). */
  role?: "dialog" | "alertdialog" | undefined;
  /** The buttons, in a row at its foot. */
  actions?: any;
  /** What it holds between its text and its buttons. */
  children?: any;
}

/**
 * A dialog over a scrim (NSH base's `Dialog`; an alert dialog is one with
 * buttons and no other content), the `ModalPrimitive`: it pops in by
 * `Modal.frame` over `Modal.scrim`. The pack draws its panel
 * (`Dialog.frame`), heading (`Dialog.title`), text (`Dialog.body`) and
 * button row (`Dialog.actions`). It fills its parent, so a game puts it on
 * the `modal` layer or over the screen it covers.
 */
export function Dialog(props: DialogProps): UiChild {
  return (
    <Portal layer="modal">
    <ModalPrimitive.Root open={props.open} dismissible={props.dismissible} onClose={props.onClose} id={props.id} class={`p-safe-4 ${props.class ?? ""}`}>
      <ModalPrimitive.Scrim />
      <ModalPrimitive.Panel
        role={props.role ?? (props.actions && !props.children ? "alertdialog" : "dialog")}
        label={props.title}
        description={props.description}
        class={`${packClass("Dialog", "frame")} ${packClass("Modal", "frame")} @Layout.pane max-w-full max-h-full overflow-hidden`}
      >
        <Scroll contentClass="gap-3">
          <Show when={props.title}>
            <Text class={packClass("Dialog", "title")} role="heading" level={2}>{props.title}</Text>
          </Show>
          <Show when={props.description}>
            <Text class={packClass("Dialog", "body")}>{props.description}</Text>
          </Show>
          {props.children}
        </Scroll>
        <Show when={props.actions}>
          <View class={`${packClass("Dialog", "actions")} @Layout.content`}>{props.actions}</View>
        </Show>
      </ModalPrimitive.Panel>
    </ModalPrimitive.Root>
    </Portal>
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
};
