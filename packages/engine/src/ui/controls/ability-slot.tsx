import type { Texture } from "@origingame/engine";
import { Image, Show, Text, View, formatNumber, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";

export interface AbilitySlotProps {
  /** Stable identifier for probes and input navigation. */
  id?: string | undefined;
  /** Makes the slot a button. Send a gameplay intent here; `action` only draws the input glyph. */
  onPress?: ((event: UiEvent) => void) | undefined;
  /** Active state of a toggle such as an equipped weapon. An off toggle can still be pressed. */
  pressed?: boolean | undefined;
  /** The ability's picture: a texture or an asset id. */
  icon: Texture | string;
  /** Its name in the player's language, read by screen readers and probes, and drawn under the slot with `showName`. */
  name: string;
  /** The input action that uses it; its glyph shows under the slot. Empty or absent shows none. */
  action?: string | undefined;
  /** Seconds until it can be used again; 0 when it waits for nothing. */
  cooldown?: number | undefined;
  /** The whole length of that wait in seconds: `cooldown` over it is the share the slot shades. */
  cooldownMax?: number | undefined;
  /** The charges it has, drawn on the socket's end edge, at its foot, when `maxCharges` is over 1. */
  charges?: number | undefined;
  /** The charges it holds at most. */
  maxCharges?: number | undefined;
  /** What a use takes from its pool; not drawn. */
  cost?: number | undefined;
  /** Its pool holds less than its cost: the picture dims. */
  unaffordable?: boolean | undefined;
  /** It can be used now; not ready and not waiting (locked, silenced) dims the picture too. */
  ready?: boolean | undefined;
  /** Draws `name` beside the glyph under the slot. */
  showName?: boolean | undefined;
  /** Smaller socket and tighter spacing for a short action bar. */
  compact?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes for the square socket (its size, corners and plate). */
  slotClass?: string | undefined;
}

/**
 * A HUD skill icon with charges and a radial cooldown. Add `onPress` for a
 * touch, pointer and gamepad button inside `SafeFrame`, without a wrapper.
 * Cooldown, `ready={false}` and `unaffordable` prevent activation. Use
 * `pressed` for a toggle, not `ready`. Without `onPress` the slot is passive.
 * The props are `AbilityView`'s fields, so a slot spreads the engine's own
 * reading of the ability and never restates a cost or a cooldown:
 *
 * ```tsx
 * const dodge = useRead((world) => og.abilities.view(world, dodgeAbility));
 * <AbilitySlot {...dodge()} id="dodge" icon="ui/dodge" name={t("skill.dodge")} onPress={requestDodge} />
 * ```
 *
 * Also known as: ability slot, skill slot, skill button, hotbar slot, action bar, cooldown slot, spell icon, item slot, charges
 */
export function AbilitySlot(props: AbilitySlotProps) {
  const left = () => {
    const c = props.cooldown ?? 0;
    return Number.isFinite(c) && c > 0 ? c : 0;
  };
  const share = () => {
    const max = props.cooldownMax ?? 0;
    return left() > 0 ? (max > 0 ? Math.min(left() / max, 1) : 1) : 0;
  };
  const ready = () => props.ready !== false && !props.unaffordable && left() === 0;
  const dim = () => props.pressed === false || props.unaffordable === true || (props.ready === false && left() <= 0);
  return (
    <View
      agentId={props.id}
      role={props.onPress ? "button" : "img"}
      tabIndex={props.onPress && ready() ? 0 : undefined}
      disabled={props.onPress ? !ready() : undefined}
      onPress={ready() ? props.onPress : undefined}
      pressed={props.pressed}
      label={props.name}
      valueText={left() > 0 ? formatNumber(Math.ceil(left())) : undefined}
      data-ready={ready()}
      data-cooling={left() > 0}
      data-unaffordable={props.unaffordable === true}
      class={`flex-col items-center flex-none ${props.onPress ? "pointer-events-auto focus-visible:outline-2 focus-visible:outline-focus active:translate-y-px" : "pointer-events-none"} ${props.compact ? "gap-y-0.5" : "gap-y-1"} ${props.class ?? ""}`}
    >
      <View class="relative">
        <View class={`relative ${props.compact ? "size-10" : "size-ability"} overflow-hidden rounded-control bg-layer-2/90 border border-tint/20 shadow-plate ${props.slotClass ?? ""}`}>
          <Image src={props.icon} class={`size-full object-cover transition duration-150 ${dim() ? "opacity-40" : ""}`} hidden />
          <Show when={left() > 0}>
            <View wipe={share()} wipeCcw class="absolute inset-0 bg-shade/75" />
            <View class="absolute inset-0 items-center justify-center">
              <Text class={`${props.compact ? "text-xs" : "text-sm"} font-mono font-bold tabular-nums text-fg text-trim`} hidden>{formatNumber(Math.ceil(left()))}</Text>
            </View>
          </Show>
        </View>
        {/* On the socket's end edge, outside its clip, and clear of the glyph under it: the seconds left keep the middle to themselves. */}
        <Show when={(props.maxCharges ?? 0) > 1}>
          <View class={`absolute bottom-0 -end-1 ${props.compact ? "px-1" : "px-1.5 py-px"} rounded-xs bg-shade/85`}>
            <Text class={`${props.compact ? "text-[10px]" : "text-xs"} leading-tight font-mono font-bold tabular-nums text-fg`} hidden>{formatNumber(props.charges ?? 0)}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.action || props.showName}>
        <View class="flex-row items-center gap-x-1.5">
          <Show when={props.action}>
            <InputGlyph action={props.action} shortcut={props.showName} size="sm" variant="badge" />
          </Show>
          <Show when={props.showName}>
            <Text class="text-xs font-semibold text-fg-soft" hidden>{props.name}</Text>
          </Show>
        </View>
      </Show>
    </View>
  );
}
