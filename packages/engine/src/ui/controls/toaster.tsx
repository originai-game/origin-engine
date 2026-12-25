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
  usePart,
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
  /** Show a dismiss action. Defaults to true for persistent notices. */
  dismissible?: boolean | undefined;
  /** The skin's part it is drawn with (default `toast`): its class and frame are a notice's plate, its pieces `title`, `text` and one by each tone (`info`, `success`, `warning`, `error`). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the toast stack container. */
  class?: string | undefined;
}

const POSITION_CLASS: Record<ToasterPosition, string> = {
  "top-start": "items-start justify-start",
  "top-center": "items-center justify-start",
  "top-end": "items-end justify-start",
  "bottom-start": "items-start justify-end",
  "bottom-center": "items-center justify-end",
  "bottom-end": "items-end justify-end",
};

/**
 * Deterministic toast notification host backed by `createToastQueue` with hover pause and zero idle tick work.
 *
 * Also known as: notification, toast, achievement popup, pickup notice, message feed, kill feed, banner notice
 */
export function Toaster(props: ToasterProps): UiChild {
  const look = usePart("toast", () => props.part);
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
                  frame={look().frame}
                  feedback={look().feedback}
                  onPointerEnter={() => props.queue.pause(item().id, now())}
                  onPointerLeave={() => props.queue.resume(item().id, now())}
                  class={`flex-row items-start gap-3 pointer-events-auto ${look().class} ${
                    look().piece(item().tone ?? "")
                  }`}
                >
                  <View class="flex-1 min-w-0 flex-col gap-0.5">
                    <Text class={`${look().piece("title")}`}>
                      {item().title}
                    </Text>
                    <Show when={item().description}>
                      <Text class={`${look().piece("text")}`}>
                        {item().description}
                      </Text>
                    </Show>
                  </View>
                  <Show when={item().action && item().onAction}>
                    <Button
                      part="button-quiet"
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
                  <Show when={props.dismissible ?? ((item().duration ?? 5) <= 0)}>
                    <Button
                      part="button-quiet"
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
