import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber, usePart, type UiChild } from "@origingame/engine/ui";
import { StateFrames } from "./plate";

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
  /** The skin's part each cell is drawn with (default `cell`): its class and frame are the cell, `data-selected` when chosen and `data-empty` with none left; its pieces are `picture`, `icon` and `count`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the grid. */
  class?: string | undefined;
}

/** A wrapping backpack or stock picker. Zero stock stays selectable for inspection. */
export function InventoryGrid(props: InventoryGridProps): UiChild {
  const look = usePart("cell", () => props.part);
  return (
    <View role="group" agentId={props.id} label={props.label} class={`flex-row flex-wrap gap-1 ${props.class ?? ""}`}>
      <For each={props.items} key={(item) => item.id}>
        {(item) => {
          const inspect = () => props.onSelect(item().id);
          const selected = () => item().id === props.selected;
          return (
            <View role="button" frame={look().frame} feedback={look().feedback} data-selected={selected() || undefined} data-empty={!item().count || undefined} agentId={`${props.id}-${item().id}`} tabIndex={0} selected={selected()}
              label={`${item().name} × ${formatNumber(item().count)}`} onFocus={inspect} onPointerEnter={inspect} onPress={inspect}
              class={`group/part relative flex-none size-11 items-center justify-center ${look().class}`}>
              <StateFrames look={look()} />
              <Show when={item().image !== undefined} fallback={<Icon name={item().icon ?? "gift"} class={look().piece("icon")} />}>
                <Image src={item().image} class={`size-9 object-contain ${look().piece("picture")}`} />
              </Show>
              <Text class={`absolute bottom-0 end-0 text-trim ${look().piece("count")}`}>{formatNumber(item().count)}</Text>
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
  /** The skin's part it is drawn with (default `detail`): its class and frame are its ground; its pieces are `socket`, `icon`, `name` and `text`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the inspector. */
  class?: string | undefined;
}

/** The selected item, quantity and properties alongside an inventory grid or shop list. */
export function ItemDetail(props: ItemDetailProps): UiChild {
  const look = usePart("detail", () => props.part);
  return (
    <View role="status" frame={look().frame} feedback={look().feedback} live="polite" label={props.item.name} valueText={props.description} class={`flex-row items-center gap-x-3 ${look().class} ${props.class ?? ""}`}>
      <View class={`flex-none items-center justify-center ${props.compact ? "size-12" : "size-20"} ${look().piece("socket")}`}>
        <Show when={props.item.image !== undefined} fallback={<Icon name={props.item.icon ?? "gift"} class={look().piece("icon")} />}>
          <Image src={props.item.image} class="size-full object-contain" />
        </Show>
      </View>
      <View class="flex-1 min-w-0 flex-col gap-y-1">
        <Text class={`truncate ${look().piece("name")}`}>{props.item.name} × {formatNumber(props.item.count)}</Text>
        <Text class={look().piece("text")}>{props.description}</Text>
      </View>
    </View>
  );
}
