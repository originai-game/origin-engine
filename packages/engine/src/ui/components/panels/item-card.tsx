import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiChild, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import { GameTile } from "../base/game-tile";
import "./item-card.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph-lg ${packClass("ItemCard", "key-cap")}`;

export interface ItemCardProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The item's name. */
  name: string;
  /** Its icon in the style's or the game's atlas, in the art slot beside the name. */
  icon: string;
  /** A painted picture of the item (og.load.texture) shown in the art slot in place of its icon; 0 shows the icon. */
  art: Texture | 0;
  /** common, uncommon, rare, epic, legendary or mythic: the card's rim, the glow behind its heading and the kind line's ink. Empty is common. */
  rarity: string;
  /** The rarity and kind line as the game words it (Legendary · Longsword), a kicker over the name in the rarity's ink. */
  kind: string;
  /** A line under the name as the game words it (One-handed · Item level 60); empty hides it. */
  line?: string;
  /** The headline figure, zero or one row of { id, icon, label, value, delta, trend, current }: value is this item's figure, current the equipped one's; trend is up, down or none; delta and current are text, empty hides them. */
  lead: ReadonlyArray<{ id: string; icon: string; label: string; value: string; delta: string; trend: string; current: string }>;
  /** The other figures, keyed rows of { id, icon, label, value, delta, trend, current } as in `lead`: a ruled list of the figure and its change; the equipped figure is read out with the row. Empty hides the list. */
  stats: ReadonlyArray<{ id: string; icon: string; label: string; value: string; delta: string; trend: string; current: string }>;
  /** The flavour text; empty hides it. Hidden on narrow cards. */
  lore: string;
  /** The main button's text (Equip, Use); empty hides it. */
  primary: string;
  /** The second button's text (Drop, Sell); empty hides it. */
  secondary: string;
  /** The main button is enabled; false disables it and the `details` action. Default true. */
  canPrimary?: boolean;
  /** The second button is enabled; false disables it. Default true. */
  canSecondary?: boolean;
  /** Why the main button is refused, as the game words it (Requires level 40); shown in red over the buttons while canPrimary is false. */
  reason?: string;
  /** The second button pressed: the event only. */
  onDiscard?: (e: UiEvent) => void;
  /** The main button pressed, or the `details` action (X, pad Y) anywhere on the card while the main button is shown and enabled: the event only. */
  onEquip?: (e: UiEvent) => void;
}

/**
 * One item in detail for the player to weigh up: name, rarity, figures
 * compared with what is equipped, lore, and up to two actions (equip, drop).
 * A plate rimmed in its rarity: the heading over a glow of that rarity (the
 * item's art in a slot, the rarity and kind as a kicker in the rarity's ink,
 * the name, its line), then under a rule the headline figure large with its
 * change and the equipped figure at the end, the other figures as a ruled
 * list (icon, name, figure, a triangle and the change in the better green or
 * the worse red), the lore beside a bar of the rarity, and up to two
 * buttons at its foot, with the reason the main one is refused in words.
 * The game words every figure and decides the trend; the card reports equip
 * (the main button, X or pad Y) and discard (the second button). It fills
 * the height it is given: the heading, the figures and the lore scroll when
 * needed; the buttons stay at its foot.
 *
 * Also known as: item tooltip, item details, item inspector, loot card, gear comparison, equipment card, item info.
 */
