import { og, type World } from "@origingame/engine";
import { Image, Show, Text, View, t, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { Compass, HudRail, KeyHints, Minimap, Progress, Prompt, QuestTracker, Readout, SafeFrame, TouchButton, TouchLayout, TouchPause, type MapMarker } from "@origingame/engine/ui/controls";
import { ISLAND_SIZE } from "../lib/landmarks.ts";
import { EXPLORER_TUNING, Explorer } from "./explorer.ts";
import { Chart } from "./chart.ts";
import { Grotto } from "./grotto.ts";
import { furnishingStage } from "./village.ts";
import { Satchel } from "./relics.ts";
import { Expedition, Shrine, shrinePositions } from "./shrines.ts";
import { Vistas } from "./vistas.ts";
import { Skies } from "./weather.ts";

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
 * 0-FFI reactive exploration HUD, drawn as ink on the world: no plates behind its text, which the hud layer's
 * halo holds against sky and grass; only the compass rail, the minimap's ring and the key caps are surfaces.
 * - Compass rail with horizontal edge-fade mask, separated caret, and nearest shrine distance.
 * - Circular minimap with rotating explorer heading vector, quest tracker, satchel, and stamina gauge.
 * - A prompt for what the explorer faces (kindling a ready wayshrine, forcing a door, pulling a lever), with its hold progress.
 */
export function ExploreHud() {
  const viewport = useViewport();
  const touch = useRead((world) => og.input.device(world) === "touch");
  const narrow = () => viewport().width < 600;
  const explorer = useRecord("explorer", Explorer);
  const transform = useRecord("explorer", og.Transform);
  const expedition = useResource(Expedition);
  const grotto = useResource(Grotto);
  const skies = useResource(Skies);
  const satchel = useResource(Satchel);
  const chart = useResource(Chart);
  const vistas = useResource(Vistas);
  const interactor = useRecord("explorer", og.Interactor);
  const shrines = useRead(shrinePositions);
  const prompt = useRead(focusPrompt);
  const furnishing = useRead(furnishingStage);

  const headingRad = () => {
    const h = explorer()?.heading ?? 0;
    return ((h % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
  };

  // The shrines on the compass and the minimap: unfound ones in the warning colour, found ones green, kindled ones spent.
  const markers = (): MapMarker[] => (shrines() ?? []).map((s) => ({ id: s.id, x: s.x, z: s.z, tone: s.kindled ? "muted" : s.discovered ? "success" : "warn", pinned: true }));

  const nearestShrineDist = () => {
    const px = transform()?.position.x ?? 0;
    const pz = transform()?.position.z ?? 0;
    const far = (shrines() ?? []).filter((s) => !s.discovered).map((s) => Math.round(Math.hypot(s.x - px, s.z - pz)));
    return far.length === 0 ? null : Math.min(...far);
  };

  const staminaVal = () => Math.round(explorer()?.stamina ?? EXPLORER_TUNING.maxStamina);
  const staminaMax = () => Math.max(1, Math.round(explorer()?.maxStamina ?? EXPLORER_TUNING.maxStamina));

  const discoveredCount = () => expedition()?.discoveredCount ?? 0;
  const totalShrines = () => expedition()?.totalShrines ?? 3;
  const kindledCount = () => expedition()?.kindledCount ?? 0;
  const grottoDone = () => grotto()?.discovered ?? false;
  const weatherLabel = () => t(`world.weather.${skies()?.weatherKind ?? "fair"}`);

  return (
    <SafeFrame class="pointer-events-none">
      <Show when={!chart()?.open}>
      {/* Top-center: the compass, the nearest unfound shrine's distance under it */}
      <View class="absolute top-4 inset-x-0 flex-col items-center gap-y-1">
        <Compass class="max-w-[36%]" heading={headingRad()} x={transform()?.position.x} z={transform()?.position.z} markers={markers()} />
        {/* Live nearest shrine distance readout */}
        <Show when={nearestShrineDist() !== null}>
          <View class="flex-row items-center gap-x-1.5">
            <View class="w-1.5 h-1.5 rotate-45 bg-amber-300 border border-black/50" />
            <Text class="font-mono text-[11px] font-semibold text-white tabular-nums text-trim">
              {`${nearestShrineDist()}m`}
            </Text>
          </View>
        </Show>
      </View>

      </Show>
      {/* Unfold the full expedition log beside the chart. */}
      <Show when={chart()?.open || viewport().width >= 600}>
      <QuestTracker
        class={chart()?.open ? "absolute top-4 start-4 w-[40%] z-10" : "absolute top-5 start-5 w-[28%]"}
        currentOnly={!chart()?.open}
        titleClass="font-title text-base text-amber-100"
        heading={chart()?.open ? t("world.objectives") : undefined}
        quest={{
          title: t("world.quest.title"),
          objectives: [
            { id: "shrines", text: t("world.obj.shrines"), count: `${discoveredCount()} / ${totalShrines()}`, done: discoveredCount() >= totalShrines() },
            { id: "kindle", text: t("world.obj.kindle"), count: `${kindledCount()} / ${totalShrines()}`, done: kindledCount() >= totalShrines() },
            { id: "grotto", text: t("world.obj.grotto"), done: grottoDone(), optional: true },
          ],
        }}
      >
        <Show when={chart()?.open}>
          <Readout size="sm" label={t("world.relics")} value={satchel()?.relics ?? 0} />
          <Readout size="sm" label={t("world.shards")} value={satchel()?.shards ?? 0} />
        </Show>
      </QuestTracker>
      </Show>

      {/* Centre: the island chart, drawn from above by its og.CameraView, while it is open: the island whole, the shrines and the explorer on it */}
      <Show when={chart()?.open}>
        <View class={`absolute inset-0 flex-col items-center justify-center gap-y-3 bg-shade/80 ${narrow() ? "pt-[40%]" : "ps-[44%]"}`}>
          <Text role="heading" level={2} class="font-title text-xl tracking-[0.14em] uppercase text-amber-100">{t("world.title")}</Text>
          <Minimap
            class={touch() ? "size-[54vh] max-w-[48vw] max-h-[48vw]" : "size-[64vh] max-w-[49vw] max-h-[49vw]"}
            shape="square"
            label={t("world.hint.chart")}
            image={chart()?.texture ?? 0}
            bounds={[-ISLAND_SIZE / 2, -ISLAND_SIZE / 2, ISLAND_SIZE / 2, ISLAND_SIZE / 2]}
            x={transform()?.position.x ?? 0}
            z={transform()?.position.z ?? 0}
            heading={headingRad()}
            markers={markers()}
          />
          <Show when={!touch()} fallback={
            <View class="flex-row gap-x-2">
              <TouchButton action="weather" label={t("world.hint.weather")} class="w-20" />
              <TouchButton action="time" label={t("world.hint.time")} />
              <TouchButton action="chart" label={t("world.chart.close")} class="w-28" />
            </View>
          }>
            <KeyHints hints={[{ action: "chart", label: t("world.chart.close") }]} />
            <KeyHints class="absolute start-6 bottom-5" hints={[{ action: "weather", label: t("world.hint.weather") }, { action: "time", label: t("world.hint.time") }]} />
          </Show>
        </View>
      </Show>

      <Show when={!chart()?.open}>
      {/* Top-center: the village's furnishings' loading stage while they stream in */}
      <Show when={furnishing()}>
        <View class="absolute inset-x-0 top-20 flex-row justify-center">
          <Text class="font-sans text-xs uppercase tracking-wider text-amber-100">{t("world.furnishing")}</Text>
        </View>
      </Show>
      {/* Bottom-center: the prompt for what the explorer faces, its ring filling over a hold */}
      <Show when={!touch() && (vistas()?.shown ?? -1) < 0 && prompt() !== null}>
        <View class="absolute inset-x-0 bottom-24 flex-row justify-center">
          <Prompt
            action="use"
            label={t(prompt()?.label ?? "world.hint.use")}
            hold={(prompt()?.hold ?? 0) > 0 ? (interactor()?.progress ?? 0) / (prompt()?.hold ?? 1) : undefined}
            labelClass="uppercase tracking-wider"
          />
        </View>
      </Show>

      {/* Top-end: circular minimap, weather and time under it */}
      <View class="absolute top-5 end-5 flex-col items-center gap-y-2">
        <View class="relative items-center justify-center">
          <Minimap
            class={viewport().height < 540 || narrow() ? "size-24" : "size-36"}
            image={chart()?.texture ?? 0}
            bounds={[-ISLAND_SIZE / 2, -ISLAND_SIZE / 2, ISLAND_SIZE / 2, ISLAND_SIZE / 2]}
            x={transform()?.position.x ?? 0}
            z={transform()?.position.z ?? 0}
            heading={headingRad()}
            markers={markers()}
          />
          {/* Crisp North bezel medallion */}
          <View class="absolute -top-1.5">
            <Text class="font-title text-[9px] font-bold text-cyan-200 leading-none text-trim">N</Text>
          </View>
        </View>

        <View class="flex-row items-center gap-x-2">
          <Text class="font-sans text-[11px] font-semibold tracking-wider uppercase text-cyan-100 text-trim">
            {weatherLabel()}
          </Text>
          <View class="w-1 h-1 rounded-full bg-white/70 shadow-plate" />
          <Text class="font-mono text-xs font-semibold text-white tabular-nums text-trim">
            {formatClock(skies()?.hour ?? 10.5)}
          </Text>
        </View>
      </View>

      {/* Bottom-start: explorer portrait & stamina gauge */}
      <HudRail edge="bottom" class={touch() ? "bottom-40" : ""} endMinWidth={480} end={() => !touch() && (
        <KeyHints class="justify-end" variant="badge" hints={[
          { action: "sprint", label: t("world.hint.sprint") },
          { action: "jump", label: t("world.hint.jump") },
          { action: "chart", label: t("world.hint.chart") },
        ]} />
      )}>
      <View class="w-52 flex-row items-center gap-x-3">
        <Image
          src="base/ui/explorer-portrait"
          class="w-10 h-10 rounded-full border border-white/70 object-cover flex-none shadow-plate"
        />
        <View class="flex-1 min-w-0 flex-col gap-y-1.5">
          <View class="flex-row items-center justify-between gap-x-2">
            <Text class="font-sans text-[11px] font-semibold tracking-wider uppercase text-white">
              {t("world.stamina")}
            </Text>
            <Show when={explorer()?.gliding}>
              <View>
                <Text class="font-sans text-[10px] font-semibold uppercase tracking-wider text-amber-200 text-trim">{t("world.gliding")}</Text>
              </View>
            </Show>
            <Show when={!explorer()?.gliding && explorer()?.sprinting}>
              <View>
                <Text class="font-sans text-[10px] font-semibold uppercase tracking-wider text-cyan-200 text-trim">{t("world.sprinting")}</Text>
              </View>
            </Show>
          </View>
          <Progress
            value={staminaVal()}
            max={staminaMax()}
            size="sm"
            label={t("world.stamina")}
            class="w-full h-1.5 bg-black/50 border border-white/25 shadow-plate"
            fillClass="bg-gradient-to-r from-cyan-400 to-emerald-300"
          />
        </View>
      </View>

      </HudRail>
      <TouchLayout move="move" look="look">
        <View class="flex-row gap-x-2">
          <TouchButton action="chart" label={t("world.hint.chart")} />
          <TouchButton action="use" label={t(prompt()?.label ?? "world.hint.use")} class="w-28">
            <Text class="text-xs text-fg-strong font-bold">{t(prompt()?.label ?? "world.hint.use")}</Text>
            <Show when={(prompt()?.hold ?? 0) > 0}>
              <Progress class="w-20 h-1" value={interactor()?.progress ?? 0} max={prompt()?.hold} />
            </Show>
          </TouchButton>
        </View>
        <View class="flex-row gap-x-2">
          <TouchButton action="sprint" label={t("world.hint.sprint")} />
          <TouchButton action="jump" label={t("world.hint.jump")} class="w-28" />
        </View>
      </TouchLayout>
      </Show>
      <TouchPause label={t("shell.pause")} class={`absolute top-5 ${chart()?.open ? "end-5" : viewport().width < 600 ? "start-5" : viewport().height < 540 ? "end-32" : "end-44"}`} />
    </SafeFrame>
  );
}
