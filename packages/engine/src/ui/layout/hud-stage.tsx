import type { UiFlowDirection, UiHudSlot, UiHudZone, UiLayoutAlign } from "@origingame/engine";
import {
  For,
  Show,
  View,
  createContext,
  createMemo,
  createSignal,
  onCleanup,
  packClass,
  provide,
  useContext,
  useHudSlot,
  useLayout,
  useViewport,
  type Accessor,
  type UiChild,
} from "@origingame/engine/ui";

interface DockEntry {
  readonly id: number;
  readonly slot: () => string;
  readonly resolved: Accessor<UiHudSlot>;
  readonly class: () => string | undefined;
  readonly render: () => UiChild;
}

interface HudStageRegistry {
  register(entry: DockEntry): () => void;
}

const HudStageContext = createContext<HudStageRegistry | null>(null);
const HudDockContext = createContext<Accessor<UiHudSlot> | undefined>(undefined);
let nextDockId = 1;

/** Whether this subtree already receives a HudStage's safe-area padding. */
export function useHudStage(): boolean {
  return useContext(HudStageContext) !== null;
}

/** The enclosing dock's resolved rule. The dock, not its widgets, applies scale, opacity, gap and visibility. */
export function useDockedHudSlot(): Accessor<UiHudSlot> | undefined {
  return useContext(HudDockContext);
}

const DIRECTION_CLASS: Record<UiFlowDirection, string> = {
  row: "flex-row",
  column: "flex-col",
};

const ALIGN_CLASS: Record<UiLayoutAlign, string> = {
  start: "items-start",
  center: "items-center",
  end: "items-end",
  stretch: "items-stretch",
};

const ZONE_BASE: Record<UiHudZone, string> = {
  "top-start": "flex-col items-start justify-start @Layout.text col-start-1",
  "top-center": "flex-col items-center justify-start @Layout.text col-start-2 justify-self-center",
  "top-end": "flex-col items-end justify-start @Layout.text col-start-3 justify-self-end ms-auto",
  "center-start": "flex-col items-start justify-center @Layout.text col-start-1",
  center: "flex-col items-center justify-center @Layout.text col-start-2 justify-self-center",
  "center-end": "flex-col items-end justify-center @Layout.text col-start-3 justify-self-end ms-auto",
  "bottom-start": "flex-col items-start justify-end @Layout.text col-start-1",
  "bottom-center": "flex-col items-center justify-end @Layout.text col-start-2 justify-self-center",
  "bottom-end": "flex-col items-end justify-end @Layout.text col-start-3 justify-self-end ms-auto",
  floating: "absolute inset-0 pointer-events-none",
};

export interface HudDockProps {
  /** Named HUD slot key resolved from `useLayout().hud.slots[slot]` (e.g. `"vitals"`, `"minimap"`, `"ammo"`, `"objectives"`). */
  slot: string;
  /** Override the docking zone from the active layout. */
  zone?: UiHudZone | undefined;
  /** Placement when the active layout has no rule for this named slot. */
  fallbackZone?: UiHudZone | undefined;
  /** Override the sort order within the docking zone. */
  order?: number | undefined;
  /** Extra classes applied to the docked wrapper. */
  class?: string | undefined;
  /** HUD content, or a render callback receiving the reactive resolved `UiHudSlot`. */
  children?: UiChild | ((slot: Accessor<UiHudSlot>) => UiChild);
}

/**
 * Docks one HUD element into its layout-resolved zone inside `<HudStage>`.
 * Reads `useHudSlot(slot)` for zone, ordering, gap, alignment, direction,
 * compact mode, scale, opacity and visibility so themes and `file.layout`
 * assets rearrange the HUD per breakpoint without editing TSX.
 */
export function HudDock(props: HudDockProps): UiChild {
  const base = useHudSlot(() => props.slot);
  const layout = useLayout();
  const resolved = createMemo<UiHudSlot>(() => {
    const s = base();
    return {
      ...s,
      zone: props.zone ?? (layout().hud.slots[props.slot] ? s.zone : props.fallbackZone ?? s.zone),
      order: props.order ?? s.order,
    };
  });
  const render = () => provide(HudDockContext, resolved, () => {
    const c = props.children;
    return typeof c === "function" ? (c as (slot: Accessor<UiHudSlot>) => UiChild)(resolved) : c;
  });
  const stage = useContext(HudStageContext);
  if (!stage) {
    return (
      <Show when={!resolved().hidden}>
        <View
          class={`pointer-events-auto @Layout.text @container ${resolved().zone === "floating" ? "absolute inset-0" : ""} ${DIRECTION_CLASS[resolved().direction]} ${ALIGN_CLASS[resolved().align]} gap-[${resolved().gap}px] ${packClass("Hud", "dock")} ${props.class ?? ""}`}
          data-hud-slot={props.slot}
          data-compact={resolved().compact}
          style={{
            opacity: resolved().opacity < 1 ? resolved().opacity : undefined,
            transform: resolved().scale !== 1 ? `scale(${resolved().scale})` : undefined,
          }}
        >
          {render()}
        </View>
      </Show>
    );
  }
  const id = nextDockId++;
  onCleanup(
    stage.register({
      id,
      slot: () => props.slot,
      resolved,
      class: () => props.class,
      render,
    }),
  );
  return null;
}

