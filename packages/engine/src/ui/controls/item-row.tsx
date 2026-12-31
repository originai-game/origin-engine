import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, formatCompact, formatNumber, usePart, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { StateFrames, useLit } from "./plate";
import { useMenuPage } from "./menu-page";

/** Props accepted by `Currency`. */
export interface CurrencyProps {
  /** How much the player has. */
  amount: number;
  /** The currency's name in the player's language, read by screen readers and probes (`t("goods.coin")`). */
  label: string;
  /** Its icon in the theme's icon set (default `coin`). */
  icon?: string | undefined;
  /** Its picture, in place of the icon: a texture or an asset id. */
  image?: Texture | string | undefined;
  /** Control size token (`sm`, `md`, `lg`). */
  size?: "sm" | "md" | "lg" | undefined;
  /** Writes it short (`12.4K`) from ten thousand up. */
  compact?: boolean | undefined;
  /** The skin's part it is drawn with (default `currency`): its class and frame are its ground, its pieces `icon` and `amount`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

const COIN = { sm: "size-3.5", md: "size-4.5", lg: "size-6" };
const AMOUNT = { sm: "text-sm", md: "text-lg", lg: "text-2xl" };

/**
 * A currency counter: the coin and how many the player has, in tabular
 * figures with the locale's grouping, on no plate. It sits in a HUD corner,
 * a `MenuPage`'s `status`, a shop's heading.
 *
 * ```tsx
 * <Currency amount={coins()} label={t("goods.coin")} />
 * ```
 *
 * Also known as: currency counter, coin counter, gold, money, wallet, purse, balance, gems, resource counter
 */
export function Currency(props: CurrencyProps): UiChild {
  const look = usePart("currency", () => props.part);
  const size = () => props.size ?? "md";
  const text = () =>
    props.compact && Math.abs(props.amount) >= 10000 ? formatCompact(props.amount, 1) : formatNumber(Math.round(props.amount));
  return (
    <View role="status" frame={look().frame} feedback={look().feedback} label={props.label} valueText={text()} class={`flex-none flex-row items-center gap-x-1.5 ${look().class} ${props.class ?? ""}`}>
      <Show when={props.image !== undefined} fallback={<Icon name={props.icon ?? "coin"} class={`${COIN[size()]} shrink-0 ${look().piece("icon")}`} />}>
        <Image src={props.image} class={`${COIN[size()]} shrink-0 object-contain`} />
      </Show>
      <Text class={`text-trim ${AMOUNT[size()]} ${look().piece("amount")}`}>{text()}</Text>
    </View>
  );
}

/** Props accepted by `ItemRow`. */
export interface ItemRowProps extends HostProps {
  /** Stable agent/probe identifier (`agentId`). */
  id: string;
  /** The item's name in the player's language. */
  name: string;
  /** What screen readers and probes read, when it says more than the name (`t("shop.buy", { name, price })`); the name without it. */
  label?: string | undefined;
  /** A line under the name: what it is for, how many are owned. */
  line?: string | undefined;
  /** What the page's side column says while the row has the focus or the pointer. */
  description?: string | undefined;
  /** The item's picture in its socket: a texture or an asset id. */
  image?: Texture | string | undefined;
  /** An icon of the theme's icon set in the socket, without a picture. */
  icon?: string | undefined;
  /** How many the row stands for, drawn at the socket's corner from 2 up. */
  count?: number | undefined;
  /** What the row does, before the price (`t("shop.buy")`, `t("shop.sell")`). */
  verb?: string | undefined;
  /** What it costs or pays, at the row's end. */
  price?: number | undefined;
  /** The price's icon in the theme's icon set (default `coin`). */
  priceIcon?: string | undefined;
  /** The player cannot pay: the skin shows it (`data-unaffordable`). The row still takes the focus, so the page can say why. */
  unaffordable?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Focuses this row automatically when mounted. */
  autofocus?: boolean | undefined;
  /** The skin's part it is drawn with (default `item`): its class and frame are the row, with a frame for each state, `data-unaffordable` when the player cannot pay; its pieces are `light` and `mark` (on the focused row), `socket`, `icon`, `count`, `name`, `line`, `verb`, `coin` and `price`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the row. */
  class?: string | undefined;
  /** Fired when activated by pointer click, Enter, Space, or confirm action. */
  onPress?: ((e: UiEvent) => void) | undefined;
}

/**
 * One item of a shop, an inventory list or a loot table as a row: its
 * picture in a socket, its name and a line about it, then what pressing the
 * row does and what that costs. On
 * a `MenuPage` its description shows in the side column.
 *
 * ```tsx
 * <ItemRow id="buy-0" name={t("goods.parsnip_seeds")} line={t("shop.owned", { count: 3 })} image="goods/parsnip_seeds"
 *   verb={t("shop.buy")} price={2} unaffordable={coins() < 2} onPress={() => buy(row)} />
 * ```
 *
 * Also known as: item row, shop row, shop item, inventory row, list item, loot row, store entry, vendor item
 */
export function ItemRow(props: ItemRowProps): UiChild {
  const look = usePart("item", () => props.part);
  const states = useLit(props as HostProps);
  const page = useMenuPage();
  const tell = () => page?.describe(() => ({ label: props.name, text: props.description }));
  return (
    <View
      {...(props as HostProps)}
      {...states.handlers}
      part={undefined}
      frame={look().frame}
      feedback={look().feedback}
      data-lit={states.lit() || undefined}
      data-selected={props.selected || undefined}
      data-disabled={props.disabled || undefined}
      data-unaffordable={props.unaffordable || undefined}
      role="button"
      agentId={props.id}
      name={props.id}
      label={props.label ?? props.name}
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      disabled={props.disabled}
      onFocus={(e) => {
        tell();
        states.handlers.onFocus?.(e);
      }}
      onPointerEnter={(e) => {
        tell();
        states.handlers.onPointerEnter?.(e);
      }}
      onPress={props.disabled ? undefined : props.onPress}
      focusCursor
      class={`group/part relative flex-none flex-row items-center gap-x-2 min-h-12 ${look().class} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      <View class={`absolute inset-0 pointer-events-none ${look().piece("light")}`} />
      <View class={`absolute start-1 pointer-events-none ${look().piece("mark")}`} />
      <View class={`relative flex-none flex items-center justify-center size-10 ${look().piece("socket")}`}>
        <Show when={props.image !== undefined} fallback={<Show when={props.icon}><Icon name={props.icon!} class={look().piece("icon")} /></Show>}>
          <Image src={props.image} class="size-8 object-contain" />
        </Show>
        <Show when={(props.count ?? 0) > 1}>
          <Text class={`absolute -bottom-1 -end-1 text-trim ${look().piece("count")}`}>{formatNumber(props.count ?? 0)}</Text>
        </Show>
      </View>
      <View class="flex-1 min-w-0 flex-col gap-y-1.5">
        <Text class={`truncate text-trim ${look().piece("name")}`}>{props.name}</Text>
        <Show when={props.line}>
          <Text class={`truncate text-trim ${look().piece("line")}`}>{props.line}</Text>
        </Show>
      </View>
      <Show when={props.verb}>
        <Text class={`flex-none text-trim ${look().piece("verb")}`}>{props.verb}</Text>
      </Show>
      <Show when={props.price !== undefined}>
        <View class="flex-none flex-row items-center justify-end gap-x-1.5 min-w-16">
          <Icon name={props.priceIcon ?? "coin"} class={`size-4 shrink-0 ${look().piece("coin")}`} />
          <Text class={`text-trim ${look().piece("price")}`}>{formatNumber(props.price ?? 0)}</Text>
        </View>
      </Show>
    </View>
  );
}
