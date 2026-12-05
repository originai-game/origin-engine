import type { UiHudZone } from "@origingame/engine";
import { apiEvent, createSignal, definePrimitive, For, Icon, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { HUD_ZONES, hudRegionStyle, hudZoneAnchor, isHudZone, nearestHudZone } from "../components/hud/hud-layout";
import { Badge } from "../controls/badge";
import { Button } from "../controls/button";
import { Select } from "../controls/select";
import { Slider } from "../controls/slider";
import { Switch } from "../controls/switch";
import "./hud-editor.en.strings.ts";

/** One editable HUD element's anchor-based placement and presentation inside the HUD safe band. */
export interface HudRegion {
  /** Stable key, given to `onSelect`; its probe target is `#<id prop>-region-<id>`. */
  readonly id: string;
  /** Human-readable name shown on the editable tile and in the inspector. */
  readonly label: string;
  /** Semantic anchor zone inside the HUD safe band (`top-start`, `bottom-center`, …); a drag re-anchors to the nearest zone unless it is `floating`. */
  readonly zone: UiHudZone;
  /** Horizontal offset from the anchor zone in CSS px (positive moves right; default 0). */
  readonly offsetX?: number | undefined;
  /** Vertical offset from the anchor zone in CSS px (positive moves down; default 0). */
  readonly offsetY?: number | undefined;
  /** Width as a 0..1 fraction of the safe area (clamped); absent or 0: sized to its content. */
  readonly width?: number | undefined;
  /** Height as a 0..1 fraction of the safe area (clamped); absent or 0: sized to its content. */
  readonly height?: number | undefined;
  /** Display scale factor (default 1, inspector range 0.5 to 1.5). */
  readonly scale?: number | undefined;
  /** Display opacity (default 1, inspector range 0.2 to 1). */
  readonly opacity?: number | undefined;
  /** When true, the HUD element is hidden in gameplay; in the editor its tile shows a dashed outline and a Hidden badge. Default false. */
  readonly hidden?: boolean | undefined;
}

export interface HudEditorScreenProps {
  /** Semantic scope; region targets are #id-region-<region.id>. */
  id?: string | undefined;
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The hint at the top shows (false once the player has moved something); default false. */
  showHint?: boolean;
  /** Editable HUD regions; when given (non-empty), renders interactive draggable boxes and an inspector dock with Reset and Done. */
  regions?: ReadonlyArray<HudRegion> | undefined;
  /** Currently selected region id (empty: none, the dock says so); omit to let the screen track selection locally. */
  selected?: string | undefined;
  /** Draw the safe-area guide frame around the editable stage (default true when regions are given). */
  safeMargin?: boolean | undefined;
  /** Snap step for dragging and keyboard nudging: values >= 1 snap in CSS px; values in (0, 1) snap in normalized fraction; 0 disables snapping. Default 0.025. */
  gridSize?: number | undefined;
  /** Called when a region is pressed or starts a drag, with its id, or with "" when the stage around the regions is pressed. */
  onSelect?: ((e: UiEvent, id: string) => void) | undefined;
  /** Called with the changed region whenever one is dragged, nudged (arrow keys, by `gridSize`), anchored (offsets reset to 0), positioned semantically, scaled, faded or toggled. The game passes the region back. */
  onRegionChange?: ((e: UiEvent, region: HudRegion) => void) | undefined;
  /** Called when the player presses Reset in the dock; absent: no Reset. */
  onReset?: ((e: UiEvent) => void) | undefined;
  /** Called when the player presses Done in the dock or the `back` action; absent: no Done. */
  onDone?: ((e: UiEvent) => void) | undefined;
  /** Content at the foot under the inspector dock (the game's own editor controls); absent: none. */
  editorEditor?: (() => JSX.Element) | undefined;
  /** Draws the live HUD element inside each region's tile (not pressable), so the player places what they will see; absent: the label alone. */
  renderRegion?: ((region: HudRegion) => JSX.Element) | undefined;
}

/** A pointer event's box on the surface (the element it fired on), empty when it has none. */
function eventBox(e: UiEvent): [number, number, number, number] {
  const b = e.bounds;
  return b ? [b.x, b.y, b.width, b.height] : [0, 0, 0, 0];
}

function snapCoord(fraction: number, extent: number, grid: number): number {
  const clamped = Math.min(1, Math.max(0, fraction));
  if (grid <= 0) return clamped;
  if (grid >= 1 && extent > 0) {
    return Math.min(1, Math.max(0, (Math.round((clamped * extent) / grid) * grid) / extent));
  }
  if (grid < 1) {
    return Math.min(1, Math.max(0, Math.round(clamped / grid) * grid));
  }
  return clamped;
}

function round1(n: number): number {
  const v = Math.round(n * 10) / 10;
  return Object.is(v, -0) ? 0 : v;
}

function clampOffset(zone: UiHudZone, ox: number, oy: number, width: number, height: number): [number, number] {
  const hEnd = zone === "top-end" || zone === "center-end" || zone === "bottom-end";
  const hCenter = zone === "top-center" || zone === "center" || zone === "bottom-center";
  const vEnd = zone === "bottom-start" || zone === "bottom-center" || zone === "bottom-end";
  const vCenter = zone === "center-start" || zone === "center" || zone === "center-end";
  const cx = hEnd
    ? Math.min(0, Math.max(-width, ox))
    : hCenter
      ? Math.min(width / 2, Math.max(-width / 2, ox))
      : Math.min(width, Math.max(0, ox));
  const cy = vEnd
    ? Math.min(0, Math.max(-height, oy))
    : vCenter
      ? Math.min(height / 2, Math.max(-height / 2, oy))
      : Math.min(height, Math.max(0, oy));
  return [round1(cx), round1(cy)];
}

const RegionPrimitive = definePrimitive({
  name: "HudRegion",
  options: { onPosition: "callback", onAnchor: "callback" },
  state: (_o: {
    onPosition?: ((e: UiEvent, x: number, y: number) => void) | undefined;
    onAnchor?: ((e: UiEvent, zone: UiHudZone) => void) | undefined;
  }) => ({}),
  api: (ctx) => ({
    available: (): ("position" | "anchor")[] => {
      const o = ctx.options();
      const actions: ("position" | "anchor")[] = [];
      if (o.onPosition) actions.push("position");
      if (o.onAnchor) actions.push("anchor");
      return actions;
    },
    position: ([x, y]: [number, number]) => ctx.options().onPosition?.(apiEvent(ctx.world, "position"), x, y),
    anchor: (zone: string) => {
      if (isHudZone(zone)) ctx.options().onAnchor?.(apiEvent(ctx.world, "anchor"), zone);
    },
  }),
  slots: (slot) => ({
    root: slot({
      role: "button",
      focus: "self",
      keys: ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"],
    }),
  }),
  agent: { actions: (api) => api.available(), args: { position: "point" } },
});

/**
 * Lets the player move, scale, fade and hide each HUD element and reset the
 * layout: given the editable regions with their anchor zones and offsets.
 * The HUD editor's frame: a hint at the top until the player moves something,
 * an interactive safe-area stage with anchor-based pointer-draggable and
 * keyboard-nudgeable HUD regions, an inspector dock for anchor zone, scale,
 * opacity and visibility, and any custom editor content the caller supplies.
 *
 * Also known as: hud layout editor, customise hud, interface layout, move hud elements, touch controls layout, ui customisation.
 */
export function HudEditorScreen(props: HudEditorScreenProps) {
  const localSelected = createSignal("");
  const dragging = createSignal<string | null>(null);
  const zoneOpen = createSignal(false);
  let grabOffsetX = 0;
  let grabOffsetY = 0;
  let stageWidth = 0;
  let stageHeight = 0;

  const regions = () => props.regions ?? [];
  const hasRegions = () => regions().length > 0;
  const grid = () => props.gridSize ?? 0.025;
  const showSafe = () => props.safeMargin ?? hasRegions();
  const activeId = () => (props.selected !== undefined ? props.selected : localSelected());
  const activeRegion = () => regions().find((r) => r.id === activeId());

  const select = (e: UiEvent, id: string) => {
    zoneOpen.set(false);
    if (props.selected === undefined) localSelected.set(id);
    props.onSelect?.(e, id);
  };

  const emitChange = (e: UiEvent, region: HudRegion, patch: Partial<HudRegion>) => {
    props.onRegionChange?.(e, { ...region, ...patch });
  };

  const position = (e: UiEvent, region: HudRegion, x: number, y: number, width: number, height: number) => {
    if (width <= 0 || height <= 0) return;
    const nx = snapCoord(x, width, grid());
    const ny = snapCoord(y, height, grid());
    const zone = region.zone === "floating" ? "floating" : nearestHudZone(nx, ny);
    const [ax, ay] = hudZoneAnchor(zone, width, height);
    const [offsetX, offsetY] = clampOffset(zone, nx * width - ax, ny * height - ay, width, height);
    emitChange(e, region, { zone, offsetX, offsetY });
  };

  const anchor = (e: UiEvent, region: HudRegion, zone: UiHudZone) => {
    emitChange(e, region, { zone, offsetX: 0, offsetY: 0 });
  };

  const startDrag = (e: UiEvent, region: HudRegion) => {
    select(e, region.id);
    const [bx, by, bw, bh] = eventBox(e);
    const z = region.zone;
    const hEnd = z === "top-end" || z === "center-end" || z === "bottom-end";
    const hCenter = z === "top-center" || z === "center" || z === "bottom-center";
    const vEnd = z === "bottom-start" || z === "bottom-center" || z === "bottom-end";
    const vCenter = z === "center-start" || z === "center" || z === "center-end";
    const refX = hEnd ? bx + bw : hCenter ? bx + bw / 2 : bx;
    const refY = vEnd ? by + bh : vCenter ? by + bh / 2 : by;
    grabOffsetX = bw > 0 ? e.x - refX : 0;
    grabOffsetY = bh > 0 ? e.y - refY : 0;
    dragging.set(region.id);
  };

  const moveDrag = (e: UiEvent) => {
    const id = dragging();
    if (!id) return;
    const region = regions().find((r) => r.id === id);
    if (!region) return;
    const [sx, sy, sw, sh] = eventBox(e);
    position(e, region, (e.x - grabOffsetX - sx) / sw, (e.y - grabOffsetY - sy) / sh, sw, sh);
  };

  const endDrag = () => {
    dragging.set(null);
  };

  const nudge = (e: UiEvent, region: HudRegion) => {
    const g = grid();
    const stepX = g >= 1 ? g : Math.max(1, (g > 0 ? g : 0.02) * (stageWidth > 0 ? stageWidth : 1000));
    const stepY = g >= 1 ? g : Math.max(1, (g > 0 ? g : 0.02) * (stageHeight > 0 ? stageHeight : 600));
    let dx = 0;
    let dy = 0;
    if (e.key === "ArrowLeft") dx = -stepX;
    else if (e.key === "ArrowRight") dx = stepX;
    else if (e.key === "ArrowUp") dy = -stepY;
    else if (e.key === "ArrowDown") dy = stepY;
    else return;
    const ox = (region.offsetX ?? 0) + dx;
    const oy = (region.offsetY ?? 0) + dy;
    const [offsetX, offsetY] =
      stageWidth > 0 && stageHeight > 0
        ? clampOffset(region.zone, ox, oy, stageWidth, stageHeight)
        : [round1(ox), round1(oy)];
    emitChange(e, region, { offsetX, offsetY });
  };

  const zoneOptions = () => HUD_ZONES.map((z) => ({ value: z, label: t(`screen.hud-editor.zone.${z}`) }));

  return (
    <View
      class={`@container/hud-editor-body absolute inset-0 ${packClass("Screen", "frame")} ${props.class ?? ""}`}
      role="region"
      label={t("screen.hud-editor.stage")}
      agentId={props.id}
      onAction={{ back: (e) => props.onDone?.(e) }}
    >
      <Show when={hasRegions() || showSafe()}>
        <View class="absolute inset-0 p-hud-gutter-hud">
          <View
            class="relative size-full"
            onLayout={(e) => {
              if (e.bounds) {
                stageWidth = e.bounds.width;
                stageHeight = e.bounds.height;
              }
            }}
            onPointerDown={(e) => {
              dragging.set(null);
              select(e, "");
            }}
            onPointerMove={moveDrag}
            onPointerUp={endDrag}
          >
            <Show when={showSafe()}>
              <View
                class="absolute inset-0 pointer-events-none border border-dashed border-border-strong rounded-card"
                label={t("screen.hud-editor.safeArea")}
              />
            </Show>
            <For each={regions()} key={(r) => r.id}>
              {(r) => {
                const isSelected = () => activeId() === r().id;
                const isDragging = () => dragging() === r().id;
                const scale = () => r().scale ?? 1;
                const opacity = () => r().opacity ?? 1;
                const valueText = () => `${r().zone} ${round1(r().offsetX ?? 0)} ${round1(r().offsetY ?? 0)}`;
                return (
                  <RegionPrimitive.Root
                    id={props.id ? `${props.id}-region-${r().id}` : undefined}
                    onPosition={props.onRegionChange ? (e, x, y) => position(e, r(), x, y, stageWidth, stageHeight) : undefined}
                    onAnchor={props.onRegionChange ? (e, zone) => anchor(e, r(), zone) : undefined}
                    label={r().label}
                    valueText={valueText()}
                    selected={isSelected()}
                    data-selected={isSelected()}
                    data-dragging={isDragging()}
                    data-hidden={r().hidden === true}
                    data-zone={r().zone}
                    class="absolute min-w-xxl min-h-control px-3 py-2 flex-col items-center justify-center gap-0.5 rounded-card bg-linear-to-b from-plate-hi/90 to-plate-lo/90 surface-bevel shadow-plate inset-ring-hairline inset-ring-border-strong transition duration-fast hover:bg-surface-hover focus-visible:inset-ring-regular focus-visible:inset-ring-accent data-selected:inset-ring-regular data-selected:inset-ring-accent data-selected:bg-surface-hover data-selected:shadow-glow data-selected:shadow-accent/50 data-dragging:scale-lift data-hidden:border data-hidden:border-dashed data-hidden:border-border-strong"
                    style={hudRegionStyle(r(), { keepOpacityWhenHidden: true })}
                    onPointerDown={(e) => startDrag(e, r())}
                    onPress={(e) => select(e, r().id)}
                    onKey={(e) => nudge(e, r())}
                  >
                    <Show when={props.renderRegion}>
                      <View class="pointer-events-none flex-col items-center">{props.renderRegion?.(r())}</View>
                    </Show>
                    <View class="flex-row items-center gap-1.5 @Layout.text">
                      <Show when={r().hidden}>
                        <Icon name="eyeOff" class="size-icon-xs text-fg-muted @Layout.content" />
                      </Show>
                      <Text class="text-sm font-semibold text-fg whitespace-nowrap truncate">
                        {r().label}
                      </Text>
                    </View>
                    <Show
                      when={!r().hidden}
                      fallback={<Badge tone="neutral" variant="soft">{t("screen.hud-editor.hidden")}</Badge>}
                    >
                      <Text class="text-xs tabular-nums text-fg-muted whitespace-nowrap">
                        {`${t(`screen.hud-editor.zone.${r().zone}`)} · ${formatNumber(Math.round(scale() * 100))}% · ${formatNumber(Math.round(opacity() * 100))}%`}
                      </Text>
                    </Show>
                  </RegionPrimitive.Root>
                );
              }}
            </For>
          </View>
        </View>
      </Show>
      <Show when={props.showHint}>
        <View class={`absolute w-max top-hud-xl mx-auto inset-x-0 transition duration-base ease-out starting:opacity-0 starting:-translate-y-sm ${packClass("Plate", "frame", "tight")}`}>
          <Text class="text-center line-clamp-2 text-reading font-semibold text-fg">
            {t("screen.hud-editor.hint")}
          </Text>
        </View>
      </Show>
      <View class="absolute w-max max-w-full bottom-xxl mx-auto inset-x-0 flex-col items-center gap-sm px-hud-gutter-hud @max-reflow/hud-editor-body:start-hud-gutter-hud @max-reflow/hud-editor-body:end-hud-gutter-hud @max-reflow/hud-editor-body:w-auto @max-reflow/hud-editor-body:mx-0 phone-landscape:start-hud-xl phone-landscape:end-hud-xl phone-landscape:w-auto phone-landscape:mx-0">
        <Show when={hasRegions()}>
          <View class={`@Layout.text max-w-full flex-row flex-wrap items-center justify-center gap-x-4 gap-y-2 phone-landscape:w-full phone-landscape:flex-col phone-landscape:flex-nowrap ${packClass("Panel", "frame")}`}>
            <Show
              when={activeRegion()}
              fallback={
                <Text class="@Layout.text max-w-full text-caption text-fg-muted">
                  {t("screen.hud-editor.none")}
                </Text>
              }
            >
              {(selected) => (
                <View class="@Layout.text max-w-full flex-row flex-wrap items-center gap-x-4 gap-y-2 @max-reflow/hud-editor-body:w-full @max-reflow/hud-editor-body:flex-col @max-reflow/hud-editor-body:items-stretch phone-landscape:w-full">
                  <Badge tone="accent" variant="soft" class="@Layout.content">
                    {selected().label}
                  </Badge>
                  <View class="flex-row items-center gap-3">
                    <Text class="text-xs font-semibold text-fg-muted whitespace-nowrap">{t("screen.hud-editor.zone")}</Text>
                    <Select
                      class="w-4xl min-w-4xl @max-reflow/hud-editor-body:w-xxl @max-reflow/hud-editor-body:min-w-0 @max-reflow/hud-editor-body:@Layout.fill"
                      label={t("screen.hud-editor.zone")}
                      value={selected().zone}
                      options={zoneOptions()}
                      open={zoneOpen()}
                      onOpenChange={(open) => zoneOpen.set(open)}
                      onValueChange={(v, d) => {
                        if (isHudZone(v)) anchor(d.event!, selected(), v);
                      }}
                    />
                  </View>
                  <View class="flex-row items-center gap-6">
                    <Text class="text-xs font-semibold text-fg-muted whitespace-nowrap">{t("screen.hud-editor.scale")}</Text>
                    <Slider
                      class="w-xxl @max-reflow/hud-editor-body:w-xl @max-reflow/hud-editor-body:@Layout.fill"
                      readout="none"
                      label={t("screen.hud-editor.scale")}
                      value={selected().scale ?? 1}
                      min={0.5}
                      max={1.5}
                      step={0.05}
                      valueText={`${formatNumber(Math.round((selected().scale ?? 1) * 100))}%`}
                      onValueChange={(v, d) => emitChange(d.event!, selected(), { scale: Math.round(v * 100) / 100 })}
                    />
                    <Text class="text-xs tabular-nums text-fg min-w-md text-end">
                      {`${formatNumber(Math.round((selected().scale ?? 1) * 100))}%`}
                    </Text>
                  </View>
                  <View class="flex-row items-center gap-6">
                    <Text class="text-xs font-semibold text-fg-muted whitespace-nowrap">{t("screen.hud-editor.opacity")}</Text>
                    <Slider
                      class="w-xxl @max-reflow/hud-editor-body:w-xl @max-reflow/hud-editor-body:@Layout.fill"
                      readout="none"
                      label={t("screen.hud-editor.opacity")}
                      value={selected().opacity ?? 1}
                      min={0.2}
                      max={1}
                      step={0.05}
                      valueText={`${formatNumber(Math.round((selected().opacity ?? 1) * 100))}%`}
                      onValueChange={(v, d) => emitChange(d.event!, selected(), { opacity: Math.round(v * 100) / 100 })}
                    />
                    <Text class="text-xs tabular-nums text-fg min-w-md text-end">
                      {`${formatNumber(Math.round((selected().opacity ?? 1) * 100))}%`}
                    </Text>
                  </View>
                  <Switch
                    label={t("screen.hud-editor.visible")}
                    checked={selected().hidden !== true}
                    onCheckedChange={(on, d) => emitChange(d.event!, selected(), { hidden: !on })}
                  >
                    <Text class="text-xs font-semibold text-fg-muted whitespace-nowrap">{t("screen.hud-editor.visible")}</Text>
                  </Switch>
                </View>
              )}
            </Show>
            <View class="flex-row items-center gap-2">
              <Show when={props.onReset}>
                <Button size="sm" variant="ghost" onPress={(e) => props.onReset?.(e)}>
                  <Text>{t("screen.hud-editor.reset")}</Text>
                </Button>
              </Show>
              <Show when={props.onDone}>
                <Button size="sm" variant="primary" onPress={(e) => props.onDone?.(e)}>
                  <Text>{t("screen.hud-editor.done")}</Text>
                </Button>
              </Show>
            </View>
          </View>
        </Show>
        {props.editorEditor?.()}
      </View>
    </View>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

const layout: ReadonlyArray<HudRegion> = [
  { id: "vitals", label: "Vitals", zone: "bottom-start", offsetX: 0, offsetY: 0, scale: 1, opacity: 1, hidden: false },
  { id: "minimap", label: "Minimap", zone: "top-end", offsetX: 0, offsetY: 0, scale: 1, opacity: 0.95, hidden: false },
  { id: "objectives", label: "Objectives", zone: "top-start", offsetX: 0, offsetY: 0, scale: 0.95, opacity: 0.9, hidden: false },
  { id: "abilities", label: "Ability Bar", zone: "bottom-center", offsetX: 0, offsetY: -96, scale: 1.05, opacity: 1, hidden: false },
  { id: "ammo", label: "Ammo", zone: "bottom-end", offsetX: 0, offsetY: 0, scale: 1, opacity: 1, hidden: false },
  { id: "compass", label: "Compass", zone: "top-center", offsetX: 0, offsetY: 0, scale: 0.9, opacity: 0.8, hidden: true },
];

export const fixtures: Record<string, Partial<HudEditorScreenProps>> = {
  default: { showHint: true, selected: "abilities", regions: layout, onReset: press, onDone: press },
  hint: { showHint: true },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Done"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"hud-editor","layer":"modal","focus":"","under":"none","input":"menu","pause":true,"capture":true,"remember":true,"back":"back"} as const;
