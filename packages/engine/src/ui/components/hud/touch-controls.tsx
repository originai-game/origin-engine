import { For, Icon, Show, TouchPrimitive, View, packClass, t } from "@origingame/engine/ui";
import { useHudStage } from "../../layout/hud-stage";
import { ActionButton, type TouchButtonRole } from "./action-button";
import "./touch-controls.en.strings.ts";

/** One action button of the cluster, as ActionButton takes it. */
export interface TouchAction {
  /** A stable key; with the controls' id, the button's target is #<controls id>-action-<this id>. */
  id: string;
  /** The og-input action it feeds while a touch holds it (fire). */
  action: string;
  /** Its accessible name; the icon is its face. */
  label: string;
  /** An icon of the atlas on its face. */
  icon: string;
  /** primary (the large button in the corner; a second primary sits in the arc as a skill), skill (the arc round it, the default) or quick (jump, dodge, sprint: the outer arc). */
  role?: TouchButtonRole;
  /** A two-axis action its drag aims; empty taps only. */
  aim?: string;
  /** Seconds of cooldown left; 0 is ready. */
  cooldown?: number;
  /** The whole cooldown in seconds: the sweep shows cooldown over it. Default 1. */
  cooldownMax?: number;
  /** Charges ready, in a corner badge when maxCharges is over 1. */
  charges?: number;
  /** Charges it holds; 0 or 1 shows no badge. */
  maxCharges?: number;
  /** An ultimate's energy, 0 to 1; negative is none. Default -1. */
  charge?: number;
  /** It feeds nothing and shows faded. */
  disabled?: boolean;
}

export interface TouchControlsProps {
  /** Semantic scope. Child targets are #id-move, #id-look, #id-action-key (key: the action row's id) and #id-cancel; unset gives them none. */
  id?: string | undefined;
  /** The two-axis og-input action the stick feeds (move); empty leaves the stick out. */
  move?: string;
  /** A d-pad in the stick's place: eight ways, each axis -1, 0 or 1. Default false. */
  pad?: boolean;
  /** The two-axis action the other side feeds (look); empty leaves it out. A stick there floats where the thumb lands and shows only while held. */
  look?: string;
  /** The move stick rests in its place and is held there, rather than coming to where the thumb lands on its side of the screen. Ignored for a d-pad. */
  fixedStick?: boolean;
  /** Use a drag pad for look instead of a stick: the drag over the other side of the screen in CSS px per fixed tick, x right and y up; holding still reads zero. A drag that starts on a button is the button's. */
  lookPad?: boolean;
  /** The sticks' dead zone as a part of their ring's radius, up to 0.95; 0 or unset is the engine's 0.15. Also passed to the buttons' aim. */
  deadZone?: number;
  /** The cluster's buttons: keyed rows of { id, action, label, icon, role, aim, cooldown, cooldownMax, charges, maxCharges, charge, disabled }, each as ActionButton takes them. The first primary sits in the corner; skills (and any later primary) fill the arc round it and quick moves the outer arc, each in order from the stick's side. */
  actions?: ReadonlyArray<TouchAction>;
  /** Shown under a mouse too (a touch laptop, a preview). Otherwise the controls show only where the primary pointer is a finger. */
  always?: boolean;
  /** Every control feeds nothing and shows faded (a cutscene, a menu over the HUD). */
  disabled?: boolean;
  /** Mirror the layout: the stick on the right, the cluster on the left (a left-handed player's setting). */
  leftHanded?: boolean;
  /** Apply HUD safe-area padding (`p-hud`) outside a HudStage (default true). A stage already supplies these insets. */
  inset?: boolean;
  /** Extra classes on the root controls frame. */
  class?: string | undefined;
}

const ENGINE_DEAD_ZONE = 0.15;

/**
 * A move stick. Floating (the default), its box is its side of the screen
 * (`Touch.zone`): a thumb landing anywhere there brings the ring from
 * where it rests (`Touch.rest`) to the thumb, and the knob follows the
 * thumb inside it past the dead zone, drawn as a faint circle. Fixed, the
 * box is the ring. The ring sets how far a drag reaches.
 */
