import { For, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Notification, NotificationStack } from "../components/base/notification";

export { NotificationPrimitive as ToastPrimitive } from "../components/base/notification";

export interface ToastItem {
  /** Its key: a toast keeps its node while it stays in the list. */
  id: string;
  /** What it says. */
  title: string;
  /** A second, quieter line. */
  description?: string | undefined;
  /** Its tone: plain, `success` or `danger` (the shared Notification border and ink slots). */
  tone?: "success" | "danger" | undefined;
}

export interface ToastStackOptions {
  /** The toasts shown, newest last. The game owns the list and its timing (`createToastQueue` keeps both by the world's clock): it drops a toast after its time, or when `onDismiss` reports a swipe or the dismiss button. */
  toasts: readonly ToastItem[];
  onDismiss?: ((e: UiEvent, id: string) => void) | undefined;
}

export interface ToastStackProps extends ToastStackOptions {
  /** Classes of the document that uses it, on the stack. */
  class?: string | undefined;
}

/**
 * Short messages that come and go at the top of the screen (NSH base's
 * `ToastStack` and `Toast`), using the shared Notification primitive and
 * keyed cards. Notification.frame.toast owns entry/exit presentation;
 * Notification border and ink slots express tone. Toast.stack clears all
 * safe edges around one bounded scroll document. A game puts it on the
 * `toast` layer. Timing remains game-owned; sideways/up swipes and the
 * optional close button report the toast id to onDismiss.
 */
export function ToastStack(props: ToastStackProps): UiChild {
  return (
    <NotificationStack toasts={props.toasts} onDismiss={props.onDismiss} class={props.class}>
      <For each={props.toasts} key={(t) => t.id}>
        {(t) => (
          <Notification
            id={t().id} title={t().title} description={t().description} tone={t().tone}
            glyph={t().tone === "danger" ? "alert" : t().tone === "success" ? "check" : undefined}
            dismissal={props.onDismiss ? "close" : "none"}
          />
        )}
      </For>
    </NotificationStack>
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
