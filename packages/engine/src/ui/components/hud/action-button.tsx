import { Icon, Show, Text, TouchPrimitive, View, formatDuration, formatNumber, packClass } from "@origingame/engine/ui";

/** Where a touch button sits and how large it is: the main action (attack, fire), a skill in the arc round it, or a quick move (jump, dodge, sprint) in the outer arc. */
export type TouchButtonRole = "primary" | "skill" | "quick";

export interface ActionButtonProps {
  /** A stable semantic target for this held input. */
  id?: string | undefined;
  /** The og-input action it feeds while a touch holds it (fire). */
  action: string;
  /** Its accessible name (Fireball); never drawn: the icon is its face. */
  label: string;
  /** An icon of the atlas on its face. */
  icon: string;
  /** Its role, which sets its size: primary, skill (the default) or quick. */
  role?: TouchButtonRole | undefined;
  /** A two-axis og-input action its drag aims while it is held (a skill shot), from its centre out to its aim ring, y up; empty taps only. Let go over the cancel target, its action releases cancelled (`ActionState.cancelled`). */
  aim?: string | undefined;
  /** The aim's dead zone, a part of the aim ring's radius up to 0.95; 0 is the engine's 0.15. */
  deadZone?: number | undefined;
  /** Seconds of cooldown left, over the face (one decimal under 10 s, a duration from 10 s); 0 is ready. Default 0. */
  cooldown?: number | undefined;
  /** The whole cooldown in seconds: the sweep shows cooldown over it; 0 or less draws a full sweep while cooling. Default 1. */
  cooldownMax?: number | undefined;
  /** Charges ready, in a corner badge when maxCharges is over 1. Default 0. */
  charges?: number | undefined;
  /** Charges it holds; 0 or 1 shows no badge. Default 0. */
  maxCharges?: number | undefined;
  /** An ultimate's energy round its rim, a 0..1 fraction (lit and breathing at 1 while ready); negative is none. Default -1. */
  charge?: number | undefined;
  /** It feeds nothing and shows faded. */
  disabled?: boolean | undefined;
  /** Placement classes from the page (TouchControls seats it on its arc). */
  class?: string | undefined;
}

const BOX: Record<TouchButtonRole, string> = {
  primary: packClass("Touch", "button", "primary"),
  skill: packClass("Touch", "button"),
  quick: packClass("Touch", "button", "quick"),
};

/**
 * An on-screen touch button that feeds an og-input action while a thumb
 * holds it, and can aim a skill shot; shows its cooldown, charges and an
 * ultimate's energy. A touch disc: its icon on a translucent face
 * that lights and sinks under the thumb. A skill shows its cooldown as a
 * dark share swept round the face with the seconds over it, its charges
 * in a corner, an ultimate's energy filling a ring round its rim (lit
 * and breathing when full), and, when it aims, an aim ring round it with
 * a knob at the thumb that turns to danger over the cancel target. The
 * disc's box is a control zone of its og-input action (touchButton) and
 * of its aim (touchAim); it has no press handler. Sizes, art and motion
 * are the pack's Touch slots.
 *
 * Also known as: touch button, virtual button, mobile button, fire button, attack button, skill button, on-screen button.
 */
export function ActionButton(props: ActionButtonProps) {
  const role = (): TouchButtonRole => props.role ?? "skill";
  const cooling = () => (props.cooldown ?? 0) > 0;
  const charged = () => (props.charge ?? -1) >= 0;
  const full = () => charged() && (props.charge ?? 0) >= 1 && !props.disabled && !cooling();
  const aimed = () => (props.aim ?? "") !== "";
  const centred = "absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2";
  return (
    <TouchPrimitive.Root
      id={props.id}
      kind="button"
      action={props.action}
      aim={props.aim ?? ""}
      deadZone={props.deadZone}
      class={`items-center justify-center group/disc ${BOX[role()]} ${props.class ?? ""}`}
      data-role={role()}
      disabled={props.disabled}
      label={props.label}
    >
      <Show when={aimed()}>
        <View class={`${centred} pointer-events-none ${packClass("Touch", "aim")}`}>
          <View knob class={`${centred} ${packClass("Touch", "aim-knob")}`} />
        </View>
      </Show>
      <Show when={charged()}>
        <View class={`absolute -inset-xs pointer-events-none ${packClass("Touch", "charge", "track")}`} />
        <View class={`absolute -inset-xs pointer-events-none ${packClass("Touch", "charge")} ${full() ? packClass("Touch", "charge", "ready") : ""}`} wipe={Math.min(Math.max(props.charge ?? 0, 0), 1)} />
      </Show>
      <View class={`items-center justify-center overflow-hidden ${packClass("Touch", "face")} ${packClass("Touch", "art")} ${role() === "primary" ? packClass("Touch", "art", "primary") : ""}`}>
        <Icon class={`${packClass("Touch", "icon")} ${cooling() ? packClass("Touch", "icon", "cooling") : ""}`} name={props.icon} />
        <Show when={cooling()}>
          <View class={`absolute inset-0 ${packClass("Touch", "sweep")}`} wipe={Math.min(Math.max((props.cooldownMax ?? 1) > 0 ? (props.cooldown ?? 0) / (props.cooldownMax ?? 1) : 1, 0), 1)} wipeCcw />
          <View class="absolute inset-0 items-center justify-center pointer-events-none">
            <Text class={`whitespace-nowrap ${packClass("Touch", "count")}`}>
              {(props.cooldown ?? 0) < 10 ? formatNumber(props.cooldown ?? 0, { decimals: 1 }) : formatDuration(props.cooldown ?? 0)}
            </Text>
          </View>
        </Show>
      </View>
      <Show when={(props.maxCharges ?? 0) > 1}>
        <Text class={`absolute -top-xs -end-xs min-w-icon-sm text-center whitespace-nowrap ${packClass("Touch", "charges")} ${packClass("ActionButton", "charges")}`}>
          {formatNumber(props.charges ?? 0)}
        </Text>
      </Show>
    </TouchPrimitive.Root>
  );
}

export const fixtures: Record<string, Partial<ActionButtonProps>> = {
  default: {"action":"fire","label":"Fire","icon":"target","role":"primary","aim":"","cooldown":0,"cooldownMax":1,"charges":0,"maxCharges":0,"charge":-1,"disabled":false},
  cooling: {"action":"dash","label":"Dash","icon":"bolt","role":"skill","aim":"","cooldown":3.2,"cooldownMax":8,"charges":0,"maxCharges":2,"charge":-1,"disabled":false},
  ultimate: {"action":"ultimate","label":"Overdrive","icon":"star","role":"skill","aim":"aim","cooldown":0,"cooldownMax":1,"charges":0,"maxCharges":0,"charge":1,"disabled":false},
};
