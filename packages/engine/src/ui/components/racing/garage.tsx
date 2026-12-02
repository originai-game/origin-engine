import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { StatBar } from "../hud/stat-bar";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import "./racing.en.strings.ts";

export interface RacingGarageProps {
  class?: string;
  /** The page's heading; empty takes the kit's (Garage). */
  title?: string;
  /** The cars in the game's order, keyed rows of { id, title, body, image, owned, locked, affordable, price }: title the car's name, body its class line, image a texture (og.load.texture, 0 none); owned the player has it; locked it cannot be had yet; affordable the game allows buying it now (false disables Buy and names it Too costly); price what buying costs or why it is locked, as the game words it (12,500 cr, Reach level 12). */
  vehicles?: ReadonlyArray<{ id: string; title: string; body: string; image: Texture | 0; owned: boolean; locked: boolean; affordable: boolean; price: string }>;
  /** The car in view (its tile selected, its stats shown, the action for it); empty is none. */
  shown: string;
  /** The shown car's place in vehicles, from 0, read out as n of N beside the arrows (the game keeps it with shown). */
  index: number;
  /** The car the player drives now (Driving); empty is none. */
  chosen: string;
  /** The shown car's ratings, keyed rows of { id, label, value, max, text }: label as the game words it (Speed); value over max fills the bar; text the figure shown beside it (8.4). */
  stats?: ReadonlyArray<{ id: string; label: string; value: number; max: number; text: string }>;
  /** Previous car. */
  onTabPrev?: (e: UiEvent) => void;
  /** Next car. */
  onTabNext?: (e: UiEvent) => void;
  /** Back. */
  onBack?: (e: UiEvent) => void;
  /** Choose a car from its tile. */
  onChoose?: (e: UiEvent, id: string) => void;
  /** Drive the shown car. */
  onSelect?: (e: UiEvent, id: string) => void;
  /** Buy the shown car. */
  onBuy?: (e: UiEvent, id: string) => void;
}

const buttonBase = `max-w-full flex-row flex-wrap items-center justify-center gap-1 ${packClass("RacingGarage", "button")}`;
const stepButton = `size-control items-center justify-center p-0 ${packClass("RacingGarage", "step")}`;
const goButton = `max-w-full flex-row flex-wrap items-center justify-center gap-1 ${packClass("RacingGarage", "go")} @Layout.action min-w-action`;
const keyCap = `@Layout.content pointer-coarse:hidden ${packClass("RacingGarage", "keycap")}`;

/**
 * Choosing a car: the shown car large (its picture, name and class) with
 * arrows to step the cars, a strip of tiles to jump to one, the shown
 * car's ratings as bars, and one action for it: Drive when owned, Buy
 * with its price when it can be had, a disabled Locked with the reason
 * when it cannot, Driving when it is already the player's car. The game
 * owns prices, unlocking and every rating; the garage reports the car's
 * key and Back.
 */
