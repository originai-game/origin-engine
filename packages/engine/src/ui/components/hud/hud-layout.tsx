import type { UiHudZone } from "@origingame/engine";
import { For, Show, View, packClass } from "@origingame/engine/ui";
import type { HudRegion } from "../../screens/hud-editor";
import { Overlay } from "../../layout/flow";
import { useHudStage } from "../../layout/hud-stage";

export const HUD_ZONES: readonly UiHudZone[] = [
  "top-start",
  "top-center",
  "top-end",
  "center-start",
  "center",
  "center-end",
  "bottom-start",
  "bottom-center",
  "bottom-end",
  "floating",
];

const ZONE_SET = new Set<string>(HUD_ZONES);

export function isHudZone(value: unknown): value is UiHudZone {
  return typeof value === "string" && ZONE_SET.has(value);
}

/** Nearest 9-grid semantic zone for normalized `(0..1, 0..1)` stage coordinates. */
export function nearestHudZone(nx: number, ny: number): UiHudZone {
  const h = nx < 1 / 3 ? "start" : nx > 2 / 3 ? "end" : "center";
  const v = ny < 1 / 3 ? "top" : ny > 2 / 3 ? "bottom" : "center";
  return (v === "center" && h === "center" ? "center" : `${v}-${h}`) as UiHudZone;
}

/** Stage anchor coordinate `(ax, ay)` in CSS px for `zone`. */
export function hudZoneAnchor(zone: UiHudZone, width: number, height: number): [number, number] {
  const ax =
    zone === "top-end" || zone === "center-end" || zone === "bottom-end"
      ? width
      : zone === "top-center" || zone === "center" || zone === "bottom-center"
        ? width / 2
        : 0;
  const ay =
    zone === "bottom-start" || zone === "bottom-center" || zone === "bottom-end"
      ? height
      : zone === "center-start" || zone === "center" || zone === "center-end"
        ? height / 2
        : 0;
  return [ax, ay];
}

const clamp01 = (n: number) => Math.min(1, Math.max(0, n));

/** Shared inline placement style for both `HudPlace` and `HudEditorScreen`. */
export function hudRegionStyle(
  region: HudRegion,
  opts?: { keepOpacityWhenHidden?: boolean },
): Record<string, string | number | undefined> {
  const ox = region.offsetX ?? 0;
  const oy = region.offsetY ?? 0;
  const zone = region.zone;
  const hEnd = zone === "top-end" || zone === "center-end" || zone === "bottom-end";
  const hCenter = zone === "top-center" || zone === "center" || zone === "bottom-center";
  const vEnd = zone === "bottom-start" || zone === "bottom-center" || zone === "bottom-end";
  const vCenter = zone === "center-start" || zone === "center" || zone === "center-end";

  const style: Record<string, string | number | undefined> = {};
  if (hEnd) {
    style.right = `${-ox}px`;
  } else if (hCenter) {
    style.left = "50%";
    if (ox !== 0) style.marginLeft = `${ox}px`;
  } else {
    style.left = `${ox}px`;
  }

  if (vEnd) {
    style.bottom = `${-oy}px`;
  } else if (vCenter) {
    style.top = "50%";
    if (oy !== 0) style.marginTop = `${oy}px`;
  } else {
    style.top = `${oy}px`;
  }

  if (region.width) style.width = `${clamp01(region.width) * 100}%`;
  if (region.height) style.height = `${clamp01(region.height) * 100}%`;

  const scale = region.scale ?? 1;
  const tx = hCenter ? "-50%" : "0";
  const ty = vCenter ? "-50%" : "0";
  if (hCenter || vCenter || scale !== 1) {
    style.transform = `translate(${tx}, ${ty}) scale(${scale})`;
  }
  if (!opts?.keepOpacityWhenHidden || !region.hidden) {
    style.opacity = region.opacity ?? 1;
  }
  return style;
}

export interface HudLayoutProps {
  /** The regions as the player placed them (the HudEditorScreen's output). */
  regions?: ReadonlyArray<HudRegion> | undefined;
  /** Draws the HUD element a region holds; a region with no element draws nothing. */
  render?: ((region: HudRegion) => JSX.Element) | undefined;
  /** Classes after its own. */
  class?: string | undefined;
}

export interface HudPlaceProps {
  /** The region to place the children in. */
  region: HudRegion;
  /** Classes after its own. */
  class?: string | undefined;
  /** The HUD element placed in the region. */
  children?: any;
}