export interface HudStageProps {
  /** Extra classes on the root HUD stage overlay. */
  class?: string | undefined;
  /** Extra classes on the layout-rule padded stage, after pack/layout variants. */
  stageClass?: string | undefined;
  /** Optional on-screen touch controls (`<TouchControls ... />`) positioned according to `useLayout().hud.touchClearance`. */
  touch?: (() => UiChild) | undefined;
  /** `<HudDock slot="...">` entries plus any full-screen playfield overlays (crosshairs, hit indicators). */
  children?: UiChild;
}

/**
 * Layout-driven HUD stage inside the safe/ultrawide HUD band (`p-hud`).
 * Organises `<HudDock slot="...">` children into nine semantic docking zones
 * plus a `floating` layer and automatically clears on-screen `touch` controls
 * according to `useLayout().hud.touchClearance` (`stack`, `inset`, `overlay`).
 */
export function HudStage(props: HudStageProps) {
  const layout = useLayout();
  const viewport = useViewport();
  const hud = () => layout().hud;
  const entries = createSignal<readonly DockEntry[]>([], { equals: false });

  const registry: HudStageRegistry = {
    register(entry) {
      entries.set([...entries(), entry]);
      return () => {
        entries.set(entries().filter((e) => e.id !== entry.id));
      };
    },
  };

  const inZone = (zone: UiHudZone) =>
    createMemo(() =>
      entries()
        .filter((e) => !e.resolved().hidden && e.resolved().zone === zone)
        .sort((a, b) => a.resolved().order - b.resolved().order || a.id - b.id),
    );

  const renderDock = (entry: DockEntry) => {
    const s = entry.resolved;
    return (
      <View
        class={`pointer-events-auto @Layout.text @container ${s().zone === "floating" ? "absolute inset-0" : ""} ${DIRECTION_CLASS[s().direction]} ${ALIGN_CLASS[s().align]} gap-[${s().gap}px] ${packClass("Hud", "dock")} ${entry.class() ?? ""}`}
        data-hud-slot={entry.slot()}
        data-compact={s().compact}
        style={{
          opacity: s().opacity < 1 ? s().opacity : undefined,
          transform: s().scale !== 1 ? `scale(${s().scale})` : undefined,
        }}
      >
        {entry.render()}
      </View>
    );
  };

  const Zone = (zprops: { zone: UiHudZone }) => {
    const items = inZone(zprops.zone);
    return (
      <Show when={items().length > 0}>
        <View
          class={`pointer-events-none ${ZONE_BASE[zprops.zone]} gap-[${hud().gap}px] ${packClass("Hud", "zone")}`}
          data-zone={zprops.zone}
        >
          <For each={items()} key={(e) => e.id}>
            {(e) => renderDock(e())}
          </For>
        </View>
      </Show>
    );
  };

  const topCenter = inZone("top-center");
  const middleCenter = inZone("center");
  const bottomCenter = inZone("bottom-center");
  const floating = inZone("floating");

  const bandClass = (hasCenter: boolean, align: string) =>
    viewport().breakpoint === "phonePortrait"
      ? "flex-col items-stretch w-full @Layout.text pointer-events-none"
      : hasCenter
        ? `@Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)_minmax(0,1fr)] ${align} w-full @Layout.text pointer-events-none`
        : `flex-row ${align} justify-between w-full @Layout.text pointer-events-none`;

  return provide(HudStageContext, registry, () => (
    <View
      class={`absolute inset-0 pointer-events-none overflow-hidden ${packClass("Hud", "frame")} ${props.class ?? ""}`}
      data-touch-clearance={hud().touchClearance}
    >
      <View class="absolute inset-0 pointer-events-none">{props.children}</View>
      <View class="absolute inset-0 p-hud pointer-events-none">
        <View
          class={`relative size-full flex-col @Layout.pane pointer-events-none p-[${hud().margin}px] gap-[${hud().gap}px] ${packClass("Hud", "stage")} ${props.stageClass ?? ""}`}
        >
          <View
            class={`@Layout.fill w-full flex-col justify-between pointer-events-none gap-[${hud().gap}px] ${props.touch && hud().touchClearance === "inset" ? "pointer-coarse:pb-36" : ""} ${packClass("Hud", "body")}`}
          >
            <View class={`@Layout.content ${bandClass(topCenter().length > 0, "items-start")} gap-[${hud().gap}px] ${packClass("Hud", "band")}`}>
              <Zone zone="top-start" />
              <Zone zone="top-center" />
              <Zone zone="top-end" />
            </View>
            <View class={`@Layout.fill ${bandClass(middleCenter().length > 0, "items-center")} gap-[${hud().gap}px] ${packClass("Hud", "band")}`}>
              <Zone zone="center-start" />
              <Zone zone="center" />
              <Zone zone="center-end" />
            </View>
            <View class={`@Layout.content ${bandClass(bottomCenter().length > 0, "items-end")} gap-[${hud().gap}px] ${packClass("Hud", "band")}`}>
              <Zone zone="bottom-start" />
              <Zone zone="bottom-center" />
              <Zone zone="bottom-end" />
            </View>
          </View>
          <Show when={floating().length > 0}>
            <View class="absolute inset-0 pointer-events-none" data-zone="floating">
              <For each={floating()} key={(e) => e.id}>
                {(e) => renderDock(e())}
              </For>
            </View>
          </Show>
          <Show when={props.touch && hud().touchClearance === "stack"}>
            <View class="@Layout.content w-full pointer-events-none">{props.touch?.()}</View>
          </Show>
          <Show when={props.touch && hud().touchClearance !== "stack"}>
            <View class="absolute inset-x-0 bottom-0 pointer-events-none">{props.touch?.()}</View>
          </Show>
        </View>
      </View>
    </View>
  ));
}
