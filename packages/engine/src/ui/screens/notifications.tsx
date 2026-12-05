import { For, type UiEvent } from "@origingame/engine/ui";
import { Notification, NotificationStack } from "../components/base/notification";

export interface NotificationsScreenProps {
  /** The game's own notifications, newest last, a keyed collection of { id, title, body, tone (info, success, warn, danger) }; the game removes one when it is read or times out. The toasts follow them. */
  items: ReadonlyArray<{ id: string; title: string; body: string; tone: string }>;
  /** The game's toasts, as its own keyed rows of { id, tone (info, success, warn, danger), text, leaving (its leave is playing): the game removes one when it leaves and a press dismisses it. */
  toasts?: ReadonlyArray<{ id: string; tone: string; text: string; leaving?: boolean }>;
  /** Fires when a notification's close is pressed, with the notification's `id` as the key. */
  onDismiss?: (e: UiEvent, key?: string) => void;
  /** Fires when a toast is pressed, with the toast's `id` as the key. */
  onDismissToast?: (e: UiEvent, key?: string) => void;
  /** Classes after the shared stack's own. */
  class?: string | undefined;
}

/**
 * Tells the player about events (an achievement, an invite, a warning) and
 * lets them dismiss each: given the game's notifications and short toasts.
 * The notification stack in the HUD's top-right corner. A notification is
 * a glass plate with two corners cut, a rail down its leading edge and a
 * wash from it in its tone, the tone's mark in an octagon socket, its
 * title in small capitals of the tone and its body in white, and a quiet
 * close. A toast is the compact form: its mark and its words on a plate
 * that slides back out when it leaves. Each tone has its own hue (warn an
 * amber well apart from gold). Under reduced motion they appear in place.
 * The mark follows the tone: success a check, warn a bolt, danger a cross,
 * any other tone a star.
 *
 * Also known as: toast, alert, popup message, achievement popup, notice, banner, message feed.
 */
export function NotificationsScreen(props: NotificationsScreenProps) {
  return (
    <NotificationStack align="end" class={props.class}>
      <For each={props.items} key={(item) => item.id}>
        {(n) => (
          <Notification
            id={n().id} presentation="notice" title={n().title} description={n().body}
            tone={n().tone} glyph={n().tone === "success" ? "check" : n().tone === "warn" ? "bolt" : n().tone === "danger" ? "close" : "star"}
            dismissal="close" dismissLabel={n().title} swipeDismiss={false} sound={false}
            onDismiss={(e) => props.onDismiss?.(e, n().id)}
          />
        )}
      </For>
      <For each={props.toasts} key={(item) => item.id}>
        {(t) => (
          <Notification
            id={t().id} presentation="compact" title={t().text} tone={t().tone}
            glyph={t().tone === "success" ? "check" : t().tone === "warn" ? "bolt" : t().tone === "danger" ? "close" : "star"}
            leaving={t().leaving} dismissal="press" swipeDismiss={false} sound={false}
            onDismiss={(e) => props.onDismissToast?.(e, t().id)}
          />
        )}
      </For>
    </NotificationStack>
  );
}

export const fixtures: Record<string, Partial<NotificationsScreenProps>> = {
  default: {"items":[{"id":"1","title":"Achievement unlocked","body":"First blood: defeat your first foe","tone":"success"},{"id":"2","title":"Party invite","body":"Mira Vell invited you to The Sunken Archive","tone":"info"},{"id":"3","title":"Storm warning","body":"The causeway floods in 2 minutes","tone":"warn"}],"toasts":[{"id":"t1","tone":"success","text":"Game saved"}]},
  toasts: {"items":[{"id":"1","title":"Connection lost","body":"Trying again in 5 s","tone":"danger"}],"toasts":[{"id":"t1","tone":"success","text":"Game saved"},{"id":"t2","tone":"warn","text":"Low battery"}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"dismiss":"Dismiss"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"notifications","layer":"toast"} as const;
