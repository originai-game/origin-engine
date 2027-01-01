import { RendererContext } from "../rt.ts";
import { type Accessor, createContext, createRenderEffect, onCleanup, useContext } from "../signals.ts";
import type { UiNode } from "../types.ts";
import { definePrimitive } from "./primitive.ts";

/** Options of `TouchPrimitive`. */
export interface TouchOptions {
  /** Which native touch input zone this control registers. */
  kind: "stick" | "pad" | "look" | "button" | "cancel";
  /** Input action name driven by this zone (or cancel target name for `kind="cancel"`). */
  action: string;
  /** Disables the touch zone and clears any active semantic hold. */
  disabled?: boolean | undefined;
  /** Dead-zone ratio `0..0.95` for stick or aimed-button deflection (default `0.15`). */
  deadZone?: number | undefined;
  /** Centers a `stick` zone where the finger lands rather than at rest center. */
  floating?: boolean | undefined;
  /** For `kind="button"`: optional two-axis aim action driven by dragging from the button. */
  aim?: string | undefined;
  /** For `kind="button"` on a one-axis action: what it gives while held, 1 (the default) or -1 for the other way. */
  value?: number | undefined;
}

/** Whether the touch controls made here are a `Hud`'s own, which it does not count as the game's. */
export const HudThumbContext = createContext(false);

/** Says that a finger drives `action` on the control made here, so a `Hud` gives it no button of its own. */
export function useDrives(action: () => string | undefined): void {
  const renderer = useContext(RendererContext)!;
  if (useContext(HudThumbContext)) return;
  createRenderEffect(() => {
    const name = action();
    if (name) onCleanup(renderer.touches(name));
  });
}

/** The actions a control of the game's own drives on touch now. */
export function useTouched(): (action: string) => boolean {
  const touched: Accessor<ReadonlyMap<string, number>> = useContext(RendererContext)!.touched;
  return (action) => touched().has(action);
}

/**
 * A retained input zone driven by real touch or semantic held input.
 * `vector` takes normalized stick/pad deflection or a button's aim before
 * the dead zone, or CSS pixels per tick for a look pad. `release` clears
 * only the semantic source; a real finger continues to own its zone while
 * held. A `cancel` zone reads nothing: an aimed button released over it
 * releases as cancelled.
 */
export const TouchPrimitive = definePrimitive({
  name: "TouchControl",
  options: { kind: "string", action: "string", disabled: "boolean", deadZone: "number", floating: "boolean", aim: "string", value: "number" },
  state: (_o: TouchOptions) => ({}),
  api: (ctx) => {
    const renderer = useContext(RendererContext)!;
    let node: UiNode | undefined;
    useDrives(() => {
      const o = ctx.options();
      return o.kind !== "cancel" && !o.disabled ? o.action : undefined;
    });
    useDrives(() => (ctx.options().disabled ? undefined : ctx.options().aim));
    const drive = (value: { x: number; y: number } | null) => {
      if (node && (!ctx.options().disabled || value === null)) renderer.control(node.id, value);
    };
    const aimed = () => ctx.options().kind === "button" && (ctx.options().aim ?? "") !== "";
    return {
      bind: (bound: UiNode) => { node = bound; return () => { node = undefined; }; },
      available: (): ("hold" | "vector" | "release")[] => {
        const o = ctx.options();
        if (o.disabled || !o.action || o.kind === "cancel") return [];
        if (o.kind !== "button") return ["vector", "release"];
        return aimed() ? ["hold", "vector", "release"] : ["hold", "release"];
      },
      hold: () => { if (ctx.options().kind === "button") drive({ x: 0, y: 0 }); },
      vector: ([x, y]: [number, number]) => {
        const kind = ctx.options().kind;
        if ((kind !== "button" && kind !== "cancel") || aimed()) drive({ x, y });
      },
      release: () => drive(null),
    };
  },
  slots: (slot) => ({
    root: slot<TouchOptions>({
      role: (_s, p) => (p.props.kind === "button" ? "button" : "group"),
      focus: "self",
      keys: { none: "Held input is driven by touch or explicit vector/hold/release actions." },
      press: { none: "A held input is not a click; use hold and release." },
      attrs: (_s, p) => ({
        disabled: p.props.disabled,
        touchStick: p.props.kind === "stick" ? p.props.action : "",
        touchPad: p.props.kind === "pad" ? p.props.action : "",
        touchLook: p.props.kind === "look" ? p.props.action : "",
        touchButton: p.props.kind === "button" ? p.props.action : "",
        touchCancel: p.props.kind === "cancel" ? p.props.action : "",
        touchAim: p.props.kind === "button" ? p.props.aim ?? "" : "",
        touchValue: p.props.value,
        deadZone: p.props.deadZone,
        floatingStick: p.props.floating,
      }),
      bind: (node, p) => p.api.bind(node),
    }),
  }),
  agent: { actions: (api) => api.available(), args: { vector: "point" } },
});
