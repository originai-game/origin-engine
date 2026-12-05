import { formatDuration, formatNumber, t, type UiEvent } from "@origingame/engine/ui";
import { GameTile } from "./game-tile";
import "./item-slot.en.strings.ts";

export interface ItemSlotProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The item name, also its accessible name and tooltip. Empty slots use the localized empty-slot name. */
  name?: string;
  /** An atlas icon. Empty is no item art. */
  icon?: string;
  /** The quantity; a badge appears above 1. Default 1. */
  count?: number;
  /** The item's rarity: common, uncommon, rare, epic, legendary or mythic; any other word frames as common. Default "common". */
  rarity?: string;
  /** Seconds remaining, supplied by the game. A cooling item can still be selected for inspection. Default 0. */
  cooldown?: number;
  /** The cooldown's full duration in seconds; the overlay shows the remaining fraction. Default 1. */
  cooldownMax?: number;
  /** A shortcut label; empty hides it. */
  keyLabel?: string;
  /** The game-selected slot, exposed as aria-pressed. Default false. */
  selected?: boolean;
  /** Unavailable; selection is disabled. Default false. */
  disabled?: boolean;
  /** Locked; shown in words and selection is disabled. Default false. */
  locked?: boolean;
  /** Waiting for item data; selection is disabled. Default false. */
  loading?: boolean;
  /** An empty slot. It can be selected so the game can offer an equip action. Default false. */
  empty?: boolean;
  /** Show the wrapping item name below the slot. Default false. */
  showName?: boolean;
  /** Fires when the player presses the slot, with the press event (no key is passed). */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * One inventory or equipment slot the player can choose: the item's `name`,
 * icon, count, rarity and cooldown, or an empty, locked or loading slot.
 * Inventory/equipment slot composing `<GameTile>` with localized accessible
 * state labels, native radial cooldown wipe, and theme-coherent rarity framing.
 *
 * Also known as: inventory slot, bag slot, equipment slot, item cell, backpack slot, gear slot.
 */
export function ItemSlot(props: ItemSlotProps) {
  const empty = () => props.empty ?? false;
  const loading = () => props.loading ?? false;
  const locked = () => props.locked ?? false;
  const disabled = () => props.disabled ?? false;
  const cooldown = () => props.cooldown ?? 0;
  const count = () => props.count ?? 1;

  const accessibleLabel = () =>
    t("base.item-slot.label", {
      name: props.name || t("base.item-slot.empty"),
      state: loading()
        ? t("base.item-slot.loading")
        : locked()
          ? t("base.item-slot.locked")
          : disabled()
            ? t("base.item-slot.disabled")
            : cooldown() > 0
              ? t("base.item-slot.cooldown", { time: formatDuration(cooldown()) })
              : empty()
                ? t("base.item-slot.empty")
                : t("base.item-slot.count", { count: count() }),
    });

  const caption = () =>
    props.showName
      ? props.name || (loading() ? t("base.item-slot.loading") : t("base.item-slot.empty"))
      : undefined;

  return (
    <GameTile
      size="lg"
      class={props.class}
      icon={props.icon}
      name={props.name}
      label={accessibleLabel()}
      caption={caption()}
      rarity={props.rarity ?? "common"}
      cooldown={cooldown()}
      cooldownMax={props.cooldownMax ?? 1}
      hotkey={props.keyLabel}
      count={count()}
      selected={props.selected}
      disabled={disabled()}
      locked={locked()}
      loading={loading()}
      empty={empty()}
      onPress={(e) => props.onChoose?.(e)}
    />
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<ItemSlotProps>> = {
  default: { name: "Healing draught", icon: "potion", count: 12, rarity: "rare", cooldown: 0, cooldownMax: 8, keyLabel: "Q", selected: false, disabled: false, locked: false, loading: false, empty: false, showName: true },
  selected: { name: "Storm crystal", icon: "gem", count: 3, rarity: "epic", cooldown: 3, cooldownMax: 8, keyLabel: "2", selected: true, disabled: false, locked: false, loading: false, empty: false, showName: true },
  locked: { name: "Sealed relic", icon: "key", rarity: "legendary", locked: true, showName: true },
  disabled: { name: "Spent potion", icon: "potion", disabled: true, showName: true },
  loading: { loading: true, showName: true },
  empty: { empty: true, showName: true },
};
