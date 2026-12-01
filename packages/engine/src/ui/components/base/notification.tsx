import {
  Icon, Image, Scroll, Show, Text, View, apiEvent, definePrimitive, packClass,
  type HostProps, type UiChild, type UiEvent,
} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";

export interface NotificationItem {
  id: string;
  title: string;
  description?: string | undefined;
  tone?: string | undefined;
}

export interface NotificationStackOptions {
  toasts: readonly NotificationItem[];
  onDismiss?: ((e: UiEvent, id: string) => void) | undefined;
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
      cue?: HostProps["sound"] | false | undefined; swipeDismiss?: boolean | undefined;
      onDismiss?: ((e: UiEvent) => void) | undefined;
    }>({
      pack: "Notification.frame",
      role: (_s, p) => (p.props.presentation ?? "toast") === "toast" && p.props.tone === "danger" ? "alert" : "status",
      variant: (_s, p) => p.props.presentation ?? "toast",
      variants: ["toast", "notice", "compact", "banner", "announcement"],
      class: (_s, p) =>
        `@container/notification @Layout.content transition duration-base ease-out starting:opacity-0 starting:-translate-y-sm starting:scale-95 exit:opacity-0 exit:-translate-y-sm exit:duration-fast data-leaving:opacity-0 data-leaving:-translate-y-sm ${packClass("Notification", "border", p.props.tone ?? "neutral")}`,
      attrs: (_s, p) => ({ sound: p.props.cue === false ? undefined : p.props.cue ?? "notify" }),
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
      class: "focus-visible:@Focus.ring transition duration-instant active:scale-press",
      attrs: () => ({ label: "Dismiss" }),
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
  align?: "center" | "end" | undefined;
  toasts?: readonly NotificationItem[] | undefined;
  onDismiss?: ((e: UiEvent, id: string) => void) | undefined;
  children?: UiChild;
  class?: string | undefined;
}

/** One bounded, scrollable document for every notification family. */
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
  presentation?: NotificationPresentation | undefined;
  kicker?: string | undefined;
  icon?: Texture | 0 | undefined;
  glyph?: string | undefined;
  leaving?: boolean | undefined;
  sound?: HostProps["sound"] | false | undefined;
  /** Press-to-dismiss is the compact notification's whole-card target. */
  dismissal?: "close" | "press" | "none" | undefined;
  dismissLabel?: string | undefined;
  onDismiss?: ((e: UiEvent) => void) | undefined;
  swipeDismiss?: boolean | undefined;
  class?: string | undefined;
}

/** Shared card, mark, body and dismissal; presentation differences belong to the pack. */
export function Notification(props: NotificationProps): UiChild {
  const presentation = () => props.presentation ?? "toast";
  /** The presentation as a pack variant: the pack dresses some presentations of each slot, and the others take the slot's own. */
  const dress = (): string => presentation();
  const ink = () => packClass("Notification", "ink", props.tone ?? "neutral");
  return (
    <NotificationPrimitive.Toast
      id={props.id} tone={props.tone} presentation={presentation()}
      cue={props.sound} swipeDismiss={props.swipeDismiss} onDismiss={props.onDismiss}
      data-leaving={props.leaving === true}
      class={props.class}
    >
      <Show when={presentation() === "notice" || presentation() === "compact"}>
        <View class={packClass("Notification", "rail", props.tone ?? "info")} />
      </Show>
      <Show when={props.icon || props.glyph || presentation() === "banner"}>
        <View class={`${packClass("Notification", "socket", dress())} ${ink()}`}>
          <Show when={props.icon} fallback={
            <Show when={props.glyph}>
              <Icon name={props.glyph} class={packClass("Notification", "mark", dress())} />
            </Show>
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
        <NotificationPrimitive.Close id={props.id} label={props.dismissLabel ?? "Dismiss"} onDismiss={props.onDismiss}>
          <Icon name="close" class="size-icon-sm" />
        </NotificationPrimitive.Close>
      </Show>
    </NotificationPrimitive.Toast>
  );
}
