import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { EmptyState } from "../base/empty-state";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import "./racing.en.strings.ts";

export interface GarageVehicle {
  /** The car's stable key: what shown and chosen name, and what the callbacks pass. */
  id: string;
  /** The car's name. */
  title: string;
  /** Its class line (Class B · Rear drive). */
  body: string;
  /** Its picture (og.load.texture); 0 shows a flag glyph (a lock when locked) on the showroom floor. */
  image: Texture | 0;
  /** The player has it: its tile reads Owned and the action is Drive. */
  owned: boolean;
  /** It cannot be had yet: its picture dims, its tile reads Locked and the action is a disabled Locked with price as the reason. */
  locked: boolean;
  /** The game allows buying it now (false disables Buy and names it Too costly). */
  affordable: boolean;
  /** What buying costs or why it is locked, as the game words it (12,500 cr, Reach level 12). */
  price: string;
}

export interface GarageStat {
  /** The rating's stable key. */
  id: string;
  /** The rating as the game words it (Speed). */
  label: string;
  /** The rating now, in the game's unit; value over max fills the bar, clamped to empty and full. */
  value: number;
  /** The rating that fills the bar, in the same unit as value. */
  max: number;
  /** The figure beside the bar (8.4). */
  text: string;
  /** The rating once the part in view is fitted, as the game computes it; equal to value (or absent) shows no delta. */
  next?: number;
  /** The delta as the game words it (+0.6, −0.2); empty or absent hides it, as does next equal to value. */
  deltaText?: string;
}

export interface GaragePart {
  /** The part's stable key: what part names and what onPart passes. */
  id: string;
  /** The part's name (Turbo, Slicks). */
  name: string;
  /** An icon of the style's atlas. Default gear; a locked part shows a lock. */
  icon?: string;
  /** Its level or stage as the game words it (Stage 2), shown when it is not fitted and has no cost; empty hides it. */
  level?: string;
  /** common, uncommon, rare, epic, legendary or mythic: its rim. Default common, as for any other word. */
  rarity?: string;
  /** It is fitted: Fitted replaces its cost and level. Default false. */
  fitted?: boolean;
  /** It cannot be fitted yet: a lock icon and the tile cannot be picked. Default false. */
  locked?: boolean;
  /** Its cost as the game words it (2,400 cr), shown when it is not fitted; empty hides it. */
  cost?: string;
}

export interface RacingGarageProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The page's heading; empty or absent takes the kit's (Garage). */
  title?: string;
  /** The cars in the game's order, along the foot as tiles; empty shows No vehicles yet with Back. Default none. */
  vehicles?: ReadonlyArray<GarageVehicle>;
  /** The car in view (its tile selected, its stats shown, the action for it); empty is none. */
  shown: string;
  /** The shown car's place in vehicles, from 0, read out as n of N beside the arrows (shown only with two or more cars); the game keeps it with shown. */
  index: number;
  /** The car the player drives now (Driving); empty is none. */
  chosen: string;
  /** The shown car's ratings as bars, with the delta of the part in view when the game gives one. Default none. */
  stats?: ReadonlyArray<GarageStat>;
  /** The shown car's upgrade parts in the game's order; empty hides the parts. */
  parts?: ReadonlyArray<GaragePart>;
  /** The part in view (its tile selected, its deltas on the bars); empty is none. */
  part?: string;
  /** Fires with the event when the previous-car arrow is pressed or on the tabPrev action; the game steps shown and index. */
  onTabPrev?: (e: UiEvent) => void;
  /** Fires with the event when the next-car arrow is pressed or on the tabNext action; the game steps shown and index. */
  onTabNext?: (e: UiEvent) => void;
  /** Fires with the event when Back is pressed or on the back action. */
  onBack?: (e: UiEvent) => void;
  /** Fires with the event and the car's id when its tile in the strip is pressed; the game sets shown. */
  onChoose?: (e: UiEvent, id: string) => void;
  /** Fires with the event and the part's id when an unlocked part tile is pressed; the game sets part and the stats' next. */
  onPart?: (e: UiEvent, id: string) => void;
  /** Fires with the event and the shown car's id when Drive is pressed or on the details action, for an owned car that is not chosen. */
  onSelect?: (e: UiEvent, id: string) => void;
  /** Fires with the event and the shown car's id when Buy is pressed, for an unowned, unlocked, affordable car. */
  onBuy?: (e: UiEvent, id: string) => void;
}

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);
const keyCap = `@Layout.content pointer-coarse:hidden ${packClass("RacingGarage", "keycap")}`;
const pct = (v: number, max: number) => `${Math.min(Math.max(v / Math.max(max, 1e-9), 0), 1) * 100}%`;

