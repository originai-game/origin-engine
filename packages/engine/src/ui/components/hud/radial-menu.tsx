import { For, Icon, Show, Text, View, createEffect, createRadial, createSignal, packClass, untrack, type UiEvent, t } from "@origingame/engine/ui";
import { math } from "@origingame/engine";
import "./radial-menu.en.strings.ts";
import { Button } from "../../controls/button";

export interface RadialMenuItem {
  /** A stable key; what chosen, onHover and onChoose name. */
  id: string;
  /** Its label (Heal). */
  label: string;
  /** An icon of the atlas; empty is none. */
  icon?: string;
  /** Its centre as a turn fraction (slice i of n: i / n). Defaults to its index share when omitted. */
  at?: number;
  /** Its cost as the game words it (300); empty is none. */
  cost?: string;
  /** It cannot be paid for: its cost is inked as short. */
  unaffordable?: boolean;
  /** It cannot be chosen: its button is disabled (on data-disabled). */
  disabled?: boolean;
  /** Optional nested sub-wheel items: choosing this slice drills into them and turns the centre hub into a Back button. */
  children?: ReadonlyArray<RadialMenuItem>;
}

export interface RadialMenuProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The slices, clockwise from the top. */
  items?: ReadonlyArray<RadialMenuItem>;
  /** One slice's share of the turn (1 / n); unset, 0 or less is 1 / the number of items. */
  span?: number;
  /** The slice the pointer or stick points at (its id); omitted uses built-in polar wedge aiming via `createRadial`. */
  chosen?: string;
  /** The centre's line for the chosen slice; empty shows its label. */
  detail?: string;
  /** Live analog stick vector `[x, y]` (y up, -1..1) for gamepad radial aiming; releasing past the dead zone picks when `pickOnRelease` is true. */
  stick?: readonly [number, number] | undefined;
  /** Whether releasing the analog stick back into the dead zone confirms the aimed slice (default false). */
  pickOnRelease?: boolean | undefined;
  /** Dead-zone radius fraction (0..0.5, default 0.15 for pointer, 0.35 for stick). */
  deadZone?: number | undefined;
  /** Fires with the pointer event whenever the pointer moves over the wheel; the game works out the aim and sets chosen. */
  onAim?: (e: UiEvent) => void;
  /** Fires when the pointer aims at a slice, enters a slice's button, or focuses it, with the event and the slice's id ("" when aimed into the centre cancel dead zone). */
  onHover?: (e: UiEvent, id: string) => void;
  /** Fires when a leaf slice is chosen, with the event and the slice's id. */
  onChoose?: (e: UiEvent, id: string) => void;
}

const TAU = Math.PI * 2;
// Buttons and slices share the same normalized disc, independent of its size.
const RADIUS = 0.3375;

/**
 * A wheel of choices (abilities, items, emotes, commands) the player picks
 * from by pointing or analog stick, each slice with its icon, label and cost,
 * the aimed one's detail in the centre. Uses polar wedge aiming with a centre
 * dead zone (cancels or steps back from a nested sub-wheel), analog stick
 * tracking via `createRadial`, and optional nested `children` sub-wheels.
 *
 * Also known as: weapon wheel, pie menu, ring menu, emote wheel, command wheel, quick wheel, selection wheel.
 */
