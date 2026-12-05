import { For, Icon, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { Spinner } from "../base/spinner";
import "./pickup-feed.en.strings.ts";
import { HudLabel, HudPlate } from "./hud-plate";

export interface PickupFeedItem {
  /** A stable key for the entry. */
  id: string;
  /** Its name (Iron ore). */
  name: string;
  /** An icon of the atlas; empty is none. */
  icon?: string;
  /** A signed change, written +12 or -40 (0 when unset); a negative one is marked as a loss and plays the purchase sound, any other the reward sound. */
  quantity?: number;
  /** Its caption (Crafting material); empty is none. */
  detail?: string;
}

export interface PickupFeedProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The feed heading, also its accessible name; empty uses Pickups. */
  label?: string;
  /** Keyed entries, in the order shown. The game owns ordering, expiry and retention; quantity is a signed change. No timers run in this document. Empty shows No pickups. */
  items?: ReadonlyArray<PickupFeedItem>;
  /** Waiting for pickup data: a spinner and Loading in place of the entries, so stale entries are hidden. */
  loading?: boolean;
  /** Hide the plate completely when there are no pickups and not loading. Default false. */
  hideWhenEmpty?: boolean;
}

/**
 * What the player just picked up or spent: a feed of items, each with its
 * icon, name, caption and signed quantity, under a heading. Straight over
 * the scene: the heading as a caption, then the entries, each a compact
 * translucent capsule (HudPlate ribbon) with a start mark in its trend's
 * colour. The game owns ordering, expiry and retention, and the empty
 * state says so. Read only.
 *
 * Also known as: item feed, loot feed, pickup log, inventory toast, resource gain, item notification.
 */
export function PickupFeed(props: PickupFeedProps) {
  const hidden = () => (props.hideWhenEmpty ?? false) && !(props.loading ?? false) && (props.items ?? []).length === 0;
  return (
    <Show when={!hidden()}>
      <View class={`flex-col items-start max-w-full ${packClass("Feed", "plate")} ${props.class ?? ""}`} label={(props.label ?? "") !== "" ? props.label : t("hud.pickup-feed.name")} busy={props.loading}>
        <HudLabel class="max-w-full truncate normal-case tracking-normal">{(props.label ?? "") !== "" ? props.label : t("hud.pickup-feed.name")}</HudLabel>
        <Show when={props.loading} fallback={
          <>
            <View class="flex-col items-start max-w-full gap-y-1" role="log" live="polite">
              <For each={props.items ?? []} key={(item) => item.id}>
                {(item) => (
                  <HudPlate
                    variant="ribbon"
                    accent="start"
                    tone={(item().quantity ?? 0) < 0 ? "danger" : "gold"}
                    compact
                    class={`items-center max-w-full gap-x-2 ps-3 ${packClass("PickupFeed", "item")}`}
                  >
                    <Show when={item().icon}>
                      <Icon class={`@Layout.content size-icon-xl ${packClass("PickupFeed", "icon")}`} name={item().icon} />
                    </Show>
                    <View class="flex-col @Layout.text min-w-0">
                      <Text class={`${packClass("PickupFeed", "name")} whitespace-nowrap truncate`}>{item().name}</Text>
                      <Show when={item().detail}>
                        <Text class={`${packClass("PickupFeed", "detail")} truncate`}>{item().detail}</Text>
                      </Show>
                    </View>
                    <Text class={`@Layout.content ${packClass("PickupFeed", "quantity")} whitespace-nowrap`} data-down={(item().quantity ?? 0) < 0} cue="pop" sound={(item().quantity ?? 0) < 0 ? "purchase" : "reward"}>
                      {(item().quantity ?? 0) > 0 ? "+" : ""}{formatNumber(item().quantity ?? 0)}
                    </Text>
                  </HudPlate>
                )}
              </For>
            </View>
            <Show when={(props.items ?? []).length === 0}>
              <Text class={`${packClass("PickupFeed", "note")} ${packClass("Hud", "text")} ${packClass("PickupFeed", "note-ink")}`}>{t("hud.pickup-feed.empty")}</Text>
            </Show>
          </>
        }>
          <View class="flex-row items-center gap-x-2">
            <Spinner name={t("hud.pickup-feed.loading")} />
            <Text class={`${packClass("PickupFeed", "note")} ${packClass("Hud", "text")} ${packClass("PickupFeed", "note-ink")}`} role="status">{t("hud.pickup-feed.loading")}</Text>
          </View>
        </Show>
      </View>
    </Show>
  );
}

export const fixtures: Record<string, Partial<PickupFeedProps>> = {
  default: {"label":"Recovered supplies","items":[{"id":"ore-7","name":"Iron ore","icon":"gem","quantity":12,"detail":"Crafting material"},{"id":"key-2","name":"Observatory key","icon":"key","quantity":1,"detail":"Quest item"},{"id":"spent","name":"Gold","icon":"coin","quantity":-40,"detail":"Supplies purchased"}],"loading":false},
  loading: {"loading":true,"items":[]},
  overflow: {"items":[{"id":"relic","name":"Fragment of the northern observatory mechanism","icon":"gem","quantity":123456,"detail":"Recovered from the abandoned expedition storehouse"}],"loading":false},
};
