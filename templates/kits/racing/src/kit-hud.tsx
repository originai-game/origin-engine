import type { World } from "@origingame/engine";
import { View, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  RacingBanner,
  RacingBoost,
  RacingLapHud,
  RacingTelemetry,
  RacingTrackMap,
  TouchControls,
} from "@origingame/engine/ui/components";
import { shellConfig } from "./shell-config.ts";
import { TRACK_MAP_PATH, TRACK_MAP_START } from "./track.ts";
import { racingHud, type RacingPresentation } from "./hud-state.ts";

const RPM_SCALE = [
  { id: "0", value: 0, label: "0" },
  { id: "3", value: 3000, label: "3" },
  { id: "6", value: 6000, label: "6" },
  { id: "9", value: 9000, label: "9" },
];

export function RacingHud(props: { state: () => RacingPresentation; class?: string }) {
  const s = props.state;
  const sectorLabel = () => (s().sectorIndex > 0 ? t("kit.racing.sector", { n: s().sectorIndex }) : "");
  const bannerText = () => (s().bannerKey ? t(s().bannerKey) : "");
  const bannerDetail = () =>
    s().bannerDetailKind === "lap"
      ? t("kit.racing.lapDetail", { lap: s().lap, laps: s().laps })
      : "";
  return (
    <View class={`absolute inset-0 pointer-events-none @container text-fg ${props.class ?? ""}`}>
      <HudDock slot="lap" fallbackZone="top-start" class="w-full max-w-pane-xs">
        <RacingLapHud
          lap={s().lap}
          laps={s().laps}
          position={s().position}
          racers={s().racers}
          gained={s().gained}
          current={s().current}
          best={s().best}
          last={s().last}
          sector={sectorLabel()}
          split={s().split}
          splitState={s().splitState}
          freshBest={s().freshBest}
          finalLap={s().finalLap}
          timeLeft={-1}
          timeTotal={0}
        />
      </HudDock>
      <HudDock slot="banner" fallbackZone="top-center" class="max-w-pane-sm">
        <RacingBanner
          kind={s().bannerKind}
          figure={0}
          text={bannerText()}
          at={s().bannerAt}
          place={s().bannerPlace}
          detail={bannerDetail()}
        />
      </HudDock>
      <HudDock slot="minimap" fallbackZone="top-end" class="max-w-pane-xs">
        <RacingTrackMap
          path={TRACK_MAP_PATH}
          driven=""
          startX={TRACK_MAP_START.x}
          startY={TRACK_MAP_START.y}
          startAngle={0}
          name={t("kit.racing.circuit")}
          length={t("kit.racing.length")}
          cars={s().cars.map((c) => ({
            id: c.id,
            x: c.x,
            y: c.y,
            heading: c.heading,
            color: c.color,
            player: c.player,
            name: t(c.nameKey),
          }))}
        />
      </HudDock>
      <HudDock slot="boost" fallbackZone="bottom-start" class="w-waypoint max-w-full">
        <RacingBoost
          label={t("kit.racing.boost")}
          icon={0}
          key={s().boostKey}
          value={s().boostValue}
          max={s().boostMax}
          cells={4}
          firing={s().boosting}
        />
      </HudDock>
      <HudDock slot="telemetry" fallbackZone="bottom-end" class="w-tile data-compact:w-card">
        <RacingTelemetry
          class="w-tile data-compact:w-card"
          speed={s().speedKmh}
          units={t("kit.racing.units")}
          gear={s().gear}
          mode={s().boosting ? t("kit.racing.mode.boost") : t("kit.racing.mode.auto")}
          rpm={s().rpm}
          rpmMax={s().rpmMax}
          redline={s().redline}
          scale={RPM_SCALE}
          lights={s().lights}
          shift={s().rpm >= s().redline}
        />
      </HudDock>
    </View>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(racingHud(world));
  return <RacingHud state={state} />;
}

export function renderKitTouch(world: World) {
  const state = useStore(racingHud(world));
  return (
    <TouchControls
      id="kit-touch"
      move="kit.drive"
      actions={[
        {
          id: "boost",
          action: "kit.boost",
          label: t("kit.racing.boost"),
          icon: "bolt",
          role: "primary",
          cooldown: state().boostCooldownLeft,
          cooldownMax: state().boostCooldownMax,
          charges: state().boostCharges,
          maxCharges: state().boostMaxCharges,
        },
        {
          id: "drift",
          action: "kit.drift",
          label: t("kit.racing.drift"),
          icon: "refresh",
          role: "quick",
        },
      ]}
      always={shellConfig.input === "touch"}
    />
  );
}
