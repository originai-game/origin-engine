import {For, Icon, Text, packClass, type UiEvent, View} from "@origingame/engine/ui";
import { Button } from "../controls/button";
import { IconButton } from "../controls/icon-button";

export interface NotificationsScreenProps {
  /** The game's own notifications, newest last, a keyed collection of { id, title, body, tone (info, success, warn, danger) }; the game removes one when it is read or times out. The toasts follow them. */
  items: ReadonlyArray<{ id: string; title: string; body: string; tone: string }>;
  /** The game's toasts, as its own keyed rows of { id, tone (info, success, warn, danger), text, leaving (its leave is playing): the game removes one when it leaves and a press dismisses it. */
  toasts?: ReadonlyArray<{ id: string; tone: string; text: string; leaving?: boolean }>;
  /** The dismiss event, with the row's key where it comes from a row. */
  onDismiss?: (e: UiEvent, key?: string) => void;
  /** The dismissToast event, with the row's key where it comes from a row. */
  onDismissToast?: (e: UiEvent, key?: string) => void;
}

/**
 * The notification stack in the HUD's top-right corner. A notification is
 * a glass plate with two corners cut, a rail down its leading edge and a
 * wash from it in its tone, the tone's mark in an octagon socket, its
 * title in small capitals of the tone and its body in white, and a quiet
 * close. A toast is the compact form: its mark and its words on a plate
 * that slides back out when it leaves. Each tone has its own hue (warn an
 * amber well apart from gold). Under reduced motion they appear in place.
 */
export function NotificationsScreen(props: NotificationsScreenProps) {
  return (
    <View class="@container/notifications-body items-end gap-2" role="log" live="polite">
      <For each={props.items}>
        {(n) => (
        <View class={`relative group/frame flex-row pr-1 pl-4.25 items-center w-90 max-w-full py-2 gap-3 @max-reflow/notifications-body:w-full ${packClass("Plate", "frame")} disabled:text-fg-subtle`} data-tone-danger={(n().tone) === 'danger'} data-tone-success={(n().tone) === 'success'} data-tone-warn={(n().tone) === 'warn'}>
          <View class="absolute left-0 w-1 bg-info inset-y-0 group-data-tone-success/frame:bg-none group-data-tone-success/frame:bg-success group-data-tone-warn/frame:bg-none group-data-tone-warn/frame:bg-warn group-data-tone-danger/frame:bg-none group-data-tone-danger/frame:bg-danger" />
          <View class={`relative shrink-0 flex-row size-12 rounded-card overflow-hidden bg-tile`}>
            <View class="absolute inset-0 rounded-card bg-transparent inset-ring-regular inset-ring-info group-data-tone-success/frame:inset-ring-success group-data-tone-warn/frame:inset-ring-warn group-data-tone-danger/frame:inset-ring-danger" />
            <View class="flex-row items-center justify-center w-full text-info group-data-tone-success/frame:text-success group-data-tone-warn/frame:text-warn group-data-tone-danger/frame:text-danger shrink">
              <Icon class="size-4 shrink" name={n().tone === 'success' ? 'check' : n().tone === 'warn' ? 'bolt' : n().tone === 'danger' ? 'close' : 'star'} />
            </View>
          </View>
          <View class="grow shrink basis-0 gap-0.5">
            <Text class={`text-caption font-bold tracking-label uppercase text-info m-0 group-data-tone-success/frame:text-success group-data-tone-warn/frame:text-warn group-data-tone-danger/frame:text-danger`}>
              {n().title}
            </Text>
            <Text class={`font-semibold m-0`}>{n().body}</Text>
          </View>
          <IconButton class="self-start" variant="ghost-muted" size="sm" icon="close" label={n().title} onPress={(e) => props.onDismiss?.(e, n().id)} />
        </View>
        )}
      </For>
      <For each={props.toasts}>
        {(t) => (
        <View class={`relative group/frame flex-row pr-0 pl-1 items-center w-auto max-w-full py-0 gap-3 transition duration-base ease-exit data-leaving:translate-x-8 data-leaving:opacity-0 @max-reflow/notifications-body:w-auto ${packClass("Plate", "frame")} disabled:text-fg-subtle`} data-leaving={t().leaving === true} data-tone-danger={(t().tone) === 'danger'} data-tone-success={(t().tone) === 'success'} data-tone-warn={(t().tone) === 'warn'}>
          <View class="absolute left-0 w-1 bg-info inset-y-0 group-data-tone-success/frame:bg-none group-data-tone-success/frame:bg-success group-data-tone-warn/frame:bg-none group-data-tone-warn/frame:bg-warn group-data-tone-danger/frame:bg-none group-data-tone-danger/frame:bg-danger" />
          <Button variant="ghost" class={`w-full text-start gap-1 shrink text-fg`} onPress={(e) => props.onDismissToast?.(e, t().id)}>
            <Icon class="text-info size-4 group-data-tone-success/frame:text-success group-data-tone-warn/frame:text-warn group-data-tone-danger/frame:text-danger" name={t().tone === 'success' ? 'check' : t().tone === 'warn' ? 'bolt' : t().tone === 'danger' ? 'close' : 'star'} />
            <Text>{t().text}</Text>
          </Button>
        </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<NotificationsScreenProps>> = {
  default: {"items":[{"id":"1","title":"Achievement","body":"First blood","tone":"success"}]},
  toasts: {"items":[{"id":"1","title":"Connection lost","body":"Trying again in 5 s","tone":"danger"}],"toasts":[{"id":"t1","tone":"success","text":"Game saved"},{"id":"t2","tone":"warn","text":"Low battery"}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"dismiss":"Dismiss"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"notifications","layer":"toast"} as const;
