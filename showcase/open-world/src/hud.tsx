import { og, type World } from "@origingame/engine";
import { For, Icon, Image, Path, Show, Text, View, t, useRead, useRecord, useResource } from "@origingame/engine/ui";
import { InputGlyph, Progress, SafeFrame } from "@origingame/engine/ui/controls";
import { ISLAND_SIZE } from "../lib/grotto.ts";
import { EXPLORER_TUNING, Explorer } from "./explorer.ts";
import { Chart } from "./chart.ts";
import { Grotto } from "./grotto.ts";
import { furnishingStage } from "./village.ts";
import { Satchel } from "./relics.ts";
import { Expedition, Shrine, shrinePositions } from "./shrines.ts";
import { Skies } from "./weather.ts";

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
  return Math.max(10, Math.min(90, (v / ISLAND_SIZE + 0.5) * 100));
}

function formatClock(hour: number): string {
  const h = Math.floor(((hour % 24) + 24) % 24);
  const m = Math.floor((hour - Math.floor(hour)) * 60);
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}

/** What the explorer is about to use: its prompt's label and the ticks use must be held on it (0: a press). */
function focusPrompt(world: World): { label: string; hold: number } | null {
  const explorer = world.find("explorer");
  const me = explorer === null ? null : world.get(explorer, og.Interactor);
  if (!me?.ok || me.value.focus === 0) return null;
  const target = world.get(me.value.focus, og.Interactable);
  const hold = target.ok ? target.value.holdTicks : 0;
  const label = world.get(me.value.focus, Shrine).ok ? "world.kindle" : me.value.focus === world.find("barrow") ? "world.dig" : hold > 0 ? "world.hold" : "world.hint.use";
  return { label, hold };
}

/**
 * 0-FFI reactive exploration HUD:
 * - Coastal sea-glass compass ribbon with horizontal edge-fade mask, separated caret, and nearest shrine distance.
 * - Circular beveled glass minimap with rotating explorer heading vector, quest tracker, satchel, and stamina gauge.
 * - A prompt for what the explorer faces (kindling a ready wayshrine, forcing a door, pulling a lever), with its hold progress.
 */
