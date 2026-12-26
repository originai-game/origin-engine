// A separate run per asset: Effect randomness includes its first paint tick.
import { og, type ParticleEmitter, type VfxAsset, type World } from "@origingame/engine";
import { createSignal, Effect, mount } from "@origingame/engine/ui";

const variants: Record<string, { emitter: boolean; layers?: number[]; params?: Record<string, number>; seed: number }> = __VARIANTS__;
const context: { unit: number } = __CONTEXT__;
const shown = createSignal<{ effect: ParticleEmitter | VfxAsset; params?: Record<string, number>; seed: number } | null>(null);

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function play(world: World, id: string, variant: typeof variants[string]) {
  if (variant.emitter) {
    shown.set({ ...variant, effect: must(og.load.emitter(world, id)) });
    return;
  }
  const original = must(og.load.vfx(world, id));
  const effect = variant.layers ? must(og.vfx.select(world, original, variant.layers)) : original;
  shown.set({ ...variant, effect });
}

export default og.game({
  tick: 60,
  seed: 1,
  systems: [],
  start(world) {
    must(world.resource(og.Camera)).background = { r: 0.014, g: 0.02, b: 0.038 };
    must(world.resource(og.RenderSettings)).sky = false;
  },
  ui(world) {
    mount(world, () => Effect({
      class: "absolute inset-0 text-white",
      unit: context.unit,
      get effect() { return shown()?.effect ?? 0; },
      get params() { return shown()?.params; },
      get seed() { return shown()?.seed; },
    }), {}, { layer: "hud" });
  },
  commands: {
    clear() { shown.set(null); },
    effect(world, args) {
      const id = args.map(String).join(":");
      play(world, id, variants[id]!);
    },
    hud_variant(world, args) {
      play(world, String(args[0]), JSON.parse(String(args[1])));
    },
  },
});
