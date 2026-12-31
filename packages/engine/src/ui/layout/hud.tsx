import { og, type Texture } from "@origingame/engine";
import { For, Image, Show, TouchPrimitive, View, useRead, useStore, useViewport, useWorld, type UiChild } from "@origingame/engine/ui";
import { AbilitySlot } from "../controls/ability-slot";
import { TouchButton, TouchPause, VirtualJoystick } from "../controls/virtual-joystick";
import { SafeFrame } from "./safe-frame";
import type { ScreenStack } from "./screen-stack";
import { thumbArc } from "./thumb-arc";

/** Something the player does, said once: a socket with its key on a keyboard or gamepad, a button under the thumb on touch. */
export interface HudAction {
  /** The input action it is. */
  action: string;
  /** Its name in the player's language. */
  label: string;
  /** Its picture. */
  icon: Texture | string;
  /** The name of its og.Ability entity: its wait, its charges and whether it can be paid are read from it. */
  ability?: string | undefined;
  /** Its picture while its `ability` has no charge left, until one is back: a catapult unloaded, an empty flask (default `icon`). */
  spentIcon?: Texture | string | undefined;
  /** Where its socket stands with a keyboard or gamepad (default `bottomEnd`). */
  at?: "bottomStart" | "bottom" | "bottomEnd" | undefined;
  /** Which row of its place its socket stands in, from the edge (default 0). */
  row?: number | undefined;
  /** The skin's part its socket is drawn with (default `slot`). */
  part?: string | undefined;
  /** The skin's part it is drawn with on touch, over the HUD's `thumb.part` (default its own `part`, or `touch-button` when it has neither a `part` nor an `ability` to be a socket). */
  button?: string | undefined;
  /** The socket's width in CSS px (default 64). */
  size?: number | undefined;
  /** Draws `label` beside its key, under its socket. */
  showName?: boolean | undefined;
  /** Shown on `touch` alone (a key is enough elsewhere), or with `keys` alone. */
  only?: "touch" | "keys" | undefined;
}

export interface HudProps {
  /** The game's screen stack: the HUD is up while its top screen's rule says `hud`, and takes touches only while the world runs. A game with no other screen leaves it out: the HUD is always up. */
  stack?: ScreenStack<string> | undefined;
  /** The top start corner. Everything given to a place shares one flow and never covers its neighbour. */
  topStart?: (() => UiChild) | undefined;
  /** The middle of the top edge: a boss, a timer, a compass. */
  top?: (() => UiChild) | undefined;
  /** The top end corner, under the pause button on touch. */
  topEnd?: (() => UiChild) | undefined;
  /** The bottom start corner, over its actions; under `topStart` on touch. */
  bottomStart?: (() => UiChild) | undefined;
  /** The middle of the bottom edge, over its actions; under `top` on touch. */
  bottom?: (() => UiChild) | undefined;
  /** The bottom end corner, over its actions; under `topEnd` on touch. */
  bottomEnd?: (() => UiChild) | undefined;
  /** What the player can do, the most used first: that one lies in the corner under the thumb, the rest in arcs round it. */
  actions?: readonly HudAction[] | (() => readonly HudAction[]) | undefined;
  /** The action a floating stick drives on touch, such as `rig.move`. */
  move?: string | undefined;
  /** The camera action the right half of a touch screen drags, such as `rig.look`. */
  look?: string | undefined;
  /** The name of the pause button on touch (ScreenStackDesc.pause), in the player's language; left out, none. It stays while the rest is `hidden`. The skin's `touch-pause` draws it, `touch-button` the actions, `stick` the stick. */
  pause?: string | undefined;
  /** The part every action's button is drawn with on touch (default its own), and the smaller buttons' width in CSS px (default 48 on a phone, 64 on a tablet). */
  thumb?: { part?: string | undefined; size?: number | undefined } | undefined;
  /** Takes the places and the thumbs' controls away for a cutscene or a great move; `children` stay. */
  hidden?: boolean | undefined;
  /** Drawn under the places over the whole safe area: world anchors, captions, a banner. What reaches the glass's edge (a wash, a vignette) is mounted beside the HUD, before it. */
  children?: UiChild;
  /** Classes for the whole HUD. */
  class?: string | undefined;
}

