// What stays on screen at sea: the work in hand and the men, the compass, the
// boat's state, the radio, and how the haul goes.
import { og, vec3, type World } from "@origingame/engine";
import { For, Show, Text, View, t, useRead, useViewport } from "@origingame/engine/ui";
import { Compass, Gauge, Opening, Plate, Progress, WorldAnchor, type HudProps, type MapMarker } from "@origingame/engine/ui/controls";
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
  const nearest = Math.min(...men.map((man) => man.distance));
  const goal = m.phase === "home" ? MOUTH : WRECK_AT;
  return {
    phase: m.phase, aboard: m.aboard, hull: Math.round(m.hull), haul: Math.round(m.haul * 50) / 50, tooFast: m.tooFast, radio: m.radio,
    cold: Math.max(0, Math.ceil(m.cold)), knots: Math.round(Math.abs(must(world.get(boat, Boat)).speed) * KNOTS * 5) / 5,
    x: Math.round(at.position.x), z: Math.round(at.position.z), heading: Math.round(Math.atan2(ahead.x, -ahead.z) * 500) / 500,
    distance: m.phase === "rescue" && men.length ? nearest : Math.round(Math.hypot(goal.x - at.position.x, goal.z - at.position.z) / 10) * 10, markers, men,
  };
}

const clock = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

/** A phone, either way up. */
function useSmall() {
  const viewport = useViewport();
  return () => Math.min(viewport().width, viewport().height) < 500;
}

/** A ring for every man there is to bring home, bright once he is aboard. */
export function Rings(props: { aboard: number; width: number }) {
  return (
    <View class="flex-row gap-2" role="img" label={t("game.aboard", { aboard: props.aboard, all: PEOPLE.adrift.length })}>
      <For each={PEOPLE.adrift.map((_, i) => i)} key={(i) => i}>
        {(i) => <Plate part={i() < props.aboard ? "buoy" : "buoy-empty"} width={props.width} />}
      </For>
    </View>
  );
}

/** The HUD's places, for mountUi. */
export function hudPlaces(): Omit<HudProps, "stack"> {
  return {
    topStart: () => {
      const m = useRead(read);
      const small = useSmall();
      const short = () => (m()?.cold ?? 99) < 45;
      return (
        <View class="flex-col items-start">
          <Show when={m() && m()!.phase !== "over"}>
            <View part="job" class={small() ? "h-9" : "h-11"}><Text part="job-words" class={small() ? "text-base" : "text-xl"}>{t(`game.work.${m()!.phase}`)}</Text></View>
            <View part="tape" class="ms-4 min-w-32"><Text part="tape-words">{t("game.metres", { distance: m()!.distance })}</Text></View>
          </Show>
          <View class="flex-row items-center gap-5 ms-4 mt-2">
            <Rings aboard={m()?.aboard ?? 0} width={36} />
            <Show when={m()?.phase === "out" || m()?.phase === "rescue"}>
              <Text part={short() ? "clock-short" : "clock"} label={t("game.cold", { left: clock(m()?.cold ?? 0) })}>{clock(m()?.cold ?? 0)}</Text>
            </Show>
          </View>
          <Show when={short() && (m()?.phase === "out" || m()?.phase === "rescue")}>
            <Text part="alarm" class="ms-4 mt-1">{t("game.cold", { left: clock(m()?.cold ?? 0) })}</Text>
          </Show>
        </View>
      );
    },
    top: () => {
      const m = useRead(read);
      const small = useSmall();
      return <Compass class={small() ? "w-56" : "w-[440px]"} heading={m()?.heading ?? 0} x={m()?.x} z={m()?.z} markers={m()?.markers ?? []} label={t("game.compass")} />;
    },
    bottomStart: () => {
      const m = useRead(read);
      const small = useSmall();
      return (
        <Plate part="dial" width={small() ? 112 : 160}>
          <Opening name="hull"><Gauge part="hull" class="size-full" plate={false} value={m()?.hull ?? 100} max={100} sweep={110} thickness={small() ? 5 : 7} label={t("game.hull")}><View /></Gauge></Opening>
          <Opening name="hull-words" class="place-items-center"><Text part="hull-words" class={small() ? "text-[10px]" : "text-sm"}>{t("game.hull")}</Text></Opening>
          <Opening name="speed"><Gauge part="speed" class="size-full" plate={false} value={m()?.knots ?? 0} max={30} sweep={240} label={t("game.speed")} valueText={t("game.knots", { knots: Math.round(m()?.knots ?? 0) })}><View /></Gauge></Opening>
        </Plate>
      );
    },
    bottom: () => {
      const m = useRead(read);
      const small = useSmall();
      return (
        <View class="flex-col items-center gap-3">
          <Show when={(m()?.haul ?? 0) > 0 || m()?.tooFast}>
            <View part="haul" class={small() ? "" : "min-w-80"}>
              <Text part="haul-words">{t(m()?.tooFast ? "game.tooFast" : "game.hauling")}</Text>
              <Progress part="haul-bar" value={m()?.haul ?? 0} max={1} segments={10} label={t("game.hauling")} size="sm" />
            </View>
          </Show>
          <Show when={!small()}><Radio width={640} /></Show>
        </View>
      );
    },
  };
}

/** What the radio says, on its own plate. */
function Radio(props: { width: number }) {
  const m = useRead(read);
  return (
    <Show when={m()?.radio}>
      <Plate part="radio" width={props.width}>
        <Opening name="words" class="place-items-center"><Text part="radio-words" class={props.width < 600 ? "text-sm" : "text-lg"}>{t(`game.radio.${m()?.radio}`)}</Text></Opening>
      </Plate>
    </Show>
  );
}

/** On a phone the radio lies between the thumbs; the middle of the top is the compass's. Upright it is above them, on a plate as tall as its words. */
export function RadioBelow() {
  const m = useRead(read);
  const small = useSmall();
  const viewport = useViewport();
  return (
    <Show when={small()}>
      <Show
        when={viewport().width < 500}
        fallback={<View class="absolute inset-x-0 bottom-2 items-center"><Radio width={460} /></View>}
      >
        <Show when={m()?.radio}>
          <View class="absolute inset-x-3 bottom-56 items-center">
            <View part="radio-upright" class="max-w-full"><Text part="radio-words" class="text-sm">{t(`game.radio.${m()?.radio}`)}</Text></View>
          </View>
        </Show>
      </Show>
    </Show>
  );
}

/** Nearer than this (m) a man shows for himself: his mark is small, and how far he is stands under the work in hand. */
const NEAR = 25;

/** A mark over each man still in the water: it stands on the point over his head, clear of him. */
export function Men() {
  const m = useRead((world) => (read(world)?.men ?? []).map((man) => ({ ...man, entity: world.find(man.id) })));
  return (
    <For each={m() ?? []}>
      {(man) => (
        <WorldAnchor target={man().entity} offset={[0, 2.4, 0]} clamp="edge" declutter="stack" class="-translate-x-1/2 -translate-y-full">
          <View class="flex-col items-center gap-1">
            <Plate part="man" width={man().distance < NEAR ? 24 : 34} />
            <Show when={man().distance >= NEAR}>
              <View part="tape" class="min-w-14"><Text part="tape-words">{t("game.metres", { distance: man().distance })}</Text></View>
            </Show>
          </View>
        </WorldAnchor>
      )}
    </For>
  );
}
