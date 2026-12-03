import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import "./slot.en.strings.ts";

export interface HudSlotProps {
  /** What a reader calls it (Ember slash). */
  name: string;
  /** Its art, a texture (og.load.texture); 0 draws the glyph in its place. */
  icon?: Texture | 0;
  /** An icon of the atlas, drawn when there is no art; empty is none. */
  glyph?: string;
  /** The input as the game names it (1, Q), on a key cap under the slot; empty is none. */
  key?: string;
  /** skill, item (a smaller consumable with its count on a tag) or ultimate (larger, inside a gold ring that fills with its charge). */
  kind?: string;
  /** The share of its cooldown still to run, 0 to 1: a translucent dark sweep; 0 is none. */
  cooldown?: number;
  /** The cooldown left as the game words it (12), over the sweep; empty is none. */
  time?: string;
  /** How many are left, on a tag at the slot's corner; 0 shows none. */
  count?: number;
  /** Resource cost (e.g. "45"); tinted red when unaffordable instead of stamping text across the icon. */
  cost?: string | undefined;
  /** Ready and worth pressing now: a lit edge and a glow (an ultimate at full charge has them without it). */
  ready?: boolean | undefined;
  /** It cannot be paid for: the icon dims with a subtle danger wash and a crisp red cost/shortage indicator. */
  unaffordable?: boolean | undefined;
  /** Temporarily disabled (cannot be activated). */
  disabled?: boolean | undefined;
  /** Why it cannot be used (No mana), announced for accessibility; empty is none. */
  reason?: string | undefined;
  /** Charges held, tucked inside the slot's top-end corner. */
  charges?: number | undefined;
  /** Charges it holds; 0 draws no charge indicator. */
  chargesMax?: number | undefined;
  /** An ultimate's charge, 0 to 1: its ring's lit arc and, under 1, the percent on it. */
  charge?: number | undefined;
  /** Optional activation handler; when provided, the slot becomes interactive (button role, focusable, pressable). */
  onUse?: ((e: UiEvent) => void) | undefined;
  /** Extra classes for the root. */
  class?: string | undefined;
}

/**
 * One slot of a HUD's skill bar: supports both read-only and interactive
 * (`onUse`) modes, distinct sizing hierarchy (`item < skill < ultimate`),
 * translucent cooldown sweep so the icon stays recognizable beneath the
 * countdown number, dimmed icon + crisp red cost/shortage pill (never
 * stamping multi-line text across the icon), and corner-tucked charge pips.
 */
