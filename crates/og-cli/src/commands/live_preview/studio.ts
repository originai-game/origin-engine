import { og, type Animation, type Entity, type Material, type Result, type Texture, type WeatherKind } from "@origingame/engine";

function must<T>(result: Result<T>): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

type Settings = {
  color?: [number, number, number]; roughness?: number; metalness?: number;
  weather?: WeatherKind; intensity?: number;
  clip?: string; speed?: number; time?: number; weight?: number; loop?: boolean;
};
let surface: Material;
let map: Texture | null = null;
let actor: { body: Entity; animation: Animation } | undefined;

export default og.game({
  tick: 60,
  seed: 1,
  systems: [],
  start(world) {
    const camera = must(world.resource(og.Camera));
    camera.position = { x: 0, y: 1.55, z: 4 };
    camera.quaternion = og.transform.lookAt(camera.position, { x: 0, y: 1, z: 0 });
    camera.fov = 40;
    must(world.resource(og.RenderSettings)).sky = true;
    const floor = must(world.spawn({ position: { x: 0, y: -0.1, z: 0 } }));
    must(world.set(floor, og.Transform, { scale: { x: 60, y: 0.2, z: 60 } }));
    must(world.insert(floor, og.Mesh, {
      geometry: must(og.render.boxGeometry(world, {})),
      material: must(og.render.standardMaterial(world, { color: { r: 0.21, g: 0.22, b: 0.24 } })),
    }));
  },
  commands: {
    mount(world, args) {
      const texture = String(args[0]);
      const model = String(args[1]);
      if (texture) map = must(og.load.texture(world, texture));
      surface = must(og.render.standardMaterial(world, {}));
      const ball = must(world.spawn({ position: { x: model ? -1 : 0, y: 0.9, z: 0 } }));
      must(world.insert(ball, og.Mesh, {
        geometry: must(og.render.sphereGeometry(world, { radius: 0.9, widthSegments: 96, heightSegments: 48 })),
        material: surface,
      }));
      if (model) {
        const asset = must(og.load.gltf(world, model));
        const animation = must(og.load.animation(world, model));
        const body = must(world.instantiate(asset, { position: { x: 1, y: 0, z: 0 } }));
        must(world.insert(body, og.Skeleton, { asset: animation.skeleton, rootMotion: "off" }));
        must(world.insert(body, og.AnimationPlayer, { clip: animation.clips[0]!.clip }));
        actor = { body, animation };
      }
    },
    tune(world, args) {
      const p: Settings = JSON.parse(String(args[0]));
      const [r, g, b] = p.color ?? [1, 1, 1];
      must(og.render.updateMaterial(world, surface, {
        map, color: { r, g, b }, roughness: p.roughness ?? 1, metalness: p.metalness ?? 0,
      }));
      const weather = must(world.resource(og.Weather));
      weather.kind = p.weather ?? "clear";
      weather.intensity = p.intensity ?? 1;
      weather.change = 0;
      if (actor) {
        const clips = actor.animation.clips;
        const clip = p.clip === undefined ? clips[0]! : clips.find(c => c.name === p.clip)!;
        must(world.set(actor.body, og.AnimationPlayer, {
          clip: clip.clip, speed: p.speed ?? 1, time: p.time ?? 0, weight: p.weight ?? 1, loop: p.loop ?? true, fade: 0,
        }));
      }
    },
  },
});
