import { og } from "@origingame/engine";
import { Show, Text, View, t, useRead, useRecord, useResource } from "@origingame/engine/ui";
import { Badge, HudDock } from "@origingame/engine/ui/controls";
import { ActionHints, Compass, HudBar, HudLabel, HudPlate, Minimap, ObjectiveList } from "@origingame/engine/ui/game";
import { ISLAND_SIZE } from "../lib/grotto.ts";
import { EXPLORER_TUNING, Expedition, Explorer } from "./state.ts";
import { shrinePositions } from "./world.ts";

function toMapCoord(v: number): number {
  return Math.max(0.04, Math.min(0.96, v / ISLAND_SIZE + 0.5));
}

function formatClock(hour: number): string {
  const h = Math.floor(((hour % 24) + 24) % 24);
  const m = Math.floor((hour - Math.floor(hour)) * 60);
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}

/**
 * 0-FFI reactive exploration HUD reading Explorer, Transform, and Expedition directly.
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

  const compassPois = () => {
    const px = transform()?.position.x ?? 0;
    const pz = transform()?.position.z ?? 0;
    return (shrines() ?? []).map((s) => {
      const dx = s.x - px;
      const dz = s.z - pz;
      const dist = Math.hypot(dx, dz);
      const bearing = ((Math.atan2(dx, -dz) % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
      return {
        id: s.id,
        bearing,
        distance: Math.round(dist),
        kind: s.discovered ? "ally" : "objective",
        label: s.title,
      };
    });
  };

  const mapMarkers = () => {
    const px = transform()?.position.x ?? 0;
    const pz = transform()?.position.z ?? 0;
    return [
      { id: "explorer", x: toMapCoord(px), y: toMapCoord(pz), player: true },
      ...(shrines() ?? []).map((s) => ({
        id: s.id,
        x: toMapCoord(s.x),
        y: toMapCoord(s.z),
        tone: s.discovered ? "success" : "accent",
      })),
    ];
  };

  // Dynamic GPS route from explorer to the nearest undiscovered shrine.
  const mapRoute = () => {
    const px = transform()?.position.x ?? 0;
    const pz = transform()?.position.z ?? 0;
    const targets = (shrines() ?? []).filter((s) => !s.discovered);
    if (targets.length === 0) return [];
    let best = targets[0]!;
    let bestD = Math.hypot(best.x - px, best.z - pz);
    for (const s of targets.slice(1)) {
      const d = Math.hypot(s.x - px, s.z - pz);
      if (d < bestD) { best = s; bestD = d; }
    }
    const sx = toMapCoord(px), sy = toMapCoord(pz);
    const tx = toMapCoord(best.x), ty = toMapCoord(best.z);
    return [
      { x: sx, y: sy },
      { x: (sx + tx) * 0.5 + (ty - sy) * 0.08, y: (sy + ty) * 0.5 - (tx - sx) * 0.08 },
      { x: tx, y: ty },
    ];
  };

  const weatherLabel = () => t(`world.weather.${expedition()?.weatherKind ?? "fair"}`);

  return (
    <>
      <HudDock slot="compass" fallbackZone="top-center">
        <Compass heading={headingRad()} pois={compassPois()} units="m" />
      </HudDock>

      <HudDock slot="objectives" fallbackZone="top-start">
        <ObjectiveList
          heading={t("world.objectives")}
          title={t("world.quest.title")}
          appearance="quest"
          items={[
            {
              id: "shrines",
              text: t("world.obj.shrines"),
              current: (expedition()?.discoveredCount ?? 0) < (expedition()?.totalShrines ?? 3),
              done: (expedition()?.discoveredCount ?? 0) >= (expedition()?.totalShrines ?? 3),
              tag: `${expedition()?.discoveredCount ?? 0} / ${expedition()?.totalShrines ?? 3}`,
              progress: (expedition()?.discoveredCount ?? 0) / Math.max(1, expedition()?.totalShrines ?? 3),
              steps: expedition()?.totalShrines ?? 3,
            },
            {
              id: "grotto",
              text: t("world.obj.grotto"),
              done: expedition()?.grottoDiscovered ?? false,
            },
          ]}
        />
      </HudDock>

      <HudDock slot="minimap" fallbackZone="top-end">
        <View class="flex-col items-end gap-y-2">
          <Minimap label={t("world.title")} size={156} markers={mapMarkers()} route={mapRoute()} />
          <HudPlate variant="ribbon" class="gap-x-2">
            <Badge tone="info">{weatherLabel()}</Badge>
            <Text class="text-xs font-semibold text-fg tabular-nums">{formatClock(expedition()?.hour ?? 10.5)}</Text>
          </HudPlate>
        </View>
      </HudDock>

      <HudDock slot="vitals" fallbackZone="bottom-start">
        <HudPlate variant="tactical" accent="start" class="gap-y-1.5 w-pane-sm">
          <View class="flex-row items-center justify-between">
            <HudLabel>{t("world.stamina")}</HudLabel>
            <Show when={explorer()?.gliding}>
              <Badge tone="gold">{t("world.gliding")}</Badge>
            </Show>
            <Show when={!explorer()?.gliding && explorer()?.sprinting}>
              <Badge tone="accent">{t("world.sprinting")}</Badge>
            </Show>
          </View>
          <HudBar
            kind="stamina"
            name={t("world.stamina")}
            value={Math.round(explorer()?.stamina ?? EXPLORER_TUNING.maxStamina)}
            max={Math.round(explorer()?.maxStamina ?? EXPLORER_TUNING.maxStamina)}
          />
        </HudPlate>
      </HudDock>

      <HudDock slot="hints" fallbackZone="bottom-end">
        <ActionHints
          hints={[
            { action: "sprint", hint: t("world.hint.sprint") },
            { action: "jump", hint: t("world.hint.jump") },
            { action: "weather", hint: t("world.hint.weather") },
            { action: "time", hint: t("world.hint.time") },
          ]}
        />
      </HudDock>
    </>
  );
}