export function ItemCard(props: ItemCardProps) {
  const tier = () => (RARITIES.has(props.rarity) ? props.rarity : "common");
  const canPrimary = () => props.canPrimary ?? true;
  const canSecondary = () => props.canSecondary ?? true;
  return (
    <View
      class={`@container/item-card-body relative self-center @Layout.pane w-pane-lg max-w-full max-h-full ${packClass("ItemCard", "root", tier())} ${props.class ?? ""}`}
      label={props.name}
      onAction={props.primary && canPrimary() ? { details: (e) => props.onEquip?.(e) } : undefined}
    >
      <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="w-full">
        <View class="relative flex-row items-center w-full gap-4 px-5 py-4 @max-reflow/item-card-body:gap-3 @max-reflow/item-card-body:px-4 @max-reflow/item-card-body:py-3">
          <View class={`absolute inset-0 pointer-events-none ${packClass("ItemCard", "glow", tier())}`} />
          <GameTile size="md" icon={props.icon} image={props.art} rarity={tier()} label={props.name} />
          <View class="@Layout.fill gap-1.5">
            <Show when={props.kind}>
              <Text class={`truncate ${packClass("ItemCard", "kind", tier())}`}>{props.kind}</Text>
            </Show>
            <Text class={`line-clamp-2 overflow-hidden ${packClass("ItemCard", "name")}`} role="heading" level={3}>
              {props.name}
            </Text>
            <Show when={props.line}>
              <Text class={`truncate ${packClass("ItemCard", "line")}`}>{props.line}</Text>
            </Show>
          </View>
        </View>
        <Show when={props.lead.length || props.stats.length || props.lore}>
        <View class={`w-full @Surface.hairline`} role="separator" />
        <View class="w-full px-5 py-3 gap-1 @max-reflow/item-card-body:px-4">
          <For each={props.lead}>
            {(s) => (
              <View class="flex-row flex-wrap items-end w-full gap-x-3 gap-y-1 pb-2" label={s().label}>
                <View class="@Layout.content gap-1">
                  <Text class={packClass("ItemCard", "lead-label")}>{s().label}</Text>
                  <Text class={`whitespace-nowrap ${packClass("ItemCard", "lead-value")}`}>{s().value}</Text>
                </View>
                <Show when={s().delta}>
                  <ItemDelta class="pb-1" size="lead" text={s().delta} trend={s().trend} />
                </Show>
                <Show when={s().current}>
                  <View class="ms-auto items-end gap-1 pb-1">
                    <Text class={packClass("ItemCard", "lead-label")}>{t("rpg.card.current")}</Text>
                    <Text class={`whitespace-nowrap ${packClass("ItemCard", "current")}`}>{s().current}</Text>
                  </View>
                </Show>
              </View>
            )}
          </For>
          <Show when={props.stats.length}>
            <Show when={props.lead.length}>
              <View class={`w-full @Surface.hairline`} role="separator" />
            </Show>
            <View class="w-full" role="list" label={props.name}>
              <For each={props.stats}>
                {(s) => (
                  <ItemStat icon={s().icon} label={s().label} value={s().value} delta={s().delta} trend={s().trend} current={s().current} />
                )}
              </For>
            </View>
          </Show>
          <Show when={props.lore}>
            <View class={`w-full my-1 @Surface.hairline @max-reflow/item-card-body:hidden`} role="separator" />
            <View class="flex-row w-full gap-2.5 @max-reflow/item-card-body:hidden">
              <View class={`@Layout.content w-line-thick ${packClass("ItemCard", "lore-bar", tier())}`} />
              <Text class={`@Layout.fill ${packClass("ItemCard", "lore")}`}>{props.lore}</Text>
            </View>
          </Show>
        </View>
        </Show>
      </Scroll>
      <Show when={props.primary || props.secondary}>
        <View class="w-full px-5 pb-5 pt-1 gap-2 @max-reflow/item-card-body:px-4 @max-reflow/item-card-body:pb-4">
          <Show when={props.primary && !canPrimary() && props.reason}>
            <Text class={packClass("ItemCard", "reason")} role="status">{props.reason}</Text>
          </Show>
          <View class="flex-row items-center w-full gap-3">
            <Show when={props.primary}>
              <Button variant="primary" size="lg" class="@Layout.action.primary gap-2" disabled={!canPrimary()} label={props.primary} onPress={(e) => props.onEquip?.(e)}>
                <Text glyph="details" class={keyCap} />
                <Text>{props.primary}</Text>
              </Button>
            </Show>
            <Show when={props.secondary}>
              <Button size="lg" class="@Layout.action gap-2" disabled={!canSecondary()} onPress={(e) => props.onDiscard?.(e)}>
                <Text>{props.secondary}</Text>
              </Button>
            </Show>
          </View>
        </View>
      </Show>
    </View>
  );
}

