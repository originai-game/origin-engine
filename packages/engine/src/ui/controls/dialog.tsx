import { Icon, Portal, Scroll, Show, Text, View, apiEvent, createFocusTrap, definePrimitive, t, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button, type ButtonVariant } from "./button";
import { InputGlyph } from "./input-glyph";
import "./dialog.en.strings.ts";

export type DialogSize = "sm" | "md" | "lg" | "full";

export interface DialogHint {
  /** Input action name whose active device glyph is rendered. */
  action?: string | undefined;
  /** Fallback literal key cap text when no input action is bound. */
  keyLabel?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label: string;
}

const SIZE_CLASS: Record<DialogSize, string> = {
  sm: "w-[360px]",
  md: "w-[480px]",
  lg: "w-[640px]",
  full: "w-full max-w-[920px]",
};

export interface DialogOptions {
  open: boolean;
  dismissible?: boolean | undefined;
  onClose?: ((e: UiEvent) => void) | undefined;
}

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
    root: slot({ class: "absolute inset-0 flex-col items-center justify-center pointer-events-auto", present: (s) => s.open, use: (api) => [api.trap] }),
    scrim: slot({
      class: "absolute inset-0 bg-black/65 backdrop-blur-sm transition-opacity duration-150 ease-out starting:opacity-0 exit:opacity-0",
      attrs: () => ({ tabIndex: -1 }),
      press: (e, c) => c.api.dismiss(e),
    }),
    panel: slot({
      class: "relative flex-col rounded-lg backdrop-blur-md backdrop-saturate-150 bg-zinc-950/90 border border-white/15 surface-rim shadow-overlay text-zinc-100 transition duration-200 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:scale-95",
      attrs: () => ({ sound: "open", exitSound: "close" }),
    }),
  }),
  agent: { actions: ["close"] },
});

export interface DialogProps extends DialogOptions {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Optional emblem or icon element shown above the title. */
  emblem?: UiChild | (() => UiChild) | undefined;
  /** Heading text displayed at the top of the control. */
  title?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** Control size token (`sm`, `md`, `lg`). */
  size?: DialogSize | undefined;
  /** Shows a close button in the header. */
  showClose?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes for the dialog panel container. */
  panelClass?: string | undefined;
  /** Explicit ARIA role override. */
  role?: "dialog" | "alertdialog" | undefined;
  /** Hold duration in seconds required to confirm destructive actions. */
  confirmHold?: number | undefined;
  /** Label for the primary confirmation button. */
  confirmLabel?: string | undefined;
  /** Visual variant for the confirmation button. */
  confirmVariant?: ButtonVariant | undefined;
  /** Fired when the primary confirmation action completes. */
  onConfirm?: ((e: UiEvent) => void) | undefined;
  /** Optional footer input hint badges. */
  hints?: ReadonlyArray<DialogHint> | undefined;
  /** Custom footer action buttons. */
  actions?: any;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/** Modal dialog overlay with backdrop blur, focus trap, and optional confirm-hold button. */
export function Dialog(props: DialogProps): UiChild {
  const canClose = () => props.dismissible !== false && props.showClose !== false;
  const hasHeader = () => Boolean(props.title || canClose());
  const hasHints = () => Boolean(props.hints && props.hints.length > 0);
  const hasConfirmButton = () => Boolean((props.confirmHold ?? 0) > 0 || props.onConfirm);
  return (
    <Show when={props.open}>
      {() => {
        // Evaluate slot getters once per mount to avoid leaking orphaned UiNodes.
        const body = props.children;
        const footerActions = props.actions;
        const emblemNode = typeof props.emblem === "function" ? props.emblem() : props.emblem;
        const hasBody = body !== undefined && body !== null && body !== false;
        const hasActions = footerActions !== undefined && footerActions !== null && footerActions !== false;
        const hasEmblem = emblemNode !== undefined && emblemNode !== null && emblemNode !== false;
        return (
          <Portal layer="modal">
            <ModalPrimitive.Root open={props.open} dismissible={props.dismissible} onClose={props.onClose} id={props.id} class={`p-6 ${props.class ?? ""}`}>
              <ModalPrimitive.Scrim />
              <ModalPrimitive.Panel
                role={props.role ?? ((hasActions || hasConfirmButton()) && !hasBody ? "alertdialog" : "dialog")}
                label={props.title}
                description={props.description}
                class={`${SIZE_CLASS[props.size ?? "md"]} max-w-full max-h-full overflow-hidden ${props.panelClass ?? ""}`}
              >
                <Show when={hasHeader()}>
                  <View class="flex-none flex-row items-center gap-3 px-6 py-4 border-b border-white/10">
                    <Show when={props.title}>
                      <Text class="flex-1 min-w-0 text-lg font-semibold tracking-wide text-zinc-50" role="heading" level={2}>{props.title}</Text>
                    </Show>
                    <Show when={canClose()}>
                      <Button
                        variant="ghost-muted"
                        size="sm"
                        label={t("control.dialog.close")}
                        class="flex-none ms-auto px-2"
                        onPress={(e) => props.onClose?.(e)}
                      >
                        <Icon name="close" class="size-4" />
                      </Button>
                    </Show>
                  </View>
                </Show>
                <Show when={hasEmblem || props.description || hasBody}>
                  <View class="flex-1 min-h-0 flex-col gap-3 px-6 py-5">
                    <Show when={hasEmblem}>
                      <View class="flex-none flex-row items-center justify-center">
                        {emblemNode}
                      </View>
                    </Show>
                    <Show when={props.description}>
                      <Text class="flex-none text-sm leading-relaxed text-zinc-300">{props.description}</Text>
                    </Show>
                    <Show when={hasBody}>
                      <Scroll class="flex-1 min-h-0" contentClass="gap-3">
                        {body}
                      </Scroll>
                    </Show>
                  </View>
                </Show>
                <Show when={hasActions || hasConfirmButton()}>
                  <View class="flex-none flex-row items-center gap-2.5 px-6 py-4 border-t border-white/10">
                    <View class="flex-1" />
                    {footerActions}
                    <Show when={hasConfirmButton()}>
                      <Button
                        variant={props.confirmVariant ?? ((props.confirmHold ?? 0) > 0 ? "danger" : "primary")}
                        hold={props.confirmHold}
                        autofocus={!hasActions}
                        onPress={(e) => props.onConfirm?.(e)}
                      >
                        {props.confirmLabel ?? t("control.dialog.confirm")}
                      </Button>
                    </Show>
                  </View>
                </Show>
                <Show when={hasHints()}>
                  <View class="flex-none flex-row items-center justify-center gap-5 px-6 py-2.5 bg-black/30 border-t border-white/5">
                    {props.hints!.map((h) => (
                      <View class="flex-row items-center gap-1.5">
                        <InputGlyph action={h.action} keyLabel={h.keyLabel} size="sm" variant="badge" />
                        <Text class="text-xs text-zinc-400">{h.label}</Text>
                      </View>
                    ))}
                  </View>
                </Show>
              </ModalPrimitive.Panel>
            </ModalPrimitive.Root>
          </Portal>
        );
      }}
    </Show>
  );
}
