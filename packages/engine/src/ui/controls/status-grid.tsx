import type { Texture } from "@origingame/engine";
import { For, Image, Show, Text, View, formatNumber } from "@origingame/engine/ui";

/** One effect of a `StatusGrid`: a `StatusView` with the picture and name the game owns. */
export interface StatusEffect {
  /** A stable key for it (`StatusView.id`). */
  id: string;
  /** Its picture: a texture or an asset id. */
  icon: Texture | string;
  /** Its name in the player's language, read by screen readers and probes. */
  name: string;
  /** The stacks it holds, drawn in the corner when over 1. */
  stacks?: number | undefined;
  /** Seconds left, drawn under the picture; 0 lasts until it is removed and draws none. */
  remaining?: number | undefined;
  /** A harmful effect: its frame takes the theme's `danger` colour, a helpful one `success`. */
  harmful?: boolean | undefined;
}

export interface StatusGridProps {
  /** The effects, in the order they are drawn. */
  effects: readonly StatusEffect[];
  /** Put seconds beside each effect, keeping the row one icon tall. */
  compact?: boolean | undefined;
  /** Accessible label read by screen readers and probes (`t("hud.effects")`). */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes for each effect's square (its size, corners and plate). */
  cellClass?: string | undefined;
}

/**
 * The effects on a character, a wrapping row of small pictures with their
 * stacks and seconds left: buffs, debuffs, poison, a shield. Its rows are
 * `og.abilities.statuses`' with the picture and name the game owns:
 *
 * ```tsx
 * const statuses = useRead((world) => og.abilities.statuses(world, hero));
 * <StatusGrid effects={(statuses() ?? []).map((s) => ({ ...s, icon: ICON[s.kind], name: t(s.kind) }))} />
 * ```
 *
 * Also known as: status effects, buff bar, debuff icons, buffs and debuffs, status icons, condition icons
 */
export function StatusGrid(props: StatusGridProps) {
  return (
    <View role="list" label={props.label} class={`flex-row flex-wrap items-start gap-1.5 pointer-events-none ${props.class ?? ""}`}>
      <For each={props.effects} key={(e) => e.id}>
        {(e) => (
          <View role="listitem" label={e().name} class={`items-center flex-none ${props.compact ? "flex-row gap-x-1" : "flex-col gap-y-0.5"}`}>
            <View
              class={`relative size-icon-xl overflow-hidden rounded-control bg-layer-2/90 border shadow-plate ${e().harmful === true ? "border-danger/70" : e().harmful === false ? "border-success/70" : "border-tint/20"} ${props.cellClass ?? ""}`}
            >
              <Image src={e().icon} class="size-full object-cover" hidden />
              <Show when={(e().stacks ?? 0) > 1}>
                <Text class="absolute bottom-0 end-0.5 text-xs font-mono font-bold tabular-nums text-fg" hidden>{formatNumber(e().stacks ?? 0)}</Text>
              </Show>
            </View>
            <Show when={(e().remaining ?? 0) > 0}>
              <Text class="text-xs font-mono tabular-nums text-fg-soft" hidden>{formatNumber(Math.ceil(e().remaining ?? 0))}</Text>
            </Show>
          </View>
        )}
      </For>
    </View>
  );
}
