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
  /** Whether the slot is currently cooling down (dims art, renders sweep and centered seconds). */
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
  /** The cost is short: a drop stands for it when no cost is given. */
  unaffordable?: boolean | undefined;
  /** Controls visibility of the cost or shortage. */
  showCost?: boolean | undefined;
  /** Pack slot class for the cost or shortage figure. */
  costChipClass?: string | undefined;
  /** Current charges held. */
  charges?: number | undefined;
  /** Maximum charges (>0 shows pips, or a numeric counter past 4, in the top-end corner). */
  chargesMax?: number | undefined;
  /** Accessible label for the charges meter. */
  chargesLabel?: string | undefined;
  /** Pack slot class for the charges holder (its pips, or its figure past 4). */
  chargesClass?: string | undefined;
  /** Pack slot class for one charge pip; a held charge has data-on. */
  chargePipClass?: string | undefined;
  /** Formatted stack/item count (e.g. "×12,345" or "9"), placed in the bottom-end corner. */
  countText?: string | undefined;
  /** Pack slot class for the stack count figure. */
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
 * - draws the cooldown's seconds as a figure centred over the sweep, a long
 *   time a step smaller;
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
    if (len > 5) return "text-xs";
    if (len > 3) return "text-base";
    return "";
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
        <View class={`absolute inset-0 pointer-events-none ${props.dangerWashClass ?? ""}`} />
      </Show>

      <Show when={cooling() && cooldownFraction() > 0}>
        <View class={`absolute inset-0 pointer-events-none ${props.sweepClass ?? ""}`} wipe={cooldownFraction()} wipeCcw />
      </Show>

      <Show when={props.slash}>
        <View class="absolute inset-0 items-center justify-center pointer-events-none">
          <View class={`@Layout.content ${props.slashClass ?? ""}`} />
        </View>
      </Show>

      {/* Top corners: the cost at the start, the charges at the end */}
      <Show when={showTopRow()}>
        <View class="absolute inset-x-xxs top-xxs flex-row items-start justify-between gap-0.5 pointer-events-none">
          <Show when={showCost()}>
            <View class={`min-w-0 max-w-full flex-row items-center gap-0.5 ${props.costChipClass ?? ""}`}>
              <Show when={props.unaffordable && (props.cost ?? "") === ""}>
                <Icon class="size-icon-xxs shrink-0" name="drop" />
              </Show>
              <Show when={(props.cost ?? "") !== ""}>
                <Text class="min-w-0 max-w-full truncate whitespace-nowrap">{props.cost}</Text>
              </Show>
            </View>
          </Show>
          <Show when={showCharges()}>
            <View
              class={`shrink-0 ms-auto flex-row items-center ${props.chargesClass ?? ""}`}
              role={props.chargesLabel ? "meter" : undefined}
              label={props.chargesLabel}
              valueMin={props.chargesLabel ? 0 : undefined}
              valueMax={props.chargesLabel ? chargesMax() : undefined}
              valueNow={props.chargesLabel ? Math.max(charges(), 0) : undefined}
            >
              <Show when={chargesMax() <= 4} fallback={<Text class="whitespace-nowrap">{formatNumber(charges())}</Text>}>
                <For each={Array.from({ length: chargesMax() }, (_, i) => i)} key={(i) => i}>
                  {(i) => <View class={props.chargePipClass ?? ""} data-on={i() < charges()} />}
                </For>
              </Show>
            </View>
          </Show>
        </View>
      </Show>

      {/* The cooldown's seconds, centred over the sweep */}
      <Show when={showCooldownText()}>
        <View class="absolute inset-0 flex-row items-center justify-center px-0.5 pointer-events-none">
          <Text class={`min-w-0 max-w-full truncate text-center whitespace-nowrap ${props.cooldownTextClass ?? ""} ${cooldownSizeClass()}`}>
            {cooldownText()}
          </Text>
        </View>
      </Show>

      {/* Bottom end: the stack count, or an ultimate's charge centred */}
      <Show when={showCount()}>
        <View class="absolute inset-x-xxs bottom-xxs flex-row items-center justify-end pointer-events-none">
          <Text class={`min-w-0 max-w-full truncate whitespace-nowrap ${props.countClass ?? ""}`}>{props.countText}</Text>
        </View>
      </Show>
      <Show when={showInnerCharge()}>
        <View class="absolute inset-x-xxs bottom-xxs flex-row items-center justify-center pointer-events-none">
          <Text class={`min-w-0 max-w-full truncate whitespace-nowrap ${props.innerChargeClass ?? ""}`}>{props.innerChargeText}</Text>
        </View>
      </Show>
    </>
  );
}
