import {
  Icon, Image, Scroll, Show, Text, View, apiEvent, definePrimitive, packClass, t,
  type HostProps, type UiChild, type UiEvent,
} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import "./notification.en.strings.ts";

export interface NotificationItem {
  /** Its key: the id the stack's `onDismiss` reports for it. */
  id: string;
  /** What happened, the notification's main line. */
  title: string;
  /** A second, quieter line; empty omits it. */
  description?: string | undefined;
  /** neutral (default), info, success, warn, danger or legendary: the ink of its kicker, glyph and rail (legendary also gilds the emblem); a danger toast is announced as an alert. */
  tone?: string | undefined;
}

export interface NotificationStackOptions {
  /** The notifications the stack holds. */
  toasts: readonly NotificationItem[];
  /** Fires when one is swiped away or its close button pressed, with the event and its id. */
  onDismiss?: ((e: UiEvent, id: string) => void) | undefined;
  /** Stays in the parent's flow instead of overlaying. Default false. */
  inline?: boolean | undefined;
}

export type NotificationPresentation = "toast" | "notice" | "compact" | "banner" | "announcement";

/** The shared notification behavior. ToastPrimitive re-exports this primitive. */
export const NotificationPrimitive = definePrimitive({
  name: "Toast",
  options: { toasts: "list", onDismiss: "callback", inline: "boolean" },
  state: (_o: NotificationStackOptions) => ({}),
  api: (ctx) => {
    const dismiss = (id: string, e: UiEvent) => ctx.options().onDismiss?.(e, id);
    return {
      dismiss: (id: string) => dismiss(id, apiEvent(ctx.world, "dismiss")),
      on: dismiss,
    };
  },
  slots: (slot) => ({
    root: slot<{ inline?: boolean | undefined }>({
      pack: "stack",
      variant: (_s, p) => p.props.inline ? "inline" : undefined,
      variants: ["inline"],
    }),
    toast: slot<{
      id: string; tone?: string | undefined; presentation?: NotificationPresentation | undefined;
      soundCue?: HostProps["sound"] | false | undefined; swipeDismiss?: boolean | undefined;
      onDismiss?: ((e: UiEvent) => void) | undefined;
    }>({
      pack: "Notification.frame",
      role: (_s, p) => (p.props.presentation ?? "toast") === "toast" && p.props.tone === "danger" ? "alert" : "status",
      variant: (_s, p) => p.props.presentation ?? "toast",
      variants: ["toast", "notice", "compact", "banner", "announcement"],
      class: `@container/notification @Layout.content ${packClass("Notification", "motion")}`,
      attrs: (_s, p) => ({ sound: p.props.soundCue === false ? undefined : p.props.soundCue ?? "notify" }),
      on: {
        swipe: (e, c) => {
          if (c.props.swipeDismiss !== false && e.key !== "down") {
            if (c.props.onDismiss) c.props.onDismiss(e);
            else c.api.on(c.key, e);
          }
        },
      },
    }),
    mark: slot<{ tone?: string | undefined }>({
      pack: "Notification.mark",
      render: "icon",
      present: (_s, p) => p.props.tone !== undefined,
      class: (_s, p) => packClass("Notification", "ink", p.props.tone ?? "neutral"),
      attrs: (_s, p) => ({ name: p.props.tone === "danger" ? "alert" : "check" }),
    }),
    close: slot<{ id: string; onDismiss?: ((e: UiEvent) => void) | undefined }>({
      pack: "Notification.dismiss",
      role: "button",
      focus: "self",
      class: `focus-visible:@Focus.ring ${packClass("Notification", "dismiss-press")}`,
      attrs: () => ({ label: t("base.notification.dismiss") }),
      press: (e, c) => {
        if (c.props.onDismiss) c.props.onDismiss(e);
        else c.api.on(c.key, e);
      },
    }),
  }),
  agent: { actions: ["dismiss"] },
});

export interface NotificationStackProps {
  /** Inline stacks stay in their parent's flow; overlays clear every safe edge. */
  inline?: boolean | undefined;
  /** Where the notifications line up across the stack: center (default) or end. */
  align?: "center" | "end" | undefined;
  /** The notifications the children show, handed to the stack's primitive so it knows them by id. Default none. */
  toasts?: readonly NotificationItem[] | undefined;
  /** Fires when a child without its own `onDismiss` is swiped away or closed, with the event and that notification's id. */
  onDismiss?: ((e: UiEvent, id: string) => void) | undefined;
  /** The `Notification`s to show, in order. */
  children?: UiChild;
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
}

/**
 * Holds the game's notifications in one place, from `toasts` and the
 * `Notification`s given as children, and reports which one the player
 * dismissed. One bounded, scrollable document for every notification family.
 *
 * Also known as: toast stack, notification list, toast container, message feed, alert stack.
 */
export function NotificationStack(props: NotificationStackProps): UiChild {
  return (
    <NotificationPrimitive.Root
      toasts={props.toasts ?? []} onDismiss={props.onDismiss} inline={props.inline}
      role="log" live="polite" class={props.class}
    >
      <Scroll class="@Layout.viewport w-full pointer-events-none" contentClass={`${packClass("Notification", "items", props.align ?? "center")}`}>
        {props.children}
      </Scroll>
    </NotificationPrimitive.Root>
  );
}

