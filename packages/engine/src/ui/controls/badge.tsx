import { Show, Text, View, formatNumber, packClass } from "@origingame/engine/ui";

export type BadgeTone =
  | "neutral"
  | "accent"
  | "success"
  | "warn"
  | "danger"
  | "info"
  | "gold"
  | "silver"
  | "bronze"
  | "epic"
  | "legendary"
  | "mythic";

export type BadgeVariant = "solid" | "soft" | "outline";

export interface BadgeProps {
  /** Semantic tone: `neutral` (default), `accent`, `success`, `warn`, `danger`, `info`, `gold`, `silver`, `bronze`, `epic`, `legendary`, or `mythic`. */
  tone?: BadgeTone | undefined;
  /** Visual emphasis: `solid` (default), `soft`, or `outline`. */
  variant?: BadgeVariant | undefined;
  /** A count to show (unread mail, new items), in place of `children`; 0 or less hides the badge unless `showZero` or `children`. */
  count?: number | undefined;
  /** Counts above this read `max+` (99+). Default 99. */
  max?: number | undefined;
  /** Show a count of 0 (or less) rather than hiding. Default false. */
  showZero?: boolean | undefined;
  /** Only a dot, no words (something new here); a `count` of 0 still hides it. Default false. */
  dot?: boolean | undefined;
  /** What a screen reader says (3 unread); the visible text when absent. */
  label?: string | undefined;
  /** Classes after its own (a placement on a corner). */
  class?: string | undefined;
  /** Words instead of a count (New, -20%). */
  children?: any;
}

/**
 * Tells the player a status, rarity or count at a glance: short words (New, Epic), a number capped at `max+`, or a lone dot for something new.
 * A status or rarity tag: words, a count capped at `max+`, or a lone dot,
 * supporting full semantic & medal/rarity tones plus `solid` / `soft` / `outline`
 * variants dressed through `Badge.frame.<tone>`, `Badge.soft`, `Badge.outline`
 * and `Badge.dot.<tone>`: a tag in its tone's word and rim, the word alone
 * (`soft`), or the rim alone (`outline`); the dot is a diamond mark.
 *
 * Also known as: tag, chip, pill, label, notification dot, unread count, rarity tag, new marker.
 */
export function Badge(props: BadgeProps) {
  const tone = () => (props.tone && props.tone !== "neutral" ? props.tone : undefined);
  const variantSlot = () =>
    props.variant === "soft"
      ? packClass("Badge", "soft")
      : props.variant === "outline"
        ? packClass("Badge", "outline")
        : "";
  const max = () => props.max ?? 99;
  const hasCount = () => props.count !== undefined;
  const hidden = () => hasCount() && (props.count ?? 0) <= 0 && !props.showZero && !props.children;
  const text = () => ((props.count ?? 0) > max() ? `${formatNumber(max())}+` : formatNumber(props.count ?? 0));
  return (
    <Show when={!hidden()}>
      <Show
        when={!props.dot}
        fallback={<View class={`${packClass("Badge", "dot", tone())} ${props.class ?? ""}`} role="status" label={props.label} />}
      >
        <View
          class={`flex-row items-center justify-center ${packClass("Badge", "frame", tone())} ${variantSlot()} ${props.class ?? ""}`}
          role="status"
          label={props.label}
          data-tone={props.tone ?? "neutral"}
          data-variant={props.variant ?? "solid"}
        >
          <Show
            when={hasCount()}
            fallback={
              typeof props.children === "string" || typeof props.children === "number" ? (
                <Text class="whitespace-nowrap">{String(props.children)}</Text>
              ) : (
                props.children
              )
            }
          >
            <Text class="tabular-nums whitespace-nowrap">{text()}</Text>
          </Show>
        </View>
      </Show>
    </Show>
  );
}

export const ground = "panel";

export const fixtures: Record<string, Partial<BadgeProps>> = {
  legendary: { tone: "legendary", children: () => <Text>Legendary</Text> },
  words: { children: () => <Text>New</Text> },
  accent: { tone: "accent", children: () => <Text>Beta</Text> },
  soft: { tone: "success", variant: "soft", children: () => <Text>Online</Text> },
  outline: { tone: "epic", variant: "outline", children: () => <Text>Epic</Text> },
  gold: { tone: "gold", children: () => <Text>BEST</Text> },
  silver: { tone: "silver", children: () => <Text>#2</Text> },
  bronze: { tone: "bronze", children: () => <Text>#3</Text> },
  count: { tone: "danger", count: 3, label: "3 unread" },
  capped: { tone: "danger", count: 240 },
  dot: { tone: "accent", dot: true, label: "New" },
};
