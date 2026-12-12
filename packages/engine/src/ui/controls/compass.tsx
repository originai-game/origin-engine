import { For, Icon, Show, Text, View, type UiChild } from "@origingame/engine/ui";

/** The colour of a marker on a `Compass` or a `Minimap`, by the theme's roles. */
export type MarkerTone = "accent" | "danger" | "warn" | "success" | "info" | "muted";

/** The fill of a marker's diamond, by tone. */
export const MARKER_FILL: Record<MarkerTone, string> = {
  accent: "bg-accent",
  danger: "bg-danger-strong",
  warn: "bg-warn",
  success: "bg-success",
  info: "bg-info",
  muted: "bg-fg-subtle",
};

/** The colour of a marker's icon, by tone. */
export const MARKER_INK: Record<MarkerTone, string> = {
  accent: "text-accent-ink",
  danger: "text-danger",
  warn: "text-warn",
  success: "text-success",
  info: "text-info",
  muted: "text-fg-subtle",
};

/** A place a `Compass` or a `Minimap` marks: a waypoint, a quest's goal, a shop, a foe. */
export interface MapMarker {
  /** Stable while it shows. */
  id: string;
  /** Where it is on the ground: the world's X. */
  x: number;
  /** Where it is on the ground: the world's Z. */
  z: number;
  /** Its colour, by the theme's roles. Default `accent`. */
  tone?: MarkerTone | undefined;
  /** An atlas icon drawn in place of the diamond. */
  icon?: string | undefined;
  /** Kept at the edge while it is out of view (a quest's goal), where another marker is left out. */
  pinned?: boolean | undefined;
}

/** Radians wrapped into (-π, π]. */
function wrap(rad: number): number {
  const turn = Math.PI * 2;
  const r = ((rad % turn) + turn) % turn;
  return r > Math.PI ? r - turn : r;
}

/** The heading from one ground point to another, in radians clockwise from north (−Z) seen from above: 0 north, π/2 east. */
export function bearingTo(fromX: number, fromZ: number, toX: number, toZ: number): number {
  return Math.atan2(toX - fromX, -(toZ - fromZ));
}

export interface CompassProps {
  /** Where the player looks, in radians clockwise from north (−Z) seen from above: `Math.atan2(forward.x, -forward.z)`. */
  heading: number;
  /** Where the player stands on the ground (the world's X and Z), for the markers' bearings. */
  x?: number | undefined;
  /** Where the player stands on the ground: the world's Z. */
  z?: number | undefined;
  /** The places to mark on the rail. */
  markers?: readonly MapMarker[] | undefined;
  /** How much of the horizon the rail shows, in radians. Default π (the half ahead). */
  span?: number | undefined;
  /** The eight directions' letters from north clockwise, in the player's language. Default `N NE E SE S SW W NW`. */
  directions?: readonly string[] | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element (where it stands; its width is the theme's `pane-sm`). */
  class?: string | undefined;
}

const DIRECTIONS = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

/**
 * The strip of horizon along the top of the screen: the directions slide
 * past as the player turns, a caret marks dead ahead, and the marked places
 * ride the rail at their bearings. A pinned place waits at the rail's end
 * while it is behind the player.
 *
 * ```tsx
 * const hero = useRecord("hero", og.Transform);
 * const look = useResource(Look);
 * <Compass
 *   class="absolute top-4 inset-x-0 mx-auto"
 *   heading={look()?.yaw ?? 0}
 *   x={hero()?.position.x}
 *   z={hero()?.position.z}
 *   markers={[{ id: "shrine", x: 120, z: -40, tone: "warn", pinned: true }]}
 * />
 * ```
 *
 * The markers are the `MapMarker`s a `Minimap` takes: one list feeds both.
 *
 * Also known as: compass, compass bar, compass strip, heading bar, direction indicator, waypoint bar, objective compass
 */
export function Compass(props: CompassProps): UiChild {
  const half = () => Math.max(props.span ?? Math.PI, 0.1) / 2;
  // A bearing's place along the rail, 0 to 100, or null out of view.
  const place = (bearing: number): number | null => {
    const delta = wrap(bearing - props.heading);
    return Math.abs(delta) <= half() ? 50 + (delta / half()) * 50 : null;
  };
  const letters = () => {
    const names = props.directions ?? DIRECTIONS;
    const out: { label: string; at: number; major: boolean }[] = [];
    for (let i = 0; i < 8; i++) {
      const at = place((i * Math.PI) / 4);
      if (at !== null) out.push({ label: names[i] ?? DIRECTIONS[i]!, at, major: i % 2 === 0 });
    }
    return out;
  };
  const marks = () => {
    const out: { marker: MapMarker; at: number; ahead: boolean }[] = [];
    for (const marker of props.markers ?? []) {
      const delta = wrap(bearingTo(props.x ?? 0, props.z ?? 0, marker.x, marker.z) - props.heading);
      const ahead = Math.abs(delta) <= half();
      if (!ahead && marker.pinned !== true) continue;
      out.push({ marker, at: ahead ? 50 + (delta / half()) * 50 : delta < 0 ? 0 : 100, ahead });
    }
    return out;
  };
  return (
    <View role="img" label={props.label} class={`w-pane-sm max-w-full flex-col items-center pointer-events-none ${props.class ?? ""}`}>
      <View class="size-dot-lg rotate-45 bg-accent border border-shade/60 -mb-1" />
      <View class="relative w-full h-9">
        <View class="absolute inset-0 mask-[linear-gradient(90deg,transparent,black_16%,black_84%,transparent)]">
          <View class="absolute inset-x-0 bottom-0 h-3 border-b border-tint/70 bg-gradient-to-b from-transparent to-shade/30 surface-ticks" />
          <For each={letters()} key={(d) => d.label}>
            {(d) => (
              <View class="absolute top-0.5 -translate-x-1/2 items-center" style={{ left: `${d().at}%` }}>
                <Text class={d().major ? "text-sm font-bold tracking-wider text-fg-strong text-halo" : "text-xs text-fg-soft text-halo"}>{d().label}</Text>
              </View>
            )}
          </For>
        </View>
        <For each={marks()} key={(m) => m.marker.id}>
          {(m) => (
            <View
              class={`absolute bottom-0.5 -translate-x-1/2 items-center justify-center ${m().ahead ? "" : "opacity-70"}`}
              style={{ left: `${4 + m().at * 0.92}%` }}
              data-ahead={m().ahead}
            >
              <Show
                when={m().marker.icon}
                fallback={<View class={`size-dot-lg rotate-45 border border-shade/70 ${MARKER_FILL[m().marker.tone ?? "accent"]}`} />}
              >
                <Icon name={m().marker.icon ?? ""} class={`size-icon-sm ${MARKER_INK[m().marker.tone ?? "accent"]}`} />
              </Show>
            </View>
          )}
        </For>
      </View>
    </View>
  );
}