export function HudSlot(props: HudSlotProps) {
  const cooldown = () => Math.min(Math.max(props.cooldown ?? 0, 0), 1);
  const charge = () => Math.min(Math.max(props.charge ?? 0, 0), 1);
  const kind = () => props.kind ?? "skill";
  const item = () => kind() === "item";
  const ultimate = () => kind() === "ultimate";
  const charges = () => props.charges ?? 0;
  const chargesMax = () => props.chargesMax ?? 0;
  const ready = () => (props.ready ?? false) || (ultimate() && charge() >= 1);
  const cooling = () => cooldown() > 0 || (ultimate() && charge() < 1);
  const unaffordable = () => props.unaffordable ?? false;
  const interactive = () => Boolean(props.onUse);
  const slotSize = () => ultimate() ? "size-slot" : item() ? "size-lg" : "size-ability";
  /** The time left in the largest step its length fits the cell in. */
  const timeSize = () => ((props.time ?? "").length > 5 ? packClass("HudSlot", "time-size", "long") : (props.time ?? "").length > 4 || ultimate() ? packClass("HudSlot", "time-size", "medium") : packClass("HudSlot", "time-size", "short"));
  const accessibleLabel = () => unaffordable() && (props.reason ?? "") !== "" ? t("hud.slot.state", { name: props.name, state: props.reason }) : props.name;
  return (
    <View
      class={`relative w-fit max-w-full flex-col items-center gap-y-1 ${props.class ?? ""}`}
      role={interactive() ? undefined : "group"}
      label={interactive() ? undefined : accessibleLabel()}
      data-kind={kind()}
      data-ultimate={ultimate()}
      data-ready={ready()}
      data-unaffordable={unaffordable()}
      data-cooling={cooling()}
    >
      <View
        class={`relative ${slotSize()} max-w-full aspect-square ${packClass("HudSlot", "root")} ${ready() ? packClass("HudSlot", "glow") : ""} ${ready() && ultimate() ? packClass("HudSlot", "glow", "ultimate") : ""} ${ultimate() ? packClass("Slot", "frame", "ultimate") : packClass("Slot", "frame")} ${interactive() ? "cursor-pointer focus-visible:@Focus.ring" : ""}`}
        role={interactive() ? "button" : undefined}
        tabIndex={interactive() && !props.disabled ? 0 : undefined}
        disabled={interactive() ? props.disabled : undefined}
        label={interactive() ? accessibleLabel() : undefined}
        onPress={interactive() ? (e) => props.onUse?.(e) : undefined}
      >
        <Show when={ultimate()}>
          <View
            class={`absolute inset-0 ${packClass("HudSlot", "rim")} overflow-hidden pointer-events-none`}
            role="meter"
            label={t("hud.slot.charge")}
            valueMin={0}
            valueMax={100}
            valueNow={charge() <= 0 ? 0 : charge() >= 1 ? 100 : charge() * 100}
          >
            <View class={`absolute inset-0 ${packClass("HudSlot", "ring-fill")}`} wipe={Math.min(Math.max(charge(), 0), 1)} />
          </View>
        </Show>
        <View
          class={`absolute inset-xxs ${packClass("HudSlot", "face")} data-ultimate:inset-xs overflow-hidden ${ultimate() ? packClass("Slot", "face", "ultimate") : packClass("Slot", "face")} ${ready() ? packClass("Slot", "face", "ready") : ""}`}
          data-ultimate={ultimate()}
        >
          <Show when={(props.icon ?? 0) > 0} fallback={
            <View class={`absolute inset-0 flex-col items-center justify-center ${packClass("Slot", "glyph")}`}>
              <Show when={(props.glyph ?? "") !== ""}>
                <Icon
                  class={`${ultimate() ? "size-3/5" : "size-1/2"} ${packClass("HudSlot", "icon")} ${unaffordable() || props.disabled ? "opacity-dim" : cooling() ? "opacity-soft" : ""}`}
                  name={props.glyph}
                />
              </Show>
            </View>
          }>
            <Image
              class={`absolute inset-0 size-full object-cover ${unaffordable() || props.disabled ? "opacity-dim" : cooling() ? "opacity-soft" : ""}`}
              src={props.icon ?? 0}
            />
          </Show>
          {/* Subtle danger wash when unaffordable (keeps icon silhouette clean & readable) */}
          <Show when={unaffordable()}>
            <View class={`absolute inset-0 bg-danger-surface border-hairline border-danger-border pointer-events-none ${packClass("HudSlot", "dim")}`} />
          </Show>
          {/* Translucent cooldown sweep so the underlying icon remains clearly recognizable */}
          <Show when={cooling() && cooldown() > 0}>
            <View class={`absolute inset-0 opacity-sweep pointer-events-none ${packClass("HudSlot", "sweep")}`} wipe={Math.min(cooldown(), 1)} wipeCcw />
          </Show>
          <Show when={cooling() && (props.time ?? "") !== ""}>
            <View class="absolute inset-0 flex-row items-center justify-center pointer-events-none">
              <Text class={`${timeSize()} text-shadow-soft font-bold tabular-nums ${packClass("HudSlot", "time")} whitespace-nowrap ${packClass("Hud", "text")}`}>{props.time}</Text>
            </View>
          </Show>
          <Show when={ultimate() && charge() < 1 && cooldown() <= 0}>
            <View class="absolute inset-x-0 bottom-xxs flex-row items-center justify-center pointer-events-none">
              <Text class={`px-1 rounded-control bg-stage/90 text-shadow-lift text-2xs font-bold tabular-nums ${packClass("HudSlot", "charge")} text-stage-fg whitespace-nowrap ${packClass("Hud", "text")}`}>{`${formatNumber(charge() * 100, { decimals: 0 })}%`}</Text>
            </View>
          </Show>
          {/* Crisp cost / shortage badge in bottom-start corner (replaces icon-covering "NO MANA" text stamp) */}
          <Show when={(props.cost ?? "") !== "" || (unaffordable() && cooldown() <= 0)}>
            <View
              class={`absolute start-xxs bottom-xxs flex-row items-center gap-0.5 px-1 rounded-control pointer-events-none ${unaffordable() ? "bg-danger-hi text-danger-fill-fg border-hairline border-danger-border" : "bg-stage/90 text-stage-fg"}`}
            >
              <Show when={unaffordable() && (props.cost ?? "") === ""}>
                <Icon class="size-icon-xxs" name="drop" />
              </Show>
              <Show when={(props.cost ?? "") !== ""}>
                <Text class="text-2xs font-bold tabular-nums leading-flat whitespace-nowrap">
                  {props.cost}
                </Text>
              </Show>
            </View>
          </Show>
          {/* Charge pips / counter tucked cleanly inside the top-end corner */}
          <Show when={chargesMax() > 0}>
            <View
              class="absolute top-xxs end-xxs flex-row items-center gap-0.5 px-1 py-0.5 rounded-control bg-stage/90 pointer-events-none"
              role="meter"
              label={t("hud.slot.charges")}
              valueMin={0}
              valueMax={chargesMax()}
              valueNow={charges() <= 0 ? 0 : charges()}
            >
              <Show
                when={chargesMax() <= 4}
                fallback={
                  <Text class="text-2xs font-bold tabular-nums leading-flat text-fx-gold whitespace-nowrap">
                    {formatNumber(charges())}
                  </Text>
                }
              >
                <For each={Array.from({ length: chargesMax() }, (_, i) => i)} key={(i) => i}>
                  {(i) => (
                    <View class={`size-dot-xs rounded-full ${i() < charges() ? "bg-fx-gold" : "bg-stage-border"}`} />
                  )}
                </For>
              </Show>
            </View>
          </Show>
        </View>
        <Show when={(props.count ?? 0) > 0}>
          <View class="absolute end-xxs bottom-xxs max-w-full pointer-events-none">
            <Text class={`max-w-full px-1 rounded-control bg-stage text-stage-fg text-2xs font-bold tabular-nums leading-flat ${packClass("HudSlot", "count")} whitespace-nowrap overflow-hidden`}>
              {t("hud.slot.count", { count: formatNumber(props.count ?? 0) })}
            </Text>
          </View>
        </Show>
      </View>
      <Show when={(props.key ?? "") !== ""}>
        <Text
          class={`min-w-icon max-w-icon-display px-1 pointer-coarse:hidden ${packClass("HudSlot", "key")} text-center whitespace-nowrap text-ellipsis overflow-hidden ${ultimate() ? packClass("HudSlot", "key", "ultimate") : packClass("HudSlot", "key", "plain")}`}
        >
          {props.key}
        </Text>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<HudSlotProps>> = {
  default: {"name":"Ember slash","icon":0,"glyph":"sword","key":"1","kind":"skill","cooldown":0,"time":"","count":0,"cost":"25","ready":true,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},
  cooling: {"name":"Arc step","icon":0,"glyph":"star","key":"3","kind":"skill","cooldown":0.4,"time":"3","count":0,"ready":false,"unaffordable":false,"reason":"","charges":2,"chargesMax":3,"charge":0},
  item: {"name":"Healing tonic","icon":0,"glyph":"potion","key":"Z","kind":"item","cooldown":0,"time":"","count":5,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},
  ultimate: {"name":"Cataclysm","icon":0,"glyph":"fire","key":"R","kind":"ultimate","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0.58},
  unaffordable: {"name":"Void rend","icon":0,"glyph":"skull","key":"4","kind":"skill","cooldown":0,"time":"","count":0,"cost":"60","ready":false,"unaffordable":true,"reason":"No mana","charges":0,"chargesMax":0,"charge":0},
  empty: {"name":"","icon":0,"glyph":"","key":"","kind":"skill","cooldown":0,"time":"","count":0,"ready":false,"unaffordable":false,"reason":"","charges":0,"chargesMax":0,"charge":0},
  overflow: {"name":"Thunderous riposte of the Ninefold Gate","icon":0,"glyph":"bolt","key":"Right Trigger","kind":"skill","cooldown":0.5,"time":"1:02:44","count":12345,"ready":false,"unaffordable":false,"reason":"","charges":7,"chargesMax":9,"charge":0},
};
