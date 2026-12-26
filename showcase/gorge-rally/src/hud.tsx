// The driver's instruments: the clock and the time left, the co-driver's next
// call, the speed, and how far along the stage the truck is.
import { og } from "@origingame/engine";
import { Show, Text, View, t, useRead, useRecord, useResource } from "@origingame/engine/ui";
import { Gauge, Readout } from "@origingame/engine/ui/controls";
import { Call, START, course } from "./course.ts";
import { Rally } from "./rally.ts";

const stopwatch = (seconds: number) => { const m = Math.floor(seconds / 60), s = seconds - m * 60; return `${m}:${s < 10 ? "0" : ""}${s.toFixed(1)}`; };
export { stopwatch };

export const Clock = () => {
  const r = useResource(Rally);
  return (
    <View class="flex-col gap-3">
      <Readout label={t("hud.time")} value={stopwatch((r()?.clock ?? 0) + (r()?.penalty ?? 0))} note={(r()?.penalty ?? 0) > 0 ? t("hud.penalty", { s: r()?.penalty ?? 0 }) : ""} noteKind="bad" />
      <Readout size="sm" label={t("hud.left")} value={Math.max(0, r()?.left ?? 0).toFixed(1)} part={(r()?.left ?? 99) < 8 && r()?.phase === 1 ? "readout-accent" : "readout"} />
    </View>
  );
};

const CALLS: Record<number, string> = { [Call.Left]: "note.left", [Call.Right]: "note.right", [Call.Ford]: "note.ford", [Call.Bridge]: "note.bridge", [Call.Finish]: "note.finish" };

export const Notes = () => {
  const next = useRead((world) => {
    const r = world.resource(Rally), c = course(world);
    if (!r.ok) return null;
    const i = c.noteAt.findIndex((at) => at > r.value.along + 2), ahead = i < 0 ? Infinity : c.noteAt[i]! - r.value.along;
    return ahead < 170 ? { call: t(CALLS[c.noteCall[i]!]!, { grade: c.noteGrade[i]! }), metres: Math.max(10, Math.round(ahead / 10) * 10) } : null;
  });
  const r = useResource(Rally);
  return (
    <View class="flex-col items-center gap-2">
      <Show when={r()?.phase === 0}><Text part="count">{String(Math.max(1, Math.ceil((r()?.countdown ?? 3) - 0.5)))}</Text></Show>
      <Show when={r()?.phase === 1 && next() !== null}>
        <View part="note" class="flex-row items-baseline gap-3 px-5 py-2 whitespace-nowrap">
          <Text part="note-call" class="whitespace-nowrap">{next()?.call ?? ""}</Text>
          <Text part="note-metres" class="whitespace-nowrap">{`${next()?.metres ?? 0} m`}</Text>
        </View>
      </Show>
      <Show when={(r()?.splitShown ?? 0) > 0}><Text part="split">{t("hud.split", { n: r()?.split ?? 0, time: stopwatch(r()?.splitTime ?? 0) })}</Text></Show>
    </View>
  );
};

export const Dash = () => {
  const v = useRecord("truck", og.Vehicle);
  return <Gauge value={Math.abs(v()?.speed ?? 0) * 3.6} max={160} unit="km/h" label={t("hud.speed")} />;
};

export const Progress = () => {
  const done = useRead((world) => { const r = world.resource(Rally), c = course(world); return r.ok ? Math.max(0, Math.min(1, (r.value.along - START) / (c.finish - START))) : 0; });
  return (
    <View part="stage" class="w-64 h-2 overflow-hidden" label={t("hud.stage")}>
      <View part="stage-fill" class="h-full" style={{ width: `${(done() ?? 0) * 100}%` }} />
    </View>
  );
};
