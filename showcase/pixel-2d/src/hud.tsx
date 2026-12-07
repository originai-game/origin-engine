import { View, t, useRecord, useResource } from "@origingame/engine/ui";
import { Badge, HudDock } from "@origingame/engine/ui/controls";
import { ActionHints, HudBar, HudCounter, HudLabel, HudPlate } from "@origingame/engine/ui/game";
import { CavernRun, HERO_TUNING, Runner } from "./state.ts";

/**
 * 0-FFI reactive 2D platformer HUD: reads Runner and CavernRun directly.
 */
export function PlatformerHud() {
  const runner = useRecord("hero", Runner);
  const run = useResource(CavernRun);
  const dashReady = () => (runner()?.dashCooldown ?? 0) === 0;

  return (
    <>
      <HudDock slot="vitals" fallbackZone="top-start">
        <HudPlate variant="tactical" accent="start" class="gap-y-1.5 w-pane-sm">
          <View class="flex-row items-center justify-between">
            <HudLabel>{t("cavern.title")}</HudLabel>
            <Badge tone={dashReady() ? "success" : "neutral"}>
              {dashReady() ? t("cavern.dash.ready") : t("cavern.dash.cooling")}
            </Badge>
          </View>
          <HudBar
            kind="health"
            name={t("cavern.health")}
            value={runner()?.hp ?? HERO_TUNING.maxHp}
            max={runner()?.maxHp ?? HERO_TUNING.maxHp}
            segment={1}
            low={(runner()?.hp ?? HERO_TUNING.maxHp) <= 2}
            showValue
          />
        </HudPlate>
      </HudDock>

      <HudDock slot="score" fallbackZone="top-end">
        <HudPlate variant="ribbon" class="gap-x-3">
          <HudLabel>{t("cavern.shards")}</HudLabel>
          <HudCounter>{`${run()?.shards ?? 0} / ${run()?.totalShards ?? 14}`}</HudCounter>
        </HudPlate>
      </HudDock>

      <HudDock slot="hints" fallbackZone="bottom-end">
        <ActionHints
          hints={[
            { action: "jump", hint: t("cavern.hint.jump") },
            { action: "dash", hint: t("cavern.hint.dash") },
            { action: "attack", hint: t("cavern.hint.attack") },
          ]}
        />
      </HudDock>
    </>
  );
}
