// The courier's HUD, in Chinese: the order card top left, the countdown and
// distance top right, the speed bottom right, a hint at the bottom. It
// reproduces a delivery game's HUD so its type, panels and contrast are
// judged over the same frames as the world.
import type { World } from "@origingame/engine";
import { Text, View, mount, setSkin, t, type Skin } from "@origingame/engine/ui";
import "../content/strings/hud.zh-CN.ts";

const SKIN: Skin = {
  parts: {
    order: { class: "bg-black/60 border-s-4 border-amber-400 rounded-md" },
    card: { class: "bg-black/60 rounded-md" },
    earnings: { class: "bg-black/50 rounded-md" },
    hint: { class: "text-lg text-white bg-black/60 rounded-full" },
    kicker: { class: "text-sm text-amber-300 tracking-wide" },
    place: { class: "text-xl font-bold text-white" },
    note: { class: "text-sm text-white/70" },
    clock: { class: "text-4xl font-bold text-white" },
    distance: { class: "text-lg text-emerald-300" },
    speed: { class: "text-6xl font-bold text-white text-shadow-lg" },
    unit: { class: "text-base text-white/80" },
    money: { class: "text-2xl font-bold text-amber-300" },
  },
};

export function mountHud(world: World): void {
  setSkin(world, SKIN);
  mount(world, () => (
    <View class="absolute inset-0 pointer-events-none">
      <View part="order" class="absolute top-6 start-6 flex-col gap-y-1 px-4 py-3">
        <Text part="kicker">{t("hud.order")}</Text>
        <Text part="place">{t("hud.dropoff")}</Text>
        <Text part="note">{t("hud.weather")}</Text>
      </View>
      <View part="card" class="absolute top-6 end-6 items-end px-4 py-3">
        <Text part="clock">{t("hud.eta", { time: "04:32" })}</Text>
        <Text part="distance">{t("hud.distance", { metres: 650 })}</Text>
      </View>
      <View class="absolute bottom-8 end-8 items-end">
        <Text part="speed">18</Text>
        <Text part="unit">{t("hud.speed")}</Text>
      </View>
      <View part="earnings" class="absolute bottom-8 start-8 flex-col px-3 py-2">
        <Text part="note">{t("hud.earnings")}</Text>
        <Text part="money">¥ 236.50</Text>
        <Text part="note">{t("hud.rating")}</Text>
      </View>
      <View class="absolute bottom-24 inset-x-0 items-center">
        <Text part="hint" class="px-5 py-1">{t("hud.hint")}</Text>
      </View>
    </View>
  ), {}, { layer: "hud" });
}