/** How the places come and go when the HUD is `hidden` and back. */
const FADE = "transition-opacity duration-200 starting:opacity-0 exit:opacity-0";

/**
 * Everything that stays on screen while the player plays, in fixed places.
 * It keeps clear of the notch, holds its corners to a 16:9 middle on an
 * ultrawide monitor, and gives the bottom corners to the thumbs on touch,
 * where what stood in them moves up under the top ones. Under 600 px wide
 * the middle of the top goes under its corners.
 *
 * It places pieces and gives them no look: `og brief uiScreen` starts the
 * game's own and says how to build it.
 *
 * ```tsx
 * <Hud stack={screens} pause={t("game.pause")} move="rig.move" look="rig.look"
 *   bottomStart={() => <Progress class="w-44" value={hp()} max={100} label={t("health")} />}
 *   actions={[{ action: "attack", label: t("attack"), icon: "ui/attack" }, { action: "dodge", label: t("dodge"), icon: "ui/dodge", ability: "hero/dodge" }]} />
 * ```
 *
 * Also known as: HUD layout, HUD zones, HUD regions, heads-up display, safe area layout, touch controls layout, skill bar, action bar, ultrawide HUD
 */
export function Hud(props: HudProps): UiChild {
  const stack = props.stack;
  const names = stack && useStore(stack.stores(useWorld()).stack);
  const state = () => (stack ? stack.hud(names!()) : "live");
  const touch = useRead((world) => og.input.device(world) === "touch");
  const viewport = useViewport();
  const narrow = () => viewport().width < 600;
  const small = () => narrow() || viewport().height < 480;
  const live = () => state() === "live";
  const actions = () => {
    const all = typeof props.actions === "function" ? props.actions() : (props.actions ?? []);
    return all.filter((a) => a.only === undefined || (a.only === "touch") === touch());
  };
  // The rows of sockets in a place, the last nearest the edge.
  const rows = (at: "bottomStart" | "bottom" | "bottomEnd") => {
    const here = actions().filter((a) => (a.at ?? "bottomEnd") === at);
    const levels = [...new Set(here.map((a) => a.row ?? 0))].sort((a, b) => b - a);
    return levels.map((row) => here.filter((a) => (a.row ?? 0) === row));
  };
  const sockets = (at: "bottomStart" | "bottom" | "bottomEnd") => (
    <Show when={!touch()}>
      <For each={rows(at)} key={(row) => row[0]!.action}>
        {(row) => (
          <View class="flex-row items-end gap-x-1">
            <For each={row()} key={(a) => a.action}>{(a) => <ActionSocket of={a()} width={a().size ?? 64} glyph />}</For>
          </View>
        )}
      </For>
    </Show>
  );
  // A desk's ultrawide screen keeps the corners where the eye still reads them.
  const span = () => (touch() ? undefined : { maxWidth: `${Math.round((viewport().height * 16) / 9)}px` });
  const side = "flex-1 flex-col gap-y-2";
  const place = `flex-col gap-y-2 ${FADE}`;
  return (
    <Show when={state() !== "hidden"}>
      <View class={`absolute inset-0 pointer-events-none ${FADE} ${props.class ?? ""}`}>
        <SafeFrame>
          {props.children}
          <Show when={touch() && live() && !props.hidden}>
            <Thumbs actions={actions()} move={props.move} look={props.look} small={small()} part={props.thumb?.part} size={props.thumb?.size ?? (small() ? 48 : 64)} />
          </Show>
          <View class="absolute inset-0 flex-col items-center">
            <View class={`w-full h-full flex-col justify-between ${narrow() ? "p-2" : "p-3"}`} style={span()}>
              <View class={`w-full flex-row items-start ${narrow() ? "flex-wrap gap-x-1 gap-y-2" : "gap-x-3"}`}>
                <View class={`${side} items-start`}>
                  <Show when={!props.hidden}>
                    <View class={`${place} items-start`}>
                      {props.topStart?.()}
                      <Show when={touch()}>{props.bottomStart?.()}</Show>
                    </View>
                  </Show>
                </View>
                <View class={`flex-col items-center gap-y-2 ${narrow() ? "order-last w-full" : "flex-none"}`}>
                  <Show when={!props.hidden}>
                    <View class={`${place} items-center`}>
                      {props.top?.()}
                      <Show when={touch()}>{props.bottom?.()}</Show>
                    </View>
                  </Show>
                </View>
                <View class={`${side} items-end`}>
                  <Show when={props.pause !== undefined && live()}>
                    <TouchPause label={props.pause!} />
                  </Show>
                  <Show when={!props.hidden}>
                    <View class={`${place} items-end`}>
                      {props.topEnd?.()}
                      <Show when={touch()}>{props.bottomEnd?.()}</Show>
                    </View>
                  </Show>
                </View>
              </View>
              <Show when={!touch() && !props.hidden}>
                <View class={`w-full flex-row items-end gap-x-3 ${FADE}`}>
                  <View class={`${side} items-start`}>{props.bottomStart?.()}{sockets("bottomStart")}</View>
                  <View class="flex-none flex-col items-center gap-y-2">{props.bottom?.()}{sockets("bottom")}</View>
                  <View class={`${side} items-end`}>{props.bottomEnd?.()}{sockets("bottomEnd")}</View>
                </View>
              </Show>
            </View>
          </View>
        </SafeFrame>
      </View>
    </Show>
  );
}

