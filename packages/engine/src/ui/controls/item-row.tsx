import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, formatCompact, formatNumber, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";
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
  const size = () => props.size ?? "md";
  const text = () =>
    props.compact && Math.abs(props.amount) >= 10000 ? formatCompact(props.amount, 1) : formatNumber(Math.round(props.amount));
  return (
    <View role="status" label={props.label} valueText={text()} class={`flex-none flex-row items-center gap-x-1.5 ${props.class ?? ""}`}>
      <Show when={props.image !== undefined} fallback={<Icon name={props.icon ?? "coin"} class={`${COIN[size()]} shrink-0 text-accent-ink`} />}>
        <Image src={props.image} class={`${COIN[size()]} shrink-0 object-contain`} />
      </Show>
      <Text class={`font-mono font-semibold tabular-nums text-trim text-fg-strong text-shadow-sm ${AMOUNT[size()]}`}>{text()}</Text>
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
  /** The player cannot pay: the price reads in the danger colour and the picture dims. The row still takes the focus, so the page can say why. */
  unaffordable?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Focuses this row automatically when mounted. */
  autofocus?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the row. */
  class?: string | undefined;
  /** Additional Tailwind classes for the picture's socket (`size-10`). */
  socketClass?: string | undefined;
  /** Fired when activated by pointer click, Enter, Space, or confirm action. */
  onPress?: ((e: UiEvent) => void) | undefined;
}

/**
 * One item of a shop, an inventory list or a loot table as a row: its
 * picture in a socket, its name and a line about it, then what pressing the
 * row does and what that costs. The focused row is lit with an accent bar; on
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
  const page = useMenuPage();
  const tell = () => page?.describe(props.name, props.description);
  return (
    <View
      {...(props as HostProps)}
      role="button"
      agentId={props.id}
      name={props.id}
      label={props.label ?? props.name}
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      disabled={props.disabled}
      onFocus={(e) => {
        tell();
        props.onFocus?.(e);
      }}
      onPointerEnter={(e) => {
        tell();
        props.onPointerEnter?.(e);
      }}
      onPress={props.disabled ? undefined : props.onPress}
      focusCursor
      class={`group/item relative flex-none flex-row items-center gap-x-2 min-h-12 ps-4 pe-2 py-1 disabled:opacity-40 ${props.class ?? ""}`}
    >
      <View class="absolute inset-0 bg-gradient-to-r rtl:bg-gradient-to-l from-accent/20 to-transparent opacity-0 group-hover/item:opacity-50 group-focus/item:opacity-100 pointer-events-none transition duration-100" />
      <View class="absolute start-1 size-2 rotate-45 bg-accent opacity-0 group-focus/item:opacity-100 pointer-events-none" />
      <View class={`relative flex-none flex items-center justify-center size-10 ${props.unaffordable ? "opacity-50" : ""} ${props.socketClass ?? ""}`}>
        <Show when={props.image !== undefined} fallback={<Show when={props.icon}><Icon name={props.icon!} class="size-5 text-fg-soft" /></Show>}>
          <Image src={props.image} class="size-8 object-contain" />
        </Show>
        <Show when={(props.count ?? 0) > 1}>
          <Text class="absolute -bottom-1 -end-1 px-1 rounded bg-shade/85 text-[11px] font-mono font-semibold tabular-nums text-fg-strong text-trim">{formatNumber(props.count ?? 0)}</Text>
        </Show>
      </View>
      <View class="flex-1 min-w-0 flex-col gap-y-1.5">
        <Text class="text-base font-medium tracking-wide truncate text-trim text-fg-soft group-focus/item:text-fg-strong">{props.name}</Text>
        <Show when={props.line}>
          <Text class="text-xs truncate text-trim text-fg-subtle">{props.line}</Text>
        </Show>
      </View>
      <Show when={props.verb}>
        <Text class="flex-none text-xs font-semibold tracking-[0.18em] uppercase text-trim text-fg-subtle group-focus/item:text-accent-ink">{props.verb}</Text>
      </Show>
      <Show when={props.price !== undefined}>
        <View class="flex-none flex-row items-center justify-end gap-x-1.5 min-w-16">
          <Icon name={props.priceIcon ?? "coin"} class={`size-4 shrink-0 ${props.unaffordable ? "text-danger-soft" : "text-accent-ink"}`} />
          <Text class={`text-base font-mono font-semibold tabular-nums text-trim ${props.unaffordable ? "text-danger-soft" : "text-fg-strong"}`}>{formatNumber(props.price ?? 0)}</Text>
        </View>
      </Show>
    </View>
  );
}
