import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Path, Show, View, usePart, type UiChild } from "@origingame/engine/ui";
import { type MapMarker } from "./compass";

export interface MinimapProps {
  /** The map's picture: an image's asset path or a texture the game draws (a chart, a camera's target); a plain ground without it. */
  image?: string | Texture | number | undefined;
  /** The ground the picture covers, in the world's X and Z: `[minX, minZ, maxX, maxZ]`. North (−Z) is the picture's top. */
  bounds: readonly [number, number, number, number];
  /** Where the player stands on the ground: the world's X. */
  x: number;
  /** Where the player stands on the ground: the world's Z. */
  z: number;
  /** Where the player looks, in radians clockwise from north (−Z) seen from above; the arrow points there. */
  heading?: number | undefined;
  /** How much ground shows across the map, in world units: the map follows the player at that zoom. The whole of `bounds` without it, the player's arrow moving over it. */
  range?: number | undefined;
  /** Turns the map so that ahead is up (the arrow stays upright); north stays up without it. */
  rotate?: boolean | undefined;
  /** The places to mark. A pinned one waits at the rim while it is off the map. */
  markers?: readonly MapMarker[] | undefined;
  /** A round map (the default) or a square one. */
  shape?: "round" | "square" | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** The skin's part it is drawn with (default `minimap`): its class is the ground under the map and its frame lies over the map's edge; its pieces are `self` (the player's arrow), `mark`, `icon` and `outside` (a place past the edge). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element (where it stands and its size: `size-36` by default). */
  class?: string | undefined;
  /** Drawn over the map, inside its frame: a north letter, a zone's name. */
  children?: UiChild;
}

/**
 * The small map in a corner of the HUD: the ground around the player from
 * above, the player's arrow, and the marked places. With a `range` it
 * follows the player; with `rotate` it turns so that ahead is up.
 *
 * ```tsx
 * const hero = useRecord("hero", og.Transform);
 * <Minimap
 *   class="absolute top-5 end-6"
 *   image="base/ui/island-chart"
 *   bounds={[-512, -512, 512, 512]}
 *   x={hero()?.position.x ?? 0}
 *   z={hero()?.position.z ?? 0}
 *   heading={look()?.yaw ?? 0}
 *   range={240}
 *   markers={[{ id: "shrine", x: 120, z: -40, kind: "quest", pinned: true }]}
 * />
 * ```
 *
 * The markers are the `MapMarker`s a `Compass` takes: one list feeds both.
 *
 * Also known as: minimap, mini map, radar, map widget, corner map, hud map, overview map
 */
export function Minimap(props: MinimapProps): UiChild {
  const look = usePart("minimap", () => props.part);
  const width = () => Math.max(props.bounds[2] - props.bounds[0], 1e-6);
  const depth = () => Math.max(props.bounds[3] - props.bounds[1], 1e-6);
  // The ground shown across the map, and the point at its centre.
  const across = () => props.range ?? Math.max(width(), depth());
  const centreX = () => (props.range === undefined ? (props.bounds[0] + props.bounds[2]) / 2 : props.x);
  const centreZ = () => (props.range === undefined ? (props.bounds[1] + props.bounds[3]) / 2 : props.z);
  const turn = () => (props.rotate ? -(props.heading ?? 0) : 0);
  // A ground point's place on the map, as fractions of its size from its centre (x right, y down), turned with the map.
  const place = (x: number, z: number): [number, number] => {
    const dx = (x - centreX()) / across();
    const dz = (z - centreZ()) / across();
    const c = Math.cos(turn()), s = Math.sin(turn());
    return [dx * c - dz * s, dx * s + dz * c];
  };
  // How far from the centre a marker may stand, as a fraction of the map's size: inside the frame, whole.
  const rim = () => (props.shape === "square" ? 0.45 : 0.44);
  const marks = () => {
    const out: { marker: MapMarker; left: number; top: number; inside: boolean }[] = [];
    for (const marker of props.markers ?? []) {
      let [px, py] = place(marker.x, marker.z);
      const reach = props.shape === "square" ? Math.max(Math.abs(px), Math.abs(py)) : Math.hypot(px, py);
      const inside = reach <= rim();
      if (!inside) {
        if (marker.pinned !== true) continue;
        const k = rim() / reach;
        px *= k;
        py *= k;
      }
      out.push({ marker, left: 50 + px * 100, top: 50 + py * 100, inside });
    }
    return out;
  };
  const self = () => place(props.x, props.z);
  const round = () => (props.shape === "square" ? "rounded-control" : "rounded-full");
  return (
    <View role="img" label={props.label} class={`relative size-36 flex-none pointer-events-none ${props.class ?? ""}`}>
      <View class={`absolute inset-0 overflow-hidden ${round()} ${look().class}`}>
        <Show when={props.image !== undefined && props.image !== 0 && props.image !== ""}>
          <View class="absolute inset-0" rotateRad={turn()}>
            <Image
              src={props.image as string}
              class="absolute object-fill"
              style={{
                left: `${50 + ((props.bounds[0] - centreX()) / across()) * 100}%`,
                top: `${50 + ((props.bounds[1] - centreZ()) / across()) * 100}%`,
                width: `${(width() / across()) * 100}%`,
                height: `${(depth() / across()) * 100}%`,
              }}
            />
          </View>
        </Show>
        <For each={marks()} key={(m) => m.marker.id}>
          {(m) => (
            <View
              class={`absolute -translate-x-1/2 -translate-y-1/2 items-center justify-center ${m().inside ? "" : look().piece("outside")}`}
              style={{ left: `${m().left}%`, top: `${m().top}%` }}
              data-inside={m().inside}
            >
              <Show
                when={m().marker.icon}
                fallback={<View class={`${look().piece("mark")} ${look().piece(`mark-${m().marker.kind ?? ""}`)}`} />}
              >
                <Icon name={m().marker.icon ?? ""} class={`${look().piece("icon")} ${look().piece(`icon-${m().marker.kind ?? ""}`)}`} />
              </Show>
            </View>
          )}
        </For>
        <View
          class="absolute size-4 -translate-x-1/2 -translate-y-1/2 items-center justify-center"
          style={{ left: `${50 + self()[0] * 100}%`, top: `${50 + self()[1] * 100}%` }}
          rotateRad={props.rotate ? 0 : (props.heading ?? 0)}
        >
          <Path d="M 6 0.5 L 11 11 L 6 8.2 L 1 11 Z" viewBox={[12, 12]} class={look().piece("self")} />
        </View>
        {props.children}
      </View>
      <Show when={look().frame}>
        <View hidden frame={look().frame} class="absolute inset-0" />
      </Show>
    </View>
  );
}
