import { Icon, Show, Text, View, packClass } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import "./world.en.strings.ts";

export interface WaypointProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** What it marks, by its bits (0: use at). Default 0. */
  entity?: number;
  /** A world point it marks without an entity (x y z), in world units; a missing or unreadable part is 0. Default "0 0 0". */
  at?: string;
  /** World units above the point. Default 0. */
  height?: number;
  /** What it is: objective (empty, gold), ping (cyan, a ripple), danger (red), ally (green) or loot (violet). */
  kind?: string;
  /** An atlas icon on the medallion; empty is the kind's own (star, eye, skull, shield, bag). */
  icon?: string;
  /** Optional vertical elevation indicator relative to the player: above or below draws a chevron on that side; level or omitted none. */
  elevation?: "above" | "below" | "level";
  /** Its name on a HUD plate under the diamond (The Ninefold Gate); empty is none. It drops when far. */
  label?: string;
  /** How far it is as the game words it (412), on a dark tag; empty is none. */
  distance?: string;
  /** The distance's unit, smaller after it (m); empty is none. */
  units?: string;
  /** near (a soft halo), mid (empty) or far (the label drops, the distance stays), as the game judges it. */
  range?: string;
  /** The side of the screen it is off, as the game reads it (left or right): a chevron toward it before the pin; empty is on screen. The anchor holds it inside the screen's edge. */
  edge?: string;
  /** Distance in world units at which the marker is drawn at scale 1 (nearer is larger); zero or omitted turns distance scaling off. */
  scaleAt?: number;
  /** Minimum world-distance scale when `scaleAt` is set. Default 0.5. */
  scaleMin?: number;
  /** Maximum world-distance scale when `scaleAt` is set. Default 1.5. */
  scaleMax?: number;
  /** Hidden beyond this distance from the camera, in world units; zero or omitted is unlimited. */
  maxDistance?: number;
  /** Behaviour when behind world geometry: fade draws it faint, hide hides it, none (default) leaves it. */
  occlusion?: "fade" | "hide" | "none";
}

function parsePoint(at?: string): [number, number, number] {
  const parts = (at ?? "0 0 0").trim().split(/\s+/).map(Number);
  return [
    Number.isFinite(parts[0]) ? parts[0]! : 0,
    Number.isFinite(parts[1]) ? parts[1]! : 0,
    Number.isFinite(parts[2]) ? parts[2]! : 0,
  ];
}

/** Each kind's icon when the game names none. */
const KIND_ICON: Record<string, string> = { objective: "star", ping: "eye", danger: "skull", ally: "shield", loot: "bag" };

/**
 * Marks a place or thing in the world the player should head for, from its
 * `kind`, `label` and `distance`, staying at the screen's edge with a chevron
 * when off screen. A place to go: a lit medallion in the kind's colour round its icon (the
 * kind's own when the game names none) with a point under it toward the
 * place, larger when near, a ripple for a ping, elevation chevrons, the
 * distance large on a dark tag and its name outlined under it. Off screen,
 * a chevron points the way and clamp="edge" holds it inside the screen.
 *
 * Also known as: objective marker, quest marker, map pin, ping, world marker, navigation marker, poi marker.
 */
