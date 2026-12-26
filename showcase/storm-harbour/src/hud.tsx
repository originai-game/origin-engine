// What stays on screen at sea: the work in hand and the men, the compass, the
// boat's state, the radio, and how the haul goes.
import { og, vec3, type World } from "@origingame/engine";
import { For, Show, Text, View, t, useRead } from "@origingame/engine/ui";
import { Compass, Progress, WorldAnchor, type HudProps, type MapMarker } from "@origingame/engine/ui/controls";
import { LIGHTHOUSE, MOUTH } from "../lib/coast.ts";
import { BOAT, Boat } from "./boat.ts";
import { Mission, Survivor } from "./mission-state.ts";
import { must } from "./must.ts";
import { PEOPLE, survivorName } from "./people.ts";
import { WRECK_AT } from "./wreck.ts";

const KNOTS = 1.944;

function read(world: World) {
  const boat = world.find(BOAT);
  if (boat === null) return undefined;
  const m = must(world.resource(Mission));
  const at = must(world.get(boat, og.Transform));
  const ahead = vec3.applyQuaternion({ x: 0, y: 0, z: 1 }, at.quaternion);
  const markers: MapMarker[] = [];
  const men: { id: string; distance: number }[] = [];
  if (m.phase === "out") markers.push({ id: "wreck", x: WRECK_AT.x, z: WRECK_AT.z, kind: "wreck", pinned: true });
  if (m.phase === "home") markers.push({ id: "home", x: MOUTH.x, z: MOUTH.z, kind: "home", pinned: true }, { id: "light", x: LIGHTHOUSE.x, z: LIGHTHOUSE.z, kind: "light" });
  if (m.phase === "rescue") {
    for (let i = 0; i < PEOPLE.adrift.length; i++) {
      const e = world.find(survivorName(i))!;
      if (must(world.get(e, Survivor)).state > 0) continue;
      const p = must(world.get(e, og.Transform)).position;
      markers.push({ id: `man-${i}`, x: p.x, z: p.z, kind: "man", pinned: true });
      men.push({ id: survivorName(i), distance: Math.round(Math.hypot(p.x - at.position.x, p.z - at.position.z)) });
    }
  }
  const goal = m.phase === "home" ? MOUTH : WRECK_AT;
  return {
    phase: m.phase, aboard: m.aboard, hull: Math.round(m.hull), haul: Math.round(m.haul * 50) / 50, tooFast: m.tooFast, radio: m.radio,
    cold: Math.max(0, Math.ceil(m.cold)), knots: Math.round(Math.abs(must(world.get(boat, Boat)).speed) * KNOTS),
    x: Math.round(at.position.x), z: Math.round(at.position.z), heading: Math.round(Math.atan2(ahead.x, -ahead.z) * 100) / 100,
    distance: Math.round(Math.hypot(goal.x - at.position.x, goal.z - at.position.z) / 10) * 10, markers, men,
  };
}

const clock = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

/** The HUD's places, for mountUi. */
export function hudPlaces(): Omit<HudProps, "stack"> {
  return {
    topStart: () => {
      const m = useRead(read);
      return (
        <View class="flex-col gap-2 w-72">
          <Text part="hud-work">{m() ? t(`game.work.${m()!.phase}`, { distance: m()!.distance }) : ""}</Text>
          <Text part="hud-line">{t("game.aboard", { aboard: m()?.aboard ?? 0, all: PEOPLE.adrift.length })}</Text>
          <Show when={m()?.phase === "out" || m()?.phase === "rescue"}>
            <Text part={(m()?.cold ?? 99) < 45 ? "hud-alarm" : "hud-line"}>{t("game.cold", { left: clock(m()?.cold ?? 0) })}</Text>
          </Show>
        </View>
      );
    },
    top: () => {
      const m = useRead(read);
      return <Compass heading={m()?.heading ?? 0} x={m()?.x} z={m()?.z} markers={m()?.markers ?? []} label={t("game.compass")} />;
    },
    bottomStart: () => {
      const m = useRead(read);
      return (
        <View class="flex-col gap-2 w-56">
          <Text part="hud-speed">{t("game.knots", { knots: m()?.knots ?? 0 })}</Text>
          <Progress value={m()?.hull ?? 100} max={100} label={t("game.hull")} showLabel trail critical={30} size="sm" />
        </View>
      );
    },
    bottom: () => {
      const m = useRead(read);
      return (
        <View class="flex-col items-center gap-3">
          <Show when={(m()?.haul ?? 0) > 0 || m()?.tooFast}>
            <View class="flex-col items-center gap-2 w-72">
              <Text part={m()?.tooFast ? "hud-alarm" : "hud-work"}>{t(m()?.tooFast ? "game.tooFast" : "game.hauling")}</Text>
              <Progress value={m()?.haul ?? 0} max={1} label={t("game.hauling")} size="sm" />
            </View>
          </Show>
          <Show when={m()?.radio}>
            <View part="radio" class="max-w-3xl">
              <Text part="radio-line">{t(`game.radio.${m()?.radio}`)}</Text>
            </View>
          </Show>
        </View>
      );
    },
  };
}

/** A mark over each man still in the water. */
export function Men() {
  const m = useRead((world) => (read(world)?.men ?? []).map((man) => ({ ...man, entity: world.find(man.id) })));
  return (
    <For each={m() ?? []}>
      {(man) => (
        <WorldAnchor target={man().entity} offset={[0, 2.9, 0]} clamp="edge">
          <Text part="man">{t("game.metres", { distance: man().distance })}</Text>
        </WorldAnchor>
      )}
    </For>
  );
}