function Stick(props: { id?: string | undefined; action: string; deadZone: number; disabled: boolean; label: string; fixed: boolean; side: string }) {
  const ring = (
    <View class={`items-center justify-center ${props.fixed ? "relative" : `absolute ${packClass("Touch", "rest")}`} ${packClass("Touch", "ring")}`}>
      <View class={`absolute ${packClass("Touch", "dead")}`} style={{ width: `${props.deadZone * 100}%`, height: `${props.deadZone * 100}%` }} />
      <View knob class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 ${packClass("Touch", "knob")}`} />
    </View>
  );
  return (
    <TouchPrimitive.Root
      id={props.id}
      kind="stick"
      action={props.action}
      class={`group/stick absolute ${props.fixed ? packClass("Touch", "rest") : `${props.side} bottom-0 ${packClass("Touch", "zone")}`}`}
      label={props.label}
      disabled={props.disabled}
      floating={!props.fixed}
      deadZone={props.deadZone}
    >
      {ring}
    </TouchPrimitive.Root>
  );
}

/**
 * A touch d-pad: its cross and its box, which is the action's d-pad zone.
 * The cross is one shape (the pack's `cross`) under its outline
 * (`cross-rim`), so it reads as one outline at any scale. Over each arm
 * lies the arm's own shape (`cross-arm`, turned), which lights while the
 * pad reads that way: the zone carries it as
 * `data-dir-up|right|down|left`, two on a diagonal.
 */
function Pad(props: { id?: string | undefined; action: string; disabled: boolean; label: string }) {
  const arm = `absolute inset-0 ${packClass("TouchControls", "pad-arm")}`;
  return (
    <TouchPrimitive.Root id={props.id} kind="pad" action={props.action} class={`group/pad absolute ${packClass("TouchControls", "pad")} ${packClass("Touch", "rest")} ${packClass("Touch", "pad")}`} label={props.label} disabled={props.disabled}>
      <View class={`${arm} ${packClass("TouchControls", "pad-arm", "up")}`} />
      <View class={`${arm} rotate-90 ${packClass("TouchControls", "pad-arm", "right")}`} />
      <View class={`${arm} rotate-180 ${packClass("TouchControls", "pad-arm", "down")}`} />
      <View class={`${arm} -rotate-90 ${packClass("TouchControls", "pad-arm", "left")}`} />
      <View class={`absolute inset-0 ${packClass("TouchControls", "pad-rim")}`} />
    </TouchPrimitive.Root>
  );
}

/**
 * On-screen thumb controls for a phone or tablet: a move stick or d-pad,
 * a look area and a cluster of action buttons, each feeding an og-input
 * action. Laid out after Honor of Kings and Genshin Impact: one side holds
 * the move stick, floating where
 * the thumb lands (or a d-pad); the other the action cluster: the main
 * action large in the corner, skills on an arc round it and quick moves
 * (jump, dodge, sprint) on an outer arc, each an icon on a translucent
 * disc that lights under the thumb, with its cooldown sweep and seconds,
 * charges and an ultimate's energy ring. A skill that aims shows its aim
 * ring while dragged and, above the cluster, the cancel target that calls
 * it off. Look is a drag over the cluster's side, or a stick there.
 *
 * Every control is an input source of the og-input action it names (its
 * box is a control zone), so the game reads the same actions as from keys
 * or a pad and handles no event. It shows only where the primary pointer
 * is a finger, unless always is set; a control that is not shown or is
 * disabled feeds nothing. It fills its box, which the page sets: the
 * whole HUD. Sizes are the theme's touch steps (`size-touch-*`, points,
 * one set for a phone held upright), places and art the pack's Touch
 * slots, drawn over the scene.
 *
 * Also known as: virtual joystick, on-screen joystick, virtual gamepad, mobile controls, thumbstick, d-pad, action buttons.
 */
export function TouchControls(props: TouchControlsProps) {
  const inStage = useHudStage();
  const dz = () => Math.min(Math.max(props.deadZone ?? 0, 0), 0.95) || ENGINE_DEAD_ZONE;
  const actions = () => props.actions ?? [];
  const primary = () => actions().find((a) => a.role === "primary");
  /** Where a button sits: the first primary in the corner, a later primary in the arc as a skill. */
  const seatOf = (a: TouchAction): TouchButtonRole => (a === primary() ? "primary" : a.role === "primary" ? "skill" : (a.role ?? "skill"));
  const ofRole = (role: TouchButtonRole) => actions().filter((a) => a !== primary() && seatOf(a) === role);
  const aims = () => actions().some((a) => (a.aim ?? "") !== "");
  const lh = () => props.leftHanded === true;
  const off = (a: TouchAction) => props.disabled === true || a.disabled === true;
  const sub = (key: string) => (props.id ? `${props.id}-${key}` : undefined);
  const button = (a: () => TouchAction, role: TouchButtonRole, seat: string) => (
    <ActionButton
      id={sub(`action-${a().id}`)}
      action={a().action}
      label={a().label}
      icon={a().icon}
      role={role}
      aim={a().aim}
      deadZone={props.deadZone}
      cooldown={a().cooldown}
      cooldownMax={a().cooldownMax}
      charges={a().charges}
      maxCharges={a().maxCharges}
      charge={a().charge}
      disabled={off(a())}
      class={seat}
    />
  );
  const arc = (slot: "arc" | "arc-quick" | "arc-cancel") =>
    `absolute inset-0 pointer-events-none ${packClass("Touch", slot)} ${lh() && slot !== "arc-cancel" ? packClass("Touch", slot, "left-handed") : ""}`;
  return (
    <View
      class={`absolute inset-0 ${!inStage && props.inset !== false ? "p-hud" : ""} ${props.always ? "flex" : "hidden pointer-coarse:flex"} ${props.class ?? ""}`}
      data-left-handed={lh()}
      role="group"
      label={t("component.touch-controls.name")}
      agentId={props.id}
    >
      <View class="relative size-full">
        <Show when={(props.look ?? "") !== ""}>
          <Show when={props.lookPad === true} fallback={
            <TouchPrimitive.Root id={sub("look")} kind="stick" action={props.look ?? ""} floating deadZone={dz()} disabled={props.disabled === true} label={t("component.touch-controls.look")}
              class={`group/stick absolute ${lh() ? "left-0" : "right-0"} top-0 items-center justify-center ${packClass("Touch", "look")}`}>
              <View class={`relative items-center justify-center ${packClass("Touch", "ring")} ${packClass("Touch", "ring", "look")}`}>
                <View knob class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 ${packClass("Touch", "knob")}`} />
              </View>
            </TouchPrimitive.Root>
          }>
            <TouchPrimitive.Root id={sub("look")} kind="look" action={props.look ?? ""} disabled={props.disabled === true} label={t("component.touch-controls.look")}
              class={`absolute ${lh() ? "left-0" : "right-0"} top-0 ${packClass("Touch", "look")}`} />
          </Show>
        </Show>
        <Show when={(props.move ?? "") !== ""}>
          <Show when={props.pad === true} fallback={
            <Stick id={sub("move")} action={props.move ?? ""} deadZone={dz()} disabled={props.disabled === true} fixed={props.fixedStick === true}
              side={lh() ? "right-0" : "left-0"} label={t("component.touch-controls.move")} />
          }>
            <Pad id={sub("move")} action={props.move ?? ""} disabled={props.disabled === true} label={t("component.touch-controls.move")} />
          </Show>
        </Show>
        <Show when={actions().length > 0}>
          <View class={`absolute ${packClass("Touch", "cluster")} ${lh() ? packClass("Touch", "cluster", "left-handed") : ""}`}>
            <View class={`relative ${packClass("Touch", "hub")}`}>
              <Show when={aims()}>
                <View class={arc("arc-cancel")}>
                  <TouchPrimitive.Root id={sub("cancel")} kind="cancel" action="cancel" label={t("component.touch-controls.cancel")}
                    class={`group/cancel absolute ${packClass("Touch", "button")}`}>
                    <View class={`absolute inset-0 items-center justify-center ${packClass("Touch", "cancel")}`}>
                      <Icon class="size-1/2" name="close" />
                    </View>
                  </TouchPrimitive.Root>
                </View>
              </Show>
              <View class={arc("arc-quick")}>
                <For each={ofRole("quick")} key={(a) => a.id}>{(a) => button(a, "quick", "absolute pointer-events-auto")}</For>
              </View>
              <View class={arc("arc")}>
                <For each={ofRole("skill")} key={(a) => a.id}>{(a) => button(a, "skill", "absolute pointer-events-auto")}</For>
              </View>
              <Show when={primary() !== undefined}>
                {button(() => primary()!, "primary", "absolute inset-0")}
              </Show>
            </View>
          </View>
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<TouchControlsProps>> = {
  default: {"move":"move","look":"look","lookPad":true,"always":true,"actions":[{"id":"attack","action":"attack","label":"Attack","icon":"sword","role":"primary"},{"id":"skill","action":"skill","label":"Fireball","icon":"fire","aim":"aim","cooldown":3.2,"cooldownMax":8},{"id":"heal","action":"heal","label":"Heal","icon":"potion","charges":2,"maxCharges":3},{"id":"ult","action":"ultimate","label":"Overdrive","icon":"star","charge":0.62},{"id":"jump","action":"jump","label":"Jump","icon":"jump","role":"quick"},{"id":"dodge","action":"dodge","label":"Dodge","icon":"bolt","role":"quick"}]},
  fixed: {"move":"move","fixedStick":true,"always":true,"actions":[{"id":"fire","action":"fire","label":"Fire","icon":"target","role":"primary"}]},
  twin: {"move":"move","look":"look","deadZone":0.2,"always":true,"actions":[{"id":"fire","action":"fire","label":"Fire","icon":"bomb","role":"primary"},{"id":"ult","action":"ultimate","label":"Ultimate","icon":"star","charge":1}]},
  pad: {"move":"move","pad":true,"always":true,"actions":[{"id":"a","action":"confirm","label":"Confirm","icon":"check","role":"primary"},{"id":"b","action":"back","label":"Back","icon":"close"}]},
  leftHanded: {"move":"move","look":"look","lookPad":true,"always":true,"leftHanded":true,"actions":[{"id":"jump","action":"jump","label":"Jump","icon":"jump","role":"primary"},{"id":"dash","action":"dash","label":"Dash","icon":"bolt"},{"id":"roll","action":"roll","label":"Roll","icon":"refresh","role":"quick"}]},
  disabled: {"move":"move","always":true,"disabled":true,"actions":[{"id":"jump","action":"jump","label":"Jump","icon":"jump","role":"primary"}]},
};
