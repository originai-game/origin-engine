import { Icon, Portal, Scroll, Show, Text, View, apiEvent, createFocusTrap, definePrimitive, packClass, t, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button, type ButtonVariant } from "./button";
import { HintBar, type HintEntry } from "./hint-bar";
import { IconButton } from "./icon-button";
import "./dialog.en.strings.ts";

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
  /** The player asked to close it: Escape, `back` or a press on the scrim (only while `dismissible`), its close button, or an agent's `close`. The game sets `open` false. */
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
  /** Optional emblem, crest, or warning medallion at the top of its body, over the description. */
  emblem?: UiChild | (() => UiChild) | undefined;
  /** Its heading, which screen readers name it by; empty or absent: none. */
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
  /** `dialog` or `alertdialog` (for example Confirm). Absent: `alertdialog` when it has buttons and no `children`, else `dialog`. */
  role?: "dialog" | "alertdialog" | undefined;
  /** Optional hold-to-confirm duration in seconds for a built-in confirm button (`onConfirm`); above 0 it adds that button even without `onConfirm`. */
  confirmHold?: number | undefined;
  /** Label for the built-in confirm button when `confirmHold` or `onConfirm` is provided (default `"Confirm"`). */
  confirmLabel?: string | undefined;
  /** Visual variant for the built-in confirm button (default `"danger"` when `confirmHold` is set, else `"primary"`). */
  confirmVariant?: ButtonVariant | undefined;
  /** Fires when the built-in confirm / hold-to-confirm button completes. */
  onConfirm?: ((e: UiEvent) => void) | undefined;
  /** Input hints in a strip under its foot (`HintBar`). */
  hints?: ReadonlyArray<HintEntry> | undefined;
  /** The buttons, at the end of its foot. */
  actions?: any;
  /** What it holds between its band and its foot, under the description; it scrolls while they stay. */
  children?: any;
}

/**
 * Asks the player to read or answer something before play goes on, given a title, a description, content and buttons; nothing behind it takes input while `open`.
 * A window over a translucent blurred scrim, mounted on the `modal` `<Portal>`
 * ONLY while open: its title on a band, then an optional `emblem`, the
 * description and its content, then a foot with its buttons at the end
 * (`confirmHold` adds a hold-to-confirm one) and, under it, its `hints`.
 * The built-in confirm button takes the focus when there are no `actions`.
 *
 * Also known as: modal, popup, confirm dialog, alert, message box, prompt, window.
 */
export function Dialog(props: DialogProps): UiChild {
  const canClose = () => props.dismissible !== false && props.showClose !== false;
  const hasHeader = () => Boolean(props.title || canClose());
  const hasHints = () => Boolean(props.hints && props.hints.length > 0);
  const hasConfirmButton = () => Boolean((props.confirmHold ?? 0) > 0 || props.onConfirm);
  const renderEmblem = () => (typeof props.emblem === "function" ? props.emblem() : props.emblem);
  return (
    <Show when={props.open}>
      <Portal layer="modal">
        <ModalPrimitive.Root open={props.open} dismissible={props.dismissible} onClose={props.onClose} id={props.id} class={`p-safe-4 ${props.class ?? ""}`}>
          <ModalPrimitive.Scrim />
          <ModalPrimitive.Panel
            role={props.role ?? ((props.actions || hasConfirmButton()) && !props.children ? "alertdialog" : "dialog")}
            label={props.title}
            description={props.description}
            class={`${packClass("Dialog", "frame")} ${packClass("Modal", "frame")} ${SIZE_CLASS[props.size ?? "md"]} @Layout.pane max-w-full max-h-full overflow-hidden ${props.panelClass ?? ""}`}
          >
            <Show when={hasHeader()}>
              <View class={`@Layout.content ${packClass("Dialog", "header")}`}>
                <Show when={props.title}>
                  <Text class={`@Layout.viewport min-w-0 ${packClass("Dialog", "title")}`} role="heading" level={2}>{props.title}</Text>
                </Show>
                <Show when={canClose()}>
                  <IconButton
                    variant="ghost-muted"
                    size="sm"
                    icon="close"
                    label={t("control.dialog.close")}
                    class={`@Layout.content ms-auto ${packClass("Dialog", "close")}`}
                    onPress={(e) => props.onClose?.(e)}
                  />
                </Show>
              </View>
            </Show>
            <Show when={props.emblem !== undefined || props.description || props.children !== undefined}>
              <View class={`@Layout.fill min-h-0 ${packClass("Dialog", "content")}`}>
                <Show when={props.emblem !== undefined}>
                  <View class="@Layout.content flex-row items-center justify-center">
                    {renderEmblem()}
                  </View>
                </Show>
                <Show when={props.description}>
                  <Text class={`@Layout.content ${packClass("Dialog", "body")}`}>{props.description}</Text>
                </Show>
                <Show when={props.children !== undefined}>
                  <Scroll class="@Layout.fill min-h-0 mask-scroll-y" contentClass="gap-md">
                    {props.children}
                  </Scroll>
                </Show>
              </View>
            </Show>
            <Show when={props.actions !== undefined || hasConfirmButton()}>
              <View class={`@Layout.content ${packClass("Dialog", "actions")}`}>
                <View class="@Layout.fill" />
                {props.actions}
                <Show when={hasConfirmButton()}>
                  <Button
                    variant={props.confirmVariant ?? ((props.confirmHold ?? 0) > 0 ? "danger" : "primary")}
                    hold={props.confirmHold}
                    autofocus={props.actions === undefined}
                    onPress={(e) => props.onConfirm?.(e)}
                  >
                    {props.confirmLabel ?? t("control.dialog.confirm")}
                  </Button>
                </Show>
              </View>
            </Show>
            <Show when={hasHints()}>
              <View class={`@Layout.content justify-center ${packClass("Dialog", "actions")}`}>
                <HintBar hints={props.hints!} />
              </View>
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
  destructive: {
    open: true,
    emblem: () => (
      <View class="relative size-xl items-center justify-center">
        <View class={`absolute inset-1/6 ${packClass("ErrorState", "icon-well")}`} />
        <Icon name="alert" class={`relative size-1/2 ${packClass("ErrorState", "icon")}`} />
      </View>
    ),
    title: "Dismantle Relic?",
    description: "Hold to permanently destroy Sunfire Blade and recover 400 Aether Shards.",
    confirmHold: 1.5,
    confirmLabel: "Hold to Dismantle",
    onConfirm: press,
    onClose: press,
    actions: () => <Button variant="ghost-muted" onPress={press}><Text>Cancel</Text></Button>,
    hints: [{ action: "confirm", label: "Hold Confirm" }, { action: "back", label: "Cancel" }],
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
