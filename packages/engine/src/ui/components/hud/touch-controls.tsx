import { For, Show, TouchPrimitive, View, packClass, t } from "@origingame/engine/ui";
import { useHudStage } from "../../layout/hud-stage";
import { ActionButton } from "./action-button";
import "./touch-controls.en.strings.ts";

/** One action button at the end side, as ActionButton takes it. */
export interface TouchAction {
  id: string;
  action: string;
  label: string;
  icon?: string;
  primary?: boolean;
  /** A charge round its rim, 0 to 1; negative is none. Default -1. */
  charge?: number;
  disabled?: boolean;
}

export interface TouchControlsProps {
  /** Semantic scope. Child targets are #id-move, #id-look and #id-action-key. */
  id?: string | undefined;
  /** The two-axis og-input action the stick at the start side feeds (move); empty leaves the stick out. */
  move?: string;
  /** A d-pad in the stick's place: eight ways, each axis -1, 0 or 1. */
  pad?: boolean;
  /** A second stick at the end side and the two-axis action it feeds (look); empty leaves it out. */
  look?: string;
  /** Centre the move stick where the finger lands inside its box. Ignored for a d-pad. */
  floatingStick?: boolean;
  /** Use a drag pad for look instead of a stick: CSS px per fixed tick, x right and y up; holding still reads zero. */
  lookPad?: boolean;
  /** The sticks' dead zone as a part of their radius, up to 0.95; 0 is the engine's 0.15. */
  deadZone?: number;
  /** The buttons at the end side, the first nearest the corner: keyed rows of { id, action, label, icon, primary, charge, disabled }, each as ActionButton takes them. */
  actions?: ReadonlyArray<TouchAction>;
  /** Shown under a mouse too (a touch laptop, a preview). Otherwise the controls show only where the primary pointer is a finger. */
  always?: boolean;
  /** Every control feeds nothing and shows faded (a cutscene, a menu over the HUD). */
  disabled?: boolean;
  /** Mirror the layout: the stick at the end side, the buttons and the look stick at the start side (a left-handed player's setting). */
  leftHanded?: boolean;
  /** Apply HUD bottom and side padding outside a HudStage (default true). A stage already supplies these insets. */
  inset?: boolean;
  /** Extra classes on the root controls frame. */
  class?: string | undefined;
}

/**
 * The on-screen controls of a game played with thumbs: a stick or a d-pad
 * at the start side, the action buttons at the end side with the first
 * nearest the corner (a row of three, the rest in rows above), and a
 * second stick beside them when the game looks with one. Each control is
 * an input source of the og-input action it names (its box is a control
 * zone: touchStick, touchPad or touchButton), so the game reads the same
 * actions as from keys or a pad and handles no event; the component
 * reports none. It shows only where the primary pointer is a finger,
 * unless always is set, and a control that is not shown or is disabled
 * feeds nothing. The page places it: it is as wide as its box and stands
 * on its bottom edge.
 */

const ENGINE_DEAD_ZONE = 0.15;

