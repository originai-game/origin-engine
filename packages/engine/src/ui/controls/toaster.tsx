import {
  For,
  Icon,
  Portal,
  Show,
  Text,
  View,
  createEffect,
  untrack,
  useClock,
  type ToastQueue,
  type UiChild,
} from "@origingame/engine/ui";
import { SafeFrame } from "../layout/safe-frame";
import { Button } from "./button";

/** Corner or edge position where `Toaster` stacks active notifications. */
export type ToasterPosition =
  | "top-start"
  | "top-center"
  | "top-end"
  | "bottom-start"
  | "bottom-center"
  | "bottom-end";

/** Props accepted by `Toaster`. */
export interface ToasterProps {
  /** Reactive toast queue created by `createToastQueue`. */
  queue: ToastQueue;
  /** Screen corner or edge where toasts stack (default `"bottom-end"`). */
  position?: ToasterPosition | undefined;
  /** Accessible label read by screen readers and probes for the toast region. */
  label?: string | undefined;
  /** Shows a dismiss close button on each toast (default `true`). */
  dismissible?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the toast stack container. */
  class?: string | undefined;
  /** Additional Tailwind classes applied to each toast card. */
  itemClass?: string | undefined;
  /** Additional Tailwind classes applied to each toast title. */
  titleClass?: string | undefined;
  /** Additional Tailwind classes applied to each toast description. */
  descriptionClass?: string | undefined;
}

const POSITION_CLASS: Record<ToasterPosition, string> = {
  "top-start": "items-start justify-start",
  "top-center": "items-center justify-start",
  "top-end": "items-end justify-start",
  "bottom-start": "items-start justify-end",
  "bottom-center": "items-center justify-end",
  "bottom-end": "items-end justify-end",
};

const TONE_ACCENT: Record<string, string> = {
  info: "border-s-2 border-s-info/80",
  success: "border-s-2 border-s-success/80",
  warning: "border-s-2 border-s-warn/80",
  error: "border-s-2 border-s-danger/80",
};

/**
 * Deterministic toast notification host backed by `createToastQueue` with hover pause and zero idle tick work.
 *
 * Also known as: notification, toast, achievement popup, pickup notice, message feed, kill feed, banner notice
 */
export function Toaster(props: ToasterProps): UiChild {
  const clock = useClock();

  const now = () => {
    const c = untrack(clock);
    return c.tick * c.dt;
  };

  // Subscribe to deterministic clock ticks ONLY while at least one toast is active.
  createEffect(() => {
    if (props.queue.items().length === 0) return;
    const c = clock();
    untrack(() => props.queue.tick(c.tick * c.dt));
  });

  const pos = () => props.position ?? "bottom-end";

  return (
    <Show when={props.queue.items().length > 0}>
      <Portal layer="toast">
        <SafeFrame class={`flex-col p-5 pointer-events-none ${POSITION_CLASS[pos()]}`}>
          <View
            role="region"
            live="polite"
            label={props.label ?? "Notifications"}
            class={`flex-col gap-2 w-80 max-w-full pointer-events-none ${props.class ?? ""}`}
          >
            <For each={props.queue.items()} key={(item) => item.id}>
              {(item) => (
                <View
                  role="status"
                  data-tone={item().tone ?? "info"}
                  onPointerEnter={() => props.queue.pause(item().id, now())}
                  onPointerLeave={() => props.queue.resume(item().id, now())}
                  class={`flex-row items-start gap-3 px-3.5 py-2.5 rounded-control backdrop-blur-md backdrop-saturate-150 bg-layer-1/92 border border-tint/15 surface-rim shadow-overlay text-fg pointer-events-auto transition duration-150 ease-out starting:opacity-0 starting:translate-y-2 exit:opacity-0 exit:translate-y-2 ${
                    TONE_ACCENT[item().tone ?? ""] ?? ""
                  } ${props.itemClass ?? ""}`}
                >
                  <View class="flex-1 min-w-0 flex-col gap-0.5">
                    <Text class={`text-sm font-semibold text-fg-strong ${props.titleClass ?? ""}`}>
                      {item().title}
                    </Text>
                    <Show when={item().description}>
                      <Text class={`text-xs text-fg-muted leading-snug ${props.descriptionClass ?? ""}`}>
                        {item().description}
                      </Text>
                    </Show>
                  </View>
                  <Show when={item().action && item().onAction}>
                    <Button
                      variant="outline"
                      size="sm"
                      class="min-h-0 px-2 py-1 text-xs shrink-0"
                      onPress={() => {
                        item().onAction?.();
                        props.queue.dismiss(item().id);
                      }}
                    >
                      {item().action}
                    </Button>
                  </Show>
                  <Show when={props.dismissible !== false}>
                    <Button
                      variant="ghost-muted"
                      size="sm"
                      label="Dismiss"
                      class="min-h-0 p-1 shrink-0"
                      onPress={() => props.queue.dismiss(item().id)}
                    >
                      <Icon name="close" class="size-3.5" />
                    </Button>
                  </Show>
                </View>
              )}
            </For>
          </View>
        </SafeFrame>
      </Portal>
    </Show>
  );
}
