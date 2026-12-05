import { Button } from "../../controls/button";
import { og, type Texture } from "@origingame/engine";
import { For, Image, Line, Match, packClass, Show, Switch, t, Text, View, ViewportPrimitive, type UiEvent, type UiNode, type ViewportValue } from "@origingame/engine/ui";
import "../hud/rpg.en.strings.ts";

export interface RpgWorldMapProps {
  /** Classes after its own on the map's root (a placement, a size). */
  class?: string;
  /** Stable probe target for the viewport group. */
  id?: string | undefined;
  /** Game-owned scale about the start corner; default 1 (0 also draws at 1). */
  zoom?: number | undefined;
  /** Game-owned absolute offset across, in UI pixels; default 0. */
  panX?: number | undefined;
  /** Game-owned absolute offset down, in UI pixels; default 0. */
  panY?: number | undefined;
  /** The least zoom a gesture requests (the lower zoom bound); default 0.25. */
  minZoom?: number | undefined;
  /** The most zoom a gesture requests; default 4. */
  maxZoom?: number | undefined;
  /** One arrow pans this many UI pixels; default 48. */
  panStep?: number | undefined;
  /** Drag, wheel, pinch, keys and semantic pan/zoom request this value. Pass it back as panX/panY/zoom. No callback makes the viewport read-only, not its markers. */
  onViewportChange?: ((event: UiEvent, value: ViewportValue) => void) | undefined;
  /** The map's texture (og.load.texture); markers sit on it in fractions of its size. */
  map: Texture | 0;
  /** Keyed rows of { id, kind, x, y, label }: kind is quest, waypoint, danger or player (any other draws only its name); x and y 0 to 1 across and down the map; label the marker's name on its plate. */
  markers?: ReadonlyArray<{ id: string; kind: string; x: number; y: number; label: string }>;
  /** The id of the marker selected (ringed and larger, its name shown even when narrow); empty is none. */
  selected: string;
  /** The legend, keyed rows of { id, kind, label }, one line along the map's foot: kind a marker kind whose shape it draws; label as the game words it (Quest). Empty hides it. */
  legend?: ReadonlyArray<{ id: string; kind: string; label: string }>;
  /** A caption pinned to the map's top corner (Current location); empty hides it. */
  here: string;
  /** Choose a marker; the marker's key. The player's marker is not a button target. */
  onChoose?: (e: UiEvent, id: string) => void;
}

/** A legend mark draws its marker's shape: a gold diamond, a red triangle, a cyan ring, a cyan disc. */
function LegendMark(props: { kind: string }) {
  return (
    <Switch fallback={
      <Show when={props.kind === "player"}>
        <View class={`size-icon-xs ${packClass("RpgWorldMap", "legend-player")}`} />
      </Show>
    }>
      <Match when={props.kind === "quest"}>
        <View class={`size-dot-lg ${packClass("RpgWorldMap", "legend-quest")}`} />
      </Match>
      <Match when={props.kind === "danger"}>
        <Line class={`size-icon-xs ${packClass("RpgWorldMap", "legend-danger")}`} points={[7, 1, 13, 12, 1, 12]} closed />
      </Match>
      <Match when={props.kind === "waypoint"}>
        <View class={`size-icon-xs ${packClass("RpgWorldMap", "legend-waypoint")}`} />
      </Match>
    </Switch>
  );
}

/**
 * The world map with its quest, waypoint, danger and player markers, a
 * legend and where the player is; the player pans, zooms and picks a marker.
 * A map with its markers, a one-line legend and an optional caption. The
 * map's art is the screen: no panel lies over it, only each marker's name on
 * a small cut plate, the legend and the caption. A marker's kind is its
 * shape as well as its colour (a quest a gold diamond, a waypoint a cyan
 * ring, danger a red triangle, the player a cyan disc with an arrow); its
 * name is white at any kind. The chosen marker is ringed and larger. The map
 * is drawn to cover the box it is given, times zoom and moved by panX and
 * panY; markers sit at fractions of it, keep their size at any zoom and
 * report choose (a marker's key). The player's marker is not a button
 * target. Drag, wheel, pinch, keys and semantic pan/zoom request one
 * onViewportChange value. The game owns that value; zoom is about the map's
 * start corner, or the focal point during a pinch.
 *
 * Also known as: map screen, full map, overworld map, region map, atlas, fast travel map.
 */
