import { og, type Texture } from "@origingame/engine";
import { For, Image, Show, TouchPrimitive, View, useOwnPart, useRead, useStore, useViewport, useWorld, type UiChild } from "@origingame/engine/ui";
import { AbilitySlot } from "../controls/ability-slot";
import { TouchButton, TouchPause, VirtualJoystick, touchId } from "../controls/virtual-joystick";
import { SafeFrame } from "./safe-frame";
import type { ScreenStack } from "./screen-stack";
import { thumbArc } from "./thumb-arc";
import { touchNeeds } from "./touch-needs";

/** Something the player does, said once: a socket with its key on a keyboard or gamepad, on touch a button under the thumb where the skin has its part. */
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
  /** The skin's part it is drawn with on touch, over the HUD's `thumb.part` (default its own `part`, else `slot` with an `ability` and `touch-button` without). A phone has the button only when the game's skin has that part. */
  button?: string | undefined;
  /** The socket's width in CSS px (default 64). */
  size?: number | undefined;
  /** What its button gives a one-axis action on touch: 1 (the default), or -1 for the other way. Two entries of one action, -1 and 1, steer. */
  value?: number | undefined;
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
  /**
   * What the hands hold on a phone, drawn and placed by the game: its buttons, its stick, its pause, over the whole safe area while touch is the
   * device in use and the world runs. They belong to the drawing of the phone's screen (`og brief uiScreen`), in the look of the rest:
   * `VirtualJoystick`, `TouchButton` and `TouchPause` take a part of the skin, and `TouchPrimitive` has no look at all. Without it a phone has
   * no control for a key's action; `og inspect ui` names those that have none.
   */
  touch?: (() => UiChild) | undefined;
  /** What the player can do, the most used first, each in a socket with its key. On touch, unless `touch` is given, those whose part the game's skin draws are buttons: the first in the corner under the thumb, the rest in arcs round it. */
  actions?: readonly HudAction[] | (() => readonly HudAction[]) | undefined;
  /** The action a floating stick drives on touch, such as `rig.move`, drawn with the skin's `stick`; none without that part, or with `touch`. */
  move?: string | undefined;
  /** The camera's two-axis action, which the right half of a touch screen drags, such as `rig.look` (default the first one defined on `mouse.xy`). Nothing of it is seen, and it takes no finger that comes down on a control. `false` is none. */
  look?: string | false | undefined;
  /** The name of the pause button on touch (ScreenStackDesc.pause), in the player's language; left out, none. It stays while the rest is `hidden`. The skin's `touch-pause` draws it; without that part there is none. */
  pause?: string | undefined;
  /** The part every action's button is drawn with on touch (default its own), and the smaller buttons' width in CSS px (default 48 on a phone, 64 on a tablet). */
  thumb?: { part?: string | undefined; size?: number | undefined } | undefined;
  /** Takes the places and the thumbs' controls away for a cutscene or a great move; `children` stay. */
  hidden?: boolean | undefined;
  /** Drawn under the places over the whole safe area: world anchors, captions, a banner, a bench of the game's own. All of it is drawn smaller, down to half, while words or a control of it stand past the edge; what follows something in the world is a `WorldAnchor`, which keeps its size and place. What reaches the glass's edge (a wash, a vignette) is mounted beside the HUD, before it. */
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
 * the middle of the top goes under its corners, and what moved up under that,
 * side by side where there is room.
 *
 * What does not fit the glass is drawn smaller, down to half: the places all
 * together, so that they keep their proportions.
 *
 * A phone's controls are the game's to draw and place, in `touch`: nothing a
 * thumb holds is ever drawn in the engine's plain look. What a finger does unseen is there already: dragging the right half of the glass
 * turns a camera on the mouse.
 *
 * It places pieces and gives them no look: `og brief uiScreen` starts the
 * game's own and says how to build it.
 *
 * ```tsx
 * <Hud stack={screens}
 *   bottomStart={() => <Progress class="w-44" value={hp()} max={100} label={t("health")} />}
 *   actions={[{ action: "attack", label: t("attack"), icon: "ui/attack" }, { action: "dodge", label: t("dodge"), icon: "ui/dodge", ability: "hero/dodge" }]}
 *   touch={() => <>
 *     <VirtualJoystick action="move" part="wheel" floating class="absolute start-8 bottom-6 size-28" />
 *     <TouchButton action="attack" part="wax-seal" label={t("attack")} class="absolute end-6 bottom-6 size-20"><Image hidden src="ui/attack" class="size-10" /></TouchButton>
 *     <TouchButton action="dodge" part="wax-seal" label={t("dodge")} class="absolute end-28 bottom-4 size-16"><Image hidden src="ui/dodge" class="size-8" /></TouchButton>
 *     <TouchPause part="ribbon" label={t("game.pause")} class="absolute end-4 top-3" />
 *   </>} />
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
  const look = useRead((world) => {
    if (props.look !== undefined || og.input.device(world) !== "touch") return undefined;
    return touchNeeds(world).find((a) => a.by === "look")?.action;
  });
  // What a thumb holds is the game's own piece or is not there.
  const own = useOwnPart();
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
            <For each={row()} key={(a) => `${a.action}${a.value ?? ""}`}>{(a) => <ActionSocket of={a()} width={a().size ?? 64} glyph />}</For>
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
          <Show when={touch() && live() && !props.hidden && (props.look === undefined ? look() : props.look)}>
            {(action) => <TouchPrimitive.Root id="touch-look" kind="look" action={action()} label={action()} class="absolute right-0 inset-y-0 w-1/2 pointer-events-auto" />}
          </Show>
          <View shrinkTo={0.5} shrinkPlaced class="absolute start-0 top-0 size-full pointer-events-none">{props.children}</View>
          <Show when={touch() && live() && !props.hidden && !props.touch}>
            <Thumbs actions={actions().filter((a) => own(buttonPart(a, props.thumb?.part)))} move={own("stick") ? props.move : undefined} small={small()} part={props.thumb?.part} size={props.thumb?.size ?? (small() ? 48 : 64)} />
          </Show>
          <View class="absolute inset-0 flex-col items-center">
            <View class={`w-full h-full ${narrow() ? "p-2" : "p-3"}`} style={span()}>
              <View shrinkTo={0.5} class="size-full flex-col justify-between">
                <View class={`w-full items-start ${narrow() ? "grid grid-cols-[1fr_1fr] gap-x-1 gap-y-2" : "flex-row gap-x-3"}`}>
                  <View class={`${side} items-start`}>
                    <Show when={!props.hidden}>
                      <View class={`${place} items-start`}>
                        {props.topStart?.()}
                        <Show when={touch() && !narrow()}>{props.bottomStart?.()}</Show>
                      </View>
                    </Show>
                  </View>
                  <View class={`flex-col items-center gap-y-2 ${narrow() ? "order-last col-span-2" : "flex-none"}`}>
                    <Show when={!props.hidden}>
                      <View class={`${place} items-center`}>
                        {props.top?.()}
                        <Show when={touch()}>{props.bottom?.()}</Show>
                      </View>
                    </Show>
                  </View>
                  <View class={`${side} items-end`}>
                    <Show when={live() && own("touch-pause") && props.pause}>
                      {(label) => <TouchPause label={label()} />}
                    </Show>
                    <Show when={!props.hidden}>
                      <View class={`${place} items-end ${narrow() ? "break-keep wrap-break-word" : ""}`}>
                        {props.topEnd?.()}
                        <Show when={touch() && !narrow()}>{props.bottomEnd?.()}</Show>
                      </View>
                    </Show>
                  </View>
                  <Show when={touch() && narrow() && !props.hidden}>
                    <View class={`order-last col-span-2 flex-row flex-wrap items-start justify-between gap-x-3 gap-y-2 ${FADE}`}>
                      <View class="flex-none flex-col items-start gap-y-2">{props.bottomStart?.()}</View>
                      <View class="flex-none flex-col items-end gap-y-2 ms-auto">{props.bottomEnd?.()}</View>
                    </View>
                  </Show>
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
          </View>
          <Show when={touch() && live() && !props.hidden}>
            {props.touch && <View shrinkTo={0.5} shrinkPlaced class={`absolute start-0 top-0 size-full pointer-events-none ${FADE}`}>{props.touch()}</View>}
          </Show>
        </SafeFrame>
      </View>
    </Show>
  );
}

/** The part an action's button under the thumb is drawn with. */
const buttonPart = (a: HudAction, all?: string) => a.button ?? all ?? a.part ?? (a.ability === undefined ? "touch-button" : "slot");

/** An action in its socket, as its ability stands. */
function ActionSocket(props: { of: HudAction; width: number; part?: string | undefined; glyph?: boolean }) {
  const view = useRead((world) => {
    const ability = props.of.ability === undefined ? null : world.find(props.of.ability);
    return ability === null ? null : og.abilities.view(world, ability);
  });
  return <AbilitySlot part={props.part ?? props.of.part} size={props.width} {...view()} action={props.glyph ? props.of.action : undefined} showName={props.glyph && props.of.showName} icon={props.of.icon} spentIcon={props.of.spentIcon} name={props.of.label} />;
}

/** The stick and the actions a `Hud` is given, in arcs round the first. */
function Thumbs(props: { actions: readonly HudAction[]; move?: string | undefined; small: boolean; part?: string | undefined; size: number }) {
  const arc = () => thumbArc(props.actions.length, props.size);
  return (
    <View class={`absolute inset-0 pointer-events-none ${FADE}`}>
      <Show when={props.move}>
        <VirtualJoystick id="touch-move" action={props.move!} floating size={props.small ? "sm" : "md"}
          class={props.small ? "absolute start-4 bottom-4" : "absolute start-8 bottom-8"} />
      </Show>
      <For each={props.actions} key={(a) => `${a.action}${a.value ?? ""}`}>
        {(a, i) => {
          const spot = () => arc()[i()]!;
          return (
            <View class={`absolute end-[${spot().end}px] bottom-[${spot().bottom}px] pointer-events-none`}>
              <Show when={(props.part ?? a().part ?? a().ability) !== undefined}
                fallback={
                  <TouchButton action={a().action} value={a().value} label={a().label} part={a().button} class={`size-[${spot().size}px]`}>
                    <Image hidden src={a().icon} class="object-contain" style={{ width: `${spot().size * 0.45}px`, height: `${spot().size * 0.45}px` }} />
                  </TouchButton>
                }>
                <TouchPrimitive.Root id={touchId(a().action, a().value)} kind="button" action={a().action} value={a().value} label={a().label} feedback={a().button ?? props.part ?? a().part ?? "slot"}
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
