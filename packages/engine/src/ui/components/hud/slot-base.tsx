import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, formatNumber } from "@origingame/engine/ui";

export interface SlotFaceContentProps {
  /** Texture artwork; 0 or undefined falls back to the atlas glyph. */
  image?: Texture | 0 | undefined;
  /** Atlas icon glyph name when no texture is set. */
  glyph?: string | undefined;
  /** Extra classes on the fallback icon glyph. */
  iconClass?: string | undefined;
  /** Optional wrapper classes around the fallback icon glyph. */
  glyphWrapperClass?: string | undefined;
  /** Whether the slot is currently cooling down (dims art, renders sweep and centered pill). */
  cooling?: boolean | undefined;
  /** Remaining cooldown fraction (0..1) for the radial sweep. */
  cooldownFraction?: number | undefined;
  /** Formatted cooldown time text (e.g. "8", "3.4", "1:02:44"). */
  cooldownText?: string | undefined;
  /** Pack slot class for the radial cooldown sweep. */
  sweepClass?: string | undefined;
  /** Pack slot class for the cooldown countdown numeral. */
  cooldownTextClass?: string | undefined;
  /** Dimmed state (disabled, locked, unaffordable, or out of range). */
  dimmed?: boolean | undefined;
  /** Renders a subtle danger wash when unaffordable or out of range. */
  dangerWash?: boolean | undefined;
  /** Extra classes on the danger wash. */
  dangerWashClass?: string | undefined;
  /** Renders a diagonal unavailable slash across the face. */
  slash?: boolean | undefined;
  /** Pack slot class for the unavailable slash. */
  slashClass?: string | undefined;
  /** Resource cost string (e.g. "25", "60"), placed in the top-start corner so it never collides with bottom-end count. */
  cost?: string | undefined;
  /** Highlights the cost/shortage pill in danger fill. */
  unaffordable?: boolean | undefined;
  /** Controls visibility of the cost/shortage pill. */
  showCost?: boolean | undefined;
  /** Pack slot class for the cost or shortage chip (geometry/corner only; background/ink stay contrast-safe). */
  costChipClass?: string | undefined;
  /** Current charges held. */
  charges?: number | undefined;
  /** Maximum charges (>0 shows pips, or a numeric counter past 4, in the top-end corner). */
  chargesMax?: number | undefined;
  /** Accessible label for the charges meter. */
  chargesLabel?: string | undefined;
  /** Formatted stack/item count (e.g. "×12,345" or "9"), placed in the bottom-end corner. */
  countText?: string | undefined;
  /** Pack slot class for the count badge (geometry/corner preserved; background/ink stay contrast-safe). */
  countClass?: string | undefined;
  /** Optional bottom-center charge percent inside the slot face (for ultimate charging when no count is shown). */
  innerChargeText?: string | undefined;
  /** Pack slot class for the inner charge text. */
  innerChargeClass?: string | undefined;
}

/**
 * The face of an ability or item slot: its art, cooldown sweep and time,
 * cost, charges and stack count, for a slot component to frame.
 * Shared internal renderer for ability/item/cooldown slot face layers:
 * - dims underlying icon/image cleanly while cooling (`opacity-faint`) so centered
 *   cooldown numerals never fight with icon strokes;
 * - renders a crisp semi-opaque dark circular/pill backing behind the centered
 *   cooldown numeral for high contrast on every light and dark theme;
 * - separates cost (top-start), charges (top-end), cooldown (center), and count
 *   (bottom-end) into dedicated non-overlapping flex zones with truncation.
 *
 * Also known as: ability icon, item icon, skill icon, hotbar icon, cooldown overlay.
 */