/** A touch stick: its ring and its knob, whose box is the action's stick zone. */
function Stick(props: { id?: string | undefined; action: string; deadZone: number; disabled: boolean; label: string; floating?: boolean; lookPad?: boolean }) {
  return (
    <TouchPrimitive.Root
      id={props.id}
      kind={props.lookPad ? "look" : "stick"}
      action={props.action}
      class={`relative @Layout.content ${packClass("Touch", "base")}`}
      label={props.label}
      disabled={props.disabled}
      floating={props.floating}
      deadZone={props.deadZone}
    >
      <Show when={!props.lookPad}>
        <View knob class={`absolute -translate-x-1/2 -translate-y-1/2 left-1/2 top-1/2 ${packClass("Touch", "knob")}`} />
      </Show>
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
  const arm = "absolute inset-0 nine-cross-arm bg-transparent";
  return (
    <TouchPrimitive.Root id={props.id} kind="pad" action={props.action} class={`group/pad relative @Layout.content nine-cross ${packClass("Touch", "pad")}`} label={props.label} disabled={props.disabled}>
      <View class={`${arm} group-data-dir-up/pad:bg-accent`} />
      <View class={`${arm} rotate-90 group-data-dir-right/pad:bg-accent`} />
      <View class={`${arm} rotate-180 group-data-dir-down/pad:bg-accent`} />
      <View class={`${arm} -rotate-90 group-data-dir-left/pad:bg-accent`} />
      <View class="absolute inset-0 nine-cross-rim bg-rim-soft" />
    </TouchPrimitive.Root>
  );
}

/**
 * On-screen controls for touch: a stick (or a d-pad) at the start side
 * feeding a move action, an optional look stick and the action buttons at
 * the end side. They feed og.input's actions and show only where touch is
 * the last input, unless always is set.
 */
export function TouchControls(props: TouchControlsProps) {
  const inStage = useHudStage();
  const dz = () => Math.min(Math.max(props.deadZone ?? 0, 0), 0.95) || ENGINE_DEAD_ZONE;
  const actions = () => props.actions ?? [];
  return (
    <View class={`w-full ${!inStage && props.inset !== false ? "pb-hud px-hud" : ""} ${props.always ? "flex" : "hidden pointer-coarse:flex"} ${props.class ?? ""}`}>
    <View
      class={`${props.leftHanded ? "flex-row-reverse" : "flex-row"} items-end justify-between w-full ${packClass("Touch", "bar")}`}
      data-left-handed={props.leftHanded === true}
      role="group"
      label={t("component.touch-controls.name")}
      agentId={props.id}
    >
      <Show when={(props.move ?? "") !== ""}>
        <Show when={props.pad === true} fallback={
          <Stick id={props.id ? `${props.id}-move` : undefined} action={props.move ?? ""} deadZone={dz()} disabled={props.disabled === true} floating={props.floatingStick === true} label={t("component.touch-controls.move")} />
        }>
          <Pad id={props.id ? `${props.id}-move` : undefined} action={props.move ?? ""} disabled={props.disabled === true} label={t("component.touch-controls.move")} />
        </Show>
      </Show>
      <View class={`${props.leftHanded ? "flex-row-reverse" : "flex-row"} items-end justify-end gap-4 @Layout.text`}>
        <Show when={actions().length > 0}>
          <View class={`${props.leftHanded ? "flex-row" : "flex-row-reverse"} flex-wrap-reverse content-end justify-end @Layout.text ${packClass("Touch", "actions")}`}>
            <For each={actions()} key={(a) => a.id}>
              {(a) => (
                <ActionButton
                  id={props.id ? `${props.id}-action-${a().id}` : undefined}
                  action={a().action}
                  label={a().label}
                  icon={(a().icon ?? "") !== "" ? a().icon : undefined}
                  primary={a().primary === true}
                  charge={(a().charge ?? -1) >= 0 ? a().charge : undefined}
                  disabled={props.disabled === true || a().disabled === true}
                />
              )}
            </For>
          </View>
        </Show>
        <Show when={(props.look ?? "") !== ""}>
          <Stick id={props.id ? `${props.id}-look` : undefined} action={props.look ?? ""} deadZone={dz()} disabled={props.disabled === true} lookPad={props.lookPad === true} label={t("component.touch-controls.look")} />
        </Show>
      </View>
    </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<TouchControlsProps>> = {
  floating: {"move":"move","always":true,"floatingStick":true},
  lookPad: {"move":"move","look":"look","always":true,"lookPad":true},
  leftHanded: {"move":"move","look":"look","always":true,"leftHanded":true,"actions":[{"id":"jump","action":"jump","label":"Jump","icon":"bolt","primary":true},{"id":"dash","action":"dash","label":"Dash","icon":"fire"}]},
  default: {"move":"move","pad":false,"look":"","deadZone":0,"always":true,"disabled":false,"actions":[{"id":"jump","action":"jump","label":"Jump","icon":"bolt","primary":true,"charge":-1,"disabled":false},{"id":"dash","action":"dash","label":"Dash","icon":"fire","primary":false,"charge":-1,"disabled":false},{"id":"use","action":"use","label":"Use","icon":"key","primary":false,"charge":-1,"disabled":false}]},
  pad: {"move":"move","pad":true,"look":"","deadZone":0,"always":true,"disabled":false,"actions":[{"id":"a","action":"confirm","label":"A","icon":"","primary":true,"charge":-1,"disabled":false},{"id":"b","action":"back","label":"B","icon":"","primary":false,"charge":-1,"disabled":false}]},
  twin: {"move":"move","pad":false,"look":"look","deadZone":0.2,"always":true,"disabled":false,"actions":[{"id":"fire","action":"fire","label":"Fire","icon":"bomb","primary":true,"charge":-1,"disabled":false},{"id":"ult","action":"ultimate","label":"Ultimate","icon":"star","primary":false,"charge":0.6,"disabled":true}]},
  many: {"move":"move","pad":false,"look":"","deadZone":0,"always":true,"disabled":false,"actions":[{"id":"attack","action":"attack","label":"Attack","icon":"sword","primary":true,"charge":-1,"disabled":false},{"id":"block","action":"block","label":"Block","icon":"shield","primary":false,"charge":-1,"disabled":false},{"id":"dodge","action":"dodge","label":"Dodge","icon":"bolt","primary":false,"charge":-1,"disabled":false},{"id":"heal","action":"heal","label":"Heal","icon":"potion","primary":false,"charge":-1,"disabled":false},{"id":"bag","action":"bag","label":"Bag","icon":"bag","primary":false,"charge":-1,"disabled":false}]},
  disabled: {"move":"move","pad":false,"look":"","deadZone":0,"always":true,"disabled":true,"actions":[{"id":"jump","action":"jump","label":"Jump","icon":"bolt","primary":true,"charge":-1,"disabled":false}]},
};
