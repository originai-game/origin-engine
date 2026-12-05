import type { Texture } from "@origingame/engine";
import { apiEvent, definePrimitive, packClass, t, useHudSlot, type UiEvent } from "@origingame/engine/ui";
import { MapRenderer } from "../world/map-renderer";
import { useDockedHudSlot } from "../../layout/hud-stage";
import "./strategy.en.strings.ts";

export interface StrategyMinimapProps {
  /** A stable probe target, `#id`, for this minimap. */
  id?: string | undefined;
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The whole map's picture (og.load.texture), drawn square; 0 draws the dark well alone. */
  map: Texture | 0;
  /** What the minimap shows, keyed rows of { id, kind, x, y, base, label }: kind own, ally, foe or neutral (a resource, a relic; on data-kind, each its colour, a neutral a diamond); x and y on the map as 0..1 fractions from the left and top, clamped; base marks a building or a town, drawn larger (data-base); label names it for a reader. */
  dots?: ReadonlyArray<{ id: string; kind: string; x: number; y: number; base: boolean; label: string }>;
  /** The camera's view on the map: its left edge as a 0..1 fraction of the map, clamped. */
  viewX: number;
  /** The camera's view: its top edge as a 0..1 fraction of the map, clamped. */
  viewY: number;
  /** The camera's view: its width as a 0..1 fraction of the map, clamped; 0 or less hides the frame. */
  viewWidth: number;
  /** The camera's view: its height as a 0..1 fraction of the map, clamped. */
  viewHeight: number;
  /** Alerts on the map, keyed rows of { id, x, y, label }: a red ring round the place (x and y as 0..1 fractions, clamped); label names it for a reader. */
  pings?: ReadonlyArray<{ id: string; x: number; y: number; label: string }>;
  /** Fires with the event and the map point ({ x, y }, 0..1 fractions) on a press, on each move while dragging, and on the semantic navigate action; without it the map ignores the pointer. */
  onNavigate?: ((e: UiEvent, at: { x: number; y: number }) => void) | undefined;
  /** Fires with the event and the map point ({ x, y }, 0..1 fractions) on a long press (which also ends a drag) and on the semantic ping action. */
  onPing?: ((e: UiEvent, at: { x: number; y: number }) => void) | undefined;
}

function clamp01(v: number): number {
  return Number.isFinite(v) ? Math.min(Math.max(v, 0), 1) : 0;
}

const MinimapPrimitive = definePrimitive({
  name: "StrategyMinimap",
  options: { onNavigate: "callback", onPing: "callback" },
  state: (_options: Pick<StrategyMinimapProps, "onNavigate" | "onPing">) => ({}),
  api: (ctx) => ({
    available: () => {
      const names: ("navigate" | "ping")[] = [];
      if (ctx.options().onNavigate) names.push("navigate");
      if (ctx.options().onPing) names.push("ping");
      return names;
    },
    navigate: ([x, y]: [number, number]) => ctx.options().onNavigate?.(apiEvent(ctx.world, "navigate"), { x: clamp01(x), y: clamp01(y) }),
    ping: ([x, y]: [number, number]) => ctx.options().onPing?.(apiEvent(ctx.world, "ping"), { x: clamp01(x), y: clamp01(y) }),
  }),
  slots: (slot) => ({ root: slot({ role: "group" }) }),
  agent: { actions: (api) => api.available(), args: { navigate: "point", ping: "point" } },
});

/**
 * Where the player's, allied and enemy units and buildings are, where the
 * camera looks and where alerts are; pressing moves the camera, a long
 * press pings. A square map on the pack's plate: named unit/building dots, a camera
 * rectangle and alert rings. Click/drag navigates; a long press pings.
 * The probe's `navigate` and `ping` take `"x y"` normalized map coordinates,
 * clamped to 0..1; only actions with callbacks are published. The game
 * owns camera and ping state. Its semantic group keeps markers readable.
 *
 * Also known as: radar, overview map, mini map, tactical map, map overlay.
 */
