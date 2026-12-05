import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatDuration, formatNumber, packClass, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Spinner } from "./spinner";

export type GameTileRarity = "common" | "uncommon" | "rare" | "epic" | "legendary" | "mythic";
export type GameTileSize = "sm" | "md" | "lg" | "fit";

const BOX_SIZE: Record<GameTileSize, string> = {
  sm: "size-ability",
  md: "size-slot",
  lg: "size-art",
  fit: "w-full aspect-square",
};

const ICON_SIZE: Record<GameTileSize, string> = {
  sm: "size-icon-xl",
  md: "size-icon-art",
  lg: "size-icon-display",
  fit: "size-icon-art",
};

const RARITIES = new Set<string>(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

export interface GameTileProps {
  /** Atlas icon shown when `image` is absent or 0. */
  icon?: string | undefined;
  /** Optional item/ability texture. */
  image?: Texture | 0 | undefined;
  /** Display name (used for accessible label and optional caption). */
  name?: string | undefined;
  /** Accessible label override. */
  label?: string | undefined;
  /** Optional caption shown below the tile (overrides `showName` text). */
  caption?: string | undefined;
  /** Show `name` below the tile. */
  showName?: boolean | undefined;
  /** Tile size step: `sm` (`size-ability`), `md` (`size-slot`, default), `lg` (`size-art`) or `fit` (`w-full aspect-square`). */
  size?: GameTileSize | undefined;
  /** common, uncommon, rare, epic, legendary or mythic, styled natively via `Tile.rarity.<rarity>` (preserved even when selected); any other word frames as common; empty or an empty slot: no rarity. */
  rarity?: GameTileRarity | string | undefined;
  /** Remaining cooldown in seconds (>0 enables radial wipe sweep + countdown, with one decimal under 10 seconds). Default 0. */
  cooldown?: number | undefined;
  /** Full cooldown duration in seconds (default 1); zero or less draws the sweep full. */
  cooldownMax?: number | undefined;
  /** Top-start hotkey label (e.g. `"Q"`, `"1"`). */
  hotkey?: string | undefined;
  /** Top-start input action glyph (used when `hotkey` is omitted). */
  action?: string | undefined;
  /** Stack count shown at bottom-end when > 1. Default 0. */
  count?: number | undefined;
  /** Resource cost shown at bottom-start, hidden while cooling, empty or locked; empty: none. */
  cost?: string | undefined;
  /** Cost cannot be paid right now (dims face and tints cost in danger). */
  unaffordable?: boolean | undefined;
  /** Current charges, a count (shown at top-end when `maxCharges > 1`). Default 0. */
  charges?: number | undefined;
  /** Maximum charges, a count (>1 displays the charge badge in place of the equipped mark). Default 0. */
  maxCharges?: number | undefined;
  /** Filled rank/charge pips below the tile, a count. Default 0. */
  pips?: number | undefined;
  /** Total pips below the tile, a count (>0 renders pip row). Default 0. */
  maxPips?: number | undefined;
  /** Selected state: a gilt rim in place of the rarity's, and corner marks. */
  selected?: boolean | undefined;
  /** Equipped: a small gilt diamond on the top-end corner. */
  equipped?: boolean | undefined;
  /** Words on a gilt tab in place of the equipped diamond (E, 2H); empty: the diamond. */
  equippedMark?: string | undefined;
  /** Active / toggled / ready highlight. */
  active?: boolean | undefined;
  /** Locked state (disabled + lock badge; with no `icon` the lock is the face). */
  locked?: boolean | undefined;
  /** Disabled / unavailable state; the face is tinted and presses are ignored. */
  disabled?: boolean | undefined;
  /** Loading state (replaces content with a single centered `<Spinner>`). */
  loading?: boolean | undefined;
  /** Empty recessed slot well (no `+` icon). */
  empty?: boolean | undefined;
  /** Optional faint silhouette atlas icon shown inside an empty recessed slot (e.g. paperdoll slot hint). */
  emptyIcon?: string | undefined;
  /** Value description for screen readers. */
  valueText?: string | undefined;
  /** Fires when the player presses the tile, with the press event; when omitted, renders as a non-interactive tile. */
  onPress?: ((e: UiEvent) => void) | undefined;
  /** Extra classes on the outer tile wrapper. */
  class?: string | undefined;
  /** Optional extra overlay children inside the tile face. */
  children?: UiChild | undefined;
}

/**
 * One item, ability or command as a square tile: its icon, rarity, stack
 * count, cost, charges, hotkey and cooldown, with selected, equipped and
 * locked states. Unified game tile for inventory slots, equipment, abilities, strategy
 * commands and puzzle boosters: a rarity rim (`Tile.rarity.<rarity>`) with
 * the rarity's light rising from the tile's foot (`GameTile.glow.<rarity>`),
 * a sunk well with a dull diamond when empty, a gilt rim and corner marks
 * when selected, a gilt diamond when equipped, stroked figures for the
 * count, cost and charges, a keycap for the hotkey and native radial
 * `wipe` cooldowns.
 *
 * Also known as: inventory slot, ability icon, skill button, action slot, hotbar slot, item icon, equipment slot.
 */
export function GameTile(props: GameTileProps): UiChild {
  const size = () => props.size ?? "md";
  const empty = () => props.empty === true;
  const loading = () => props.loading === true;
  const locked = () => props.locked === true;
  const disabled = () => props.disabled === true || locked() || loading();
  const cooling = () => (props.cooldown ?? 0) > 0 && !empty() && !loading();
  const coolFraction = () => {
    const max = props.cooldownMax ?? 1;
    return max > 0 ? Math.min(Math.max((props.cooldown ?? 0) / max, 0), 1) : 1;
  };
  const rarityKey = () => (empty() || !props.rarity ? undefined : RARITIES.has(props.rarity) ? props.rarity : "common");
  const raritySlot = () => (rarityKey() ? packClass("Tile", "rarity", rarityKey()) : "");
  const frameClasses = () =>
    `relative group/tile p-0 ${packClass("GameTile", "tile")} ${BOX_SIZE[size()]} ${packClass("Tile", "frame")} ${raritySlot()} ${packClass("GameTile", "tile-state")}`;

  const innerContent = () => (
    <>
      <View class={`absolute inset-0 flex items-center justify-center overflow-hidden ${packClass("Tile", "face")}`}>
        <Show when={rarityKey() && !loading()}>
          <View class={`absolute inset-0 pointer-events-none ${packClass("GameTile", "glow", rarityKey())}`} />
        </Show>
        <Show when={!loading()} fallback={<Spinner size="sm" name={props.label ?? props.name} />}>
          <Show
            when={!empty()}
            fallback={
              <View class={`size-full items-center justify-center ${packClass("GameTile", "empty-well")}`}>
                <Show when={props.emptyIcon} fallback={<View class={`pointer-events-none ${packClass("GameTile", "empty-mark")}`} />}>
                  <Icon
                    name={props.emptyIcon!}
                    class={`${ICON_SIZE[size()]} pointer-events-none ${packClass("GameTile", "placeholder")}`}
                  />
                </Show>
              </View>
            }
          >
            <Show
              when={(props.image ?? 0) !== 0}
              fallback={
                <Show when={props.icon || locked()}>
                  <Icon
                    name={locked() && !props.icon ? "lock" : (props.icon ?? "")}
                    class={`${ICON_SIZE[size()]} ${packClass("GameTile", "face-veil", cooling() || props.unaffordable ? "veiled" : undefined)} ${packClass("GameTile", "face-tint", disabled() ? "disabled" : undefined)}`}
                  />
                </Show>
              }
            >
              <Image
                src={props.image}
                class={`size-full object-cover ${packClass("GameTile", "face-veil", cooling() || props.unaffordable ? "veiled" : undefined)} ${packClass("GameTile", "face-tint", disabled() ? "disabled" : undefined)}`}
              />
            </Show>
          </Show>
        </Show>

        <Show when={cooling()}>
          <View
            class={`absolute inset-0 pointer-events-none ${packClass("Tile", "cooldown")} ${packClass("Ability", "sweep")}`}
            wipe={coolFraction()}
            wipeCcw
          />
          <View class="absolute inset-0 flex items-center justify-center pointer-events-none">
            <Text class={`${packClass("GameTile", "cooldown-text")} whitespace-nowrap`}>
              {(props.cooldown ?? 0) < 10
                ? formatNumber(props.cooldown ?? 0, { decimals: 1 })
                : formatDuration(props.cooldown ?? 0)}
            </Text>
          </View>
        </Show>

        <Show when={locked() && props.icon && !loading()}>
          <View class={`absolute inset-0 flex items-center justify-center pointer-events-none ${packClass("GameTile", "lock-veil")}`}>
            <Icon name="lock" class={`size-icon ${packClass("GameTile", "lock-icon")}`} />
          </View>
        </Show>

        {props.children}
      </View>

      <Show when={(props.hotkey || props.action) && !loading()}>
        <View class={`absolute top-xxs start-xxs px-1 py-0.5 items-center pointer-events-none ${packClass("GameTile", "hotkey")}`}>
          <Text
            class="whitespace-nowrap"
            glyph={props.hotkey ? undefined : props.action}
          >
            {props.hotkey ?? ""}
          </Text>
        </View>
      </Show>

      <Show when={(props.maxCharges ?? 0) > 1 && !empty() && !locked() && !loading()}>
        <View class="absolute top-xxs end-xs pointer-events-none">
          <Text class={`${packClass("GameTile", "charges")} whitespace-nowrap`}>{formatNumber(props.charges ?? 0)}</Text>
        </View>
      </Show>

      <Show when={props.equipped && (props.maxCharges ?? 0) <= 1 && !empty() && !loading()}>
        <Show
          when={props.equippedMark}
          fallback={<View class={`absolute top-0 end-0 pointer-events-none ${packClass("GameTile", "equipped")}`} />}
        >
          <View class={`absolute top-0 end-0 px-1 py-0.5 pointer-events-none ${packClass("GameTile", "equipped-tab")}`}>
            <Text class="whitespace-nowrap">{props.equippedMark}</Text>
          </View>
        </Show>
      </Show>

      <Show when={props.cost && !cooling() && !empty() && !locked() && !loading()}>
        <View class="absolute bottom-xxs start-xs pointer-events-none">
          <Text class={`${packClass("GameTile", "cost")} ${packClass("GameTile", "cost-ink", props.unaffordable ? "unaffordable" : undefined)} whitespace-nowrap`}>{props.cost}</Text>
        </View>
      </Show>

      <Show when={(props.count ?? 0) > 1 && !empty() && !loading()}>
        <View class="absolute bottom-xxs end-xs pointer-events-none">
          <Text class={`${packClass("GameTile", "count")} whitespace-nowrap`}>{formatNumber(props.count ?? 0)}</Text>
        </View>
      </Show>

      <Show when={props.selected && !loading()}>
        <View class={`absolute top-xxs start-xxs size-dot-lg border-t-thick border-s-thick pointer-events-none ${packClass("GameTile", "reticle")}`} />
        <View class={`absolute top-xxs end-xxs size-dot-lg border-t-thick border-e-thick pointer-events-none ${packClass("GameTile", "reticle")}`} />
        <View class={`absolute bottom-xxs start-xxs size-dot-lg border-b-thick border-s-thick pointer-events-none ${packClass("GameTile", "reticle")}`} />
        <View class={`absolute bottom-xxs end-xxs size-dot-lg border-b-thick border-e-thick pointer-events-none ${packClass("GameTile", "reticle")}`} />
      </Show>
    </>
  );

  const captionText = () => props.caption ?? (props.showName ? props.name : undefined);

  return (
    <View
      class={`@Layout.content flex-col items-center gap-xs ${size() === "fit" ? "w-full" : ""} ${props.class ?? ""}`}
      data-selected={props.selected || undefined}
    >
      <Show
        when={props.onPress !== undefined}
        fallback={
          <View
            class={frameClasses()}
            label={props.label ?? props.name}
            valueText={props.valueText}
            busy={loading() || undefined}
            data-active={props.active || undefined}
            data-empty={empty() || undefined}
            data-locked={locked() || undefined}
            data-equipped={props.equipped || undefined}
            data-selected={props.selected || undefined}
            data-rarity={props.rarity || undefined}
          >
            {innerContent()}
          </View>
        }
      >
        <Button
          variant="ghost"
          class={frameClasses()}
          label={props.label ?? props.name}
          valueText={props.valueText}
          pressed={props.selected}
          disabled={disabled()}
          onPress={props.onPress}
          data-active={props.active || undefined}
          data-empty={empty() || undefined}
          data-locked={locked() || undefined}
          data-equipped={props.equipped || undefined}
          data-selected={props.selected || undefined}
          data-rarity={props.rarity || undefined}
        >
          {innerContent()}
        </Button>
      </Show>

      <Show when={(props.maxPips ?? 0) > 0}>
        <View class="flex-row items-center justify-center gap-xxs" role="meter" valueMin={0} valueMax={props.maxPips} valueNow={props.pips ?? 0}>
          <For each={Array.from({ length: props.maxPips ?? 0 }, (_, i) => i)}>
            {(i) => (
              <View class={`${packClass("Ability", "pip")} ${i() < (props.pips ?? 0) ? packClass("Ability", "pip", "on") : ""}`} />
            )}
          </For>
        </View>
      </Show>

      <Show when={captionText()}>
        <Text class={`${packClass("GameTile", "caption")} text-center max-w-full truncate`}>
          {captionText()}
        </Text>
      </Show>
    </View>
  );
}

const press = () => {};

export const ground = "panel" as const;

export const fixtures: Record<string, Partial<GameTileProps>> = {
  default: { name: "Ember Blade", icon: "sword", rarity: "legendary", hotkey: "1", count: 1, equipped: true, showName: true, onPress: press },
  large: { name: "Phoenix Crown", icon: "crown", rarity: "mythic", size: "lg", showName: true, onPress: press },
  common: { name: "Iron Ore", icon: "crate", rarity: "common", count: 48, showName: true, onPress: press },
  cooldown: { name: "Fireball", icon: "fire", rarity: "epic", hotkey: "Q", cooldown: 3.4, cooldownMax: 8, cost: "40", charges: 2, maxCharges: 3, pips: 2, maxPips: 3, onPress: press },
  stack: { name: "Health Potion", icon: "potion", rarity: "rare", count: 12, hotkey: "2", showName: true, onPress: press },
  selected: { name: "Storm Crystal", icon: "gem", rarity: "mythic", selected: true, showName: true, onPress: press },
  locked: { name: "Sealed Relic", icon: "key", rarity: "epic", locked: true, showName: true, onPress: press },
  loading: { name: "Loading", loading: true, showName: true },
  empty: { empty: true, emptyIcon: "shield", caption: "Off hand", showName: true, onPress: press },
};