/**
 * A car showroom where the player picks, buys and upgrades cars: their
 * ratings, a part's gain, and whether each is owned, locked or priced, from
 * `vehicles`, `stats` and `parts`. The shown car large on a lit floor (its picture, or its
 * silhouette) with its name in big italic capitals, its class and arrows
 * to step the cars (tabPrev/tabNext too); beside it the ratings as thick
 * bars that show the part in view's gain or loss as a green or red
 * segment with the game's delta, and the car's parts as rarity-rimmed
 * tiles (fitted, locked, cost); along the foot a strip of car tiles, Back
 * and one big gold action: Drive when owned, Buy with its price, a
 * disabled Locked with the reason, Driving when it is already the
 * player's car. The game owns prices, unlocking, parts and every rating.
 *
 * Also known as: car select, vehicle select, car dealership, upgrade shop, tuning menu, showroom, car customisation.
 */
export function RacingGarage(props: RacingGarageProps) {
  const heading = () => ((props.title ?? "") !== "" ? (props.title ?? "") : t("racing.garage.title"));
  const vehicles = () => props.vehicles ?? [];
  const stats = () => props.stats ?? [];
  const parts = () => props.parts ?? [];
  const shown = () => vehicles().find((v) => v.id === props.shown);
  const steps = { tabPrev: (e: UiEvent) => props.onTabPrev?.(e), tabNext: (e: UiEvent) => props.onTabNext?.(e) };
  return (
    <View class={`@container/garage-body relative w-full h-full flex-col gap-4 overflow-hidden p-6 @max-reflow/garage-body:p-3 ${packClass("RacingGarage", "root")} ${props.class ?? ""}`} role="group" label={heading()} onAction={steps}>
      <View class={`absolute inset-0 pointer-events-none ${packClass("RacingGarage", "floor")}`} />
      <View class="relative @Layout.content flex-row items-center justify-between gap-4 w-full">
        <Text role="heading" level={2} class={packClass("RacingGarage", "heading")}>{heading()}</Text>
        <Show when={vehicles().length > 1}>
          <Toolbar class="@Layout.content flex-row items-center gap-2" label={t("racing.garage.vehicles")}>
            <Button variant="ghost" class={`size-control-lg p-0 ${packClass("RacingGarage", "step")}`} label={t("racing.garage.prev")} onPress={(e) => props.onTabPrev?.(e)}>
              <Icon name="chevronLeft" class="size-icon-xl" />
            </Button>
            <Text class={`min-w-xl text-center whitespace-nowrap ${packClass("RacingGarage", "count")}`}>
              {t("racing.garage.count", { n: props.index + 1, total: vehicles().length })}
            </Text>
            <Button variant="ghost" class={`size-control-lg p-0 ${packClass("RacingGarage", "step")}`} label={t("racing.garage.next")} onPress={(e) => props.onTabNext?.(e)}>
              <Icon name="chevronRight" class="size-icon-xl" />
            </Button>
          </Toolbar>
        </Show>
      </View>
      <Show when={vehicles().length} fallback={
        <View class="relative @Layout.fill flex-col items-center justify-center gap-4 w-full" role="status">
          <EmptyState icon="flag" title={t("racing.garage.empty")} />
          <Button size="lg" label={t("racing.garage.back")} onPress={(e) => props.onBack?.(e)} onAction={{ back: (e) => props.onBack?.(e) }}>
            <Text glyph="back" class={keyCap} />
            <Text>{t("racing.garage.back")}</Text>
          </Button>
        </View>
      }>
        <View class="relative @Layout.fill flex-row items-stretch gap-6 min-h-0 w-full @max-reflow/garage-body:flex-col @max-reflow/garage-body:gap-3">
          <Show when={shown()} keyed>
            {(v) => (
              <View class="@Layout.fill flex-col justify-end gap-2 min-w-0 min-h-0" label={v().title}>
                <View class={`relative @Layout.fill min-h-5xl flex-row items-center justify-center overflow-hidden ${packClass("RacingGarage", "stage")}`} cue="pop" cueKey={v().id}>
                  <View class={`absolute inset-0 ${packClass("RacingGarage", "spotlight")}`} />
                  <Show when={v().image !== 0} fallback={
                    <Icon class={`relative size-6xl @max-reflow/garage-body:size-4xl ${packClass("RacingGarage", "vehicle")}`} name={v().locked ? "lock" : "flag"} />
                  }>
                    <Image src={v().image} class={`relative size-full object-contain ${v().locked ? packClass("RacingGarage", "image", "locked") : ""}`} />
                  </Show>
                  <Show when={v().locked}>
                    <View class={`absolute bottom-md start-md flex-row items-center gap-x-1.5 ${packClass("RacingGarage", "lock")}`}>
                      <Icon class="size-icon-sm" name="lock" />
                      <Text>{v().price}</Text>
                    </View>
                  </Show>
                </View>
                <Text class={`w-full ${packClass("RacingGarage", "class")}`}>{v().body}</Text>
                <Text class={`w-full line-clamp-2 overflow-hidden ${packClass("RacingGarage", "title")}`}>{v().title}</Text>
              </View>
            )}
          </Show>
          <View class={`@Layout.content w-pane-sm max-w-full flex-col gap-3 min-h-0 @max-reflow/garage-body:w-full ${packClass("RacingGarage", "spec")}`}>
            <Text class={packClass("RacingGarage", "section")}>{t("racing.garage.stats")}</Text>
            <View class="flex-col gap-3" role="list" label={t("racing.garage.stats")}>
              <For each={stats()} key={(s) => s.id}>
                {(s) => {
                  const next = () => s().next ?? s().value;
                  const up = () => next() > s().value;
                  const low = () => Math.min(s().value, next());
                  const high = () => Math.max(s().value, next());
                  return (
                    <View class="flex-row items-center gap-3 w-full" role="listitem" label={s().label} description={[s().text, s().deltaText ?? ""].filter((x) => x !== "").join(" ")}>
                      <Text class={`@Layout.content w-3xl truncate ${packClass("RacingGarage", "stat-label")}`}>{s().label}</Text>
                      <View class={`@Layout.fill relative h-meter-thick overflow-hidden ${packClass("RacingGarage", "track")}`} aria-hidden="true">
                        <View class={`absolute inset-y-0 start-0 transition-[width] duration-base ${packClass("RacingGarage", "fill")}`} style={{ width: pct(low(), s().max) }} />
                        <Show when={next() !== s().value}>
                          <View class={`absolute inset-y-0 transition-[width] duration-base ${packClass("RacingGarage", "gain", up() ? "up" : "down")}`} style={{ left: pct(low(), s().max), width: pct(high() - low(), s().max) }} />
                        </Show>
                      </View>
                      <View class="@Layout.content w-xxl flex-row items-baseline justify-end gap-1.5">
                        <Text class={`${packClass("RacingGarage", "stat-value")} ${packClass("Count", "roll")}`}>{s().text}</Text>
                        <Show when={(s().deltaText ?? "") !== "" && next() !== s().value}>
                          <Text class={packClass("RacingGarage", "delta", up() ? "up" : "down")} cue="pop" cueKey={s().deltaText}>{s().deltaText}</Text>
                        </Show>
                      </View>
                    </View>
                  );
                }}
              </For>
            </View>
            <Show when={parts().length > 0}>
              <Text class={packClass("RacingGarage", "section")}>{t("racing.garage.parts")}</Text>
              <Scroll class={`@Layout.fill min-h-3xl ${packClass("RacingGarage", "list")}`} contentClass="w-full p-0.5">
                <View class={`grid grid-cols-3 gap-2 ${packClass("List", "cascade")}`} role="listbox" label={t("racing.garage.parts")}>
                  <For each={parts()} key={(p) => p.id}>
                    {(p) => (
                      <View
                        class={`relative flex-col items-center gap-y-0.5 p-1.5 min-w-0 ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", RARITIES.has(p().rarity ?? "") ? p().rarity : "common")} ${p().locked ? packClass("State", "locked") : ""} ${packClass("List", "item")}`}
                        role="option"
                        label={p().name}
                        description={[p().level ?? "", p().fitted ? t("racing.garage.fitted") : "", p().cost ?? ""].filter((x) => x !== "").join(" · ")}
                        selected={props.part === p().id}
                        disabled={p().locked}
                        onPress={(e) => props.onPart?.(e, p().id)}
                      >
                        <Icon class={`size-icon-xl ${packClass("RacingGarage", "part-icon")}`} name={p().locked ? "lock" : (p().icon || "gear")} />
                        <Text class={`w-full text-center truncate ${packClass("RacingGarage", "part-name")}`}>{p().name}</Text>
                        <Show when={p().fitted} fallback={
                          <Show when={(p().cost ?? "") !== "" || (p().level ?? "") !== ""}>
                            <Text class={`w-full text-center truncate ${packClass("RacingGarage", "part-cost")}`}>{(p().cost ?? "") !== "" ? p().cost : p().level}</Text>
                          </Show>
                        }>
                          <Text class={`w-full text-center truncate ${packClass("RacingGarage", "part-fitted")}`}>{t("racing.garage.fitted")}</Text>
                        </Show>
                      </View>
                    )}
                  </For>
                </View>
              </Scroll>
            </Show>
          </View>
        </View>
        <View class="relative @Layout.content flex-row items-end gap-4 w-full @max-reflow/garage-body:flex-col @max-reflow/garage-body:items-stretch">
          <Scroll class={`@Layout.fill min-w-0 ${packClass("RacingGarage", "strip")}`} contentClass="@Layout.content p-0.5">
            <Toolbar class={`flex-row flex-nowrap items-stretch gap-2 ${packClass("List", "cascade")}`} label={t("racing.garage.vehicles")}>
              <For each={vehicles()} key={(v) => v.id}>
                {(v) => (
                  <Button variant="ghost" pressed={v().id === props.shown}
                    class={`@Layout.content w-4xl flex-col items-start gap-1 px-2.5 py-2 ${packClass("RacingGarage", "tab")} ${v().id === props.shown ? packClass("RacingGarage", "tab", "shown") : ""} ${v().locked ? packClass("RacingGarage", "tab", "locked") : ""} ${packClass("List", "item")}`}
                    label={v().title}
                    description={v().id === props.chosen ? t("racing.garage.driving") : v().locked ? t("racing.garage.locked") : v().owned ? t("racing.garage.owned") : v().price}
                    onPress={(e) => props.onChoose?.(e, v().id)}
                  >
                    <Text class={`w-full text-start truncate ${packClass("RacingGarage", "tab-title")}`}>{v().title}</Text>
                    <Text class={`w-full text-start truncate ${packClass("RacingGarage", "tab-state", v().id === props.chosen ? "driving" : v().locked ? "locked" : v().owned ? "owned" : "price")}`}>
                      {v().id === props.chosen ? t("racing.garage.driving") : v().locked ? t("racing.garage.locked") : v().owned ? t("racing.garage.owned") : v().price}
                    </Text>
                  </Button>
                )}
              </For>
            </Toolbar>
          </Scroll>
          <Toolbar class="@Layout.content flex-row flex-wrap items-center justify-end gap-3" label={heading()}>
            <Button size="lg" variant="ghost" label={t("racing.garage.back")} onPress={(e) => props.onBack?.(e)} onAction={{ back: (e) => props.onBack?.(e) }}>
              <Text glyph="back" class={keyCap} />
              <Text>{t("racing.garage.back")}</Text>
            </Button>
            <Show when={shown()} keyed>
              {(v) => (
                <Show when={!v().locked} fallback={
                  <Button size="lg" variant="primary" class="min-w-6xl" disabled={true} description={v().price} label={t("racing.garage.locked")} leadingIcon="lock">
                    <Text class={packClass("RacingGarage", "go")}>{t("racing.garage.locked")}</Text>
                  </Button>
                }>
                  <Show when={v().owned} fallback={
                    <Button size="lg" variant="primary" class="min-w-6xl" disabled={!v().affordable} label={t("racing.garage.buy", { price: v().price })} description={v().affordable ? "" : t("racing.garage.short")} onPress={(e) => props.onBuy?.(e, v().id)}>
                      <Icon class="size-icon-lg" name="coin" />
                      <Text class={packClass("RacingGarage", "go")}>{v().affordable ? t("racing.garage.buy", { price: v().price }) : t("racing.garage.short")}</Text>
                    </Button>
                  }>
                    <Button size="lg" variant="primary" class="min-w-6xl" disabled={v().id === props.chosen} label={v().id === props.chosen ? t("racing.garage.driving") : t("racing.garage.select")} onPress={(e) => props.onSelect?.(e, v().id)} onAction={{ details: (e) => { if (v().id !== props.chosen) props.onSelect?.(e, v().id); } }}>
                      <Text glyph="details" class={keyCap} />
                      <Text class={packClass("RacingGarage", "go")}>{v().id === props.chosen ? t("racing.garage.driving") : t("racing.garage.select")}</Text>
                    </Button>
                  </Show>
                </Show>
              )}
            </Show>
          </Toolbar>
        </View>
      </Show>
    </View>
  );
}