export function RacingGarage(props: RacingGarageProps) {
  const heading = () => ((props.title ?? "") !== "" ? (props.title ?? "") : t("racing.garage.title"));
  const vehicles = () => props.vehicles ?? [];
  const stats = () => props.stats ?? [];
  const shownVehicle = () => vehicles().find((v) => v.id === props.shown);
  return (
    <View class={`@container/garage-body @Layout.fill relative flex-col gap-6 w-full overflow-hidden ${packClass("RacingGarage", "root")} p-6 ${props.class ?? ""}`} role="group" label={heading()}>
      <Show when={shownVehicle()?.image} keyed>
        {(img) => <Image src={img()} class="absolute inset-0 size-full" />}
      </Show>
      <View class={`absolute inset-0 pointer-events-none ${packClass("RacingGarage", "shade")} @max-reflow/garage-body:bottom-auto @max-reflow/garage-body:h-19/50`} />
      <View class="relative flex-row w-full @Layout.content">
        <Text class={`self-start ${packClass("RacingGarage", "heading")} ${packClass("Plate", "frame", "tag")}`}>{heading()}</Text>
      </View>
      <Show when={vehicles().length} fallback={
        <View class="relative flex-col items-center justify-center gap-4 w-full h-full" role="status">
          <EmptyState icon="flag" title={t("racing.garage.empty")} />
          <Button class={buttonBase} label={t("racing.garage.back")} onPress={(e) => props.onBack?.(e)} onAction={{ back: (e) => props.onBack?.(e) }}>
            <Text glyph="back" class={keyCap} />
            <Text>{t("racing.garage.back")}</Text>
          </Button>
        </View>
      }>
        <Scroll class={`relative w-full ${packClass("RacingGarage", "list")}`} contentClass="flex-row flex-wrap items-end justify-between gap-x-8 gap-y-4 @max-reflow/garage-body:flex-col @max-reflow/garage-body:flex-nowrap @max-reflow/garage-body:items-stretch @max-reflow/garage-body:justify-end">
          <View
            class="relative flex-col items-start @Layout.text max-w-full @max-reflow/garage-body:w-full @max-reflow/garage-body:@Layout.content"
            onAction={{ tabPrev: (e) => props.onTabPrev?.(e), tabNext: (e) => props.onTabNext?.(e) }}
          >
            <Show when={shownVehicle()} keyed>
              {(v) => (
                <View class="flex-col gap-1.5 w-full" label={v().title}>
                  <Show when={!v().image}>
                    <View class={`relative w-full aspect-[3.2] overflow-hidden items-center justify-center ${packClass("Well", "frame")}`}>
                      <View class={`absolute inset-0 ${packClass("RacingGarage", "spotlight")} pointer-events-none`} />
                      <Icon class={`relative size-icon-display ${packClass("RacingGarage", "vehicle")}`} name={v().locked ? "lock" : "flag"} />
                    </View>
                  </Show>
                  <Badge tone="accent" variant="soft" class="self-start">{v().body}</Badge>
                  <Text class={`w-full text-start ${packClass("RacingGarage", "title")} line-clamp-3 overflow-hidden`}>{v().title}</Text>
                </View>
              )}
            </Show>
            <Toolbar class="flex-row flex-wrap items-center gap-4" label={t("racing.garage.vehicles")}>
              <Button class={stepButton} label={t("racing.garage.prev")} onPress={(e) => props.onTabPrev?.(e)}>
                <Icon name="back" class={`size-icon-lg ${packClass("RacingGarage", "step-icon")}`} />
              </Button>
              <Text class={`min-w-xl text-center whitespace-nowrap ${packClass("RacingGarage", "count")}`}>
                {t("racing.garage.count", { n: props.index + 1, total: vehicles().length })}
              </Text>
              <Button class={stepButton} label={t("racing.garage.next")} onPress={(e) => props.onTabNext?.(e)}>
                <Icon name="back" class={`size-icon-lg rotate-180 ${packClass("RacingGarage", "step-icon")}`} />
              </Button>
            </Toolbar>
          </View>
          <View class={`@Layout.viewport max-w-full flex-col gap-3 @max-reflow/garage-body:w-full @max-reflow/garage-body:@Layout.content ${packClass("Panel", "frame", "tight")}`}>
            <View class="flex-col gap-3" role="list" label={t("racing.garage.stats")}>
              <For each={stats()} key={(s) => s.id}>
                {(s) => (
                  <View class="@Layout.text" role="listitem">
                    <StatBar value={s().value} max={s().max} kind="stamina" label={s().label} showValue valueText={s().text} low={0} critical={0} bare name={s().label} />
                  </View>
                )}
              </For>
            </View>
            <Show when={shownVehicle()?.locked && shownVehicle()?.price}>
              <Badge tone="warn" variant="soft" class="self-end">
                {shownVehicle()!.price}
              </Badge>
            </Show>
            <Toolbar class="flex-row flex-wrap justify-end gap-2 @max-reflow/garage-body:w-full" label={heading()}>
              <Button class={buttonBase} label={t("racing.garage.back")} onPress={(e) => props.onBack?.(e)} onAction={{ back: (e) => props.onBack?.(e) }}>
                <Text glyph="back" class={keyCap} />
                <Text>{t("racing.garage.back")}</Text>
              </Button>
              <Show when={shownVehicle()} keyed>
                {(v) => (
                  <Show
                    when={v().locked}
                    fallback={
                      <Show
                        when={v().owned}
                        fallback={
                          <Button variant="primary" class={goButton} disabled={!v().affordable} label={t("racing.garage.buy", { price: v().price })} onPress={(e) => props.onBuy?.(e, v().id)}>
                            <Text>{t("racing.garage.buy", { price: v().price })}</Text>
                            <Show when={!v().affordable}>
                              <Text>{t("racing.garage.short")}</Text>
                            </Show>
                          </Button>
                        }
                      >
                        <Button variant="primary" class={goButton} disabled={v().id === props.chosen} label={v().id === props.chosen ? t("racing.garage.driving") : t("racing.garage.select")} onPress={(e) => props.onSelect?.(e, v().id)}>
                          <Text>{v().id === props.chosen ? t("racing.garage.driving") : t("racing.garage.select")}</Text>
                        </Button>
                      </Show>
                    }
                  >
                    <Button variant="primary" class={goButton} disabled={true} description={v().price} label={t("racing.garage.locked")}>
                      <Text>{t("racing.garage.locked")}</Text>
                    </Button>
                  </Show>
                )}
              </Show>
            </Toolbar>
          </View>
        </Scroll>
        <Scroll class={`relative max-w-full ${packClass("RacingGarage", "strip")}`} contentClass="@Layout.content min-w-full p-0.5">
          <Toolbar class="flex-row flex-nowrap items-stretch gap-2" label={t("racing.garage.vehicles")} onAction={{ tabPrev: (e) => props.onTabPrev?.(e), tabNext: (e) => props.onTabNext?.(e) }}>
            <For each={vehicles()} key={(v) => v.id}>
              {(v) => (
                <Button variant="ghost" pressed={v().id === props.shown} selected={v().id === props.shown}
                  class={`flex-row items-center justify-center gap-1 @Layout.content w-tile min-h-lg px-2.5 py-1.5 ${packClass("RacingGarage", "tab")} ${v().id === props.shown ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${v().locked ? packClass("RacingGarage", "tab", "locked") : packClass("RacingGarage", "tab", "open")}`}
                  label={v().title}
                  onPress={(e) => props.onChoose?.(e, v().id)}
                >
                  <View class="flex-col gap-1 w-full items-start">
                    <Text class={`w-full text-start ${packClass("RacingGarage", "tab-title")} ${v().locked ? packClass("RacingGarage", "tab", "locked") : packClass("RacingGarage", "tab", "open")}`}>{v().title}</Text>
                    <Badge
                      tone={v().id === props.chosen ? "accent" : v().locked ? "neutral" : v().owned ? "success" : "gold"}
                      variant={v().id === props.chosen ? "solid" : "soft"}
                      class="max-w-full"
                    >
                      {v().id === props.chosen ? t("racing.garage.driving") : v().locked ? t("racing.garage.locked") : v().owned ? t("racing.garage.owned") : v().price}
                    </Badge>
                  </View>
                </Button>
              )}
            </For>
          </Toolbar>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RacingGarageProps>> = {
  default: { "title": "", "shown": "gt", "index": 1, "chosen": "hatch", "vehicles": [{ "id": "hatch", "title": "Pulse Hatch", "body": "Class D · Front drive", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "gt", "title": "Corsa GT", "body": "Class B · Rear drive", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "rally", "title": "Talon Rally", "body": "Class B · All-wheel drive", "image": 0, "owned": false, "locked": false, "affordable": true, "price": "18,500 cr" }, { "id": "proto", "title": "Vanta LMP", "body": "Class S · Prototype", "image": 0, "owned": false, "locked": true, "affordable": true, "price": "Reach level 20" }], "stats": [{ "id": "speed", "label": "Speed", "value": 7.8, "max": 10, "text": "7.8" }, { "id": "accel", "label": "Acceleration", "value": 6.9, "max": 10, "text": "6.9" }, { "id": "handling", "label": "Handling", "value": 8.4, "max": 10, "text": "8.4" }, { "id": "braking", "label": "Braking", "value": 7.1, "max": 10, "text": "7.1" }] },
  selected: { "title": "", "shown": "hatch", "index": 0, "chosen": "hatch", "vehicles": [{ "id": "hatch", "title": "Pulse Hatch", "body": "Class D · Front drive", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "gt", "title": "Corsa GT", "body": "Class B · Rear drive", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }], "stats": [{ "id": "speed", "label": "Speed", "value": 5.2, "max": 10, "text": "5.2" }, { "id": "handling", "label": "Handling", "value": 7.7, "max": 10, "text": "7.7" }] },
  buy: { "title": "", "shown": "rally", "index": 1, "chosen": "hatch", "vehicles": [{ "id": "hatch", "title": "Pulse Hatch", "body": "Class D · Front drive", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "rally", "title": "Talon Rally", "body": "Class B · All-wheel drive", "image": 0, "owned": false, "locked": false, "affordable": true, "price": "18,500 cr" }], "stats": [{ "id": "speed", "label": "Speed", "value": 7.2, "max": 10, "text": "7.2" }, { "id": "handling", "label": "Handling", "value": 8.9, "max": 10, "text": "8.9" }] },
  short: { "title": "", "shown": "rally", "index": 1, "chosen": "hatch", "vehicles": [{ "id": "hatch", "title": "Pulse Hatch", "body": "Class D · Front drive", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "rally", "title": "Talon Rally", "body": "Class B · All-wheel drive", "image": 0, "owned": false, "locked": false, "affordable": false, "price": "18,500 cr" }], "stats": [{ "id": "speed", "label": "Speed", "value": 7.2, "max": 10, "text": "7.2" }, { "id": "handling", "label": "Handling", "value": 8.9, "max": 10, "text": "8.9" }] },
  locked: { "title": "", "shown": "proto", "index": 1, "chosen": "hatch", "vehicles": [{ "id": "hatch", "title": "Pulse Hatch", "body": "Class D · Front drive", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "proto", "title": "Vanta LMP", "body": "Class S · Prototype", "image": 0, "owned": false, "locked": true, "affordable": true, "price": "Reach level 20" }], "stats": [{ "id": "speed", "label": "Speed", "value": 9.8, "max": 10, "text": "9.8" }, { "id": "handling", "label": "Handling", "value": 9.1, "max": 10, "text": "9.1" }] },
  empty: { "title": "", "shown": "", "index": 0, "chosen": "", "vehicles": [], "stats": [] },
  overflow: { "title": "Garage of the Grand Touring Championship", "shown": "v7", "index": 6, "chosen": "v1", "vehicles": [{ "id": "v1", "title": "Pulse Hatch", "body": "Class D", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "v2", "title": "Corsa GT", "body": "Class B", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "v3", "title": "Talon Rally", "body": "Class B", "image": 0, "owned": false, "locked": false, "affordable": true, "price": "18,500 cr" }, { "id": "v4", "title": "Vanta LMP", "body": "Class S", "image": 0, "owned": false, "locked": true, "affordable": true, "price": "Reach level 20" }, { "id": "v5", "title": "Kestrel Roadster", "body": "Class C", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "v6", "title": "Basalt Truck", "body": "Class D", "image": 0, "owned": false, "locked": false, "affordable": true, "price": "9,900 cr" }, { "id": "v7", "title": "Meridian Hyperion Twin-Turbo Competizione Evoluzione", "body": "Class S · Mid-engine · Carbon monocoque · Limited series", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }, { "id": "v8", "title": "Nimbus EV", "body": "Class A", "image": 0, "owned": false, "locked": true, "affordable": true, "price": "Win the Coastal Cup" }, { "id": "v9", "title": "Ridge Buggy", "body": "Class C", "image": 0, "owned": false, "locked": false, "affordable": true, "price": "6,200 cr" }, { "id": "v10", "title": "Solace Coupe", "body": "Class A", "image": 0, "owned": true, "locked": false, "affordable": true, "price": "" }], "stats": [{ "id": "speed", "label": "Top speed", "value": 9.9, "max": 10, "text": "9.9" }, { "id": "accel", "label": "Acceleration", "value": 9.6, "max": 10, "text": "9.6" }, { "id": "handling", "label": "Handling", "value": 7.4, "max": 10, "text": "7.4" }, { "id": "braking", "label": "Braking", "value": 8.8, "max": 10, "text": "8.8" }, { "id": "offroad", "label": "Off-road", "value": 1.2, "max": 10, "text": "1.2" }] },
};