/** An action in its socket, as its ability stands. */
function ActionSocket(props: { of: HudAction; width: number; part?: string | undefined; glyph?: boolean }) {
  const view = useRead((world) => {
    const ability = props.of.ability === undefined ? null : world.find(props.of.ability);
    return ability === null ? null : og.abilities.view(world, ability);
  });
  return <AbilitySlot part={props.part ?? props.of.part} size={props.width} {...view()} action={props.glyph ? props.of.action : undefined} showName={props.glyph && props.of.showName} icon={props.of.icon} spentIcon={props.of.spentIcon} name={props.of.label} />;
}

/** The thumbs' half of the HUD: the stick, the camera's drag and the actions in arcs round the first. */
function Thumbs(props: { actions: readonly HudAction[]; move?: string | undefined; look?: string | undefined; small: boolean; part?: string | undefined; size: number }) {
  const arc = () => thumbArc(props.actions.length, props.size);
  return (
    <View class={`absolute inset-0 pointer-events-none ${FADE}`}>
      <Show when={props.look}>
        <TouchPrimitive.Root id="touch-look" kind="look" action={props.look!} label={props.look}
          class="absolute right-0 inset-y-0 w-1/2 pointer-events-auto" />
      </Show>
      <Show when={props.move}>
        <VirtualJoystick id="touch-move" action={props.move!} floating size={props.small ? "sm" : "md"}
          class={props.small ? "absolute start-4 bottom-4" : "absolute start-8 bottom-8"} />
      </Show>
      <For each={props.actions} key={(a) => a.action}>
        {(a, i) => {
          const spot = () => arc()[i()]!;
          return (
            <View class={`absolute end-[${spot().end}px] bottom-[${spot().bottom}px] pointer-events-none`}>
              <Show when={(props.part ?? a().part ?? a().ability) !== undefined}
                fallback={
                  <TouchButton action={a().action} label={a().label} part={a().button} class={`size-[${spot().size}px]`}>
                    <Image hidden src={a().icon} class="object-contain" style={{ width: `${spot().size * 0.45}px`, height: `${spot().size * 0.45}px` }} />
                  </TouchButton>
                }>
                <TouchPrimitive.Root id={`touch-${a().action}`} kind="button" action={a().action} label={a().label} feedback={a().button ?? props.part ?? a().part ?? "slot"}
                  class="rounded-full pointer-events-auto active:scale-95 transition duration-100">
                  <ActionSocket of={a()} part={a().button ?? props.part} width={spot().size} />
                </TouchPrimitive.Root>
              </Show>
            </View>
          );
        }}
      </For>
    </View>
  );
}