const CARS: GarageVehicle[] = [
  { id: "hatch", title: "Pulse Hatch", body: "Class D · Front drive", image: 0, owned: true, locked: false, affordable: true, price: "" },
  { id: "gt", title: "Corsa GT", body: "Class B · Rear drive", image: 0, owned: true, locked: false, affordable: true, price: "" },
  { id: "rally", title: "Talon Rally", body: "Class B · All-wheel drive", image: 0, owned: false, locked: false, affordable: true, price: "18,500 cr" },
  { id: "proto", title: "Vanta LMP", body: "Class S · Prototype", image: 0, owned: false, locked: true, affordable: true, price: "Reach level 20" },
  { id: "kestrel", title: "Kestrel Roadster", body: "Class C · Rear drive", image: 0, owned: true, locked: false, affordable: true, price: "" },
];
const PARTS: GaragePart[] = [
  { id: "turbo", name: "Turbo", icon: "bolt", level: "Stage 2", rarity: "rare", fitted: false, cost: "2,400 cr" },
  { id: "tyres", name: "Slicks", icon: "drop", level: "Stage 1", rarity: "uncommon", fitted: true },
  { id: "brakes", name: "Carbon brakes", icon: "shield", level: "Stage 3", rarity: "epic", cost: "6,800 cr" },
  { id: "ecu", name: "Race ECU", icon: "gear", level: "Stage 1", rarity: "common", fitted: true },
  { id: "aero", name: "Aero kit", icon: "flag", rarity: "legendary", locked: true, cost: "Reach level 15" },
  { id: "nitro", name: "Nitro", icon: "fire", level: "Stage 1", rarity: "rare", cost: "3,100 cr" },
];
const GT_STATS: GarageStat[] = [
  { id: "speed", label: "Top speed", value: 7.8, max: 10, text: "7.8", next: 8.4, deltaText: "+0.6" },
  { id: "accel", label: "Acceleration", value: 6.9, max: 10, text: "6.9", next: 7.7, deltaText: "+0.8" },
  { id: "handling", label: "Handling", value: 8.4, max: 10, text: "8.4", next: 8.1, deltaText: "−0.3" },
  { id: "braking", label: "Braking", value: 7.1, max: 10, text: "7.1" },
];

