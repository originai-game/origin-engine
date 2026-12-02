import { og } from "@origingame/engine";
import { apiEvent, boxOf, createRange, definePrimitive, packClass, stepKey, t, View, type UiEvent, type UiNode } from "@origingame/engine/ui";
import "./split-view.en.strings.ts";

export interface SplitViewProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** A stable probe target for the divider. */
  id?: string | undefined;
  /** The start pane's share of the room excluding the divider, 0 to 1; the game owns it. Default 0.5. */
  ratio?: number | undefined;
  /** One pane over the other; false is side by side. */
  column?: boolean | undefined;
  /** What a screen reader calls the divider; empty is Resize. */
  label: string;
  /** Content the caller supplies (was the end snippet). */
  end?: (() => JSX.Element) | undefined;
  /** Content the caller supplies (was the start snippet). */
  start?: (() => JSX.Element) | undefined;
  /** Requests the start pane's share, 0 to 1, from drag, keys or semantic actions. The game passes it back as ratio. Keys and agent steps move by 0.01. */
  onResize?: ((e: UiEvent, ratio: number) => void) | undefined;
}

const share = (v: number | undefined) => v === undefined || !Number.isFinite(v) ? 0.5 : Math.min(1, Math.max(0, v));

const Divider = definePrimitive({
  name: "SplitView",
  options: { ratio: "number", column: "boolean", onResize: "callback", container: "callback" },
  state: (o: SplitViewProps & { container: () => UiNode | undefined }) => ({ ratio: share(o.ratio) }),
  sync: (o) => ({ ratio: share(o.ratio) }),
  api: (ctx) => {
    let dragging = false;
    let offset = 0;
    const range = createRange({
      value: () => ctx.store().ratio, min: () => 0, max: () => 1, step: () => 0.01,
      setValue: (value, why) => {
        const callback = ctx.options().onResize;
        if (!callback) return false;
        callback(why?.event ?? apiEvent(ctx.world, "resize"), value);
        return true;
      },
    });
    const move = (e: UiEvent) => {
      const node = ctx.options().container();
      const rect = node && og.ui.nodeRect(ctx.world, node.id);
      if (!rect) return;
      const [, , w, h] = boxOf(e);
      const column = ctx.options().column;
      const extent = column ? rect.height - h : rect.width - w;
      if (extent <= 0) return;
      const position = column ? e.y - rect.y - offset : og.ui.frameDirection() === "rtl" ? rect.x + rect.width - e.x - offset : e.x - rect.x - offset;
      range.set(position / extent, { reason: "drag", event: e });
    };
    return {
      ...range,
      available: (): ("set" | "increment" | "decrement")[] => ctx.options().onResize ? ["set", "increment", "decrement"] : [],
      down: (e: UiEvent) => {
        if (!ctx.options().onResize) return;
        const [x, y, w] = boxOf(e);
        offset = ctx.options().column ? e.y - y : og.ui.frameDirection() === "rtl" ? x + w - e.x : e.x - x;
        dragging = true;
      },
      move: (e: UiEvent) => { if (dragging) move(e); },
      up: () => { dragging = false; },
      key: (e: UiEvent) => {
        const column = ctx.options().column;
        if (column ? e.key === "ArrowLeft" || e.key === "ArrowRight" : e.key === "ArrowUp" || e.key === "ArrowDown") return;
        let key = e.key;
        if (column) {
          if (key === "ArrowDown") key = "ArrowRight";
          else if (key === "ArrowUp") key = "ArrowLeft";
        } else if (og.ui.frameDirection() === "rtl") {
          if (key === "ArrowLeft") key = "ArrowRight";
          else if (key === "ArrowRight") key = "ArrowLeft";
        }
        const next = stepKey(key, ctx.store().ratio, 0, 1, 0.01);
        if (next !== undefined) range.set(next, { reason: "step", event: e });
      },
    };
  },
  slots: (slot) => ({ root: slot({
    role: "separator", focus: "self",
    keys: ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"],
    attrs: (s) => ({ valueNow: s.ratio, valueMin: 0, valueMax: 1 }),
    on: {
      pointerDown: (e, c) => c.api.down(e), pointerMove: (e, c) => c.api.move(e),
      pointerUp: (_e, c) => c.api.up(), blur: (_e, c) => c.api.up(), key: (e, c) => c.api.key(e),
    },
  }) }),
  agent: { actions: (api) => api.available(), args: { set: "number" } },
});

/** Two game-owned panes on the pack's HUD plate. Drag the divider, use arrows/Home/End/Page keys, or set its normalized ratio through the probe. */
export function SplitView(props: SplitViewProps) {
  let container: UiNode | undefined;
  return (
    <View class={`@container/split-view-body relative @Layout.fill w-full max-w-full max-h-full ${packClass("Panel", "frame")} ${packClass("Panel", "body")} ${props.class ?? ""}`}>
      <View ref={(node) => { container = node; }} class={`group/splitview @Layout.viewport flex-row gap-0 ${packClass("SplitView", "pane")} overflow-hidden data-column:flex-col`} data-column={props.column}>
        <View class="overflow-auto @container/split-view-start group-data-column/splitview:w-full @Layout.fill" style={{ "flex-grow": share(props.ratio) }}>
          {props.start?.()}
        </View>
        <Divider.Root
          id={props.id} ratio={props.ratio} column={props.column} onResize={props.onResize} container={() => container}
          class={`justify-center items-center @Layout.content w-dot-lg gap-0 group-data-column/splitview:w-full group-data-column/splitview:h-dot-lg ${packClass("SplitView", "divider")}`}
          label={props.label || t("component.split-view.name")}
          valueText={t(props.column ? "component.split-view.column" : "component.split-view.row", { ratio: Math.round(share(props.ratio) * 100) })}
          disabled={!props.onResize}
        >
          <View class={`w-line-thick h-icon-xxs group-data-column/splitview:w-icon-xxs group-data-column/splitview:h-line-thick ${packClass("SplitView", "grip")}`} data-dim={!props.onResize} />
        </Divider.Root>
        <View class="@Layout.fill overflow-auto @container/split-view-end" style={{ "flex-grow": 1 - share(props.ratio) }}>{props.end?.()}</View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<SplitViewProps>> = {
  default: {"ratio":0.35,"column":false,"label":""},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"resize":"Resize"} as const;