export function RpgWorldMap(props: RpgWorldMapProps) {
  let node: UiNode | undefined;
  return (
    <View class={`@container/world-map-body @Layout.pane relative flex-col size-full ${packClass("RpgWorldMap", "frame")} ${props.class ?? ""}`}>
      <ViewportPrimitive.Root
        id={props.id} panX={props.panX} panY={props.panY} zoom={props.zoom}
        minZoom={props.minZoom} maxZoom={props.maxZoom} panStep={props.panStep}
        onViewportChange={props.onViewportChange}
        ref={(value) => { node = value; }}
        origin={(world) => {
          const rect = node && og.ui.nodeRect(world, node.id);
          return rect ? [rect.x, rect.y] : [0, 0];
        }}
        class={`relative @Layout.viewport w-full overflow-hidden`}
        label={t("rpg.map.name")}
        valueText={t("rpg.map.viewport", { zoom: props.zoom || 1, x: props.panX ?? 0, y: props.panY ?? 0 })}
      >
        <View class="absolute left-0 top-0" style={{ width: `${((props.zoom ?? 1) || 1) * 100}%`, height: `${((props.zoom ?? 1) || 1) * 100}%`, translate: `${props.panX ?? 0}px ${props.panY ?? 0}px` }}>
          <Image class={`absolute inset-0 size-full`} src={props.map} />
          <View class="absolute inset-0" role="group" label={t("rpg.map.places")}>
            <For each={props.markers ?? []} key={(m) => m.id}>
              {(m) => (
                <Button
                  class={`group/marker absolute size-control -translate-x-1/2 -translate-y-1/2 overflow-visible flex-col items-center data-selected:z-10 ${packClass("RpgWorldMap", "marker")}`}
                  style={{ left: `${m().x * 100}%`, top: `${m().y * 100}%` }}
                  variant="ghost"
                  label={m().label}
                  disabled={m().kind === "player"}
                  selected={m().id === props.selected}
                  data-selected={m().id === props.selected}
                  onPress={(e) => props.onChoose?.(e, m().id)}
                >
                  <Show when={m().id === props.selected}>
                    <View class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-xl ${packClass("RpgWorldMap", "selection")}`} />
                  </Show>
                  <View class="relative flex-row items-center justify-center size-icon-lg group-data-selected/marker:size-control">
                    <Switch fallback={
                      <Show when={m().kind === "player"}>
                        <View class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-71/100 ${packClass("RpgWorldMap", "player")}`} />
                        <Line class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-3/5 ${packClass("RpgWorldMap", "player-arrow")}`} points={[8, 1, 14, 14, 8, 10.5, 2, 14]} closed />
                      </Show>
                    }>
                      <Match when={m().kind === "quest"}>
                        <View class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-31/50 ${packClass("RpgWorldMap", "quest")}`} />
                        <View class="relative flex-col items-center gap-0.5">
                          <View class={`w-dot-xs h-icon-xxs ${packClass("RpgWorldMap", "quest-bang")}`} />
                          <View class={`size-dot-xs ${packClass("RpgWorldMap", "quest-dot")}`} />
                        </View>
                      </Match>
                      <Match when={m().kind === "danger"}>
                        <Line class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-icon-lg ${packClass("RpgWorldMap", "danger")}`} points={[15, 3, 27, 26, 3, 26]} closed />
                        <View class="relative mt-1.75 flex-col items-center gap-0.5">
                          <View class={`w-dot-xs h-icon-xxs ${packClass("RpgWorldMap", "danger-bang")}`} />
                          <View class={`size-dot-xs ${packClass("RpgWorldMap", "danger-dot")}`} />
                        </View>
                      </Match>
                      <Match when={m().kind === "waypoint"}>
                        <View class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-71/100 ${packClass("RpgWorldMap", "waypoint")}`} />
                        <View class={`absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-7/20 ${packClass("RpgWorldMap", "waypoint-core")}`} />
                      </Match>
                    </Switch>
                  </View>
                  <Text class={`absolute left-1/2 -translate-x-1/2 top-full whitespace-nowrap ${packClass("RpgWorldMap", "label")} @max-reflow/world-map-body:hidden @max-reflow/world-map-body:group-data-selected/marker:block group-data-selected/marker:top-section ${packClass("Chip", "frame")}`}>
                    {m().label}
                  </Text>
                </Button>
              )}
            </For>
          </View>
        </View>
      </ViewportPrimitive.Root>
      <Show when={props.here}>
        <View class={`absolute start-sm top-sm flex-row items-center gap-1 @max-reflow/world-map-body:start-xs @max-reflow/world-map-body:top-xs ${packClass("Plate", "frame")}`}>
          <View class={`size-icon-xs ${packClass("RpgWorldMap", "here-mark")}`} />
          <Text class={`${packClass("RpgWorldMap", "here")} whitespace-nowrap`}>{props.here}</Text>
        </View>
      </Show>
      <Show when={(props.legend ?? []).length}>
        <View class={`absolute start-sm bottom-sm max-w-47/50 flex-row flex-wrap items-center gap-x-2 gap-y-1 ${packClass("RpgWorldMap", "legend")} @max-reflow/world-map-body:start-xs @max-reflow/world-map-body:end-xs @max-reflow/world-map-body:bottom-xs @max-reflow/world-map-body:flex-nowrap @max-reflow/world-map-body:justify-center ${packClass("Plate", "frame")}`} role="group" label={t("rpg.map.legend")}>
          <For each={props.legend ?? []} key={(l) => l.id}>
            {(l) => (
              <View class={`@Layout.content flex-row items-center gap-1 whitespace-nowrap`}>
                <LegendMark kind={l().kind} />
                <Text class={`${packClass("RpgWorldMap", "legend-label")}`}>{l().label}</Text>
              </View>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgWorldMapProps>> = {
  default: {"map":0,"markers":[{"id":"crown","kind":"quest","x":0.48,"y":0.3,"label":"Dawnhold"},{"id":"me","kind":"player","x":0.3,"y":0.55,"label":"You"}],"selected":"crown","zoom":1,"panX":0,"panY":0,"legend":[{"id":"quest","kind":"quest","label":"Quest"},{"id":"danger","kind":"danger","label":"Danger"}],"here":""},
  places: {"map":0,"markers":[{"id":"abbey","kind":"quest","x":0.42,"y":0.22,"label":"Saltmere Abbey"},{"id":"w1","kind":"waypoint","x":0.15,"y":0.4,"label":"Reedford"},{"id":"d1","kind":"danger","x":0.72,"y":0.32,"label":"Drowned Barrows"},{"id":"w2","kind":"waypoint","x":0.66,"y":0.62,"label":"Gullstone"},{"id":"me","kind":"player","x":0.34,"y":0.55,"label":"You"}],"selected":"abbey","zoom":1,"panX":0,"panY":0,"legend":[{"id":"quest","kind":"quest","label":"Quest"},{"id":"waypoint","kind":"waypoint","label":"Waypoint"},{"id":"danger","kind":"danger","label":"Danger"},{"id":"player","kind":"player","label":"You"}],"here":"Brannoch Ford"},
};
