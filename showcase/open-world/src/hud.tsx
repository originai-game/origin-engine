import { og, type World } from "@origingame/engine";
import { Image, Show, Text, View, t, useRead, useRecord, useResource } from "@origingame/engine/ui";
import { Compass, KeyHints, Minimap, Progress, Prompt, QuestTracker, Readout, SafeFrame, type MapMarker } from "@origingame/engine/ui/controls";
import { ISLAND_SIZE } from "../lib/grotto.ts";
import { EXPLORER_TUNING, Explorer } from "./explorer.ts";
import { Chart } from "./chart.ts";
import { Grotto } from "./grotto.ts";
import { furnishingStage } from "./village.ts";
import { Satchel } from "./relics.ts";
import { Expedition, Shrine, shrinePositions } from "./shrines.ts";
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
        <Compass class="max-w-[44%]" heading={headingRad()} x={transform()?.position.x} z={transform()?.position.z} markers={markers()} />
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

      {/* Top-start: the expedition's objectives, the satchel's counts under them */}
      <QuestTracker
        class="absolute top-6 start-7"
        heading={t("world.objectives")}
        quest={{
          title: t("world.quest.title"),
          objectives: [
            { id: "shrines", text: t("world.obj.shrines"), count: `${discoveredCount()} / ${totalShrines()}`, done: discoveredCount() >= totalShrines() },
            { id: "kindle", text: t("world.obj.kindle"), count: `${kindledCount()} / ${totalShrines()}`, done: kindledCount() >= totalShrines() },
            { id: "grotto", text: t("world.obj.grotto"), done: grottoDone(), optional: true },
          ],
        }}
      >
        <Readout size="sm" label={t("world.relics")} value={satchel()?.relics ?? 0} />
        <Readout size="sm" label={t("world.shards")} value={satchel()?.shards ?? 0} />
      </QuestTracker>
      </Show>

      {/* Centre: the island chart, drawn from above by its og.CameraView, while it is open: the island whole, the shrines and the explorer on it */}
      <Show when={chart()?.open}>
        <View class="absolute inset-0 flex-col items-center justify-center gap-y-4 bg-shade/55">
          <View class="flex-col items-center gap-y-2">
            <Text class="text-xs font-semibold tracking-[0.26em] uppercase text-accent-ink">{t("world.hint.chart")}</Text>
            <Text role="heading" level={2} class="text-3xl leading-none font-bold tracking-[0.06em] uppercase text-fg-strong">{t("world.title")}</Text>
          </View>
          <Minimap
            class="size-[62vh]"
            shape="square"
            label={t("world.hint.chart")}
            image={chart()?.texture ?? 0}
            bounds={[-ISLAND_SIZE / 2, -ISLAND_SIZE / 2, ISLAND_SIZE / 2, ISLAND_SIZE / 2]}
            x={transform()?.position.x ?? 0}
            z={transform()?.position.z ?? 0}
            heading={headingRad()}
            markers={markers()}
          />
          <KeyHints hints={[{ action: "chart", label: t("world.chart.close") }]} />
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
      <Show when={prompt() !== null}>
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
      <View class="absolute top-5 end-6 flex-col items-center gap-y-2">
        <View class="relative items-center justify-center">
          <Minimap
            image={chart()?.texture ?? 0}
            bounds={[-ISLAND_SIZE / 2, -ISLAND_SIZE / 2, ISLAND_SIZE / 2, ISLAND_SIZE / 2]}
            x={transform()?.position.x ?? 0}
            z={transform()?.position.z ?? 0}
            heading={headingRad()}
            markers={markers()}
          />
          {/* Crisp North bezel medallion */}
          <View class="absolute -top-1.5 px-1.5 py-0.5 rounded-full bg-[#08141e]/92 border border-cyan-200/40 shadow-plate">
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
      <View class="absolute bottom-7 start-7 w-60 flex-row items-center gap-x-3">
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

      {/* Bottom-end: exploration key hints, a cap and its word each */}
      <KeyHints
        class="absolute bottom-7 end-7"
        labelClass="font-semibold uppercase tracking-wider text-fg"
        hints={[
          { action: "sprint", label: t("world.hint.sprint") },
          { action: "jump", label: t("world.hint.jump") },
          { action: "use", label: t("world.hint.use") },
          { action: "chart", label: t("world.hint.chart") },
          { action: "weather", label: t("world.hint.weather") },
          { action: "time", label: t("world.hint.time") },
        ]}
      />
      </Show>
    </SafeFrame>
  );
}