/** A change against what is equipped: a triangle and the figure, in the better green going up, the worse red going down; no trend is plain muted type. */
export function ItemDelta(props: {
  /** Formatted change string (e.g. "+4" or "−5%"). */
  text: string;
  /** Direction of the change: "up", "down", or "none". */
  trend: string;
  /** Optional size preset ("lead" for the headline stat row). */
  size?: "lead" | undefined;
  /** Caller classes applied to the wrapper. */
  class?: string | undefined;
}): UiChild {
  const up = () => props.trend === "up";
  const down = () => props.trend === "down";
  return (
    <View
      class={`@Layout.content flex-row items-center gap-1 ${packClass("ItemCard", "delta", props.size)} ${props.class ?? ""}`}
      data-up={up()}
      data-down={down()}
    >
      <Show when={up() || down()}>
        <View class={`size-0 ${packClass("ItemCard", "triangle", props.size)}`} data-up={up()} data-down={down()} />
      </Show>
      <Text class="whitespace-nowrap">{props.text}</Text>
    </View>
  );
}

/** One row of a ruled figure list: an icon, the figure's name, the figure, and its change; `current`, the equipped figure, is read out with it. */
export function ItemStat(props: { icon?: string | undefined; label: string; value: string; delta?: string | undefined; trend?: string | undefined; current?: string | undefined }): UiChild {
  return (
    <View
      class="flex-row items-center w-full min-h-control gap-2.5"
      role="listitem"
      label={props.label}
      description={[props.value, props.current ? `${t("rpg.card.current")} ${props.current}` : ""].filter((x) => x !== "").join(" · ")}
    >
      <Show when={props.icon}>
        <Icon class={`@Layout.content size-icon text-fg-muted`} name={props.icon!} />
      </Show>
      <Text class={`@Layout.fill ${packClass("ItemCard", "stat-name")}`}>{props.label}</Text>
      <Text class={`@Layout.content whitespace-nowrap text-end ${packClass("ItemCard", "stat-value")}`}>{props.value}</Text>
      <View class="@Layout.content flex-row justify-end w-xl">
        <Show when={props.delta}>
          <ItemDelta text={props.delta!} trend={props.trend ?? "none"} />
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ItemCardProps>> = {
  default: {"name":"Emberwake Blade","icon":"sword","art":0,"rarity":"legendary","kind":"Legendary · Longsword","lead":[{"id":"dmg","icon":"sword","label":"Damage","value":"12–20","delta":"+4","trend":"up","current":"8–16"}],"stats":[{"id":"crit","icon":"star","label":"Critical chance","value":"12%","delta":"+4%","trend":"up","current":"8%"},{"id":"res","icon":"shield","label":"Spell resistance","value":"+10%","delta":"−5%","trend":"down","current":"+15%"}],"line":"One-handed · Item level 60","lore":"Forged in a dying star.","primary":"Equip","secondary":"Drop","canPrimary":true,"canSecondary":true},
  plain: {"name":"Bread","icon":"apple","art":0,"rarity":"common","kind":"Common · Food","lead":[],"stats":[],"lore":"","primary":"Use","secondary":"","canPrimary":true,"canSecondary":false},
  refused: {"name":"Staff of the Drowned Choir and the Last Hymn","icon":"drop","art":0,"rarity":"epic","kind":"Epic · Staff","line":"Two-handed","lead":[{"id":"sp","icon":"star","label":"Spell power","value":"38","delta":"−6","trend":"down","current":"44"}],"stats":[{"id":"int","icon":"star","label":"Intellect","value":"+18","delta":"+2","trend":"up","current":"+16"}],"lore":"","primary":"Equip","secondary":"Drop","canPrimary":false,"canSecondary":true,"reason":"Requires level 40"},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"details":"Equip"} as const;
