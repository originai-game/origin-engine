import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, packClass, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";

export interface CardProps {
  /** Caller classes, applied last to the root. */
  class?: string | undefined;
  /** Its heading, set over the foot of its art. */
  title: string;
  /** A line or two under the heading; empty: none. */
  body?: string | undefined;
  /** A picture the game registered, filling the art window; 0: the icon. */
  image?: Texture | 0 | undefined;
  /** An atlas icon in the art window when there is no picture; empty: none. */
  icon?: string | undefined;
  /** common, uncommon, rare, epic, legendary or mythic: its frame and the glow under its art; empty or any other word is plain. */
  rarity?: string | undefined;
  /** A tag at the art's top corner (New, -20%); empty: none. */
  badge?: string | undefined;
  /** Content the caller supplies in a row under the body (buttons); omitted: no row. */
  actions?: (() => JSX.Element) | undefined;
  /** Fires when the player presses the card, with the press event (a caller that needs the row's key closes over its own); when omitted, the card is not a button. */
  onOpen?: ((e: UiEvent) => void) | undefined;
}

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

/**
 * One item, offer or unlock shown as a card the player can open: its `title`,
 * art, `rarity`, a corner tag and a line of text, with optional actions under it.
 * A raised plate whose rim takes the rarity (`Card.rarity.<rarity>`): a
 * sunk art window (the picture or a large icon over the rarity's glow), its
 * title in the display face over a shade at the art's foot, a corner tag,
 * a body line and optional actions. It is one button when `onOpen` is given.
 *
 * Also known as: item card, shop card, offer card, collectible card, reward card, product tile.
 */
export function Card(props: CardProps) {
  const tier = () => (props.rarity && RARITIES.has(props.rarity) ? props.rarity : undefined);
  const face = () => (
    <View class="w-full gap-0 normal-case tracking-normal">
      <View class={`relative w-full aspect-square items-center justify-center overflow-hidden ${packClass("Card", "image")}`}>
        <View class={`absolute inset-0 ${packClass("Card", "glow", tier())}`} />
        <Show
          when={(props.image ?? 0) !== 0}
          fallback={
            <Show when={props.icon}>
              <View class="absolute inset-x-0 top-xl bottom-1/3 items-center justify-center">
                <Icon class={`size-xxl ${packClass("Card", "icon")}`} name={props.icon ?? ""} />
              </View>
            </Show>
          }
        >
          <Image class="absolute inset-0 size-full object-cover" src={props.image} />
        </Show>
        <View class={`absolute inset-x-0 bottom-0 h-1/2 ${packClass("Card", "shade")}`} />
        <Text class={`absolute inset-x-0 bottom-0 px-md pb-sm text-start line-clamp-2 ${packClass("Card", "title")}`}>{props.title}</Text>
        <Show when={props.badge}>
          <View class={`absolute top-sm end-sm px-sm py-xxs ${packClass("Card", "badge")}`}>
            <Text class="whitespace-nowrap">{props.badge}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.body}>
        <Text class={`px-md pt-sm pb-md text-start ${packClass("Card", "body")}`}>{props.body}</Text>
      </Show>
    </View>
  );

  return (
    <View class={`@container/card w-tile max-w-full overflow-hidden ${packClass("Card", "root")} ${tier() ? packClass("Card", "rarity", tier()) : ""} ${props.class ?? ""}`} data-rarity={tier()}>
      <Show when={props.onOpen !== undefined} fallback={face()}>
        <Button variant="ghost" class={`w-full p-0 text-start ${packClass("Card", "button")}`} onPress={(e) => props.onOpen?.(e)} label={props.title}>
          {face()}
        </Button>
      </Show>
      <Show when={props.actions !== undefined}>
        <View class="flex-row flex-wrap items-center justify-end gap-sm px-md pb-md">{props.actions?.()}</View>
      </Show>
    </View>
  );
}

const open = () => {};

export const fixtures: Record<string, Partial<CardProps>> = {
  default: { title: "Ember Blade", body: "Burns on hit. Two-handed.", icon: "sword", rarity: "legendary", badge: "New", onOpen: open },
  rare: { title: "Moonlit Band", body: "+4 Intellect while the moon is up.", icon: "gem", rarity: "rare" },
  plain: { title: "Healing draught", body: "Restores 40 health over 4 seconds.", icon: "potion" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { open: "Open" } as const;
