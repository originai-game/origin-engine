import { RendererContext } from "../rt.ts";
import { useContext } from "../signals.ts";
import type { UiNode } from "../types.ts";
import { definePrimitive } from "./primitive.ts";

interface TouchOptions {
  kind: "stick" | "pad" | "look" | "button";
  action: string;
  disabled?: boolean | undefined;
  deadZone?: number | undefined;
  floating?: boolean | undefined;
}

/** A retained input zone, driven by real touch or semantic held input.
 * `vector` takes normalized stick/pad deflection before the dead zone,
 * or CSS pixels per tick for a look pad. `release` clears only the
 * semantic source; a real finger continues to own its zone while held.
 * No gameplay state or pack art is owned by this primitive.
 */
export const TouchPrimitive = definePrimitive({
  name: "TouchControl",
  options: { kind: "string", action: "string", disabled: "boolean", deadZone: "number", floating: "boolean" },
  state: (_o: TouchOptions) => ({}),
  api: (ctx) => {
    const renderer = useContext(RendererContext)!;
    let node: UiNode | undefined;
    const drive = (value: { x: number; y: number } | null) => {
      if (node && (!ctx.options().disabled || value === null)) renderer.control(node.id, value);
    };
    return {
      bind: (bound: UiNode) => { node = bound; return () => { node = undefined; }; },
      available: (): ("hold" | "vector" | "release")[] => !ctx.options().disabled && ctx.options().action
        ? [ctx.options().kind === "button" ? "hold" : "vector", "release"] : [],
      hold: () => { if (ctx.options().kind === "button") drive({ x: 1, y: 0 }); },
      vector: ([x, y]: [number, number]) => { if (ctx.options().kind !== "button") drive({ x, y }); },
      release: () => drive(null),
    };
  },
  slots: (slot) => ({ root: slot<TouchOptions>({
    role: (_s, p) => p.props.kind === "button" ? "button" : "group",
    focus: "self", keys: { none: "Held input is driven by touch or explicit vector/hold/release actions." },
    press: { none: "A held input is not a click; use hold and release." },
    attrs: (_s, p) => ({
      disabled: p.props.disabled,
      touchStick: p.props.kind === "stick" ? p.props.action : "",
      touchPad: p.props.kind === "pad" ? p.props.action : "",
      touchLook: p.props.kind === "look" ? p.props.action : "",
      touchButton: p.props.kind === "button" ? p.props.action : "",
      deadZone: p.props.deadZone,
      floatingStick: p.props.floating,
    }),
    bind: (node, p) => p.api.bind(node),
  }) }),
  agent: { actions: (api) => api.available(), args: { vector: "point" } },
});
