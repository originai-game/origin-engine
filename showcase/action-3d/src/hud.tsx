import { og } from "@origingame/engine";
import { Show, Text, View, createEffect, createSignal, t, untrack, useRecord, useResource } from "@origingame/engine/ui";
import { Badge, HudDock, Panel } from "@origingame/engine/ui/controls";
import { ActionHints, BossBar, Combo, DamageNumbers, HitFeedback, HudBar, HudLabel, HudPlate, type DamageHit } from "@origingame/engine/ui/game";
import { Arena, HERO_TUNING, Hero, Opponent } from "./state.ts";

/**
 * 0-FFI reactive combat HUD: reads ECS simulation state directly via
 * useRecord / useResource (skipped in O(1) on idle ticks via world_change_rev).
 */
export function CombatHud() {
  const heroHp = useRecord("knight", og.Health);
  const hero = useRecord("knight", Hero);
  const foeHp = useRecord("revenant-0", og.Health);
  const foeTransform = useRecord("revenant-0", og.Transform);
  const foe = useRecord("revenant-0", Opponent);
  const arena = useResource(Arena);

  // Reactive combat juice signals: screen damage flash, parry flash, and floating damage numbers.
  const damageFlash = createSignal("");
  const parryFlash = createSignal("");
  const hits = createSignal<readonly DamageHit[]>([]);
  let prevHeroHp: number = HERO_TUNING.health;
  let prevFoeHp = 120;
  let prevParry = 0;
  let hitSeq = 0;

  createEffect(() => {
    const curHp = heroHp()?.value ?? HERO_TUNING.health;
    if (curHp < prevHeroHp) {
      damageFlash.set(`hit-${++hitSeq}`);
    }
    prevHeroHp = curHp;
  });

  createEffect(() => {
    const parry = hero()?.parryTicks ?? 0;
    if (parry > 0 && prevParry === 0) {
      parryFlash.set(`parry-${++hitSeq}`);
    }
    prevParry = parry;
  });

  createEffect(() => {
    const curFoe = foeHp()?.value ?? prevFoeHp;
    if (curFoe < prevFoeHp) {
      const delta = Math.round(prevFoeHp - curFoe);
      const pos = untrack(foeTransform)?.position;
      const at = pos ? { x: pos.x, y: pos.y + 1.8, z: pos.z } : { x: 0, y: 2, z: 0 };
      const combo = untrack(hero)?.combo ?? 0;
      const next: DamageHit = {
        id: `dmg-${++hitSeq}`,
        at,
        amount: delta,
        kind: delta >= 25 || combo >= 3 ? "crit" : "normal",
      };
      hits.set([...untrack(hits).slice(-15), next]);
    }
    prevFoeHp = curFoe;
  });

  const foePhase = () => {
    const state = foe()?.aiState ?? "engage";
    if (state === "telegraph") return "telegraph";
    if (state === "stagger") return "stagger";
    return "engage";
  };

  const heroLow = () => (heroHp()?.value ?? HERO_TUNING.health) <= HERO_TUNING.health * 0.25;

  return (
    <>
      <HitFeedback
        flash={damageFlash()}
        parryFlash={parryFlash()}
        critical={heroLow()}
      />
      <DamageNumbers hits={hits()} heavy={25} aggregate scaleAt={14} />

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
            weaknesses={[
              { id: "fire", name: "Fire", glyph: "fire" },
              { id: "shock", name: "Light", glyph: "bolt" },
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
            low={heroLow()}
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
          <Panel
            title={arena()?.victory ? t("arena.victory") : t("arena.defeat")}
            subtitle={arena()?.victory ? t("arena.victory.sub") : t("arena.defeat.sub")}
            class="w-pane-sm max-w-full"
          >
            <View class="flex-col gap-y-2">
              <View class="flex-row items-center justify-between">
                <Text class="text-sm text-fg-muted">{t("arena.health")}</Text>
                <Text class="text-sm font-semibold text-fg tabular-nums">
                  {`${Math.round(heroHp()?.value ?? 0)} / ${Math.round(heroHp()?.max ?? HERO_TUNING.health)}`}
                </Text>
              </View>
              <View class="flex-row items-center justify-between">
                <Text class="text-sm text-fg-muted">{t("arena.combo")}</Text>
                <Text class="text-sm font-semibold text-accent tabular-nums">{`${hero()?.combo ?? 0}×`}</Text>
              </View>
            </View>
          </Panel>
        </View>
      </Show>
    </>
  );
}
