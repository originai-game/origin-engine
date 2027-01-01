import { og, type Texture } from "@origingame/engine";
import { For, HudThumbContext, Image, Show, TouchPrimitive, View, createSignal, provide, t, useRead, useStore, useTouched, useViewport, useWorld, type UiChild } from "@origingame/engine/ui";
import { AbilitySlot, type AbilitySlotProps } from "../controls/ability-slot";
import { TouchButton, TouchPause, VirtualJoystick, touchId } from "../controls/virtual-joystick";
import { SafeFrame } from "./safe-frame";
import { PAUSE_ACTION, type ScreenStack } from "./screen-stack";
import { thumbArc } from "./thumb-arc";
import { THUMB_MOST, UnderThumbContext, thumbNeeds } from "./under-thumb";
import "./hud.en.strings.ts";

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
   * What the player can do, the most used first: that one lies in the corner under the thumb, the rest in arcs round it.
   *
   * Left out, on touch the HUD does this itself with every button and one-axis action of the live action maps that has a key: each is a
   * button, drawn as the `AbilitySlot` with its `action` in one of the HUD's places, or else with its
   * `ActionDesc.label` in words. They stand in the order they were defined (og.input.defineAction), so the most used
   * is defined first, and only the first eight are drawn: a hand reaches no more, and a game with more names those it wants here.
   * An axis with a key each way (steering) is a pair of buttons, in the other thumb's corner when no stick stands there.
   * Left to others are the interface's own actions, a `locked` one, one on the keys F1 to F12 or the backquote alone (the
   * developer's), one bound to `touch`, and one a control of the game's own drives while it is on the screen: a `TouchButton`, a `Button` or `AbilitySlot` with its `action` and an `onPress`, a `ChoiceList` with its `actions`.
   *
   * Given, these are all there are, and `[]` is none.
   */
  actions?: readonly HudAction[] | (() => readonly HudAction[]) | undefined;
  /** The two-axis action a floating stick drives on touch, such as `rig.move` (default the first one defined with keys that no control of the game's own drives). `false` is none. */
  move?: string | false | undefined;
  /** The camera's two-axis action, which the right half of a touch screen drags, such as `rig.look` (default the first one defined on `mouse.xy` that no control of the game's own drives). `false` is none. */
  look?: string | false | undefined;
  /** The name of the pause button on touch, which is there while the screen stack can pause (ScreenStackDesc.pause), in the player's language (default the engine's word). `false` is none. It stays while the rest is `hidden`. The skin's `touch-pause` draws it, `touch-button` the actions, `stick` the stick. */
  pause?: string | false | undefined;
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
 * What does not fit the glass is drawn smaller, down to half: the places all
 * together, so that they keep their proportions.
 *
 * On touch it puts a button under the thumb for each action the game defined
 * with a key, a stick for its movement, the camera's drag on the right half,
 * and the pause button in its corner, unasked: `actions`, `move`, `look` and
 * `pause` choose others, or none.
 *
 * It places pieces and gives them no look: `og brief uiScreen` starts the
 * game's own and says how to build it.
 *
 * ```tsx
 * <Hud stack={screens} pause={t("game.pause")}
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
  const own = props.actions === undefined;
  const touched = useTouched();
  const input = useRead((world) => {
    if (og.input.device(world) !== "touch") return undefined;
    const maps = og.input.actionMaps(world);
    return {
      needs: thumbNeeds(world),
      translated: og.input.actions(world).filter((a) => og.i18n.has(world, a.label)).map((a) => a.label),
      pauses: og.input.actions(world).some((a) => a.name === PAUSE_ACTION && (maps.length === 0 || maps.includes(a.actionMap))),
    };
  });
  const axis = (given: string | false | undefined, needed: "move" | "look") => {
    if (given !== undefined) return given || undefined;
    const action = input()?.needs[needed];
    return action !== undefined && !touched(action) ? action : undefined;
  };
  const move = () => axis(props.move, "move");
  // Pairs in the other thumb's corner take no place in the arcs.
  const found = () => {
    let drawn = 0;
    return (own ? (input()?.needs.buttons ?? []) : []).filter((a) => !touched(a.action) && ((a.value !== undefined && !move()) || drawn++ < THUMB_MOST));
  };
  const slots = createSignal<ReadonlyMap<string, AbilitySlotProps>>(new Map());
  const under = {
    has: (action: string) => found().some((a) => a.action === action),
    socket: (action: string, slot: AbilitySlotProps) => {
      slots.update((was) => new Map(was).set(action, slot));
      return () => slots.update((was) => {
        const now = new Map(was);
        if (now.get(action) === slot) now.delete(action);
        return now;
      });
    },
  };
  const pause = () => (props.pause !== false && input()?.pauses && !touched(PAUSE_ACTION) ? (props.pause ?? t("control.hud.pause")) : undefined);
  const actions = (): readonly ThumbAction[] => {
    if (own) return found().map((a) => ({ ...a, label: input()?.translated.includes(a.label) ? t(a.label) : a.label, slot: a.value === undefined ? slots().get(a.action) : undefined }));
    const all = typeof props.actions === "function" ? props.actions() : (props.actions ?? []);
    return all.filter((a) => a.only === undefined || (a.only === "touch") === touch());
  };
  // The rows of sockets in a place, the last nearest the edge.
  const rows = (at: "bottomStart" | "bottom" | "bottomEnd") => {
    const here = own ? [] : (actions() as readonly HudAction[]).filter((a) => (a.at ?? "bottomEnd") === at);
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
  return provide(UnderThumbContext, own ? under : null, () => (
    <Show when={state() !== "hidden"}>
      <View class={`absolute inset-0 pointer-events-none ${FADE} ${props.class ?? ""}`}>
        <SafeFrame>
          {props.children}
          <Show when={touch() && live() && !props.hidden}>
            <Thumbs actions={actions()} move={move()} look={axis(props.look, "look")} small={small()} part={props.thumb?.part} size={props.thumb?.size ?? (small() ? 48 : 64)} />
          </Show>
          <View class="absolute inset-0 flex-col items-center">
            <View class={`w-full h-full ${narrow() ? "p-2" : "p-3"}`} style={span()}>
              <View shrinkTo={0.5} class="size-full flex-col justify-between">
                <View class={`w-full items-start ${narrow() ? "grid grid-cols-[1fr_1fr] gap-x-1 gap-y-2" : "flex-row gap-x-3"}`}>
                  <View class={`${side} items-start`}>
                    <Show when={!props.hidden}>
                      <View class={`${place} items-start`}>
                        {props.topStart?.()}
                        <Show when={touch()}>{props.bottomStart?.()}</Show>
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
                    <Show when={live() && pause()}>
                      {(label) => provide(HudThumbContext, true, () => <TouchPause label={label()} />)}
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
          </View>
        </SafeFrame>
      </View>
    </Show>
  ));
}

/** What a thumb's button shows: a `HudAction`, or one the HUD found, with the socket the game drew for it. */
type ThumbAction = Omit<HudAction, "icon"> & { icon?: Texture | string; slot?: AbilitySlotProps | undefined; way?: string | undefined };

/** An action in its socket, as its ability stands. */
function ActionSocket(props: { of: HudAction; width: number; part?: string | undefined; glyph?: boolean }) {
  const view = useRead((world) => {
    const ability = props.of.ability === undefined ? null : world.find(props.of.ability);
    return ability === null ? null : og.abilities.view(world, ability);
  });
  return <AbilitySlot part={props.part ?? props.of.part} size={props.width} {...view()} action={props.glyph ? props.of.action : undefined} showName={props.glyph && props.of.showName} icon={props.of.icon} spentIcon={props.of.spentIcon} name={props.of.label} />;
}

/** The thumbs' half of the HUD: the stick, or the pairs that steer in its place, the camera's drag, and the actions in arcs round the first. */
function Thumbs(props: { actions: readonly ThumbAction[]; move?: string | undefined; look?: string | undefined; small: boolean; part?: string | undefined; size: number }) {
  // The other thumb steers, when it has no stick to hold.
  const steers = (a: ThumbAction) => !props.move && a.value !== undefined;
  const reached = () => {
    const pairs = props.actions.filter(steers);
    const rest = props.actions.filter((a) => !steers(a));
    const arc = thumbArc(rest.length, props.size);
    const side = Math.round((props.size * 4) / 3);
    const from = (k: number) => `${12 + k * (side + 12)}px`;
    return [
      // Left is left whichever way the words run.
      ...pairs.map((of, i) => ({ of, size: side, place: `start-[${from(i % 2)}] rtl:start-[${from(1 - (i % 2))}] bottom-[${from(Math.floor(i / 2))}]` })),
      ...rest.map((of, i) => ({ of, size: arc[i]!.size, place: `end-[${arc[i]!.end}px] bottom-[${arc[i]!.bottom}px]` })),
    ];
  };
  return provide(HudThumbContext, true, () => (
    <View class={`absolute inset-0 pointer-events-none ${FADE}`}>
      <Show when={props.look}>
        <TouchPrimitive.Root id="touch-look" kind="look" action={props.look!} label={props.look}
          class="absolute right-0 inset-y-0 w-1/2 pointer-events-auto" />
      </Show>
      <Show when={props.move}>
        <VirtualJoystick id="touch-move" action={props.move!} floating size={props.small ? "sm" : "md"}
          class={props.small ? "absolute start-4 bottom-4" : "absolute start-8 bottom-8"} />
      </Show>
      <For each={reached()} key={({ of }) => `${of.action}${of.value ?? ""}`}>
        {(spot) => {
          const a = () => spot().of;
          return (
            <View class={`absolute ${spot().place} pointer-events-none`}>
              <Show when={(props.part ?? a().part ?? a().ability ?? a().slot) !== undefined}
                fallback={
                  <TouchButton action={a().action} value={a().value} label={[(a().value ?? 1) < 0 ? a().way : undefined, a().label, (a().value ?? 1) > 0 ? a().way : undefined].filter((w) => w !== undefined).join(" ")} part={a().button} class={`size-[${spot().size}px]`}>
                    {a().icon ? <Image hidden src={a().icon!} class="object-contain" style={{ width: `${spot().size * 0.45}px`, height: `${spot().size * 0.45}px` }} /> : undefined}
                  </TouchButton>
                }>
                <TouchPrimitive.Root id={touchId(a().action, a().value)} kind="button" action={a().action} value={a().value} label={a().label} feedback={a().button ?? props.part ?? a().part ?? "slot"}
                  class="rounded-full pointer-events-auto active:scale-95 transition duration-100">
                  <Show when={a().slot} fallback={<ActionSocket of={a() as HudAction} part={a().button ?? props.part} width={spot().size} />}>
                    {(slot) => <AbilitySlot {...slot()} id={undefined} action={undefined} showName={false} class={undefined} part={props.part ?? slot().part} size={spot().size} />}
                  </Show>
                </TouchPrimitive.Root>
              </Show>
            </View>
          );
        }}
      </For>
    </View>
  ));
}
