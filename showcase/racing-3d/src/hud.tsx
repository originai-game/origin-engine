// The HUD over play: the dials (assets/ui/hud.tsx), bottom right, the speed
// and, in a race for a car with a gearbox, its revs with the gear in them;
// in a race, the place, the lap clock and the split against the best lap,
// top left, and the countdown's calls in the middle. A system feeds it through
// og.ui.scope stores in the tick each value is true.
import { defineSystem, og, type World } from "@origingame/engine";
import { Show, Text, View, formatDuration, formatNumber, t, useStore } from "@origingame/engine/ui";
import { Readout, SafeFrame, TouchButton, TouchLayout, TouchPause } from "@origingame/engine/ui/controls";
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
    manual: scope.writable("manual", false),
    revs: scope.writable("revs", 0),
  };
};

/** What the HUD shows, written in the tick it is true. */
export const HudFeed = defineSystem("HudFeed", { reads: [Drive, Race], access: { read: [og.Vehicle, Racer] } }, (_q, _t, world) => {
  const s = stores(world);
  s.kmh.set(Math.round(must(world.resource(Drive)).kmh));
  const race = must(world.resource(Race));
  s.racing.set(race.phase >= Phase.Countdown);
  const player = named(world, "car");
  const car = must(world.get(player, og.Vehicle));
  s.manual.set(car.model === "drivetrain" && !car.automatic);
  s.gear.set(car.model === "drivetrain" ? (car.gear < 0 ? "R" : car.gear === 0 ? "N" : String(car.gear)) : "");
  s.revs.set(car.maxRpm > 0 ? car.rpm / car.maxRpm : 0);
  if (race.phase < Phase.Countdown) return;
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
  // Under the lap clock: the split against the best lap while a gate shows it, else the best lap.
  const note = () => (deltaShown() ? `${delta() <= 0 ? "−" : "+"}${formatNumber(Math.abs(delta()), { decimals: 2 })}` : best() > 0 ? t("hud.best", { time: formatDuration(best(), "stopwatch") }) : undefined);
  return (
    <View class="absolute inset-0 pointer-events-none">
      <View class="absolute top-hud-4 start-hud-4 flex-row items-start gap-x-5 bg-gradient-to-r from-shade/90 to-shade/50 border-s-4 border-accent-ink px-4 py-2">
        <Readout value={t("hud.place", { place: place() })} size="lg" part={place() === 1 ? "readout-accent" : undefined} />
        <Readout label={t("hud.lap", { lap: lap(), laps: laps() })} value={formatDuration(clock(), "stopwatch")} note={note()} noteKind={deltaShown() ? (delta() <= 0 ? "good" : "bad") : undefined} />
      </View>
      <Show when={call() !== ""}>
        <View class="absolute inset-0 pb-32 justify-center items-center">
          <Text class="text-8xl font-bold tracking-wide text-accent-ink text-shadow-lg">{call()}</Text>
        </View>
      </Show>
    </View>
  );
}

export function Hud(props: { world: World }) {
  const s = stores(props.world);
  const kmh = useStore(s.kmh);
  const racing = useStore(s.racing);
  const gear = useStore(s.gear);
  const manual = useStore(s.manual);
  const revs = useStore(s.revs);
  return (
    <SafeFrame>
      <TouchLayout move="steer" fallback={Speed({
        get kmh() { return kmh(); },
        get gear() { return racing() ? gear() : ""; },
        get revs() { return revs(); },
        get gearLabel() { return t("hud.gear"); },
      })}>
        <View class="flex-row items-center gap-x-2">
          <Readout value={`${kmh()} km/h`} note={gear() ? `${t("hud.gear")} ${gear()} · ${Math.round(revs() * 100)}%` : undefined} />
          <Show when={racing()}><TouchButton action="reset" label={t("controls.reset")} /></Show>
          <TouchButton action="lights" label={t("controls.beam")} />
        </View>
        <Show when={manual()}>
          <View class="flex-row gap-x-2">
            <TouchButton action="shiftDown" label={`${t("hud.gear")} −`} />
            <TouchButton action="shiftUp" label={`${t("hud.gear")} +`} />
          </View>
        </Show>
        <View class="flex-row gap-x-2">
          <TouchButton action="handbrake" label={t("controls.drift")} />
          <TouchButton action="brake" label={t("controls.brake")} />
          <TouchButton action="throttle" label={t("controls.gas")} />
        </View>
      </TouchLayout>
      <TouchPause class="absolute top-hud-4 end-hud-4" label={t("shell.paused")} />
      <Show when={racing()}>
        <RacePanel world={props.world} />
      </Show>
      <Show when={!racing()}>
        <View class="absolute top-hud-4 start-hud-4 flex-row items-center gap-x-3 bg-gradient-to-r from-shade/95 to-shade/60 px-3 py-2">
          <View class="flex-row gap-x-1 rotate-12">
            <View class="h-5 w-1.5 bg-accent-ink" />
            <View class="h-5 w-1 bg-accent-ink" />
          </View>
          <Text class="text-sm font-bold tracking-wide uppercase text-fg-strong">{t("menu.freeDrive")}</Text>
        </View>
      </Show>
    </SafeFrame>
  );
}
