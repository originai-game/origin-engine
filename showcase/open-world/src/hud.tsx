import { og } from "@origingame/engine";
import { For, Image, Show, Text, View, t, useRead, useRecord, useResource } from "@origingame/engine/ui";
import { InputGlyph, SafeFrame } from "@origingame/engine/ui/controls";
import { ISLAND_SIZE } from "../lib/grotto.ts";
import { EXPLORER_TUNING, Expedition, Explorer } from "./state.ts";
import { shrinePositions } from "./world.ts";

const CARDINALS: ReadonlyArray<{ label: string; rad: number; major: boolean }> = [
  { label: "N", rad: 0, major: true },
  { label: "NE", rad: Math.PI * 0.25, major: false },
  { label: "E", rad: Math.PI * 0.5, major: true },
  { label: "SE", rad: Math.PI * 0.75, major: false },
  { label: "S", rad: Math.PI, major: true },
  { label: "SW", rad: Math.PI * 1.25, major: false },
  { label: "W", rad: Math.PI * 1.5, major: true },
  { label: "NW", rad: Math.PI * 1.75, major: false },
];

function wrapDelta(rad: number): number {
  let d = ((rad + Math.PI) % (Math.PI * 2) + Math.PI * 2) % (Math.PI * 2) - Math.PI;
  if (d < -Math.PI) d += Math.PI * 2;
  return d;
}

function toMapPct(v: number): number {
  return Math.max(6, Math.min(94, (v / ISLAND_SIZE + 0.5) * 100));
}

function formatClock(hour: number): string {
  const h = Math.floor(((hour % 24) + 24) % 24);
  const m = Math.floor((hour - Math.floor(hour)) * 60);
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}

/**
 * 0-FFI reactive exploration HUD:
 * - Minimalist translucent compass ribbon with guaranteed non-overlapping cardinals & shrine pips.
 * - Framed island minimap with live explorer & shrine markers, quest strip, and stamina bar.
 */
