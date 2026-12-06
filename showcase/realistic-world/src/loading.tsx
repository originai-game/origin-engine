// The loading screen: the island's key art and a tip over the bar of its
// streaming groups' bytes, until the island is built (src/main.ts) and
// og.loading.done shows the first frame of play.
import { og, type World } from "@origingame/engine";
import { mount, Show, Text, useStore, View } from "@origingame/engine/ui";
import { LoadingPanel } from "@origingame/engine/ui/components/system/loading.tsx";

const TIPS = [
  "Hold Shift to run. In the sea, Space swims up.",
  "T passes an hour and a half; the sun and the stars move with it.",
  "R turns the weather on to its next spell.",
  "G steps the graphics quality: low, medium, high.",
];

/** How far the island has arrived (0 to 1) and whether play has started. */
export function arrival(world: World) {
  const scope = og.ui.scope(world, "arrival");
  const store = scope.writable("arrival", { progress: 0, done: false, tip: 0 });
  return { store, get: () => scope.get(store) };
}

export function mountLoading(world: World) {
  const { store } = arrival(world);
  mount(world, () => {
    const a = useStore(store);
    return <Show when={!a().done}>
      <LoadingPanel keyArt={0} place="Skerra" tip={TIPS[a().tip % TIPS.length]!} progress={a().progress} ready={a().done}
        onNextTip={() => store.set({ ...a(), tip: a().tip + 1 })} />
    </Show>;
  }, {});
}

/** The car's speed, bottom right inside the HUD insets, while the walker drives (src/car.ts). */
export function hud(world: World) {
  return og.ui.scope(world, "hud").writable("car", { driving: false, kmh: 0 });
}

export function mountHud(world: World) {
  const store = hud(world);
  mount(world, () => {
    const c = useStore(store);
    return <Show when={c().driving}>
      <View class="absolute inset-0 justify-end items-end p-hud pointer-events-none">
        <View class="gap-3 py-2.5 px-4 bg-surface rounded-panel border border-rim" role="status">
          <Text class="text-display-sm font-mono text-fg whitespace-nowrap">{c().kmh}</Text>
          <Text class="text-meta text-fg-muted">km/h</Text>
        </View>
      </View>
    </Show>;
  }, {}, { layer: "hud" });
}