export interface NotificationProps extends NotificationItem {
  /** toast (default), notice, compact, banner or announcement: a toast, notice or compact is a plate (notice and compact add a tone rail), a banner a strip of shade across the scene that always has an emblem, an announcement words on the scene with a rule under the title. */
  presentation?: NotificationPresentation | undefined;
  /** A short display word over the title (ACHIEVEMENT, SAVED); empty omits it. */
  kicker?: string | undefined;
  /** A picture in the emblem's place, in place of the glyph; 0: none. */
  icon?: Texture | 0 | undefined;
  /** An atlas icon in the diamond emblem when there is no picture; empty: none. */
  glyph?: string | undefined;
  /** It is leaving: the pack slides it back out. Default false. */
  leaving?: boolean | undefined;
  /** The sound cue it plays as it appears; false plays none. Default "notify". */
  sound?: HostProps["sound"] | false | undefined;
  /** close (a small keycap that closes it), press (the whole notification is one button) or none (default). Press-to-dismiss is the compact notification's whole-card target. */
  dismissal?: "close" | "press" | "none" | undefined;
  /** The close button's accessible name. Default "Dismiss". */
  dismissLabel?: string | undefined;
  /** Fires when it is swiped away, pressed or closed, with the event; when omitted, a swipe or close goes to the stack's `onDismiss`. */
  onDismiss?: ((e: UiEvent) => void) | undefined;
  /** A swipe in any direction but down dismisses it; false turns that off. Default true. */
  swipeDismiss?: boolean | undefined;
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
}

/**
 * One message to the player, such as an achievement, a friend coming online
 * or a lost connection: its `title`, kicker, line and tone, which they can dismiss.
 * A game notice, not a web toast: a plate (or a strip of shade, or bare
 * words on the scene) led by the motif's diamond emblem holding its glyph,
 * a display kicker in its tone and its title. Shared emblem, body and
 * dismissal; presentation differences belong to the pack.
 *
 * Also known as: toast, notice, alert, banner, announcement, popup message.
 */
export function Notification(props: NotificationProps): UiChild {
  const presentation = () => props.presentation ?? "toast";
  /** The presentation as a pack variant: the pack dresses some presentations of each slot, and the others take the slot's own. */
  const dress = (): string => presentation();
  /** Over the scene (a banner, an announcement) the tone is a stage ink; on a plate it is the palette's. */
  const ink = () => packClass("Notification", presentation() === "banner" || presentation() === "announcement" ? "stage-ink" : "ink", props.tone ?? "neutral");
  return (
    <NotificationPrimitive.Toast
      id={props.id} tone={props.tone} presentation={presentation()}
      soundCue={props.sound} swipeDismiss={props.swipeDismiss} onDismiss={props.onDismiss}
      data-leaving={props.leaving === true}
      class={props.class}
    >
      <Show when={presentation() === "notice" || presentation() === "compact"}>
        <View class={`${packClass("Notification", "rail")} ${packClass("Notification", "ink", props.tone ?? "info")}`} />
      </Show>
      <Show when={props.icon || props.glyph || presentation() === "banner"}>
        <View class={`${packClass("Notification", "socket", dress())} ${ink()}`}>
          <Show when={props.icon} fallback={
            <>
              <View class={`absolute inset-1/6 ${packClass("Notification", "emblem", props.tone === "legendary" ? "legendary" : undefined)}`} />
              <Show when={props.glyph}>
                <Icon name={props.glyph} class={`relative ${packClass("Notification", "mark", dress())}`} />
              </Show>
            </>
          }>
            <Image src={props.icon as Texture} class={packClass("Notification", "image", dress())} />
          </Show>
        </View>
      </Show>
      <View class={packClass("Notification", "body", dress())}>
        <Show when={props.kicker}>
          <Text class={`${packClass("Notification", "kicker", dress())} ${ink()}`}>{props.kicker}</Text>
        </Show>
        <Text class={`${packClass("Notification", "title", dress())} ${presentation() === "notice" ? ink() : ""}`}>{props.title}</Text>
        <Show when={presentation() === "announcement"}>
          <View class={packClass("Notification", "rule")} />
        </Show>
        <Show when={props.description}>
          <Text class={packClass("Notification", "description", dress())}>{props.description}</Text>
        </Show>
      </View>
      <Show when={props.dismissal === "press"}>
        <Button variant="ghost" label={props.title} class={packClass("Notification", "press")} onPress={props.onDismiss} />
      </Show>
      <Show when={props.dismissal === "close"}>
        <NotificationPrimitive.Close id={props.id} label={props.dismissLabel ?? t("base.notification.dismiss")} onDismiss={props.onDismiss}>
          <Icon name="close" class="size-icon-sm" />
        </NotificationPrimitive.Close>
      </Show>
    </NotificationPrimitive.Toast>
  );
}