/**
 * Places one HUD element where the player put it in the HUD editor, from
 * its saved region. One HUD element anchored at its region's semantic `zone` (`top-start`,
 * `bottom-center`, …) plus `(offsetX, offsetY)` in CSS px, at its `scale` and
 * `opacity`, absent while `hidden`. Dressed by `HudLayout.region`.
 *
 * Also known as: hud anchor, hud slot, anchored element, hud region, placed widget.
 */
export function HudPlace(props: HudPlaceProps) {
  return (
    <Show when={props.region.hidden !== true}>
      <View
        class={`absolute flex-col items-center justify-center ${packClass("HudLayout", "region")} ${props.class ?? ""}`}
        data-region={props.region.id}
        data-zone={props.region.zone}
        style={hudRegionStyle(props.region)}
      >
        {props.children}
      </View>
    </Show>
  );
}

/**
 * Lays out the whole in-play HUD where the player arranged it, from the
 * regions saved by the HUD editor and a function that draws each element.
 * The gameplay HUD laid out from the anchor-based regions a player saved in the
 * HudEditorScreen. Outside HudStage it supplies the editor's HUD safe band;
 * inside HudStage it reuses that band, so every region keeps its corner or edge across
 * desktop, ultrawide and 9:16 portrait viewports.
 *
 * Also known as: custom hud, hud editor layout, movable hud, hud arrangement, hud customisation, player hud layout.
 */
export function HudLayout(props: HudLayoutProps) {
  const staged = useHudStage();
  return (
    <Overlay class={`pointer-events-none ${staged ? "" : "p-hud-gutter-hud"} ${props.class ?? ""}`}>
      <View class="relative size-full">
        <For each={props.regions ?? []} key={(r) => r.id}>
          {(r) => (
            <HudPlace region={r()}>
              <View class="pointer-events-auto">{props.render?.(r())}</View>
            </HudPlace>
          )}
        </For>
      </View>
    </Overlay>
  );
}

/** The regions as text for a save or a settings file: a JSON array of the fields that matter. */
export function serializeHudLayout(regions: ReadonlyArray<HudRegion>): string {
  return JSON.stringify(
    regions.map((r) => ({
      id: r.id,
      label: r.label,
      zone: r.zone,
      ...(r.offsetX ? { offsetX: r.offsetX } : {}),
      ...(r.offsetY ? { offsetY: r.offsetY } : {}),
      ...(r.width !== undefined ? { width: r.width } : {}),
      ...(r.height !== undefined ? { height: r.height } : {}),
      ...(r.scale !== undefined ? { scale: r.scale } : {}),
      ...(r.opacity !== undefined ? { opacity: r.opacity } : {}),
      ...(r.hidden ? { hidden: true } : {}),
    })),
  );
}

/**
 * Regions read back from `serializeHudLayout` text, merged over `defaults`:
 * a saved region whose id is no longer in `defaults` is dropped, and a
 * default the save lacks keeps its default placement. Malformed text returns
 * `defaults`.
 */
export function deserializeHudLayout(text: string, defaults: ReadonlyArray<HudRegion>): HudRegion[] {
  let saved: unknown;
  try {
    saved = JSON.parse(text);
  } catch {
    return [...defaults];
  }
  if (!Array.isArray(saved)) return [...defaults];
  const byId = new Map<string, Record<string, unknown>>();
  for (const entry of saved) {
    if (entry && typeof entry === "object" && typeof (entry as { id?: unknown }).id === "string") {
      byId.set((entry as { id: string }).id, entry as Record<string, unknown>);
    }
  }
  const num = (v: unknown, fallback: number | undefined) => (typeof v === "number" && Number.isFinite(v) ? v : fallback);
  return defaults.map((d) => {
    const s = byId.get(d.id);
    if (!s) return d;
    return {
      ...d,
      zone: isHudZone(s.zone) ? s.zone : d.zone,
      offsetX: num(s.offsetX, d.offsetX) ?? 0,
      offsetY: num(s.offsetY, d.offsetY) ?? 0,
      width: num(s.width, d.width),
      height: num(s.height, d.height),
      scale: num(s.scale, d.scale),
      opacity: num(s.opacity, d.opacity),
      hidden: typeof s.hidden === "boolean" ? s.hidden : d.hidden,
    };
  });
}
