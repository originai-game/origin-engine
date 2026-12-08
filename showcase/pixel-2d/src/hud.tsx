import { Image, Text, View, t, useRecord, useResource } from "@origingame/engine/ui";
import { InputGlyph, SafeFrame } from "@origingame/engine/ui/controls";
import { CavernRun, HERO_TUNING, Runner } from "./state.ts";

const HEART_SLOTS = [1, 2, 3, 4, 5] as const;

/**
 * 0-FFI reactive 16-bit pixel platformer HUD:
 * - Zero blur, crisp pixel-grid borders (`corner-pixel`), generated pixel art portrait & heart/dash/shard icons.
 * - Uses FusionPixel12-Latin font loaded in `startUi`.
 */
export function PlatformerHud() {
  const runner = useRecord("hero", Runner);
  const run = useResource(CavernRun);

  const hp = () => runner()?.hp ?? HERO_TUNING.maxHp;
  const maxHp = () => runner()?.maxHp ?? HERO_TUNING.maxHp;
  const dashReady = () => (runner()?.dashCooldown ?? 0) === 0;
  const lowHp = () => hp() <= 2;

  return (
    <SafeFrame class="pointer-events-none pixelated">
      {/* Top-start: 16-bit RPG Hero Portrait, Heart Pips & Dash Status */}
      <View class="absolute top-4 start-5 flex-row items-center gap-x-3 bg-[#140f22]/92 border-2 border-[#9482b5] corner-pixel px-3 py-2.5 shadow-plate">
        <View class="w-12 h-12 bg-[#221938] border-2 border-[#e8a848] overflow-hidden flex-none">
          <Image src="base/ui/hero-portrait" class="w-full h-full object-cover pixelated" />
        </View>

        <View class="flex-col gap-y-1.5">
          <View class="flex-row items-center justify-between gap-x-3">
            <Text class="text-xs tracking-wider uppercase text-[#fff2d6]">
              {t("cavern.title")}
            </Text>
            <View
              class={`flex-row items-center gap-x-1 px-1.5 py-0.5 border ${
                dashReady()
                  ? "bg-[#1a3329] border-[#4ade80]"
                  : "bg-[#241e33] border-[#6b6085]"
              }`}
            >
              <Image src="base/ui/icon-dash" class="w-3.5 h-3.5 object-contain pixelated" />
              <Text class={`text-[10px] uppercase ${dashReady() ? "text-[#86efac]" : "text-[#a398bf]"}`}>
                {dashReady() ? t("cavern.dash.ready") : t("cavern.dash.cooling")}
              </Text>
            </View>
          </View>

          <View class="flex-row items-center gap-x-2">
            <View class="flex-row items-center gap-x-1">
              {HEART_SLOTS.map((slot) => (
                <Image
                  src="base/ui/icon-heart"
                  class={`w-5 h-5 object-contain pixelated ${hp() >= slot ? "opacity-100" : "opacity-25"}`}
                />
              ))}
            </View>
            <Text class={`text-xs font-bold tabular-nums ${lowHp() ? "text-[#ff6b6b]" : "text-[#fff2d6]"}`}>
              {`${hp()} / ${maxHp()}`}
            </Text>
          </View>
        </View>
      </View>

      {/* Top-end: Ember Shard Counter */}
      <View
        cue="pop"
        cueKey={run()?.shards ?? 0}
        class="absolute top-4 end-5 flex-row items-center gap-x-2.5 bg-[#140f22]/92 border-2 border-[#e8a848] corner-pixel px-3.5 py-2 shadow-plate"
      >
        <Image src="base/ui/icon-shard" class="w-6 h-6 object-contain pixelated" />
        <Text class="text-xs tracking-wider uppercase text-[#d2c8e8]">
          {t("cavern.shards")}
        </Text>
        <Text class="text-base font-bold text-[#ffd26a] tabular-nums">
          {`${run()?.shards ?? 0} / ${run()?.totalShards ?? 14}`}
        </Text>
      </View>

      {/* Bottom-end: Crisp Pixel Key Hints */}
      <View class="absolute bottom-4 end-5 flex-row items-center gap-x-2">
        {[
          { action: "jump", label: t("cavern.hint.jump") },
          { action: "dash", label: t("cavern.hint.dash") },
          { action: "attack", label: t("cavern.hint.attack") },
        ].map((h) => (
          <View class="flex-row items-center gap-x-1.5 bg-[#140f22]/90 border-2 border-[#6e5f8f] corner-pixel px-2.5 py-1">
            <InputGlyph action={h.action} size="sm" />
            <Text class="text-[11px] uppercase tracking-wider text-[#ede6ff]">{h.label}</Text>
          </View>
        ))}
      </View>
    </SafeFrame>
  );
}
