import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber, type UiChild } from "@origingame/engine/ui";

/** One inventory stack. Use a slot id rather than a type id for duplicate stacks. */
export interface InventoryItem {
  /** Stable key unique within the bag, also used to select the stack. */
  id: string;
  /** The item's name in the player's language. */
  name: string;
  /** A texture or asset id for the stack's picture. */
  image?: Texture | string | undefined;
  /** Theme icon when the stack has no picture (default `gift`). */
  icon?: string | undefined;
  /** Quantity held. Zero dims the picture without disabling selection. */
  count: number;
}

/** Props accepted by `InventoryGrid`. */
export interface InventoryGridProps {
  /** Probe id, also prefixes each slot's id. */
  id: string;
  /** Localized name of the bag. */
  label: string;
  /** Stacks in display order, including any empty slots to show. */
  items: readonly InventoryItem[];
  /** The stack currently shown in the inspector. */
  selected?: string | undefined;
  /** Preview only: focus, pointer entry and activation all inspect a stack. */
  onSelect: (id: string) => void;
  /** Additional Tailwind utility classes applied to the grid. */
  class?: string | undefined;
}

/** A wrapping backpack or stock picker. Zero stock stays selectable for inspection. */
export function InventoryGrid(props: InventoryGridProps): UiChild {
  return (
    <View role="group" agentId={props.id} label={props.label} class={`flex-row flex-wrap gap-1 ${props.class ?? ""}`}>
      <For each={props.items} key={(item) => item.id}>
        {(item) => {
          const inspect = () => props.onSelect(item().id);
          const selected = () => item().id === props.selected;
          return (
            <View role="button" agentId={`${props.id}-${item().id}`} tabIndex={0} selected={selected()}
              label={`${item().name} × ${formatNumber(item().count)}`} onFocus={inspect} onPointerEnter={inspect} onPress={inspect}
              class={`relative flex-none size-11 items-center justify-center border-2 rounded-control focus-visible:outline-2 focus-visible:outline-focus ${selected() ? "bg-accent/25 border-accent" : "bg-shade/60 border-tint/20"}`}>
              <Show when={item().image !== undefined} fallback={<Icon name={item().icon ?? "gift"} class="size-6 text-fg-soft" />}>
                <Image src={item().image} class={`size-9 object-contain ${item().count ? "" : "opacity-50"}`} />
              </Show>
              <Text class="absolute bottom-0 end-0 px-1 bg-shade/90 text-xs font-mono text-trim text-fg-strong">{formatNumber(item().count)}</Text>
            </View>
          );
        }}
      </For>
    </View>
  );
}

/** Props accepted by `ItemDetail`. */
export interface ItemDetailProps {
  /** The stack whose picture, name and quantity to show. */
  item: InventoryItem;
  /** A localized explanation of the selected stack's effect or trade. */
  description: string;
  /** Use a smaller picture for a narrow inspector (default `false`). */
  compact?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the inspector. */
  class?: string | undefined;
}

/** The selected item, quantity and properties alongside an inventory grid or shop list. */
export function ItemDetail(props: ItemDetailProps): UiChild {
  return (
    <View role="status" live="polite" label={props.item.name} valueText={props.description} class={`flex-row items-center gap-x-3 ${props.class ?? ""}`}>
      <View class={`flex-none items-center justify-center rounded-control border-2 border-accent/50 bg-accent/15 ${props.compact ? "size-12" : "size-20"}`}>
        <Show when={props.item.image !== undefined} fallback={<Icon name={props.item.icon ?? "gift"} class="size-8 text-accent-ink" />}>
          <Image src={props.item.image} class="size-full object-contain" />
        </Show>
      </View>
      <View class="flex-1 min-w-0 flex-col gap-y-1">
        <Text class="text-base font-semibold text-accent-ink truncate">{props.item.name} × {formatNumber(props.item.count)}</Text>
        <Text class="text-sm text-fg-soft">{props.description}</Text>
      </View>
    </View>
  );
}
