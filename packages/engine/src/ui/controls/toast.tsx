import { For, Icon, Show, Text, View, apiEvent, definePrimitive, type UiChild, type UiEvent } from "@origingame/engine/ui";

export interface ToastItem {
  /** Its key: a toast keeps its node while it stays in the list. */
  id: string;
  /** What it says. */
  title: string;
  /** A second, quieter line. */
  description?: string | undefined;
  /** Its tone: plain, `success` or `danger` (the pack's `Toast.frame.<tone>`). */
  tone?: "success" | "danger" | undefined;
}

export interface ToastStackOptions {
  /** The toasts shown, newest last. The game owns the list and its timing (`createToastQueue` keeps both by the world's clock): it drops a toast after its time, or when `onDismiss` reports a swipe or the dismiss button. */
  toasts: readonly ToastItem[];
  onDismiss?: ((e: UiEvent, id: string) => void) | undefined;
}

/**
 * The toast stack's primitive (ui-sdk's `toastPrimitive`): `Root` (the
 * region at the top of the screen, which passes presses through between
 * toasts), `Toast` (one toast, keyed by `id`: announced as it arrives, a
 * `status` or a danger one's `alert`; a swipe sideways or up dismisses it), `Mark` (a toned toast's
 * check or alert, so its tone is not hue alone) and `Close` (its dismiss button, keyed by the toast's `id`).
 */
export const ToastPrimitive = definePrimitive({
  name: "Toast",
  options: { toasts: "list", onDismiss: "callback" },
  state: (_o: ToastStackOptions) => ({}),
  api: (ctx) => {
    const dismiss = (id: string, e: UiEvent) => ctx.options().onDismiss?.(e, id);
    return {
      dismiss: (id: string) => dismiss(id, apiEvent(ctx.world, "dismiss")),
      on: dismiss,
    };
  },
  slots: (slot) => ({
    root: slot({ pack: "stack", class: "absolute inset-x-0 top-0" }),
    toast: slot<{ id: string; tone?: ToastItem["tone"] }>({
      pack: "frame",
      role: (_s, p) => (p.props.tone === "danger" ? "alert" : "status"),
      variant: (_s, p) => p.props.tone,
      variants: ["success", "danger"],
      attrs: () => ({ sound: "notify" }),
      on: {
        swipe: (e, c) => {
          if (e.key !== "down") c.api.on(c.key, e);
        },
      },
    }),
    mark: slot<{ tone?: ToastItem["tone"] }>({
      render: "icon",
      present: (_s, p) => p.props.tone !== undefined,
      variant: (_s, p) => p.props.tone,
      variants: ["success", "danger"],
      attrs: (_s, p) => ({ name: p.props.tone === "danger" ? "alert" : "check" }),
    }),
    close: slot<{ id: string }>({
      role: "button",
      focus: "self",
      class: "flex items-center justify-center size-8 shrink-0 rounded-control text-fg-muted hover:bg-hover hover:text-fg active:bg-pressed",
      attrs: () => ({ label: "Dismiss" }),
      press: (e, c) => c.api.on(c.key, e),
    }),
  }),
  agent: { actions: ["dismiss"] },
});

export interface ToastStackProps extends ToastStackOptions {
  /** Classes of the document that uses it, on the stack. */
  class?: string | undefined;
}

/**
 * Short messages that come and go at the top of the screen (NSH base's
 * `ToastStack` and `Toast`), the `ToastPrimitive` dressed by the pack:
 * each enters and leaves by `Toast.frame`, a toned one leads with its mark
 * (`Toast.mark`), and the stack (`Toast.stack`) clears the top safe area. A game puts it on the `toast` layer.
 */
export function ToastStack(props: ToastStackProps): UiChild {
  return (
    <ToastPrimitive.Root toasts={props.toasts} onDismiss={props.onDismiss} class={props.class}>
      <For each={props.toasts} key={(t) => t.id}>
        {(t) => (
          <ToastPrimitive.Toast id={t().id} tone={t().tone}>
            <ToastPrimitive.Mark tone={t().tone} />
            <View class="flex-col min-w-0 grow">
              <Text class="font-semibold truncate">{t().title}</Text>
              <Show when={t().description}>
                <Text class="text-sm text-fg-muted">{t().description}</Text>
              </Show>
            </View>
            <Show when={props.onDismiss}>
              <ToastPrimitive.Close id={t().id}>
                <Icon name="close" class="size-4" />
              </ToastPrimitive.Close>
            </Show>
          </ToastPrimitive.Toast>
        )}
      </For>
    </ToastPrimitive.Root>
  );
}

export const fixtures: Record<string, Partial<ToastStackProps>> = {
  default: {
    toasts: [
      { id: "a", title: "Saved", description: "Your progress is in the cloud.", tone: "success" },
      { id: "b", title: "Friend request from Mira" },
      { id: "c", title: "Connection lost", description: "Retrying…", tone: "danger" },
    ],
  },
};