export function SlotFaceContent(props: SlotFaceContentProps) {
  const cooling = () => props.cooling === true;
  const cooldownFraction = () => Math.min(Math.max(props.cooldownFraction ?? 0, 0), 1);
  const cooldownText = () => props.cooldownText ?? "";
  const showCooldownText = () => cooling() && cooldownText() !== "";
  const showCost = () => props.showCost !== false && ((props.cost ?? "") !== "" || props.unaffordable === true);
  const chargesMax = () => props.chargesMax ?? 0;
  const charges = () => props.charges ?? 0;
  const showCharges = () => chargesMax() > 0;
  const showTopRow = () => showCost() || showCharges();
  const showCount = () => (props.countText ?? "") !== "";
  const showInnerCharge = () => !showCount() && (props.innerChargeText ?? "") !== "";
  const artOpacity = () => (cooling() ? "opacity-faint" : props.dimmed ? "opacity-dim" : "");
  const cooldownSizeClass = () => {
    const len = cooldownText().length;
    if (len > 5) return "text-2xs";
    if (len > 3) return "text-xs";
    return "text-base";
  };

  return (
    <>
      <Show
        when={(props.image ?? 0) > 0}
        fallback={
          <View class={`absolute inset-0 flex-col items-center justify-center ${props.glyphWrapperClass ?? ""}`}>
            <Show when={(props.glyph ?? "") !== ""}>
              <Icon class={`${props.iconClass ?? "size-1/2"} ${artOpacity()}`} name={props.glyph} />
            </Show>
          </View>
        }
      >
        <Image class={`absolute inset-0 size-full object-cover ${artOpacity()}`} src={props.image ?? 0} />
      </Show>

      <Show when={props.dangerWash}>
        <View class={`absolute inset-0 pointer-events-none bg-danger-surface border-hairline border-danger-border ${props.dangerWashClass ?? ""}`} />
      </Show>

      <Show when={cooling() && cooldownFraction() > 0}>
        <View
          class={`absolute inset-0 opacity-sweep pointer-events-none ${props.sweepClass ?? ""}`}
          wipe={cooldownFraction()}
          wipeCcw
        />
      </Show>

      <Show when={props.slash}>
        <View class="absolute inset-0 items-center justify-center pointer-events-none">
          <View class={`@Layout.content ${props.slashClass ?? ""}`} />
        </View>
      </Show>

      {/* Top non-overlapping corner row: cost/shortage at top-start, charges at top-end */}
      <Show when={showTopRow()}>
        <View class="absolute inset-x-xxs top-xxs flex-row items-center justify-between gap-0.5 pointer-events-none">
          <Show when={showCost()}>
            <View
              class={`min-w-0 max-w-full flex-row items-center gap-0.5 px-1 py-0.5 rounded-control ${props.costChipClass ?? ""} nine-none bg-none inset-ring-0 ${props.unaffordable ? "bg-danger-lo text-danger-fill-fg border-0" : "bg-stage/90 text-stage-fg border-hairline border-stage-border/60"}`}
            >
              <Show when={props.unaffordable && (props.cost ?? "") === ""}>
                <Icon class="size-icon-xxs shrink-0" name="drop" />
              </Show>
              <Show when={(props.cost ?? "") !== ""}>
                <Text class="min-w-0 max-w-full truncate text-2xs font-bold tabular-nums leading-flat whitespace-nowrap text-inherit">
                  {props.cost}
                </Text>
              </Show>
            </View>
          </Show>
          <Show when={showCharges()}>
            <View
              class="shrink-0 ms-auto flex-row items-center gap-0.5 px-1 py-0.5 rounded-control nine-none bg-none bg-stage/90 border-hairline border-stage-border/60"
              role={props.chargesLabel ? "meter" : undefined}
              label={props.chargesLabel}
              valueMin={props.chargesLabel ? 0 : undefined}
              valueMax={props.chargesLabel ? chargesMax() : undefined}
              valueNow={props.chargesLabel ? Math.max(charges(), 0) : undefined}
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
      </Show>

      {/* Centered cooldown numeral with crisp semi-opaque dark circular/pill backing */}
      <Show when={showCooldownText()}>
        <View class="absolute inset-0 flex-row items-center justify-center px-0.5 pointer-events-none">
          <View class="max-w-full min-w-icon-lg px-1.5 py-0.5 rounded-capsule nine-none bg-none bg-stage/90 border-hairline border-stage-border/70 shadow-plate flex-row items-center justify-center">
            <Text
              class={`min-w-0 max-w-full truncate text-center font-bold tabular-nums leading-none whitespace-nowrap ${props.cooldownTextClass ?? ""} ${cooldownSizeClass()} text-stage-fg text-shadow-none text-stroke-0`}
            >
              {cooldownText()}
            </Text>
          </View>
        </View>
      </Show>

      {/* Bottom non-overlapping row: stack/item count at bottom-end, or ultimate charge % centered */}
      <Show when={showCount()}>
        <View class="absolute inset-x-xxs bottom-xxs flex-row items-center justify-end pointer-events-none">
          <Text
            class={`min-w-0 max-w-full truncate px-1 rounded-control text-2xs font-bold tabular-nums leading-flat whitespace-nowrap ${props.countClass ?? ""} nine-none bg-none inset-ring-0 bg-stage/90 text-stage-fg border-hairline border-stage-border/60`}
          >
            {props.countText}
          </Text>
        </View>
      </Show>
      <Show when={showInnerCharge()}>
        <View class="absolute inset-x-xxs bottom-xxs flex-row items-center justify-center pointer-events-none">
          <Text
            class={`min-w-0 max-w-full truncate px-1 rounded-control text-2xs font-bold tabular-nums leading-flat whitespace-nowrap ${props.innerChargeClass ?? ""} nine-none bg-none bg-stage/90 text-stage-fg border-hairline border-stage-border/60`}
          >
            {props.innerChargeText}
          </Text>
        </View>
      </Show>
    </>
  );
}
