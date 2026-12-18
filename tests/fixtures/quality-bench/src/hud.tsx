// The courier's HUD, in Chinese: the order card top left, the countdown and
// distance top right, the speed bottom right, a hint at the bottom. It
// reproduces a delivery game's HUD so its type, panels and contrast are
// judged over the same frames as the world.
import type { World } from "@origingame/engine";
import { Text, View, mount, t } from "@origingame/engine/ui";
import "../content/strings/hud.zh-CN.ts";

export function mountHud(world: World): void {
  mount(world, () => (
    <View class="absolute inset-0 pointer-events-none">
      <View class="absolute top-6 start-6 flex-col gap-y-1 bg-black/60 border-s-4 border-amber-400 rounded-md px-4 py-3">
        <Text class="text-sm text-amber-300 tracking-wide">{t("hud.order")}</Text>
        <Text class="text-xl font-bold text-white">{t("hud.dropoff")}</Text>
        <Text class="text-sm text-white/70">{t("hud.weather")}</Text>
      </View>
      <View class="absolute top-6 end-6 items-end bg-black/60 rounded-md px-4 py-3">
        <Text class="text-4xl font-bold text-white">{t("hud.eta", { time: "04:32" })}</Text>
        <Text class="text-lg text-emerald-300">{t("hud.distance", { metres: 650 })}</Text>
      </View>
      <View class="absolute bottom-8 end-8 items-end">
        <Text class="text-6xl font-bold text-white text-shadow-lg">18</Text>
        <Text class="text-base text-white/80">{t("hud.speed")}</Text>
      </View>
      <View class="absolute bottom-8 start-8 flex-col bg-black/50 rounded-md px-3 py-2">
        <Text class="text-sm text-white/70">{t("hud.earnings")}</Text>
        <Text class="text-2xl font-bold text-amber-300">¥ 236.50</Text>
        <Text class="text-sm text-white/70">{t("hud.rating")}</Text>
      </View>
      <View class="absolute bottom-24 inset-x-0 items-center">
        <Text class="text-lg text-white bg-black/60 rounded-full px-5 py-1">{t("hud.hint")}</Text>
      </View>
    </View>
  ), {}, { layer: "hud" });
}