export function Waypoint(props: WaypointProps) {
  const kind = () => ((props.kind ?? "") == "" ? "objective" : (props.kind ?? ""));
  const range = () => ((props.range ?? "") == "" ? "mid" : (props.range ?? ""));
  const edge = () => ((props.edge ?? "") == "" ? "none" : (props.edge ?? ""));
  const label = () => props.label ?? "";
  const distance = () => props.distance ?? "";
  const units = () => props.units ?? "";
  const icon = () => props.icon || KIND_ICON[kind()] || "star";
  return (
    <View
      anchor={props.entity ? (props.entity as Entity) : parsePoint(props.at)}
      lift={[0, props.height ?? 0, 0]}
      clamp="edge"
      scaleAt={props.scaleAt}
      scaleMin={props.scaleMin}
      scaleMax={props.scaleMax}
      maxDistance={props.maxDistance}
      occlusion={props.occlusion}
      class={`@container/waypoint group -translate-x-1/2 -translate-y-1/2 pointer-events-none flex-col items-center gap-y-1 ${props.class ?? ""}`}
      label={label() !== "" ? label() : distance()}
      data-objective={kind() === "objective"}
      data-ping={kind() === "ping"}
      data-danger={kind() === "danger"}
      data-ally={kind() === "ally"}
      data-loot={kind() === "loot"}
      data-near={range() === "near"}
      data-far={range() === "far"}
      data-way-left={edge() === "left"}
      data-way-right={edge() === "right"}
    >
      <Show when={props.elevation === "above"}>
        <View class={`size-icon-xs ${packClass("Waypoint", "above")}`} />
      </Show>
      <View class="relative flex-row items-center justify-center gap-x-2">
        <View class={`hidden group-data-way-left:block group-data-edge-left:block size-icon-sm ${packClass("Waypoint", "chevron-left")}`} />
        <View class="relative flex-col items-center justify-center gap-y-1">
          <View class={`hidden group-data-edge-top:block size-icon-sm ${packClass("Waypoint", "chevron-up")}`} />
          <View class="relative flex-col items-center">
            <View class="relative size-xl items-center justify-center group-data-near:size-xxl">
              <Show when={kind() === "ping"}>
                <View class={`absolute inset-0 ${packClass("Waypoint", "ripple")} pointer-events-none`} />
              </Show>
              <View class={`absolute inset-0 ${packClass("Waypoint", "marker")}`}>
                <View class={`absolute inset-xs ${packClass("Waypoint", "core")}`} />
              </View>
              <Icon class={`relative size-icon-xl ${packClass("Waypoint", "icon")}`} name={icon()} />
            </View>
            <View class={`-mt-2 size-icon-xs ${packClass("Waypoint", "tip")}`} />
          </View>
          <View class={`hidden group-data-edge-bottom:block size-icon-sm ${packClass("Waypoint", "chevron-down")}`} />
        </View>
        <View class={`hidden group-data-way-right:block group-data-edge-right:block size-icon-sm ${packClass("Waypoint", "chevron-right")}`} />
      </View>
      <Show when={props.elevation === "below"}>
        <View class={`size-icon-xs ${packClass("Waypoint", "below")}`} />
      </Show>
      <Show when={(label() !== "" && range() !== "far") || (distance() !== "")}>
        <View class="flex-col items-center gap-y-1 @Layout.text group-data-way-left:items-start group-data-edge-left:items-start group-data-way-right:items-end group-data-edge-right:items-end">
          <Show when={distance() !== ""}>
            <View class={`@Layout.content flex-row items-baseline gap-x-0.5 py-1 px-2.5 ${packClass("Waypoint", "distance")}`}>
              <Text class={`whitespace-nowrap ${packClass("Waypoint", "figure")}`}>{distance()}</Text>
              <Show when={units() !== ""}>
                <Text class={packClass("Waypoint", "units")}>{units()}</Text>
              </Show>
            </View>
          </Show>
          <Show when={label() !== "" && range() !== "far"}>
            <Text class={`@Layout.text max-w-waypoint whitespace-nowrap truncate ${packClass("Waypoint", "label")}`}>{label()}</Text>
          </Show>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<WaypointProps>> = {
  default: {"entity":0,"at":"0 0 0","height":1.5,"kind":"","label":"The Ninefold Gate","distance":"412","units":"m","range":"","edge":""},
  near: {"label":"Ninefold Gate","distance":"12","units":"m","range":"near","elevation":"above"},
  far: {"distance":"1,240","range":"far"},
  ping: {"kind":"ping","label":"Look here","distance":"34"},
  danger: {"kind":"danger","label":"Enemy","distance":"58"},
  ally: {"kind":"ally","label":"Sylvenne","distance":"22"},
  loot: {"kind":"loot","label":"Cache","distance":"140","icon":"gem","elevation":"below"},
  offscreen: {"kind":"ally","label":"Brannoch","distance":"86","edge":"left"},
  offscreenRight: {"kind":"danger","label":"Enemy","distance":"58","edge":"right"},
  overflow: {"label":"Light every lamp of the northern reach before nightfall","distance":"12,400","units":"km"},
};
