import { useDockedHudSlot } from "../../layout/hud-stage";
import { For, Icon, Image, Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { HudPlate } from "../hud/hud-plate";
import "./shooter.en.strings.ts";

export interface PickupItem {
  id: string;
  /** What the game calls it. */
  name: string;
  /** Its art, a texture (og.load.texture); 0 draws the glyph in its place. */
  icon?: Texture | 0;
  /** An icon of the atlas, drawn when there is no art; empty is none. */
  glyph?: string;
  /** The count gained (+30). */
  quantity?: number;
  /** common, rare, epic or legendary: the edge's and the count's colour. */
  rarity?: string;
}

export interface ShooterPickupsProps {
  class?: string;
  /**
   * What the player just picked up, newest first. The game trims old rows
   * (a phone shows the newest); a new row slides in from the screen's edge
   * and an old one fades out. Read only.
   */
  items?: ReadonlyArray<PickupItem>;
}

/**
 * The pickup feed lower on the screen's side: each row an icon, the item's
 * name and the count gained on a dark glass that fades toward the middle,
 * its edge at the screen's side tinted by rarity. Read only. A row the For
 * removes fades out on exit: by itself; the rows' FLIP reflow (the svelte's
 * animate:flip) has no TSX surface and is dropped, as is the row's
 * right-to-left mirror.
 */
export function ShooterPickups(props: ShooterPickupsProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`@Layout.content group/dock-shooter-pickups @container/shooter-pickups flex-col items-end gap-y-1.25 max-w-full text-fg ${props.class ?? ""}`} role="log" label={t("shooter.pickups.name")} data-compact={dock?.().compact}>
      <For each={props.items ?? []} key={(p) => p.id}>
        {(p, i) => (
          <View
            class={`group/pickup relative flex-row items-center @Layout.text max-w-full @max-reflow/shooter-pickups:data-later:hidden group-data-compact/dock-shooter-pickups:data-later:hidden transition duration-base ease-out starting:opacity-0 starting:translate-x-lg exit:opacity-0`}
            label={t("shooter.pickups.row", { name: p().name, quantity: p().quantity ?? 0 })}
            data-rarity-rare={p().rarity === "rare"}
            data-rarity-epic={p().rarity === "epic"}
            data-rarity-legendary={p().rarity === "legendary"}
            data-later={i() >= 1}
          >
            <HudPlate variant="ribbon" compact class="gap-x-2 pe-0 overflow-hidden">
            <View class="@Layout.content my-0.5 size-icon @max-reflow/shooter-pickups:size-icon-sm group-data-compact/dock-shooter-pickups:size-icon-sm rounded-control overflow-hidden bg-plate-hi">
              <Show when={p().icon} fallback={
                <Show when={p().glyph}>
                  <Icon class="size-full text-fg" name={p().glyph} />
                </Show>
              }>
                <Image class="size-full" src={p().icon} />
              </Show>
            </View>
            <Text class="@Layout.text text-sm font-semibold whitespace-nowrap truncate @max-reflow/shooter-pickups:text-caption group-data-compact/dock-shooter-pickups:text-caption">{p().name}</Text>
            <Text
              class={`@Layout.content text-sm font-bold tabular-nums whitespace-nowrap text-fg-muted @max-reflow/shooter-pickups:text-caption group-data-compact/dock-shooter-pickups:text-caption group-data-rarity-rare/pickup:text-rare group-data-rarity-epic/pickup:text-epic group-data-rarity-legendary/pickup:text-gold`}
            >
              {t("shooter.pickups.count", { quantity: formatNumber(p().quantity ?? 0) })}
            </Text>
            <View
              class={`@Layout.content self-stretch w-indicator -my-1 bg-fg-muted group-data-rarity-rare/pickup:bg-rare group-data-rarity-rare/pickup:shadow-glow-sm group-data-rarity-rare/pickup:shadow-rare group-data-rarity-epic/pickup:bg-epic group-data-rarity-epic/pickup:shadow-glow-sm group-data-rarity-epic/pickup:shadow-epic group-data-rarity-legendary/pickup:bg-gold group-data-rarity-legendary/pickup:shadow-glow-sm group-data-rarity-legendary/pickup:shadow-gold`}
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
