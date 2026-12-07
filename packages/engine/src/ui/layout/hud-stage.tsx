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
  untrack,
  useViewport,
  type Accessor,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";
import { ModalPrimitive } from "../controls/dialog";

interface DockEntry {
  readonly id: number;
  readonly slot: () => string;
  readonly resolved: Accessor<UiHudSlot>;
  readonly asSheet: () => boolean;
  readonly class: () => string | undefined;
  readonly label: () => string | undefined;
  readonly onClose: () => ((e: UiEvent) => void) | undefined;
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
  "top-end": "flex-col items-end justify-start @Layout.text col-start-3 justify-self-end",
  "center-start": "flex-col items-start justify-center @Layout.text col-start-1",
  center: "flex-col items-center justify-center @Layout.text col-start-2 justify-self-center",
  "center-end": "flex-col items-end justify-center @Layout.text col-start-3 justify-self-end",
  "bottom-start": "flex-col items-start justify-end @Layout.text col-start-1",
  "bottom-center": "flex-col items-center justify-end @Layout.text col-start-2 justify-self-center",
  "bottom-end": "flex-col items-end justify-end @Layout.text col-start-3 justify-self-end",
  floating: "absolute inset-0 pointer-events-none",
};

/** Corner-anchored RTL-aware `transform-origin` classes per zone so scaled docks stay pinned to their edge. */
const ZONE_ORIGIN_CLASS: Record<UiHudZone, string> = {
  "top-start": "origin-[0%_0%] rtl:origin-[100%_0%]",
  "top-center": "origin-[50%_0%]",
  "top-end": "origin-[100%_0%] rtl:origin-[0%_0%]",
  "center-start": "origin-[0%_50%] rtl:origin-[100%_50%]",
  center: "origin-[50%_50%]",
  "center-end": "origin-[100%_50%] rtl:origin-[0%_50%]",
  "bottom-start": "origin-[0%_100%] rtl:origin-[100%_100%]",
  "bottom-center": "origin-[50%_100%]",
  "bottom-end": "origin-[100%_100%] rtl:origin-[0%_100%]",
  floating: "origin-[50%_50%]",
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
  /** Opt-in: present this dock as a modal bottom sheet on short landscape phones (`phoneLandscape`). Default `false` so non-modal HUD prompts are never hijacked. */
  asSheet?: boolean | undefined;
  /** Extra classes applied to the docked wrapper. */
  class?: string | undefined;
  /** Accessible name when presented as a sheet. */
  label?: string | undefined;
  /** Dismiss a sheet-presented dock on `phoneLandscape`. The game owns its visibility. */
  onClose?: ((e: UiEvent) => void) | undefined;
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
    return typeof c === "function" && c.length > 0 ? (c as (slot: Accessor<UiHudSlot>) => UiChild)(resolved) : c;
  });
  const stage = useContext(HudStageContext);
  if (!stage) {
    return (
      <Show when={!resolved().hidden}>
        <View
          class={`pointer-events-auto @Layout.text @container ${resolved().zone === "floating" ? "absolute inset-0" : ""} ${DIRECTION_CLASS[resolved().direction]} ${ALIGN_CLASS[resolved().align]} ${resolved().scale !== 1 ? ZONE_ORIGIN_CLASS[resolved().zone] : ""} ${packClass("Hud", "dock")} ${props.class ?? ""}`}
          data-hud-slot={props.slot}
          data-compact={resolved().compact}
          data-anchor-obstacle={resolved().zone !== "floating"}
          style={{
            gap: resolved().gap,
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
  // The dock owns its content, not the desktop zone or phone sheet that
  // happens to contain it. Moving the same nodes keeps widget-local state.
  const content = untrack(render);
  onCleanup(
    stage.register({
      id,
      slot: () => props.slot,
      resolved,
      asSheet: () => props.asSheet === true,
      class: () => props.class,
      label: () => props.label,
      onClose: () => props.onClose,
      render: () => content,
    }),
  );
  return null;
}

export interface HudStageProps {
  /** Extra classes on the root HUD stage overlay. */
  class?: string | undefined;
  /** Extra classes on the layout-rule padded stage, after pack/layout variants. */
  stageClass?: string | undefined;
  /** Optional on-screen touch controls (`<TouchControls ... />`), over the whole HUD band; bottom zones clear them dynamically by `useLayout().hud.touchClearance`. */
  touch?: (() => UiChild) | undefined;
  /** Clamp the HUD safe-frame horizontally on super-ultrawide viewports (default `true`). */
  clampUltrawide?: boolean | undefined;
  /** Maximum HUD aspect ratio when `clampUltrawide` is enabled (default `21 / 9`). */
  maxAspect?: number | undefined;
  /** `<HudDock slot="...">` entries plus any full-screen playfield overlays (crosshairs, hit indicators). */
  children?: UiChild;
}

/**
 * Layout-driven HUD stage inside the safe/ultrawide HUD band (`p-hud`).
 * Organises `<HudDock slot="...">` children into nine semantic docking zones
 * using stable `minmax(0,1fr)_auto_minmax(0,1fr)` tracks (preventing layout
 * snaps or crushed corner slots when center banners mount), supports explicit
 * per-dock `asSheet` on short landscape phones, and dynamically measures the
 * mounted touch-control clearance band for `stack` vs `inset` vs `overlay`.
 */
export function HudStage(props: HudStageProps) {
  const layout = useLayout();
  const viewport = useViewport();
  const hud = () => layout().hud;
  const entries = createSignal<readonly DockEntry[]>([], { equals: false });
  // Dynamically measured touch band height when `<TouchControls>` is active.
  const touchBandHeight = createSignal(0);

  // Sheet presentation on short landscape phones is strictly opt-in per dock
  // (`<HudDock asSheet ...>`), so non-modal center prompts stay inline.
  const isSheet = (entry: DockEntry) =>
    viewport().breakpoint === "phoneLandscape" && entry.asSheet();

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
        .filter((e) => !e.resolved().hidden && !isSheet(e) && e.resolved().zone === zone)
        .sort((a, b) => a.resolved().order - b.resolved().order || a.id - b.id),
    );

  const renderDock = (entry: DockEntry, sheet = false) => {
    const s = entry.resolved;
    return (
      <View
        class={`pointer-events-auto ${s().zone.startsWith("center") ? "@Layout.fill justify-center" : "@Layout.text"} min-h-0 max-h-full @container ${s().zone === "floating" ? "absolute inset-0" : ""} ${DIRECTION_CLASS[s().direction]} ${s().zone.startsWith("center") ? "items-stretch" : ALIGN_CLASS[s().align]} ${s().scale !== 1 ? ZONE_ORIGIN_CLASS[s().zone] : ""} ${packClass("Hud", "dock")} ${entry.class() ?? ""} ${sheet ? "w-full max-w-full" : ""}`}
        data-hud-slot={entry.slot()}
        data-compact={s().compact}
        data-anchor-obstacle={s().zone !== "floating"}
        style={{
          gap: s().gap,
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
          class={`pointer-events-none ${ZONE_BASE[zprops.zone]} min-h-0 max-h-full ${zprops.zone.startsWith("center") ? "h-full" : ""} ${viewport().breakpoint === "phonePortrait" && zprops.zone.startsWith("center") ? "ms-0 w-full items-stretch" : ""} ${viewport().breakpoint === "phonePortrait" && zprops.zone === "top-center" ? "order-first w-full items-stretch" : ""} ${packClass("Hud", "zone")}`}
          style={{ gap: hud().gap }}
          data-zone={zprops.zone}
        >
          <For each={items()} key={(e) => e.id}>
            {(e) => renderDock(e())}
          </For>
        </View>
      </Show>
    );
  };

  const floating = inZone("floating");
  const sheets = createMemo(() =>
    entries()
      .filter((e) => !e.resolved().hidden && isSheet(e))
      .sort((a, b) => a.resolved().order - b.resolved().order || a.id - b.id),
  );

  // In portrait the top band wraps its corners into rows under a full-width
  // centre readout (a boss bar), and the middle band keeps what does not fit
  // inside its own height instead of drawing over the bands around it.
  // Stable 3-column grid across landscape/tablet/desktop: the corners keep at
  // least their content's width, an empty center collapses to 0px with zero
  // reflow jump, and a wide center readout (a boss bar) takes only what the
  // corners leave, shrinking to its max-w-full instead of running over them.
  const bandClass = (align: string, stackPortrait = true) =>
    viewport().breakpoint === "phonePortrait"
      ? `${stackPortrait ? "flex-col items-stretch" : "flex-row flex-wrap items-start justify-between"} w-full @Layout.text pointer-events-none`
      : `@Layout.grid grid-cols-[minmax(min-content,1fr)_minmax(0,auto)_minmax(min-content,1fr)] ${align} w-full @Layout.text pointer-events-none`;

  const onTouchBandLayout = (e: UiEvent) => {
    const h = e.bounds?.height ?? 0;
    if (Math.abs(h - touchBandHeight()) > 0.5) touchBandHeight.set(h);
  };

  const ultrawidePadX = () => {
    if (props.clampUltrawide === false) return 0;
    const vp = viewport();
    const limit = props.maxAspect && props.maxAspect > 0 ? props.maxAspect : 21 / 9;
    if (vp.height <= 0 || vp.width / vp.height <= limit) return 0;
    return Math.max(0, Math.round((vp.width - vp.height * limit) / 2));
  };

  return provide(HudStageContext, registry, () => (
    <View
      class={`absolute inset-0 pointer-events-none overflow-hidden ${packClass("Hud", "frame")} ${props.class ?? ""}`}
      data-touch-clearance={hud().touchClearance}
    >
      <View class="absolute inset-0 pointer-events-none">{props.children}</View>
      <View
        class="absolute inset-0 p-hud pointer-events-none"
        style={ultrawidePadX() > 0 ? { paddingLeft: ultrawidePadX(), paddingRight: ultrawidePadX() } : undefined}
      >
        <View
          class={`relative size-full flex-col @Layout.pane pointer-events-none ${packClass("Hud", "stage")} ${props.stageClass ?? ""}`}
          style={{ padding: hud().margin, gap: hud().gap }}
        >
          <View
            class={`@Layout.fill w-full flex-col justify-between pointer-events-none ${packClass("Hud", "body")}`}
            style={{ gap: hud().gap }}
          >
            <View class={`@Layout.content ${bandClass("items-start", false)} ${packClass("Hud", "band")}`} style={{ gap: hud().gap }} data-anchor-obstacle>
              <Zone zone="top-start" />
              <Zone zone="top-center" />
              <Zone zone="top-end" />
            </View>
            <View class={`@Layout.fill ${bandClass("items-center")} ${viewport().breakpoint === "phonePortrait" ? "overflow-hidden" : ""} ${packClass("Hud", "band")}`} style={{ gap: hud().gap }}>
              <Zone zone="center-start" />
              <Zone zone="center" />
              <Zone zone="center-end" />
            </View>
            <View
              class={`@Layout.content ${bandClass("items-end")} ${packClass("Hud", "band")}`}
              style={{
                gap: hud().gap,
                // In `inset` mode, only the bottom band receives measured bottom
                // clearance while the center playfield keeps its full height.
                paddingBottom: props.touch && hud().touchClearance === "inset" && touchBandHeight() > 0 ? touchBandHeight() : undefined,
              }}
              data-anchor-obstacle
            >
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
          {/* In `stack` mode, the measured touch band sits below the entire HUD body. */}
          <Show when={props.touch && hud().touchClearance === "stack"}>
            <View class={`pointer-events-none ${packClass("Hud", "touch-band")}`} onLayout={onTouchBandLayout} data-anchor-obstacle />
          </Show>
          {/* In `inset` mode, measure the pack's touch-band height off-flow without taking body height. */}
          <Show when={props.touch && hud().touchClearance === "inset"}>
            <View class={`absolute inset-x-0 bottom-0 pointer-events-none ${packClass("Hud", "touch-band")}`} onLayout={onTouchBandLayout} />
          </Show>
          <Show when={props.touch}>
            <View class="absolute inset-0 pointer-events-none">{props.touch?.()}</View>
          </Show>
        </View>
      </View>
      <For each={sheets()} key={(e) => e.id}>
        {(entry) => (
          <ModalPrimitive.Root
            open
            dismissible={Boolean(entry().onClose())}
            onClose={(e) => entry().onClose()?.(e)}
            class="p-hud pointer-events-auto"
            data-hud-presentation="sheet"
          >
            <ModalPrimitive.Scrim />
            <ModalPrimitive.Panel
              role="dialog"
              label={entry().label()}
              class={`${packClass("Sheet", "frame")} @Layout.pane max-h-5/6 overflow-hidden`}
              onSwipe={(e: UiEvent) => {
                if (e.key === "down") entry().onClose()?.(e);
              }}
            >
              <Show when={entry().onClose()}>
                <View class={`${packClass("Sheet", "grabber")} @Layout.content`} />
              </Show>
              {renderDock(entry(), true)}
            </ModalPrimitive.Panel>
          </ModalPrimitive.Root>
        )}
      </For>
    </View>
  ));
}
