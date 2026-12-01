import { For, Icon, Show, Text, View, packClass, type UiEvent, t } from "@origingame/engine/ui";
import { math } from "@origingame/engine";
import "./radial-menu.en.strings.ts";
import { Button } from "../../controls/button";

export interface RadialMenuItem {
  id: string;
  /** Its label (Heal). */
  label: string;
  /** An icon of the atlas. */
  icon?: string;
  /** Its centre as a turn fraction (slice i of n: i / n). */
  at: number;
  /** Its cost as the game words it (300); empty is none. */
  cost?: string;
  /** It cannot be paid for. */
  unaffordable?: boolean;
  disabled?: boolean;
}

export interface RadialMenuProps {
  class?: string;
  /** The slices, clockwise from the top. */
  items?: ReadonlyArray<RadialMenuItem>;
  /** One slice's share of the turn (1 / n). */
  span?: number;
  /** The slice the pointer or stick points at (its id); empty is none. */
  chosen?: string;
  /** The centre's line for the chosen slice; empty shows its label. */
  detail?: string;
  /** Aim: the pointer moved. */
  onAim?: (e: UiEvent) => void;
  /** Optional slice hover callback when pointer enters a slice's button. */
  onHover?: (e: UiEvent, id: string) => void;
  /** Choose a slice. */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * A wheel of slices over the scene: a frosted disc, each slice a wedge with
 * its icon, label and cost upright at its centre, the chosen slice's wedge
 * lit and its line in a frosted centre well. The game owns the aim and the
 * choice; the buttons report theirs.
 */
const TAU = Math.PI * 2;
// Buttons and slices share the same normalized disc, independent of its size.
const RADIUS = 0.3375;

/**
 * A radial menu: slices clockwise from the top, the one the pointer or
 * stick aims at lit, and its detail in the centre. It reports onAim and
 * onChoose; the game decides what a slice does.
 */
export function RadialMenu(props: RadialMenuProps) {
  const items = () => props.items ?? [];
  const span = () => (props.span && props.span > 0 ? props.span : items().length > 0 ? 1 / items().length : 0);
  const chosen = () => props.chosen ?? "";
  return (
    <View class={`@container/radial-menu relative w-pane-xs min-w-0 max-w-full aspect-square rounded-full pointer-events-auto ${props.class ?? ""}`} role="menu" label={t("component.radial-menu.name")} onPointerMove={(e) => props.onAim?.(e)}>
      <View class={`absolute inset-0 rounded-full ${packClass("Radial", "disc")}`} />
      <For each={items()} key={(item) => item.id}>
        {(item) => {
          const isChosen = () => item().id === chosen();
          return (
            <View class="absolute inset-0 rounded-full">
              <View
                class={`absolute inset-1/16 nine-disc pointer-events-none transition duration-instant ${isChosen() ? `${packClass("Radial", "slice", "active")} scale-lift` : packClass("Radial", "slice")} rounded-full`}
                wipe={Math.min(Math.max(span() - 0.008, 0), 1)}
                wipeStart={(item().at - span() / 2 + 0.004) * TAU}
              />
              <View
                class="absolute size-1/4 -translate-x-1/2 -translate-y-1/2"
                style={{ left: `${50 + RADIUS * 100 * math.sin(item().at * TAU)}%`, top: `${50 - RADIUS * 100 * math.cos(item().at * TAU)}%` }}
              >
                <View class="size-full flex-col items-center justify-center gap-y-0.5">
                  <Button
                    variant="ghost"
                    class="group/radialitem flex-col items-center justify-center size-full min-w-0 min-h-0 p-0 gap-0.5 rounded-full transition duration-instant data-chosen:scale-lift @max-xs/radial-menu:gap-0"
                    role="menuitem"
                    label={item().label}
                    current={isChosen()}
                    disabled={item().disabled}
                    onPointerEnter={(e) => props.onHover?.(e, item().id)}
                    onFocus={(e) => props.onHover?.(e, item().id)}
                    onPress={(e) => props.onChoose?.(e, item().id)}
                    data-chosen={isChosen()}
                    data-disabled={item().disabled === true}
                  >
                    <Show when={(item().icon ?? "") !== ""}>
                      <Icon class="size-1/3 text-fg group-data-chosen/radialitem:text-accent-fg group-data-disabled/radialitem:opacity-dim" name={item().icon} />
                    </Show>
                    <Text class="max-w-full text-caption @max-xs/radial-menu:text-xs leading-none whitespace-nowrap truncate text-fg text-shadow-lift group-data-chosen/radialitem:text-accent-fg group-data-chosen/radialitem:font-bold group-data-disabled/radialitem:opacity-dim">{item().label}</Text>
                    <Show when={(item().cost ?? "") !== ""}>
                      <View class="flex-row items-center gap-x-0.5">
                        <Icon class="size-icon-xs text-fg group-data-chosen/radialitem:text-accent-fg" name="coin" />
                        <Text class={`${item().unaffordable ? "text-danger" : "text-warn group-data-chosen/radialitem:text-accent-fg"} text-xs leading-none font-bold tabular-nums whitespace-nowrap text-shadow-lift`}>{item().cost}</Text>
                      </View>
                    </Show>
                  </Button>
                </View>
              </View>
            </View>
          );
        }}
      </For>
      <View class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-1/3 rounded-full flex-col items-center justify-center p-xs pointer-events-none ${packClass("Radial", "center")}`}>
        <Show when={(props.detail ?? "") !== ""} fallback={
          <For each={items().filter((item) => item.id === chosen())} key={(item) => item.id}>
            {(item) => <Text class="text-center text-caption @max-xs/radial-menu:text-xs font-semibold text-fg text-shadow-lift line-clamp-2">{item().label}</Text>}
          </For>
        }>
          <Text class="text-center text-caption @max-xs/radial-menu:text-xs text-fg-muted text-shadow-lift line-clamp-3">{props.detail}</Text>
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RadialMenuProps>> = {
  default: {"span":0.1667,"chosen":"heal","detail":"Restore 40 health","items":[{"id":"heal","label":"Heal","icon":"heart","at":0,"cost":"","unaffordable":false,"disabled":false},{"id":"shield","label":"Ward","icon":"shield","at":0.1667,"cost":"150","unaffordable":false,"disabled":false},{"id":"bomb","label":"Bomb","icon":"bomb","at":0.3333,"cost":"300","unaffordable":true,"disabled":false},{"id":"map","label":"Map","icon":"map","at":0.5,"cost":"","unaffordable":false,"disabled":false},{"id":"bag","label":"Bag","icon":"bag","at":0.6667,"cost":"","unaffordable":false,"disabled":true},{"id":"flag","label":"Rally","icon":"flag","at":0.8333,"cost":"","unaffordable":false,"disabled":false}]},
};
