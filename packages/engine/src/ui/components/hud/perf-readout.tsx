import { Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./perf-readout.en.strings.ts";
import { HudDivider, HudLabel, HudPlate } from "./hud-plate";

export interface PerfReadoutProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Frames per second; negative means unavailable, zero is a real reading. */
  fps?: number;
  /** Frame time in milliseconds; negative means unavailable. */
  frameMs?: number;
  /** Round-trip milliseconds; negative means unavailable. */
  ping?: number;
  /** Packet loss as a fraction, 0 to 1, written as a whole percent (above 1 reads 100%); negative means unavailable. */
  loss?: number;
  /** offline (the default, and any other value), connecting, online or degraded. The game supplies connection state and thresholds; the document samples no clocks or network. */
  status?: string;
}

/**
 * How the game is running and connected: frame rate, frame time, ping,
 * packet loss and the connection state, all supplied by the game.
 * A HUD plate: a lit dot and the connection state in
 * its tone's colour, the plate's edge lit to match, then four metrics —
 * frames, frame time, ping and packet loss — each its caption over its
 * large figure, split by hairlines, Unavailable where the game has no
 * reading. The game supplies every value and threshold; the document
 * samples no clocks or network. Read only.
 *
 * Also known as: fps counter, net graph, performance overlay, ping display, latency meter, connection status, debug stats.
 */
export function PerfReadout(props: PerfReadoutProps) {
  const status = () => props.status ?? "offline";
  const state = () => status() === "degraded" ? packClass("PerfReadout", "status", "degraded") : status() === "online" ? packClass("PerfReadout", "status", "online") : packClass("PerfReadout", "status", "offline");
  const tone = () => status() === "online" ? "ally" : status() === "degraded" ? "warn" : status() === "connecting" ? "accent" : "danger";
  const cell = (label: string, value: () => string) => (
    <View class="@Layout.content flex-col gap-y-0.5">
      <HudLabel>{label}</HudLabel>
      <Text class={`whitespace-nowrap ${packClass("PerfReadout", "value")}`}>{value()}</Text>
    </View>
  );
  return (
    <HudPlate variant="tactical" accent="start" tone={tone()} class={`max-w-full gap-y-2 ${props.class ?? ""}`} role="group" label={t("hud.perf-readout.name")}>
      <View class="flex-row items-center gap-x-2">
        <View class={`${packClass("PerfReadout", "dot")} ${state()}`} />
        <Text class={`${packClass("PerfReadout", "status")} ${state()}`} role="status">
          {status() === "online" ? t("hud.perf-readout.online") : status() === "connecting" ? t("hud.perf-readout.connecting") : status() === "degraded" ? t("hud.perf-readout.degraded") : t("hud.perf-readout.offline")}
        </Text>
      </View>
      <View class="flex-row flex-wrap items-stretch gap-x-4 gap-y-2">
        {cell(t("hud.perf-readout.fps"), () => (props.fps ?? -1) >= 0 ? formatNumber(props.fps ?? 0) : t("hud.perf-readout.unknown"))}
        <HudDivider />
        {cell(t("hud.perf-readout.frame"), () => (props.frameMs ?? -1) >= 0 ? t("hud.perf-readout.ms", { value: props.frameMs ?? 0 }) : t("hud.perf-readout.unknown"))}
        <HudDivider />
        {cell(t("hud.perf-readout.ping"), () => (props.ping ?? -1) >= 0 ? t("hud.perf-readout.ms", { value: props.ping ?? 0 }) : t("hud.perf-readout.unknown"))}
        <HudDivider />
        {cell(t("hud.perf-readout.loss"), () => (props.loss ?? -1) >= 0 ? `${formatNumber(Math.min(props.loss ?? 0, 1) * 100, { decimals: 0 })}%` : t("hud.perf-readout.unknown"))}
      </View>
    </HudPlate>
  );
}

export const fixtures: Record<string, Partial<PerfReadoutProps>> = {
  default: {"fps":60,"frameMs":16.7,"ping":42,"loss":0,"status":"online"},
  degraded: {"fps":24,"frameMs":41.7,"ping":240,"loss":0.12,"status":"degraded"},
  offline: {"fps":60,"frameMs":16.7,"ping":-1,"loss":-1,"status":"offline"},
  connecting: {"fps":-1,"frameMs":-1,"ping":-1,"loss":-1,"status":"connecting"},
  unknown: {"fps":-1,"frameMs":-1,"ping":-1,"loss":-1,"status":"offline"},
  zero: {"fps":0,"frameMs":0,"ping":0,"loss":0,"status":"online"},
};
