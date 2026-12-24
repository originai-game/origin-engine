import type { Texture } from "@origingame/engine";
import { For, Image, Show, Text, View, formatNumber, usePart } from "@origingame/engine/ui";
import { Socket } from "./plate";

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
  /** A harmful effect, or a helpful one: `data-harmful` or `data-helpful` for the skin. */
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
  /** Each effect's width in CSS px (default 32). */
  size?: number | undefined;
  /** The skin's part each effect is drawn with (default `status`): its class and frame, or its picture with the opening `icon`, are the square; its pieces are `icon`, `stacks` and `time`. */
  part?: string | undefined;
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
  const look = usePart("status", () => props.part);
  return (
    <View role="list" label={props.label} class={`flex-row flex-wrap items-start gap-1.5 pointer-events-none ${props.class ?? ""}`}>
      <For each={props.effects} key={(e) => e.id}>
        {(e) => (
          <View role="listitem" label={e().name} data-harmful={e().harmful === true || undefined} data-helpful={e().harmful === false || undefined}
            class={`group/part items-center flex-none ${props.compact ? "flex-row gap-x-1" : "flex-col gap-y-0.5"}`}>
            <Socket part={props.part ?? "status"} look={look()} width={props.size ?? 32}
              over={
                <Show when={(e().stacks ?? 0) > 1}>
                  <Text hidden class={`absolute z-20 ${look().piece("stacks")}`}>{formatNumber(e().stacks ?? 0)}</Text>
                </Show>
              }
            >
              <Image hidden src={e().icon} class={look().piece("icon")} />
            </Socket>
            <Show when={(e().remaining ?? 0) > 0}>
              <Text hidden class={look().piece("time")}>{formatNumber(Math.ceil(e().remaining ?? 0))}</Text>
            </Show>
          </View>
        )}
      </For>
    </View>
  );
}
