// The HUD over play: the speed panel (assets/ui/hud.tsx), bottom right; in a
// race, the lap, the clock, the place and the split against the best lap,
// top left, the countdown's calls in the middle and, for a car with a
// gearbox, its gear and revs beside the speed. A system feeds it through
// og.ui.scope stores in the tick each value is true.
import { defineSystem, og, type World } from "@origingame/engine";
import { Show, Text, View, formatDuration, t, useStore } from "@origingame/engine/ui";
import { Hud as Speed } from "../assets/ui/hud.tsx";
import { Drive } from "./car.ts";
import { must, named } from "./must.ts";
import { Phase, Race, Racer } from "./race.ts";

const stores = (world: World) => {
  const scope = og.ui.scope(world, "hud");
  return {
    kmh: scope.writable("kmh", 0),
    racing: scope.writable("racing", false),
    lap: scope.writable("lap", 1),
    laps: scope.writable("laps", 1),
    clock: scope.writable("clock", 0),
    best: scope.writable("best", 0),
    place: scope.writable("place", 1),
    delta: scope.writable("delta", 0),
    deltaShown: scope.writable("deltaShown", false),
    call: scope.writable("call", ""),
    gear: scope.writable("gear", ""),
    revs: scope.writable("revs", 0),
  };
};

/** Race seconds as a lap clock, `1:05.42`, in the locale's digits. */
export function lapTime(seconds: number): string {
  const hundredths = Math.floor((seconds % 1) * 100);
  return `${formatDuration(Math.floor(seconds))}.${hundredths < 10 ? "0" : ""}${hundredths}`;
}

/** What the HUD shows, written in the tick it is true. */
export const HudFeed = defineSystem("HudFeed", { reads: [Drive, Race], access: { read: [og.Vehicle, Racer] } }, (_q, _t, world) => {
  const s = stores(world);
  s.kmh.set(Math.round(must(world.resource(Drive)).kmh));
  const race = must(world.resource(Race));
  s.racing.set(race.phase >= Phase.Countdown);
  if (race.phase < Phase.Countdown) return;
  const player = named(world, "car");
  const car = must(world.get(player, og.Vehicle));
  s.gear.set(car.model === "drivetrain" ? (car.gear < 0 ? "R" : car.gear === 0 ? "N" : String(car.gear)) : "");
  s.revs.set(car.maxRpm > 0 ? car.rpm / car.maxRpm : 0);
  s.lap.set(must(world.get(player, Racer)).lap);
  s.laps.set(race.laps);
  s.clock.set(race.phase === Phase.Finished ? race.total : race.clock - race.lapStart);
  s.best.set(race.bestLap);
  s.place.set(race.place);
  s.delta.set(race.splitDelta);
  s.deltaShown.set(race.splitShown);
  s.call.set(race.countdown);
});

function RacePanel(props: { world: World }) {
  const s = stores(props.world);
  const lap = useStore(s.lap);
  const laps = useStore(s.laps);
  const clock = useStore(s.clock);
  const best = useStore(s.best);
  const place = useStore(s.place);
  const delta = useStore(s.delta);
  const deltaShown = useStore(s.deltaShown);
  const call = useStore(s.call);
  const gear = useStore(s.gear);
  const revs = useStore(s.revs);
  return (
    <View class="absolute inset-0 pointer-events-none">
      <View class="absolute top-hud-6 start-hud-6 flex-col gap-1 py-2.5 px-4 bg-layer-1 rounded-panel border border-border" role="status">
        <View class="flex-row items-baseline gap-x-4">
          <Text class="text-display-sm font-mono text-fg">{t("hud.place", { place: place() })}</Text>
          <Text class="text-meta text-fg-muted">{t("hud.lap", { lap: lap(), laps: laps() })}</Text>
        </View>
        <Text class="text-lg font-mono text-fg">{lapTime(clock())}</Text>
        <Show when={best() > 0}>
          <Text class="text-meta text-fg-muted">{t("hud.best", { time: lapTime(best()) })}</Text>
        </Show>
        <Show when={deltaShown()}>
          <Text class={`text-sm font-mono ${delta() <= 0 ? "text-emerald-300" : "text-rose-300"}`}>{`${delta() <= 0 ? "−" : "+"}${Math.abs(delta()).toFixed(2)}`}</Text>
        </Show>
      </View>
      <Show when={call() !== ""}>
        <View class="absolute inset-0 justify-center items-center">
          <Text class="text-7xl font-bold text-amber-200 text-shadow-lg">{call()}</Text>
        </View>
      </Show>
      <Show when={gear() !== ""}>
        <View class="absolute bottom-hud-6 end-[150px] flex-col items-center gap-1 py-2.5 px-4 bg-layer-1 rounded-panel border border-border">
          <Text class="text-display-sm font-mono text-fg">{gear()}</Text>
          <View class="w-16 h-1.5 bg-layer-2 rounded-full overflow-hidden">
            <View class={`h-full rounded-full ${revs() > 0.9 ? "bg-rose-400" : "bg-amber-300"}`} style={{ width: `${Math.round(revs() * 100)}%` }} />
          </View>
          <Text class="text-meta text-fg-muted">{t("hud.gear")}</Text>
        </View>
      </Show>
    </View>
  );
}

export function Hud(props: { world: World }) {
  const s = stores(props.world);
  const kmh = useStore(s.kmh);
  const racing = useStore(s.racing);
  return (
    <View class="absolute inset-0 pointer-events-none">
      {Speed({ get kmh() { return kmh(); } })}
      <Show when={racing()}>
        <RacePanel world={props.world} />
      </Show>
    </View>
  );
}
