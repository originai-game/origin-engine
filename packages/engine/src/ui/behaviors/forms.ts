// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/forms/{toggle-control,value}.ts and
// components/{radio,tabs,segmented-control}'s value groups. There are no
// HTML forms: a control's value is its primitive's state, which the game
// owns or leaves to the primitive, and screen readers read it from the
// host's a11y props.

import type { ChangeOptions } from "./change.ts";
import type { HostOut, SlotPiece } from "./primitive.ts";

type Why = ChangeOptions<string>;

/** A control that is checked, unchecked or neither (`"mixed"`, a "select all" over a partial selection). */
export type Checked = boolean | "mixed";

/**
 * A control that is on or off (ui-sdk's `toggleControl`): a switch, a
 * checkbox, a toggle button, a checkable menu item. Its `control` piece
 * says it is checked (or `pressed`, with `as: "pressed"`) and disabled,
 * and a press, Enter, Space, `confirm`, a screen reader or the probe's
 * `activate` asks for the next value: `true` from unchecked and from
 * mixed, `false` from checked. A read-only one says so and refuses.
 *
 * ```ts
 * const toggle = createToggle({ checked: () => s().checked, setChecked: (v, why) => change("checked", v, why) });
 * // root: role: "switch", use: [toggle.control]
 * ```
 */
export function createToggle(options: {
  checked: () => Checked;
  setChecked: (checked: boolean, why: Why) => boolean;
  disabled?: (() => boolean) | undefined;
  readOnly?: (() => boolean) | undefined;
  /** The a11y prop it reports through: `checked` (a switch, a checkbox; the default) or `pressed` (a toggle button). */
  as?: "checked" | "pressed" | undefined;
}) {
  const refuses = () => options.disabled?.() === true || options.readOnly?.() === true;
  const set = (checked: boolean, why: Why = {}) => !refuses() && options.setChecked(checked, why);
  const control: SlotPiece<object, unknown, unknown> = {
    host: () => {
      const c = options.checked();
      return {
        [options.as ?? "checked"]: options.as === "pressed" ? c === true : c,
        disabled: options.disabled?.(),
        readOnly: options.readOnly?.(),
        "data-state": c === "mixed" ? "mixed" : c ? "on" : "off",
      };
    },
    on: {
      press: (e) => {
        set(options.checked() !== true, { reason: "press", event: e });
      },
    },
  };
  return {
    /** The piece on the part that is pressed. */
    control,
    /** Its value now. */
    getChecked: options.checked,
    /** Asks for `checked`, as a player would; false when refused. */
    setChecked: set,
    /** Asks for the next value. */
    toggle: (why: Why = {}) => set(options.checked() !== true, why),
  };
}

/** What `createToggle` returns. */
export type Toggle = ReturnType<typeof createToggle>;

/**
 * A value one of a set holds (ui-sdk's radio group, tabs and segmented
 * control): radios, tabs, a segmented control's segments, a difficulty
 * row. Each `item` piece is keyed by its part's `value` and says whether
 * it is the one (`checked` and `selected`); a press asks for its value.
 * With `followFocus`, the arrows of its roving group pick as they move
 * (WAI-ARIA's automatic activation, as tab lists do); otherwise the focus
 * moves and `confirm` or a press picks. `required` (the default) never
 * empties it: pressing the chosen one again does nothing.
 */
export function createValueGroup(options: {
  value: () => string | null;
  setValue: (value: string | null, why: Why) => boolean;
  disabled?: ((value: string) => boolean) | undefined;
  followFocus?: (() => boolean) | undefined;
  required?: (() => boolean) | undefined;
  /** The a11y states an item reports: `checked` (a radio), `selected` (a tab, a segment) or both (the default). */
  states?: readonly ("checked" | "selected")[] | undefined;
}) {
  const states = options.states ?? ["checked", "selected"];
  const pick = (value: string, why: Why) => {
    if (options.disabled?.(value)) return false;
    if (options.value() === value) {
      if (options.required?.() ?? true) return false;
      return options.setValue(null, why);
    }
    return options.setValue(value, why);
  };
  const item: SlotPiece<object, unknown, unknown> = {
    host: (_s, part) => {
      const on = options.value() === part.key;
      const out: HostOut = { disabled: options.disabled?.(part.key), "data-state": on ? "on" : "off" };
      for (const s of states) out[s] = on;
      return out;
    },
    on: {
      press: (e, c) => {
        pick(c.key, { reason: "item-press", event: e });
      },
      focus: (e, c) => {
        if (options.followFocus?.() && options.value() !== c.key) pick(c.key, { reason: "list-navigation", event: e });
      },
    },
  };
  return {
    /** Each item's piece; its part is keyed by `value`. */
    item,
    /** The value now. */
    value: options.value,
    /** Asks for `value`, as a player would; false when refused. */
    pick: (value: string, why: Why = {}) => pick(value, why),
  };
}

/** What `createValueGroup` returns. */
export type ValueGroup = ReturnType<typeof createValueGroup>;
