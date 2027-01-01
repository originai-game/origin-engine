import type { Texture } from "@origingame/engine";
import { Image, Show, Text, View, createRenderEffect, createSignal, formatNumber, onCleanup, untrack, useContext, useDrives, usePart, type UiEvent } from "@origingame/engine/ui";
import { UnderThumbContext } from "../layout/under-thumb";
import { InputGlyph } from "./input-glyph";
import { Socket } from "./plate";

export interface AbilitySlotProps {
  /** Stable identifier for probes and input navigation. */
  id?: string | undefined;
  /** Makes the slot a button. Send a gameplay intent here; `action` only draws the input glyph. */
  onPress?: ((event: UiEvent) => void) | undefined;
  /** Active state of a toggle such as an equipped weapon. An off toggle can still be pressed. */
  pressed?: boolean | undefined;
  /** The ability's picture: a texture or an asset id. */
  icon: Texture | string;
  /** Its picture while it has no charge left, until one is back: a catapult unloaded, an empty flask (default `icon`). */
  spentIcon?: Texture | string | undefined;
  /** Its name in the player's language, read by screen readers and probes, and drawn under the slot with `showName`. */
  name: string;
  /** The input action that uses it; its key shows under the slot. On touch, which has no key, a slot in one of a `Hud`'s places is itself the button under the thumb, unless the `Hud` is given its `actions`. Empty or absent shows none. */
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
  /** The socket's width in CSS px (default 48). */
  size?: number | undefined;
  /** The skin's part it is drawn with (default `slot`). Its class and frame, or its picture with the opening `icon`, are the socket; its pieces are `icon` (the picture in it), `shade` (the wait, wiping away), `wait` (the seconds), `count`, `rim` (over the picture), `foot` (the row under it with its key), `name` and `focus` (classes of the whole slot when it is a button). The slot is `data-dim` while it cannot be used. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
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
  const icon = () => (props.charges === 0 ? props.spentIcon : undefined) ?? props.icon;
  const look = usePart("slot", () => props.part);
  // One more each time it is back from its wait. Only drawing follows this,
  // so it may skip a value no frame shows.
  const returns = createSignal(0);
  let waited = false;
  createRenderEffect(() => {
    const waits = left() > 0;
    if (waited && !waits) returns.set(untrack(returns) + 1);
    waited = waits;
  });
  const inside = () => (
    <View class="absolute inset-0 items-center justify-center">
      {/* Back from its wait, the picture kicks once; the part's `feedback` may answer the `pop`. */}
      <View class="absolute inset-0 items-center justify-center" cue="pop" cueKey={returns()}>
        <Image hidden src={icon()} class={look().piece("icon")} />
      </View>
      <Show when={left() > 0}>
        <View wipe={share()} wipeCcw class={`absolute inset-0 ${look().piece("shade")}`} />
        <Text hidden class={`relative text-trim ${look().piece("wait")}`}>{formatNumber(Math.ceil(left()))}</Text>
      </Show>
      <Show when={look().piece("rim")}>
        <View class={`absolute inset-0 pointer-events-none ${look().piece("rim")}`} />
      </Show>
    </View>
  );
  // On the socket's edge, outside its clip: the seconds left keep the middle to themselves.
  const count = () => (
    <Show when={(props.maxCharges ?? 0) > 1}>
      <Text hidden class={`absolute z-20 ${look().piece("count")}`}>{formatNumber(props.charges ?? 0)}</Text>
    </Show>
  );
  // In a HUD that puts the actions under the thumb itself, the socket goes there with its action.
  const thumb = props.onPress ? null : useContext(UnderThumbContext);
  useDrives(() => (props.onPress ? props.action : undefined));
  if (thumb) {
    createRenderEffect(() => {
      if (props.action) onCleanup(thumb.socket(props.action, props));
    });
  }
  const slot = () => (
    <View
      agentId={props.id}
      role={props.onPress ? "button" : "img"}
      tabIndex={props.onPress && ready() ? 0 : undefined}
      disabled={props.onPress ? !ready() : undefined}
      onPress={ready() ? props.onPress : undefined}
      pressed={props.pressed}
      label={props.name}
      valueText={left() > 0 ? formatNumber(Math.ceil(left())) : (props.maxCharges ?? 0) > 1 ? formatNumber(props.charges ?? 0) : undefined}
      data-ready={ready()}
      data-cooling={left() > 0}
      data-unaffordable={props.unaffordable === true}
      data-dim={dim() || undefined}
      feedback={look().feedback}
      class={`group/part z-0 flex-col items-center flex-none gap-y-1 ${props.onPress ? `pointer-events-auto active:translate-y-px ${look().piece("focus")}` : "pointer-events-none"} ${props.class ?? ""}`}
    >
      <Socket part={props.part ?? "slot"} look={look()} width={props.size ?? 48} over={count()}>
        {inside()}
      </Socket>
      <Show when={props.action || props.showName}>
        <View class={`relative z-10 flex-row items-center gap-x-1.5 ${look().piece("foot")}`}>
          <Show when={props.action}>
            <InputGlyph action={props.action} size="sm" />
          </Show>
          <Show when={props.showName}>
            <Text class={look().piece("name")} hidden>{props.name}</Text>
          </Show>
        </View>
      </Show>
    </View>
  );
  return thumb ? <Show when={!(props.action && thumb.has(props.action))}>{slot}</Show> : slot();
}