export function ExploreHud() {
  const explorer = useRecord("explorer", Explorer);
  const transform = useRecord("explorer", og.Transform);
  const expedition = useResource(Expedition);
  const shrines = useRead(shrinePositions);

  const headingRad = () => {
    const h = explorer()?.heading ?? 0;
    return ((h % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
  };

  const visibleCardinals = () => {
    const h = headingRad();
    const out: Array<{ label: string; pct: number; major: boolean }> = [];
    for (const c of CARDINALS) {
      const delta = wrapDelta(c.rad - h);
      if (Math.abs(delta) <= Math.PI * 0.52) {
        out.push({ label: c.label, pct: 50 + (delta / (Math.PI * 0.52)) * 46, major: c.major });
      }
    }
    return out;
  };

  const compassShrines = () => {
    const h = headingRad();
    const px = transform()?.position.x ?? 0;
    const pz = transform()?.position.z ?? 0;
    const out: Array<{ id: string; pct: number; discovered: boolean; dist: number }> = [];
    for (const s of shrines() ?? []) {
      const dx = s.x - px;
      const dz = s.z - pz;
      const dist = Math.round(Math.hypot(dx, dz));
      const bearing = ((Math.atan2(dx, -dz) % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
      const delta = wrapDelta(bearing - h);
      const pct = Math.max(6, Math.min(94, 50 + (delta / (Math.PI * 0.52)) * 46));
      out.push({ id: s.id, pct, discovered: s.discovered, dist });
    }
    return out;
  };

  const playerMapX = () => toMapPct(transform()?.position.x ?? 0);
  const playerMapY = () => toMapPct(transform()?.position.z ?? 0);

  const staminaVal = () => Math.round(explorer()?.stamina ?? EXPLORER_TUNING.maxStamina);
  const staminaMax = () => Math.max(1, Math.round(explorer()?.maxStamina ?? EXPLORER_TUNING.maxStamina));
  const staminaPct = () => Math.max(0, Math.min(100, (staminaVal() / staminaMax()) * 100));

  const discoveredCount = () => expedition()?.discoveredCount ?? 0;
  const totalShrines = () => expedition()?.totalShrines ?? 3;
  const grottoDone = () => expedition()?.grottoDiscovered ?? false;
  const weatherLabel = () => t(`world.weather.${expedition()?.weatherKind ?? "fair"}`);

  return (
    <SafeFrame class="pointer-events-none">
      {/* Top-center: Minimalist Compass Ribbon with separated cardinal row and shrine pip track */}
      <View class="absolute top-5 start-1/2 -translate-x-1/2 w-pane-sm max-w-[46%] flex-col items-center gap-y-1">
        <View class="w-full h-10 relative overflow-hidden rounded-full backdrop-blur-md bg-[#0a141c]/72 border border-white/15 shadow-plate">
          {/* Center hairline caret */}
          <View class="absolute top-0 start-1/2 -translate-x-1/2 w-0.5 h-2.5 bg-cyan-300" />
          {/* Cardinal labels */}
          <For each={visibleCardinals()} key={(c) => c.label}>
            {(c) => (
              <View
                class="absolute top-1.5 -translate-x-1/2 items-center"
                style={{ left: `${c().pct}%` }}
              >
                <Text
                  class={
                    c().major
                      ? "font-title text-xs font-bold tracking-wider text-sky-50"
                      : "font-mono text-[10px] text-sky-200/65"
                  }
                >
                  {c().label}
                </Text>
              </View>
            )}
          </For>
          {/* Shrine waypoint diamonds along lower rail (zero overlap with cardinals) */}
          <For each={compassShrines()} key={(s) => s.id}>
            {(s) => (
              <View
                class="absolute bottom-1.5 -translate-x-1/2 flex-row items-center gap-x-1"
                style={{ left: `${s().pct}%` }}
              >
                <View
                  class={`w-2 h-2 rotate-45 ${
                    s().discovered ? "bg-emerald-400" : "bg-amber-300"
                  }`}
                />
              </View>
            )}
          </For>
        </View>
      </View>

      {/* Top-start: Minimalist Quest Tracker */}
      <View class="absolute top-5 start-6 w-pane-xs flex-col gap-y-2 backdrop-blur-md bg-[#0a141c]/72 border border-white/12 border-s-2 border-s-cyan-400/85 rounded-sm px-3.5 py-3 shadow-float">
        <View class="flex-row items-center justify-between gap-x-2">
          <Text class="font-title text-[10px] tracking-[0.2em] uppercase text-cyan-300/90">
            {t("world.objectives")}
          </Text>
          <Text class="font-mono text-xs font-semibold text-cyan-200 tabular-nums">
            {`${discoveredCount()} / ${totalShrines()}`}
          </Text>
        </View>
        <Text class="font-sans text-sm font-semibold text-sky-50 text-start">
          {t("world.quest.title")}
        </Text>
        <View class="flex-col gap-y-1.5 pt-0.5">
          <View class="flex-row items-center gap-x-2">
            <View class={`w-2 h-2 rounded-full flex-none ${discoveredCount() >= totalShrines() ? "bg-emerald-400" : "bg-amber-300"}`} />
            <Text class="flex-1 min-w-0 font-sans text-xs text-sky-100/85 text-start">
              {t("world.obj.shrines")}
            </Text>
          </View>
          <View class="flex-row items-center gap-x-2">
            <View class={`w-2 h-2 rounded-full flex-none ${grottoDone() ? "bg-emerald-400" : "bg-sky-300/45"}`} />
            <Text class="flex-1 min-w-0 font-sans text-xs text-sky-100/75 text-start">
              {t("world.obj.grotto")}
            </Text>
          </View>
        </View>
      </View>

      {/* Top-end: Framed Island Minimap + Weather/Time Pill */}
      <View class="absolute top-5 end-6 flex-col items-end gap-y-2">
        <View class="w-36 h-36 rounded-lg overflow-hidden border border-white/25 bg-[#08131b] shadow-float relative">
          <Image src="base/ui/island-map" class="absolute inset-0 w-full h-full object-cover opacity-90" />
          <View class="absolute inset-0 border border-cyan-200/15 rounded-lg" />
          {/* Shrine markers */}
          <For each={shrines() ?? []} key={(s) => s.id}>
            {(s) => (
              <View
                class={`absolute w-2.5 h-2.5 -translate-x-1/2 -translate-y-1/2 rotate-45 border border-black/70 ${
                  s().discovered ? "bg-emerald-400" : "bg-amber-300"
                }`}
                style={{ left: `${toMapPct(s().x)}%`, top: `${toMapPct(s().z)}%` }}
              />
            )}
          </For>
          {/* Explorer marker */}
          <View
            class="absolute w-3 h-3 -translate-x-1/2 -translate-y-1/2 rounded-full bg-cyan-300 border-2 border-white shadow-plate"
            style={{ left: `${playerMapX()}%`, top: `${playerMapY()}%` }}
          />
        </View>

        <View class="flex-row items-center gap-x-2 backdrop-blur-md bg-[#0a141c]/75 border border-white/15 rounded-full px-3 py-1 shadow-plate">
          <Text class="font-sans text-[11px] font-semibold tracking-wider uppercase text-cyan-200">
            {weatherLabel()}
          </Text>
          <View class="w-1 h-1 rounded-full bg-white/35" />
          <Text class="font-mono text-xs font-semibold text-sky-50 tabular-nums">
            {formatClock(expedition()?.hour ?? 10.5)}
          </Text>
        </View>
      </View>

      {/* Bottom-start: Explorer Portrait & Stamina Gauge */}
      <View class="absolute bottom-6 start-6 w-pane-xs flex-row items-center gap-x-3 backdrop-blur-md bg-[#0a141c]/78 border border-white/15 rounded-sm px-3.5 py-2.5 shadow-float">
        <Image
          src="base/ui/explorer-portrait"
          class="w-11 h-11 rounded-full border border-cyan-300/50 object-cover flex-none"
        />
        <View class="flex-1 min-w-0 flex-col gap-y-1.5">
          <View class="flex-row items-center justify-between gap-x-2">
            <Text class="font-sans text-xs font-semibold tracking-wider uppercase text-sky-100/90">
              {t("world.stamina")}
            </Text>
            <Show when={explorer()?.gliding}>
              <View class="px-1.5 py-0.5 rounded-xs bg-amber-400/20 border border-amber-300/50">
                <Text class="font-sans text-[10px] font-semibold uppercase text-amber-200">{t("world.gliding")}</Text>
              </View>
            </Show>
            <Show when={!explorer()?.gliding && explorer()?.sprinting}>
              <View class="px-1.5 py-0.5 rounded-xs bg-cyan-400/20 border border-cyan-300/50">
                <Text class="font-sans text-[10px] font-semibold uppercase text-cyan-200">{t("world.sprinting")}</Text>
              </View>
            </Show>
          </View>
          <View class="w-full h-2 bg-black/55 border border-white/15 rounded-full overflow-hidden">
            <View
              class="h-full bg-gradient-to-r from-cyan-500 to-emerald-300"
              style={{ width: `${staminaPct()}%` }}
            />
          </View>
        </View>
      </View>

      {/* Bottom-end: Exploration Key Hints */}
      <View class="absolute bottom-6 end-6 flex-row items-center gap-x-2.5">
        {[
          { action: "sprint", label: t("world.hint.sprint") },
          { action: "jump", label: t("world.hint.jump") },
          { action: "weather", label: t("world.hint.weather") },
          { action: "time", label: t("world.hint.time") },
        ].map((h) => (
          <View class="flex-row items-center gap-x-1.5 px-2.5 py-1 rounded-sm backdrop-blur-sm bg-[#0a141c]/68 border border-white/12">
            <InputGlyph action={h.action} size="sm" />
            <Text class="font-sans text-[11px] tracking-wider uppercase text-sky-100/85">{h.label}</Text>
          </View>
        ))}
      </View>
    </SafeFrame>
  );
}
