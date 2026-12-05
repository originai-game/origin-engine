import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Icon, Image, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { HudPlate } from "../hud/hud-plate";
import "./shooter.en.strings.ts";

export interface PickupItem {
  /** The row's key; a new key slides in as a new row. */
  id: string;
  /** What the game calls it. */
  name: string;
  /** Its art, a texture (og.load.texture); 0 draws the glyph in its place. */
  icon?: Texture | 0;
  /** An icon of the atlas, drawn when there is no art; empty is none. */
  glyph?: string;
  /** The count gained (+30); always shown, absent reads +0. */
  quantity?: number;
  /** common, rare, epic or legendary: the edge's and the count's colour; any other value or absent is common. */
  rarity?: string;
}

export interface ShooterPickupsProps {
  /** Classes after its own on the column (a placement, a width). */
  class?: string;
  /**
   * What the player just picked up, newest first. The game trims old rows
   * (a phone shows the newest); a new row slides in from the screen's edge
   * and an old one fades out. Read only.
   */
  items?: ReadonlyArray<PickupItem>;
}

/**
 * What the player just picked up, newest first: each item's name and the
 * count gained, marked by rarity. The pickup feed lower on the screen's
 * side: each row an icon, the item's name and the count gained on a dark
 * glass that fades toward the middle, its edge at the screen's side tinted
 * by rarity. Read only. A row the For removes fades out on exit: by itself;
 * the rows' FLIP reflow (the svelte's animate:flip) has no TSX surface and
 * is dropped, as is the row's right-to-left mirror.
 *
 * Also known as: pickup feed, item feed, loot notifications, ammo pickups, acquired items, loot log.
 */
export function ShooterPickups(props: ShooterPickupsProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`@Layout.content group/dock-shooter-pickups @container/shooter-pickups flex-col items-end gap-y-1.25 max-w-full ${packClass("ShooterPickups", "root")} ${props.class ?? ""}`} role="log" label={t("shooter.pickups.name")} data-compact={dock?.().compact}>
      <For each={props.items ?? []} key={(p) => p.id}>
        {(p, i) => (
          <View
            class={`group/pickup relative flex-row items-center @Layout.text max-w-full group-data-compact/dock-shooter-pickups:data-later:hidden ${packClass("ShooterPickups", "item")}`}
            label={t("shooter.pickups.row", { name: p().name, quantity: p().quantity ?? 0 })}
            data-rarity-rare={p().rarity === "rare"}
            data-rarity-epic={p().rarity === "epic"}
            data-rarity-legendary={p().rarity === "legendary"}
            data-later={i() >= 1}
          >
            <HudPlate variant="ribbon" compact class="gap-x-2 pe-0 overflow-hidden">
            <View class={`@Layout.content my-0.5 size-icon-xl group-data-compact/dock-shooter-pickups:size-icon ${packClass("ShooterPickups", "icon-frame")} overflow-hidden`}>
              <Show when={p().icon} fallback={
                <Show when={p().glyph}>
                  <Icon class={`size-full ${packClass("ShooterPickups", "icon")}`} name={p().glyph} />
                </Show>
              }>
                <Image class="size-full" src={p().icon} />
              </Show>
            </View>
            <Text class={`@Layout.text ${packClass("ShooterPickups", "name")} whitespace-nowrap truncate`}>{p().name}</Text>
            <Text
              class={`@Layout.content ${packClass("ShooterPickups", "count")} whitespace-nowrap`}
            >
              {t("shooter.pickups.count", { quantity: formatNumber(p().quantity ?? 0) })}
            </Text>
            <View
              class={`@Layout.content self-stretch w-indicator -my-1 ${packClass("ShooterPickups", "rarity")}`}
            />
            </HudPlate>
          </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShooterPickupsProps>> = {
  default: {"items":[{"id":"frag","name":"Frag grenade","icon":0,"glyph":"bomb","quantity":1,"rarity":"legendary"},{"id":"cell","name":"Shield cell","icon":0,"glyph":"shield","quantity":2,"rarity":"rare"},{"id":"light","name":"Light rounds","icon":0,"glyph":"bolt","quantity":30,"rarity":"common"}]},
  epic: {"items":[{"id":"optic","name":"Holo optic","icon":0,"glyph":"gem","quantity":1,"rarity":"epic"}]},
  overflow: {"items":[{"id":"long","name":"Extended heavy magazine for the Northern Relay marksman rifle","icon":0,"glyph":"","quantity":123456,"rarity":"legendary"}]},
};
