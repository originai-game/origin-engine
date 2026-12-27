// The driver's instruments, as livery decals: the stage clock and the time
// left, the co-driver's next calls, the speed, and how far along the stage the
// truck is. The road and the truck keep the middle of the screen.
import { og } from "@origingame/engine";
import { Show, Text, View, t, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { START, course } from "./course.ts";
import { Rally } from "./rally.ts";
import { NotePlate, Plate, Strip, Symbol } from "./roadbook.tsx";

const stopwatch = (seconds: number) => { const tenths = Math.round(seconds * 10); return `${Math.floor(tenths / 600)}:${(tenths % 600 / 10).toFixed(1).padStart(4, "0")}`; };
export { stopwatch };

/** Seconds left at which the clock starts to press. */
const PRESSING = 8;

export const Clock = () => {
  const r = useResource(Rally);
  const pressing = () => r()?.phase === 1 && (r()?.left ?? 99) < PRESSING;
  return (
    <View class="flex-col items-start gap-2 phone:gap-1 -skew-x-12 ms-4 mt-2">
      <Strip label={t("hud.time")} value={stopwatch((r()?.clock ?? 0) + (r()?.penalty ?? 0))} valueClass="w-40 phone:w-20" />
      <Strip label={t("hud.left")} value={Math.max(0, r()?.left ?? 0).toFixed(1)} part={pressing() ? "strip-pressing" : "strip-value"} valueClass="w-32 phone:w-16" />
      <Show when={(r()?.penalty ?? 0) > 0}><View part="strip-dark" class="px-4 h-8 phone:px-2.5 phone:h-6 flex-row items-center"><Text part="strip-dark-text">{t("hud.penalty", { s: r()?.penalty ?? 0 })}</Text></View></Show>
    </View>
  );
};

/** How far ahead the co-driver reads, and how many calls after the next one. */
const READS = 420, AFTER = 2;

export const Notes = () => {
  const r = useResource(Rally);
  const first = useRead((world) => {
    const run = world.resource(Rally);
    return run.ok ? course(world).noteAt.findIndex((at) => at > run.value.along + 2) : -1;
  });
  const note = (k: number) => useRead((world) => {
    const run = world.resource(Rally), c = course(world), i = (first() ?? -1) + k;
    if (!run.ok || (first() ?? -1) < 0 || i >= c.noteAt.length) return null;
    const ahead = c.noteAt[i]! - run.value.along;
    return ahead < READS ? { call: c.noteCall[i]!, grade: c.noteGrade[i]!, metres: Math.max(10, Math.round(ahead / 10) * 10) } : null;
  });
  const next = note(0), after = Array.from({ length: AFTER }, (_, k) => note(k + 1));
  return (
    <View class="flex-col items-center gap-2 mt-1">
      <Progress under />
      <Show when={r()?.phase === 0}>
        <Plate class="size-40 phone:size-24"><Text part="count" class="-skew-x-12">{String(Math.max(1, Math.ceil((r()?.countdown ?? 3) - 0.5)))}</Text></Plate>
      </Show>
      <Show when={r()?.phase === 1 && next() !== null}>
        <View class="relative">
          <NotePlate call={next()?.call ?? 0} grade={next()?.grade ?? 0} class="z-10" />
          <View class="absolute left-full top-0 bottom-0 -ms-5 phone:-ms-3 flex-row items-center gap-2 -skew-x-12">
            <View part="strip-value" class="flex-none h-16 phone:h-9 w-48 phone:w-28 ps-8 phone:ps-5 flex-row items-center"><Text part="note-metres" class="whitespace-nowrap">{`${next()?.metres ?? 0} m`}</Text></View>
            {after.map((later) => (
              <Show when={later() !== null}>
                <View part="strip-dark" class="phone:hidden flex-none h-12 px-4 flex-row items-center gap-3">
                  <Symbol call={later()?.call ?? 0} grade={later()?.grade ?? 0} part="symbol-light" class="size-7" />
                  <Text part="note-later" class="whitespace-nowrap">{`${later()?.metres ?? 0} m`}</Text>
                </View>
              </Show>
            ))}
          </View>
        </View>
      </Show>
      <Show when={(r()?.splitShown ?? 0) > 0}>
        <Strip class="-skew-x-12 transition duration-200 ease-out starting:opacity-0 starting:-translate-x-6 exit:opacity-0" label={t("result.split", { n: r()?.split ?? 0 })} value={stopwatch(r()?.splitTime ?? 0)} />
      </Show>
    </View>
  );
};

/** The speed's bar: its ticks, and the speed (km/h) that lights them all. */
const TICKS = 10, FULL = 100;

export const Dash = () => {
  const v = useRecord("truck", og.Vehicle), speed = () => Math.abs(v()?.speed ?? 0) * 3.6;
  return (
    <View part="speed" class="-skew-x-12 me-6 mb-1 px-5 pt-3 pb-3 phone:px-3 phone:py-2 flex-col gap-2 phone:gap-1" label={t("hud.speed")}>
      <View class="flex-row items-baseline justify-end gap-2">
        <Text part="speed-value" class="w-36 phone:w-16 text-end text-trim">{String(Math.round(speed()))}</Text>
        <Text part="speed-unit">km/h</Text>
      </View>
      <View class="flex-row items-end gap-1">
        {Array.from({ length: TICKS }, (_, i) => (
          <View part={speed() > ((i + 0.5) / TICKS) * FULL ? "tick-lit" : "tick"} class="flex-1" style={{ height: `${8 + i * 1.6}px` }} />
        ))}
      </View>
    </View>
  );
};

/** Over the notes on a narrow screen, where the speed takes the bottom; else along the bottom. */
export const Progress = (props: { under?: boolean }) => {
  const viewport = useViewport();
  return <Show when={(viewport().width < 600) === (props.under === true)}><Stage /></Show>;
};

const Stage = () => {
  const done = useRead((world) => { const r = world.resource(Rally), c = course(world); return r.ok ? Math.max(0, Math.min(1, (r.value.along - START) / (c.finish - START))) : 0; });
  return (
    <View part="stage" class="relative w-[34rem] phone:w-64 h-2.5 phone:h-1.5 mb-3 -skew-x-12" label={t("hud.stage")}>
      <View part="stage-fill" class="h-full" style={{ width: `${(done() ?? 0) * 100}%` }} />
      {[25, 50, 75, 100].map((at) => <View part="stage-split" class="absolute -top-1 -bottom-1 w-2 -ms-1" style={{ left: `${at}%` }} />)}
    </View>
  );
};
