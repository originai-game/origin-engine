// og run . --headless --size 1920x1080 --capture-only --commands "wait:13;screenshot:rain.png;quit"
// For the thin-cloud control add cover: 0.02 to Weather. Rain supplies 1 when omitted.
import { og } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export default og.game({
  render: { antialias: "taa", taaSharpen: 0.25 },
  start(world) {
    Object.assign(must(world.resource(og.DayNight)), { enabled: true, start: 23.6, speed: 0 });
    Object.assign(must(world.resource(og.Wind)), { direction: { x: 0.8, y: 0, z: 0.6 }, speed: 5, gust: 0.6 });
    Object.assign(must(world.resource(og.Weather)), { kind: "rain", intensity: 1.9, change: 0, visibility: 900, wind: 3 });
    Object.assign(must(world.resource(og.Fog)), {
      enabled: true, density: 0.002, heightDensity: 0.006, height: 1, falloff: 0.12,
      color: { r: 0.85, g: 0.9, b: 0.95 }, anisotropy: 0.55, sky: 0.3, patches: 0.4, patchSize: 30,
    });
    must(og.render.applyQuality(world, "high"));
    Object.assign(must(world.resource(og.RenderSettings)), {
      autoExposure: false, exposure: 1.4, bloomIntensity: 0.22, bloomThreshold: 1.2, agxContrast: 1.2, agxSaturation: 1.2,
    });
    Object.assign(must(world.resource(og.PostEffects)), { ssr: true, ao: true, vignette: true, vignetteIntensity: 0.25, filmGrain: 0 });
    const camera = must(world.resource(og.Camera));
    camera.position = { x: 0, y: 2, z: 0 };
    camera.quaternion = og.transform.lookAt(camera.position, { x: 0, y: 5, z: -10 });
  },
});