export function ExploreHud() {
  const explorer = useRecord("explorer", Explorer);
  const transform = useRecord("explorer", og.Transform);
  const expedition = useResource(Expedition);
  const grotto = useResource(Grotto);
  const skies = useResource(Skies);
  const satchel = useResource(Satchel);
  const chart = useResource(Chart);
  const interactor = useRecord("explorer", og.Interactor);
  const shrines = useRead(shrinePositions);
  const prompt = useRead(focusPrompt);
  const furnishing = useRead(furnishingStage);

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
    const out: Array<{ id: string; pct: number; discovered: boolean; kindled: boolean; dist: number }> = [];
    for (const s of shrines() ?? []) {
      const dx = s.x - px;
      const dz = s.z - pz;
      const dist = Math.round(Math.hypot(dx, dz));
      const bearing = ((Math.atan2(dx, -dz) % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
      const delta = wrapDelta(bearing - h);
      const pct = Math.max(8, Math.min(92, 50 + (delta / (Math.PI * 0.52)) * 46));
      out.push({ id: s.id, pct, discovered: s.discovered, kindled: s.kindled, dist });
    }
    return out;
  };

  const nearestShrineDist = () => {
    const remaining = compassShrines().filter((s) => !s.discovered);
    if (remaining.length === 0) return null;
    return Math.min(...remaining.map((s) => s.dist));
  };

  const playerMapX = () => toMapPct(transform()?.position.x ?? 0);
  const playerMapY = () => toMapPct(transform()?.position.z ?? 0);

  const staminaVal = () => Math.round(explorer()?.stamina ?? EXPLORER_TUNING.maxStamina);
  const staminaMax = () => Math.max(1, Math.round(explorer()?.maxStamina ?? EXPLORER_TUNING.maxStamina));
  const staminaPct = () => Math.max(0, Math.min(100, (staminaVal() / staminaMax()) * 100));

  const discoveredCount = () => expedition()?.discoveredCount ?? 0;
  const totalShrines = () => expedition()?.totalShrines ?? 3;
  const kindledCount = () => expedition()?.kindledCount ?? 0;
  const grottoDone = () => grotto()?.discovered ?? false;
  const holdPct = () => Math.min(100, ((interactor()?.progress ?? 0) / Math.max(1, prompt()?.hold ?? 1)) * 100);
  const weatherLabel = () => t(`world.weather.${skies()?.weatherKind ?? "fair"}`);

  return (
    <SafeFrame class="pointer-events-none">
      {/* Top-center: Coastal Sea-Glass Compass Ribbon with above-bar caret & edge-fade mask */}
      <View class="absolute top-4 start-1/2 -translate-x-1/2 rtl:translate-x-1/2 w-pane-sm max-w-[44%] flex-col items-center gap-y-1">
        {/* Crisp center heading caret perched cleanly ABOVE the bar — zero overlap with cardinals */}
        <View class="w-2 h-2 rotate-45 bg-cyan-300 border border-white/60 shadow-plate -mb-1.5" />
        <View class="w-full h-10 relative overflow-hidden rounded-full backdrop-blur-md backdrop-saturate-150 bg-[#08141e]/74 border border-white/18 border-t-cyan-200/38 surface-ticks surface-rim shadow-panel">
          <View class="absolute inset-0 mask-[linear-gradient(90deg,transparent,black_14%,black_86%,transparent)]">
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
                        ? "font-title text-xs font-bold tracking-wider text-sky-50 text-shadow-sm"
                        : "font-mono text-[10px] text-sky-200/70"
                    }
                  >
                    {c().label}
                  </Text>
                </View>
              )}
            </For>
            {/* Shrine waypoint diamonds along lower rail */}
            <For each={compassShrines()} key={(s) => s.id}>
              {(s) => (
                <View
                  class="absolute bottom-1.5 -translate-x-1/2 flex-row items-center"
                  style={{ left: `${s().pct}%` }}
                >
                  <View
                    class={`w-2 h-2 rotate-45 border border-black/50 ${
                      s().kindled ? "bg-orange-400" : s().discovered ? "bg-emerald-400" : "bg-amber-300"
                    }`}
                  />
                </View>
              )}
            </For>
          </View>
        </View>
        {/* Live nearest shrine distance readout */}
        <Show when={nearestShrineDist() !== null}>
          <View class="flex-row items-center gap-x-1.5 px-2.5 py-0.5 rounded-full backdrop-blur-sm bg-[#08141e]/68 border border-white/14">
            <View class="w-1.5 h-1.5 rotate-45 bg-amber-300" />
            <Text class="font-mono text-[10px] font-semibold text-sky-100/90 tabular-nums text-trim">
              {`${nearestShrineDist()}m`}
            </Text>
          </View>
        </Show>
      </View>

      {/* Top-start: Coastal Sea-Glass Quest Tracker */}
      <View class="absolute top-5 start-6 w-pane-xs flex-col gap-y-2 backdrop-blur-md backdrop-saturate-150 bg-[#08141e]/76 border border-white/15 border-s-2 border-s-cyan-300/90 border-t-white/25 surface-rim rounded-md px-3.5 py-3 shadow-panel">
        <View class="flex-row items-center justify-between gap-x-2">
          <Text class="font-title text-[10px] tracking-[0.2em] uppercase text-cyan-300/95">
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
            <Show
              when={discoveredCount() >= totalShrines()}
              fallback={<View class="w-2 h-2 rotate-45 bg-amber-300 flex-none" />}
            >
              <Icon name="check" class="size-3.5 text-emerald-400 flex-none" />
            </Show>
            <Text class="flex-1 min-w-0 font-sans text-xs text-sky-100/90 text-start">
              {t("world.obj.shrines")}
            </Text>
          </View>
          <View class="flex-row items-center gap-x-2">
            <Show
              when={kindledCount() >= totalShrines()}
              fallback={<View class="w-2 h-2 rotate-45 bg-amber-300/60 flex-none" />}
            >
              <Icon name="check" class="size-3.5 text-emerald-400 flex-none" />
            </Show>
            <Text class="flex-1 min-w-0 font-sans text-xs text-sky-100/90 text-start">
              {t("world.obj.kindle")}
            </Text>
            <Text class="font-mono text-[10px] text-cyan-200 tabular-nums">{`${kindledCount()}/${totalShrines()}`}</Text>
          </View>
          <View class="flex-row items-center gap-x-2">
            <Show
              when={grottoDone()}
              fallback={<View class="w-2 h-2 rotate-45 border border-cyan-300/60 bg-cyan-400/20 flex-none" />}
            >
              <Icon name="check" class="size-3.5 text-emerald-400 flex-none" />
            </Show>
            <Text class="flex-1 min-w-0 font-sans text-xs text-sky-100/80 text-start">
              {t("world.obj.grotto")}
            </Text>
          </View>
        </View>
        <View class="flex-row items-center justify-between gap-x-2 pt-1 border-t border-white/10">
          <Text class="font-sans text-[10px] tracking-wider uppercase text-sky-200/80">{t("world.satchel")}</Text>
          <Text class="font-mono text-[10px] text-cyan-200 tabular-nums">{`${satchel()?.relics ?? 0} · ${satchel()?.shards ?? 0}`}</Text>
        </View>
      </View>

      {/* Centre: the island chart, drawn from above by its og.CameraView, while it is open */}
      <Show when={chart()?.open}>
        <View class="absolute inset-0 items-center justify-center">
          <View class="w-[62vh] h-[62vh] rounded-xl overflow-hidden border-2 border-white/30 bg-[#08131b] shadow-float">
            <Image src={chart()?.texture ?? 0} class="w-full h-full object-cover" />
          </View>
        </View>
      </Show>

      {/* Top-center: the village's furnishings' loading stage while they stream in */}
      <Show when={furnishing()}>
        <View class="absolute top-4 left-1/2 -translate-x-1/2 rounded bg-black/50 px-3 py-1">
          <Text class="font-sans text-xs uppercase tracking-wider text-amber-100">{t("world.furnishing")}</Text>
        </View>
      </Show>
      {/* Bottom-center: the prompt for what the explorer faces, with a hold's progress */}
      <Show when={prompt() !== null}>
        <View class="absolute bottom-24 start-1/2 -translate-x-1/2 rtl:translate-x-1/2 w-pane-xs flex-col items-center gap-y-1.5 px-3 py-2 rounded-lg backdrop-blur-md bg-[#08141e]/78 border border-amber-300/50 shadow-panel">
          <View class="flex-row items-center gap-x-2">
            <InputGlyph action="use" size="sm" />
            <Text class="font-sans text-xs font-semibold uppercase tracking-wider text-amber-100">{t(prompt()?.label ?? "world.hint.use")}</Text>
          </View>
          <Show when={(prompt()?.hold ?? 0) > 0}>
            <Progress value={holdPct()} size="sm" label={t(prompt()?.label ?? "world.hint.use")} class="w-full h-1.5 bg-black/55" fillClass="bg-amber-300" />
          </Show>
        </View>
      </Show>

      {/* Top-end: Circular Beveled Glass Minimap + Weather/Time Pill */}
      <View class="absolute top-5 end-6 flex-col items-center gap-y-2">
        <View class="relative items-center justify-center">
          <View class="w-36 h-36 rounded-full overflow-hidden border-2 border-white/28 bg-[#08131b] surface-rim shadow-float relative">
            <Image src={chart()?.texture ?? 0} class="absolute inset-0 w-full h-full object-cover opacity-90" />
            <View class="absolute inset-1 rounded-full border border-cyan-200/20" />
            {/* Shrine markers */}
            <For each={shrines() ?? []} key={(s) => s.id}>
              {(s) => (
                <View
                  class={`absolute w-2.5 h-2.5 -translate-x-1/2 -translate-y-1/2 rotate-45 border border-black/75 ${
                    s().kindled ? "bg-orange-400" : s().discovered ? "bg-emerald-400" : "bg-amber-300"
                  }`}
                  style={{ left: `${toMapPct(s().x)}%`, top: `${toMapPct(s().z)}%` }}
                />
              )}
            </For>
            {/* Rotating directional explorer chevron */}
            <View
              class="absolute w-4 h-4 -translate-x-1/2 -translate-y-1/2 items-center justify-center"
              style={{ left: `${playerMapX()}%`, top: `${playerMapY()}%` }}
              rotateRad={headingRad()}
            >
              <Path
                d="M 6 0.5 L 11 11 L 6 8.2 L 1 11 Z"
                viewBox={[12, 12]}
                class="w-3.5 h-3.5 fill-cyan-300 stroke-white stroke-[1.2]"
              />
            </View>
          </View>
          {/* Crisp North bezel medallion */}
          <View class="absolute -top-1.5 px-1.5 py-0.5 rounded-full bg-[#08141e]/92 border border-cyan-200/40 shadow-plate">
            <Text class="font-title text-[9px] font-bold text-cyan-200 leading-none text-trim">N</Text>
          </View>
        </View>

        <View class="flex-row items-center gap-x-2 backdrop-blur-md backdrop-saturate-150 bg-[#08141e]/78 border border-white/16 border-t-white/28 surface-rim rounded-full px-3 py-1 shadow-panel">
          <Text class="font-sans text-[11px] font-semibold tracking-wider uppercase text-cyan-200 text-trim">
            {weatherLabel()}
          </Text>
          <View class="w-1 h-1 rounded-full bg-white/35" />
          <Text class="font-mono text-xs font-semibold text-sky-50 tabular-nums text-trim">
            {formatClock(skies()?.hour ?? 10.5)}
          </Text>
        </View>
      </View>

      {/* Bottom-start: Explorer Portrait & Stamina Gauge */}
      <View class="absolute bottom-6 start-6 w-pane-xs flex-row items-center gap-x-3 backdrop-blur-md backdrop-saturate-150 bg-[#08141e]/78 border border-white/16 border-t-white/28 surface-rim rounded-lg px-3.5 py-2.5 shadow-panel">
        <Image
          src="base/ui/explorer-portrait"
          class="w-11 h-11 rounded-full border border-cyan-300/55 object-cover flex-none shadow-plate"
        />
        <View class="flex-1 min-w-0 flex-col gap-y-1.5">
          <View class="flex-row items-center justify-between gap-x-2">
            <Text class="font-sans text-xs font-semibold tracking-wider uppercase text-sky-100/95">
              {t("world.stamina")}
            </Text>
            <Show when={explorer()?.gliding}>
              <View class="px-1.5 py-0.5 rounded-full bg-amber-400/20 border border-amber-300/55">
                <Text class="font-sans text-[10px] font-semibold uppercase text-amber-200 text-trim">{t("world.gliding")}</Text>
              </View>
            </Show>
            <Show when={!explorer()?.gliding && explorer()?.sprinting}>
              <View class="px-1.5 py-0.5 rounded-full bg-cyan-400/20 border border-cyan-300/55">
                <Text class="font-sans text-[10px] font-semibold uppercase text-cyan-200 text-trim">{t("world.sprinting")}</Text>
              </View>
            </Show>
          </View>
          <Progress
            value={staminaPct()}
            size="sm"
            label={t("world.stamina")}
            class="w-full h-2 bg-black/55 border border-white/15"
            fillClass="bg-gradient-to-r from-cyan-400 to-emerald-300"
          />
        </View>
      </View>

      {/* Bottom-end: Exploration Key Hints */}
      <View class="absolute bottom-6 end-6 flex-row items-center gap-x-2">
        {[
          { action: "sprint", label: t("world.hint.sprint") },
          { action: "jump", label: t("world.hint.jump") },
          { action: "use", label: t("world.hint.use") },
          { action: "chart", label: t("world.hint.chart") },
          { action: "weather", label: t("world.hint.weather") },
          { action: "time", label: t("world.hint.time") },
        ].map((h) => (
          <View class="flex-row items-center gap-x-1.5 px-2.5 py-1 rounded-full backdrop-blur-md bg-[#08141e]/72 border border-white/15 surface-rim">
            <InputGlyph action={h.action} size="sm" />
            <Text class="font-sans text-[11px] font-medium tracking-wider uppercase text-sky-100/90 text-shadow-sm">{h.label}</Text>
          </View>
        ))}
      </View>
    </SafeFrame>
  );
}
