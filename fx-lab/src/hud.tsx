import { og, type World } from "@origingame/engine";
import { Effect, View, mount } from "@origingame/engine/ui";

/** An effect played in the UI, in the middle of the picture. */
export function hud(world: World, id: string) {
  const r = og.load.vfx(world, id);
  if (!r.ok) throw new Error(r.reason);
  const effect = r.value;
  mount(world, () => (
    <View class="absolute inset-0 items-center justify-center">
      <Effect effect={effect} class="w-64 h-64" />
    </View>
  ));
}
