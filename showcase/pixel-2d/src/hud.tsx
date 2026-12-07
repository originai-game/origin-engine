import { View, createEffect, createSignal, t, useRecord, useResource } from "@origingame/engine/ui";
import { Badge, HudDock } from "@origingame/engine/ui/controls";
import { ActionHints, HitFeedback, HudBar, HudCounter, HudLabel, HudPlate } from "@origingame/engine/ui/game";
import { CavernRun, HERO_TUNING, Runner } from "./state.ts";

/**
 * 0-FFI reactive 2D pixel platformer HUD: reads Runner and CavernRun directly
 * under the `pixel-crisp` Style Kit with inherited crisp pixel rendering.
 */
export function PlatformerHud() {
  const runner = useRecord("hero", Runner);
  const run = useResource(CavernRun);
  const dashReady = () => (runner()?.dashCooldown ?? 0) === 0;
  const lowHp = () => (runner()?.hp ?? HERO_TUNING.maxHp) <= 2;

  const hurtFlash = createSignal("");
  let prevHp: number = HERO_TUNING.maxHp;
  let seq = 0;
  createEffect(() => {
    const cur = runner()?.hp ?? HERO_TUNING.maxHp;
    if (cur < prevHp) hurtFlash.set(`hurt-${++seq}`);
    prevHp = cur;
  });

  return (
    <>
      <HitFeedback flash={hurtFlash()} critical={lowHp()} />

      <HudDock slot="vitals" fallbackZone="top-start" class="pixelated">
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
            low={lowHp()}
            showValue
          />
        </HudPlate>
      </HudDock>

      <HudDock slot="score" fallbackZone="top-end" class="pixelated">
        <View cue="pop" cueKey={run()?.shards ?? 0}>
          <HudPlate variant="ribbon" class="gap-x-3">
            <HudLabel>{t("cavern.shards")}</HudLabel>
            <HudCounter>{`${run()?.shards ?? 0} / ${run()?.totalShards ?? 14}`}</HudCounter>
          </HudPlate>
        </View>
      </HudDock>

      <HudDock slot="hints" fallbackZone="bottom-end" class="pixelated">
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