export function StrategyMinimap(props: StrategyMinimapProps) {
  const dock = useDockedHudSlot();
  const fallback = useHudSlot("minimap");
  const slot = dock ?? fallback;
  let dragging = false;
  const coords = (e: UiEvent) => {
    const { x: bx = 0, y: by = 0, width: bw = 0, height: bh = 0 } = e.bounds ?? {};
    return {
      x: clamp01((e.x - bx) / (bw || 1)),
      y: clamp01((e.y - by) / (bh || 1)),
    };
  };
  return (
      <MinimapPrimitive.Root
        id={props.id}
        onNavigate={props.onNavigate}
        onPing={props.onPing}
        class={`@container/strategy-map @Layout.content w-minimap data-compact:w-minimap-compact max-w-full ${packClass("Plate", "frame", "flush")} ${packClass("StrategyMinimap", "bezel")} ${props.class ?? ""}`}
        data-compact={slot().compact}
        label={t("strategy.minimap.name")}
        valueText={t("strategy.minimap.view", { x: clamp01(props.viewX), y: clamp01(props.viewY), width: clamp01(props.viewWidth), height: clamp01(props.viewHeight) })}
        onPointerDown={(e) => {
          if (props.onNavigate) {
            dragging = true;
            props.onNavigate(e, coords(e));
          }
        }}
        onPointerMove={(e) => {
          if (!dragging || !props.onNavigate) return;
          props.onNavigate(e, coords(e));
        }}
        onPointerUp={() => { dragging = false; }}
        onPointerLeave={() => { dragging = false; }}
        onBlur={() => { dragging = false; }}
        onLongPress={(e) => {
          dragging = false;
          props.onPing?.(e, coords(e));
        }}
      >
        <MapRenderer texture={props.map} label="" class="w-full data-compact:w-full pointer-events-none"
          viewport={props.viewWidth > 0 ? { x: clamp01(props.viewX), y: clamp01(props.viewY), width: clamp01(props.viewWidth), height: clamp01(props.viewHeight) } : undefined}
          markers={[
            ...(props.dots ?? []).map((d) => ({ ...d, x: clamp01(d.x), y: clamp01(d.y), class: packClass("StrategyMinimap", "marker") })),
            ...(props.pings ?? []).map((p) => ({ ...p, kind: "alert", x: clamp01(p.x), y: clamp01(p.y) })),
          ]} />
      </MinimapPrimitive.Root>
  );
}

export const fixtures: Record<string, Partial<StrategyMinimapProps>> = {
  default: {"map":0,"viewX":0.34,"viewY":0.38,"viewWidth":0.34,"viewHeight":0.24,"dots":[{"id":"keep","kind":"own","x":0.22,"y":0.5,"base":true,"label":"Your keep"},{"id":"u1","kind":"own","x":0.44,"y":0.52,"base":false,"label":"Men-at-Arms"},{"id":"u2","kind":"own","x":0.47,"y":0.51,"base":false,"label":"Archers"},{"id":"u3","kind":"own","x":0.5,"y":0.5,"base":false,"label":"Archers"},{"id":"u4","kind":"own","x":0.3,"y":0.36,"base":false,"label":"Villagers"},{"id":"camp","kind":"foe","x":0.82,"y":0.5,"base":true,"label":"Enemy camp"},{"id":"f1","kind":"foe","x":0.7,"y":0.46,"base":false,"label":"Raiders"},{"id":"f2","kind":"foe","x":0.73,"y":0.55,"base":false,"label":"Raiders"},{"id":"gold","kind":"neutral","x":0.2,"y":0.26,"base":false,"label":"Gold mine"}],"pings":[{"id":"p1","x":0.64,"y":0.34,"label":"The east tower is under attack"}]},
  allies: {"map":0,"viewX":0.05,"viewY":0.6,"viewWidth":0.3,"viewHeight":0.22,"dots":[{"id":"keep","kind":"own","x":0.18,"y":0.7,"base":true,"label":"Your keep"},{"id":"ally","kind":"ally","x":0.75,"y":0.25,"base":true,"label":"Ally keep"},{"id":"a1","kind":"ally","x":0.6,"y":0.35,"base":false,"label":"Ally army"},{"id":"relic","kind":"neutral","x":0.5,"y":0.5,"base":false,"label":"Relic"}],"pings":[]},
  empty: {"map":0,"viewX":0,"viewY":0,"viewWidth":0,"viewHeight":0,"dots":[],"pings":[]},
  overflow: {"map":0,"viewX":0.8,"viewY":0.85,"viewWidth":0.4,"viewHeight":0.3,"dots":[{"id":"d1","kind":"own","x":0,"y":0,"base":true,"label":"Corner"},{"id":"d2","kind":"foe","x":1,"y":1,"base":true,"label":"Corner"},{"id":"d3","kind":"ally","x":1,"y":0,"base":false,"label":"Corner"},{"id":"d4","kind":"neutral","x":0,"y":1,"base":false,"label":"Corner"},{"id":"d5","kind":"foe","x":0.5,"y":0.5,"base":false,"label":"Centre"},{"id":"d6","kind":"foe","x":0.51,"y":0.5,"base":false,"label":"Centre"},{"id":"d7","kind":"foe","x":0.52,"y":0.51,"base":false,"label":"Centre"}],"pings":[{"id":"p1","x":0.02,"y":0.98,"label":"A corner raid"},{"id":"p2","x":0.5,"y":0.5,"label":"The centre"},{"id":"p3","x":0.9,"y":0.1,"label":"The far north east"}]},
};
