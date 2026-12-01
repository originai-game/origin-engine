import type { Texture } from "@origingame/engine";
import { Image, Show, Text, View, packClass, type UiEvent } from "@origingame/engine/ui";
import { Badge, type BadgeTone } from "../../controls/badge";
import { Button } from "../../controls/button";

export interface CardProps {
  class?: string | undefined;
  /** Its heading. */
  title: string;
  /** A line or two under the heading; empty: none. */
  body?: string | undefined;
  /** A picture the game registered across its top; 0: none. */
  image?: Texture | 0 | undefined;
  /** A badge at its top end (New, -20%); empty: none. */
  badge?: string | undefined;
  /** Optional semantic tone for the badge. */
  badgeTone?: BadgeTone | undefined;
  /** Content the caller supplies (was the actions snippet). */
  actions?: (() => JSX.Element) | undefined;
  /** The open event; when omitted, the card renders non-interactively instead of wrapping in a `<Button>`. */
  onOpen?: ((e: UiEvent, key?: string) => void) | undefined;
}

/**
 * A card dressed via `Panel.frame.flush` and `<Badge>`: only wraps its body
 * in a `<Button>` when `onOpen` is provided, and uses `<Show>` for conditional
 * media, badge, body, and actions.
 */
export function Card(props: CardProps) {
  const bodyContent = () => (
    <View class="w-full gap-2">
      <Show when={(props.image ?? 0) !== 0}>
        <Image class="w-full aspect-16/9 rounded-card object-cover" src={props.image} />
      </Show>
      <View class="flex-row flex-wrap items-start justify-between gap-y-1 gap-x-2">
        <Text class="font-display text-base font-bold leading-snug @Layout.viewport min-w-0 w-action text-start whitespace-normal">
          {props.title}
        </Text>
        <Show when={(props.badge ?? "") !== ""}>
          <Badge tone={props.badgeTone ?? "accent"} variant="soft">{props.badge}</Badge>
        </Show>
      </View>
      <Show when={(props.body ?? "") !== ""}>
        <Text class="text-fg-muted text-start whitespace-normal">
          {props.body}
        </Text>
      </Show>
    </View>
  );

  return (
    <View class={`@container/card w-tile max-w-full gap-sm overflow-hidden disabled:text-fg-subtle ${packClass("Panel", "frame", "flush")} ${props.class ?? ""}`}>
      <Show
        when={props.onOpen !== undefined}
        fallback={<View class="w-full p-3">{bodyContent()}</View>}
      >
        <Button variant="ghost" class="w-full text-start p-3 rounded-panel focus-visible:inset-ring-regular focus-visible:inset-ring-focus" onPress={(e) => props.onOpen?.(e)} label={props.title}>
          {bodyContent()}
        </Button>
      </Show>
      <Show when={props.actions !== undefined}>
        <View class="flex-row flex-wrap items-center justify-end gap-2 px-3 pb-3">{props.actions?.()}</View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<CardProps>> = {
  default: { title: "Ember Blade", body: "Burns on hit. Two-handed.", image: 0, badge: "New" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { open: "Open" } as const;
