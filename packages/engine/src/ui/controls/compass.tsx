import { For, Icon, Image, Show, Text, View, usePart, type PartLook, type UiChild } from "@origingame/engine/ui";

/** A place a `Compass` or a `Minimap` marks: a waypoint, a quest's goal, a shop, a foe. */
export interface MapMarker {
  /** Stable while it shows. */
  id: string;
  /** Where it is on the ground: the world's X. */
  x: number;
  /** Where it is on the ground: the world's Z. */
  z: number;
  /** What it is, in the game's own word (`quest`, `shop`, `foe`): the skin draws it with the pieces `mark-<kind>` and `icon-<kind>` over `mark` and `icon`. A `mark-<kind>` with a picture is that picture (a wreck, an anchor) in place of the diamond. */
  kind?: string | undefined;
  /** An atlas icon drawn in place of the diamond. */
  icon?: string | undefined;
  /** Kept at the edge while it is out of view (a quest's goal), where another marker is left out. */
  pinned?: boolean | undefined;
}

/** @internal One marker as the skin draws it: its atlas icon, its kind's picture, or the plain mark. */
export function MarkerSign(props: { look: PartLook; marker: MapMarker }): UiChild {
  const kind = () => props.marker.kind ?? "";
  const mark = () => `${props.look.piece("mark")} ${props.look.piece(`mark-${kind()}`)}`;
  return (
    <Show
      when={props.marker.icon}
      fallback={
        <Show when={props.look.image(`mark-${kind()}`)} fallback={<View class={mark()} />}>
          <Image hidden src={props.look.image(`mark-${kind()}`)!} class={`object-contain ${mark()}`} />
        </Show>
      }
    >
      <Icon name={props.marker.icon ?? ""} class={`${props.look.piece("icon")} ${props.look.piece(`icon-${kind()}`)}`} />
    </Show>
  );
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
  /** The skin's part it is drawn with (default `compass`): its class and frame are its ground; its pieces are `caret`, `strip`, `rail`, `letter`, `letter-minor`, `tick` and `tick-major` (a degree card that turns with the player: a line every 5 degrees, every third one major; none without them), `mark`, `icon` and `behind` (a place the player faces away from). */
  part?: string | undefined;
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
 *   markers={[{ id: "shrine", x: 120, z: -40, kind: "quest", pinned: true }]}
 * />
 * ```
 *
 * The markers are the `MapMarker`s a `Minimap` takes: one list feeds both.
 *
 * Also known as: compass, compass bar, compass strip, heading bar, direction indicator, waypoint bar, objective compass
 */
export function Compass(props: CompassProps): UiChild {
  const look = usePart("compass", () => props.part);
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
  const ticks = () => {
    const out: { degrees: number; at: number }[] = [];
    if (!look().piece("tick")) return out;
    for (let degrees = 0; degrees < 360; degrees += 5) {
      const at = place((degrees * Math.PI) / 180);
      if (at !== null) out.push({ degrees, at });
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
    <View role="img" label={props.label} frame={look().frame} feedback={look().feedback} class={`w-pane-sm max-w-full flex-col items-center pointer-events-none ${look().class} ${props.class ?? ""}`}>
      <View class={look().piece("caret")} />
      <View class="relative w-full h-9">
        <View class={`absolute inset-0 ${look().piece("strip")}`}>
          <View class={`absolute inset-x-0 bottom-0 ${look().piece("rail")}`} />
          <For each={ticks()} key={(d) => d.degrees}>
            {(d) => (
              <View
                class={`absolute bottom-0 -translate-x-1/2 ${look().piece(d().degrees % 15 === 0 ? "tick-major" : "tick")}`}
                style={{ left: `${d().at}%` }}
              />
            )}
          </For>
          <For each={letters()} key={(d) => d.label}>
            {(d) => (
              <View class="absolute top-0.5 -translate-x-1/2 items-center" style={{ left: `${d().at}%` }}>
                <Text class={look().piece(d().major ? "letter" : "letter-minor")}>{d().label}</Text>
              </View>
            )}
          </For>
        </View>
        <For each={marks()} key={(m) => m.marker.id}>
          {(m) => (
            <View
              class={`absolute bottom-0.5 -translate-x-1/2 items-center justify-center ${m().ahead ? "" : look().piece("behind")}`}
              style={{ left: `${4 + m().at * 0.92}%` }}
              data-ahead={m().ahead}
            >
              <MarkerSign look={look()} marker={m().marker} />
            </View>
          )}
        </For>
      </View>
    </View>
  );
}