export const fixtures: Record<string, Partial<RacingGarageProps>> = {
  default: { title: "", shown: "gt", index: 1, chosen: "hatch", vehicles: CARS, stats: GT_STATS, parts: PARTS, part: "turbo" },
  selected: { title: "", shown: "hatch", index: 0, chosen: "hatch", vehicles: CARS, stats: [{ id: "speed", label: "Top speed", value: 5.2, max: 10, text: "5.2" }, { id: "accel", label: "Acceleration", value: 5.9, max: 10, text: "5.9" }, { id: "handling", label: "Handling", value: 7.7, max: 10, text: "7.7" }, { id: "braking", label: "Braking", value: 6.0, max: 10, text: "6.0" }], parts: PARTS.slice(0, 3), part: "" },
  buy: { title: "", shown: "rally", index: 2, chosen: "hatch", vehicles: CARS, stats: [{ id: "speed", label: "Top speed", value: 7.2, max: 10, text: "7.2" }, { id: "handling", label: "Handling", value: 8.9, max: 10, text: "8.9" }, { id: "offroad", label: "Off-road", value: 9.4, max: 10, text: "9.4" }], parts: [] },
  short: { title: "", shown: "rally", index: 2, chosen: "hatch", vehicles: CARS.map((v) => v.id === "rally" ? { ...v, affordable: false } : v), stats: [{ id: "speed", label: "Top speed", value: 7.2, max: 10, text: "7.2" }, { id: "handling", label: "Handling", value: 8.9, max: 10, text: "8.9" }] },
  locked: { title: "", shown: "proto", index: 3, chosen: "hatch", vehicles: CARS, stats: [{ id: "speed", label: "Top speed", value: 9.8, max: 10, text: "9.8" }, { id: "handling", label: "Handling", value: 9.1, max: 10, text: "9.1" }] },
  empty: { title: "", shown: "", index: 0, chosen: "", vehicles: [], stats: [] },
  overflow: { title: "Garage of the Grand Touring Championship", shown: "v7", index: 6, chosen: "hatch", vehicles: [...CARS, { id: "truck", title: "Basalt Truck", body: "Class D", image: 0, owned: false, locked: false, affordable: true, price: "9,900 cr" }, { id: "v7", title: "Meridian Hyperion Twin-Turbo Competizione Evoluzione", body: "Class S · Mid-engine · Carbon monocoque · Limited series", image: 0, owned: true, locked: false, affordable: true, price: "" }, { id: "ev", title: "Nimbus EV", body: "Class A", image: 0, owned: false, locked: true, affordable: true, price: "Win the Coastal Cup" }], stats: [...GT_STATS, { id: "offroad", label: "Off-road capability on loose surfaces", value: 1.2, max: 10, text: "1.2", next: 0.8, deltaText: "−0.4" }], parts: PARTS, part: "aero" },
};
