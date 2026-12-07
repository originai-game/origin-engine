import { og } from "@origingame/engine";
import { Show, Text, View, t, useRecord, useResource } from "@origingame/engine/ui";
import { Badge, HudDock } from "@origingame/engine/ui/controls";
import { ActionHints, BossBar, Combo, HudBar, HudLabel, HudPlate } from "@origingame/engine/ui/game";
import { Arena, HERO_TUNING, Hero, Opponent } from "./state.ts";

/**
 * 0-FFI reactive combat HUD: reads ECS simulation state directly via
 * useRecord / useResource (skipped in O(1) on idle ticks via world_change_rev).
 */
export function CombatHud() {
  const heroHp = useRecord("knight", og.Health);
  const hero = useRecord("knight", Hero);
  const foeHp = useRecord("revenant-0", og.Health);
  const foe = useRecord("revenant-0", Opponent);
  const arena = useResource(Arena);

  const foePhase = () => {
    const state = foe()?.aiState ?? "engage";
    if (state === "telegraph") return "telegraph";
    if (state === "stagger") return "stagger";
    return "engage";
  };

  return (
    <>
      <HudDock slot="boss" fallbackZone="top-center">
        <Show when={foeHp() !== undefined && foe() !== undefined}>
          <BossBar
            name={t("arena.foe.name")}
            epithet={t("arena.foe.epithet")}
            value={Math.round(foeHp()?.value ?? 0)}
            max={Math.round(foeHp()?.max ?? 120)}
            stagger={(foe()?.stagger ?? 0) / Math.max(1, foe()?.maxStagger ?? 100)}
            phase={foePhase()}
            phases={[
              { id: "engage", label: t("arena.phase.engage") },
              { id: "telegraph", label: t("arena.phase.telegraph") },
              { id: "stagger", label: t("arena.phase.stagger") },
            ]}
            defeated={foe()?.dead ?? false}
          />
        </Show>
      </HudDock>

      <HudDock slot="vitals" fallbackZone="bottom-start">
        <HudPlate variant="tactical" accent="start" class="gap-y-2 w-pane-sm">
          <View class="flex-row items-center justify-between">
            <HudLabel>{t("arena.title")}</HudLabel>
            <Show when={(hero()?.parryTicks ?? 0) > 0}>
              <Badge tone="gold">{t("arena.parry")}</Badge>
            </Show>
          </View>
          <HudBar
            kind="health"
            name={t("arena.health")}
            value={Math.round(heroHp()?.value ?? HERO_TUNING.health)}
            max={Math.round(heroHp()?.max ?? HERO_TUNING.health)}
            low={(heroHp()?.value ?? HERO_TUNING.health) <= HERO_TUNING.health * 0.25}
            showValue
          />
          <HudBar
            kind="stamina"
            name={t("arena.stamina")}
            value={Math.round(hero()?.stamina ?? HERO_TUNING.stamina)}
            max={Math.round(hero()?.maxStamina ?? HERO_TUNING.stamina)}
          />
        </HudPlate>
      </HudDock>

      <HudDock slot="combo" fallbackZone="top-end">
        <Combo
          count={hero()?.combo ?? 0}
          multiplier={1 + Math.min(3, (hero()?.combo ?? 0) * 0.25)}
          remaining={(hero()?.comboTimer ?? 0) > 0 ? (hero()?.comboTimer ?? 0) / HERO_TUNING.comboWindow : -1}
          state={(hero()?.combo ?? 0) > 0 ? "active" : "idle"}
          label={t("arena.combo")}
          hideWhenIdle
        />
      </HudDock>

      <HudDock slot="hints" fallbackZone="bottom-end">
        <ActionHints
          hints={[
            { action: "attack", hint: t("arena.hint.attack") },
            { action: "heavy", hint: t("arena.hint.heavy") },
            { action: "dodge", hint: t("arena.hint.dodge") },
            { action: "parry", hint: t("arena.hint.parry") },
          ]}
        />
      </HudDock>

      <Show when={arena()?.victory || arena()?.defeat}>
        <View class="absolute inset-0 items-center justify-center pointer-events-none">
          <View class="bg-layer-1 border border-border rounded-lg px-8 py-5 items-center gap-y-2">
            <Text role="heading" level={1} class="text-2xl font-bold text-fg">
              {arena()?.victory ? t("arena.victory") : t("arena.defeat")}
            </Text>
            <Text class="text-sm text-fg-muted">
              {arena()?.victory ? t("arena.victory.sub") : t("arena.defeat.sub")}
            </Text>
          </View>
        </View>
      </Show>
    </>
  );
}