export function RadialMenu(props: RadialMenuProps) {
  const stack = createSignal<readonly RadialMenuItem[]>([]);
  const localChosen = createSignal<string>("");
  const wheelBox = createSignal<{ x: number; y: number; width: number; height: number } | null>(null);

  const activeItems = () => {
    const s = stack();
    return s.length > 0 ? (s[s.length - 1]!.children ?? []) : (props.items ?? []);
  };
  const span = () => (props.span && props.span > 0 && stack().length === 0 ? props.span : activeItems().length > 0 ? 1 / activeItems().length : 0);
  const chosen = () => (props.chosen !== undefined && stack().length === 0 ? props.chosen : localChosen());

  const sliceAt = (item: RadialMenuItem, idx: number, total: number) =>
    item.at !== undefined && Number.isFinite(item.at) ? item.at : total > 0 ? idx / total : 0;

  const chooseItem = (e: UiEvent, item: RadialMenuItem | undefined) => {
    if (!item || item.disabled) return;
    if (item.children && item.children.length > 0) {
      stack.set([...untrack(stack), item]);
      localChosen.set("");
      return;
    }
    props.onChoose?.(e, item.id);
  };

  const stepBack = () => {
    const s = untrack(stack);
    if (s.length === 0) return false;
    stack.set(s.slice(0, -1));
    localChosen.set("");
    return true;
  };

  const radial = createRadial({
    count: () => activeItems().length,
    highlighted: () => {
      const id = chosen();
      const idx = activeItems().findIndex((it) => it.id === id);
      return idx >= 0 ? idx : null;
    },
    setHighlighted: (idx, why) => {
      const item = idx !== null ? activeItems()[idx] : undefined;
      const nextId = item && !item.disabled ? item.id : "";
      localChosen.set(nextId);
      if (why.event) props.onHover?.(why.event, nextId);
    },
    onPick: (idx, why) => {
      const item = activeItems()[idx];
      if (!item || item.disabled) return;
      const ev = why.event ?? ({ world: undefined as never, type: "press", x: 0, y: 0, key: "", value: "", bounds: null, scroll: null } as UiEvent);
      chooseItem(ev, item);
    },
    deadZone: props.deadZone ?? 0.35,
    pickOnRelease: props.pickOnRelease ?? false,
  });

  createEffect(() => {
    const st = props.stick;
    if (!st) return;
    radial.stick(st[0], st[1]);
  });

  const handlePointerAim = (e: UiEvent) => {
    props.onAim?.(e);
    const b = e.bounds ?? untrack(wheelBox);
    if (!b || b.width <= 0 || b.height <= 0) return;
    const dx = e.x - (b.x + b.width / 2);
    const dy = b.y + b.height / 2 - e.y;
    const dist = Math.hypot(dx, dy);
    const dz = Math.min(b.width, b.height) * (props.deadZone ?? 0.15);
    if (dist < dz) {
      if (untrack(localChosen) !== "") {
        localChosen.set("");
        props.onHover?.(e, "");
      }
      return;
    }
    const list = activeItems();
    if (list.length === 0) return;
    const angle = Math.atan2(dx, dy);
    const idx = radial.sector(angle);
    const hit = list[idx];
    const nextId = hit && !hit.disabled ? hit.id : "";
    if (untrack(localChosen) !== nextId) {
      localChosen.set(nextId);
      props.onHover?.(e, nextId);
    }
  };

  return (
    <View
      class={`@container/radial-menu relative w-pane-xs min-w-0 max-w-full aspect-square ${packClass("RadialMenu", "root")} pointer-events-auto ${props.class ?? ""}`}
      role="menu"
      label={t("component.radial-menu.name")}
      onLayout={(e) => {
        if (e.bounds) wheelBox.set(e.bounds);
      }}
      onPointerMove={handlePointerAim}
      onAction={{
        back: () => {
          stepBack();
        },
      }}
    >
      <View class={`absolute inset-0 ${packClass("RadialMenu", "clip")} ${packClass("Radial", "disc")}`} />
      <For each={activeItems()} key={(item) => item.id}>
        {(item, idx) => {
          const isChosen = () => item().id === chosen();
          const at = () => sliceAt(item(), idx(), activeItems().length);
          return (
            <View class={`absolute inset-0 ${packClass("RadialMenu", "slice-seat")}`}>
              <View
                class={`absolute inset-1/16 ${packClass("RadialMenu", "slice")} pointer-events-none ${isChosen() ? `${packClass("Radial", "slice", "active")} ${packClass("RadialMenu", "slice-chosen")}` : packClass("Radial", "slice")} ${packClass("RadialMenu", "slice-shape")}`}
                wipe={Math.min(Math.max(span() - 0.008, 0), 1)}
                wipeStart={(at() - span() / 2 + 0.004) * TAU}
              />
              <View
                class="absolute size-1/4 -translate-x-1/2 -translate-y-1/2"
                style={{ left: `${50 + RADIUS * 100 * math.sin(at() * TAU)}%`, top: `${50 - RADIUS * 100 * math.cos(at() * TAU)}%` }}
              >
                <View class="size-full flex-col items-center justify-center gap-y-0.5">
                  <Button
                    variant="ghost"
                    class={`group/radialitem flex-col items-center justify-center size-full min-w-0 min-h-0 p-0 gap-0.5 ${packClass("RadialMenu", "item")} @max-xs/radial-menu:gap-0`}
                    role="menuitem"
                    label={item().label}
                    current={isChosen()}
                    disabled={item().disabled}
                    onPointerEnter={(e) => {
                      localChosen.set(item().id);
                      props.onHover?.(e, item().id);
                    }}
                    onFocus={(e) => {
                      localChosen.set(item().id);
                      props.onHover?.(e, item().id);
                    }}
                    onPress={(e) => chooseItem(e, item())}
                    data-chosen={isChosen()}
                    data-disabled={item().disabled === true}
                  >
                    <Show when={(item().icon ?? "") !== ""}>
                      <Icon class={`size-1/3 ${packClass("RadialMenu", "icon")}`} name={item().icon} />
                    </Show>
                    <Text class={`max-w-full ${packClass("RadialMenu", "label")} whitespace-nowrap truncate`}>{item().label}</Text>
                    <Show when={(item().cost ?? "") !== ""}>
                      <View class="flex-row items-center gap-x-0.5">
                        <Icon class={`size-icon-xs ${packClass("RadialMenu", "cost-icon")}`} name="coin" />
                        <Text class={`${item().unaffordable ? packClass("RadialMenu", "cost-ink", "short") : packClass("RadialMenu", "cost-ink", "affordable")} ${packClass("RadialMenu", "cost")} whitespace-nowrap`}>{item().cost}</Text>
                      </View>
                    </Show>
                  </Button>
                </View>
              </View>
            </View>
          );
        }}
      </For>
      <View
        class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-1/3 ${packClass("RadialMenu", "hub")} flex-col items-center justify-center p-xs ${stack().length > 0 ? "pointer-events-auto cursor-pointer" : "pointer-events-none"} ${packClass("Radial", "center")}`}
        onPress={stack().length > 0 ? () => { stepBack(); } : undefined}
      >
        <Show
          when={stack().length === 0}
          fallback={
            <View class="flex-col items-center justify-center gap-y-0.5">
              <Icon class={`size-icon-sm ${packClass("RadialMenu", "icon")}`} name="back" />
              <Text class={`text-center ${packClass("RadialMenu", "hub-label")} whitespace-nowrap`}>
                {stack()[stack().length - 1]?.label ?? "Back"}
              </Text>
            </View>
          }
        >
          <Show when={(props.detail ?? "") !== ""} fallback={
            <For each={activeItems().filter((item) => item.id === chosen())} key={(item) => item.id}>
              {(item) => <Text class={`text-center ${packClass("RadialMenu", "hub-label")} line-clamp-2`}>{item().label}</Text>}
            </For>
          }>
            <Text class={`text-center ${packClass("RadialMenu", "hub-detail")} line-clamp-3`}>{props.detail}</Text>
          </Show>
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RadialMenuProps>> = {
  default: {"span":0.1667,"chosen":"heal","detail":"Restore 40 health","items":[{"id":"heal","label":"Heal","icon":"heart","at":0,"cost":"","unaffordable":false,"disabled":false},{"id":"shield","label":"Ward","icon":"shield","at":0.1667,"cost":"150","unaffordable":false,"disabled":false},{"id":"bomb","label":"Bomb","icon":"bomb","at":0.3333,"cost":"300","unaffordable":true,"disabled":false},{"id":"map","label":"Map","icon":"map","at":0.5,"cost":"","unaffordable":false,"disabled":false},{"id":"bag","label":"Bag","icon":"bag","at":0.6667,"cost":"","unaffordable":false,"disabled":true},{"id":"flag","label":"Rally","icon":"flag","at":0.8333,"cost":"","unaffordable":false,"disabled":false}]},
};
