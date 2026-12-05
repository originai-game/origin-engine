import type { Texture } from "@origingame/engine";
import { For, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Notification, NotificationStack } from "../components/base/notification";

export { NotificationPrimitive as ToastPrimitive } from "../components/base/notification";

export type ToastTone = "neutral" | "info" | "success" | "warn" | "danger" | "legendary";

export interface ToastItem {
  /** Its key: a notification keeps its node while it stays in the list. */
  id: string;
  /** What happened (Achievement unlocked: First Blood). */
  title: string;
  /** A short display word over the title (ACHIEVEMENT, FRIEND, SAVED). */
  kicker?: string | undefined;
  /** A second, quieter line. */
  description?: string | undefined;
  /** Its colour, the medallion's ink and the banner's rim: `neutral`, `info` (the default), `success`, `warn`, `danger` or `legendary` (a reward's gold). */
  tone?: ToastTone | undefined;
  /** The atlas icon in its medallion; by default the tone's (check, alert, star …). */
  glyph?: string | undefined;
  /** A picture in its medallion instead of the glyph (an achievement's art, a friend's portrait); 0 or absent: the glyph. */
  icon?: Texture | 0 | undefined;
  /** It is leaving: it slides back out. Default false. */
  leaving?: boolean | undefined;
}

export interface ToastStackOptions {
  /** The notifications shown, newest last. The game owns the list and its timing (`createToastQueue` keeps both by the world's clock): it drops one after its time, or when `onDismiss` reports a swipe or a press on it. */
  toasts: readonly ToastItem[];
  /** The player swiped a notification away (any way but down) or pressed it: the event and its id; the game drops it from `toasts`. Without it, the player cannot dismiss one. */
  onDismiss?: ((e: UiEvent, id: string) => void) | undefined;
}

export interface ToastStackProps extends ToastStackOptions {
  /** Classes of the document that uses it, on the stack. */
  class?: string | undefined;
}

const GLYPH: Record<ToastTone, string> = { neutral: "star", info: "star", success: "check", warn: "bolt", danger: "close", legendary: "trophy" };

/**
 * Tells the player that something happened (an achievement, a friend online, a save, a lost connection) with banners that slide in, given the list the game keeps.
 * A game's notification banners (`ToastStack`), stacked at the top trailing
 * corner: each a bevelled plate led by an octagon medallion in its tone
 * (its glyph or picture), a display kicker, its title and a line, sliding
 * in from the edge with the pack's `notify` sound and sliding back out
 * (`Notification.frame.toast`, `.socket.toast`, `.title.toast`). A game
 * puts it on the `toast` layer and owns the timing; a sideways or upward
 * swipe and a press on a notification report its id to `onDismiss`.
 *
 * Also known as: toasts, notifications, snackbar, achievement popup, alerts, notification banner.
 */
export function ToastStack(props: ToastStackProps): UiChild {
  return (
    <NotificationStack toasts={props.toasts} onDismiss={props.onDismiss} align="end" class={props.class}>
      <For each={props.toasts} key={(t) => t.id}>
        {(t) => (
          <Notification
            id={t().id} kicker={t().kicker} title={t().title} description={t().description}
            tone={t().tone ?? "info"} icon={t().icon} glyph={t().glyph ?? GLYPH[t().tone ?? "info"]}
            leaving={t().leaving} sound="notify"
            dismissal={props.onDismiss ? "press" : "none"}
            onDismiss={props.onDismiss ? (e: UiEvent) => props.onDismiss?.(e, t().id) : undefined}
          />
        )}
      </For>
    </NotificationStack>
  );
}

export const fixtures: Record<string, Partial<ToastStackProps>> = {
  default: {
    toasts: [
      { id: "a", kicker: "Achievement", title: "First Blood", description: "Win your first ranked match.", tone: "legendary" },
      { id: "b", kicker: "Friend", title: "Mira_the_Bold is online", description: "Party up from the social menu.", tone: "info", glyph: "person" },
      { id: "c", kicker: "Saved", title: "Progress saved", description: "Chapter 3 · The Ash Wastes", tone: "success" },
      { id: "d", kicker: "Connection", title: "Connection lost", description: "Retrying in 5 s…", tone: "danger" },
    ],
  },
  single: {
    toasts: [{ id: "lvl", kicker: "Level up", title: "Level 24 reached", description: "+2 skill points", tone: "legendary", glyph: "crown" }],
  },
};
