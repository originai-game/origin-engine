import { file, ref } from "@origingame/engine/author";

// One painted flame, grey on black: turned over, scrolled and burnt away by its own colours.
export default file.vfx({
  duration: 2, looping: true,
  elements: [
    { life: 2, offset: [0, 0.05, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive", opacity: 0.6 }, rate: 11, prewarm: true, maxParticles: 20, shape: { kind: "box", halfExtents: [0.16, 0, 0.12] }, speed: [0.25, 0.5], spread: 8, gravity: [0, 0.4, 0],
      lifetime: [0.7, 1.1], size: [0.8, 1.25], pivot: [0, -0.4], rotation: [-9, 9], sizeOverLife: [[0, 0.55], [0.3, 1], [1, 0.85]], heightOverLife: [[0, 0.7], [1, 1.5]],
      colorOverLife: [[0, [1, 1, 1, 0]], [0.15, [1, 1, 1, 1]], [0.7, [1, 1, 1, 0.8]], [1, [1, 1, 1, 0]]],
      effect: { main: { texture: ref("base/flame"), channel: "red" }, ramp: [[0, [0.25, 0.02, 0.002, 1]], [0.35, [1.6, 0.22, 0.015, 1]], [0.7, [3.4, 1.0, 0.1, 1]], [1, [5, 2.4, 0.6, 1]]],
        erosion: { kind: "curve", keys: [[0, 0.05], [0.4, 0.25], [1, 0.9]] }, erosionSoftness: 0.4, noise: { uv: { tile: [1.6, 1.1], scroll: [0, 0.9] } } },
    } } },
    { life: 2, node: { kind: "emitter", asset: { look: { kind: "emissive" }, rate: 9, prewarm: true, maxParticles: 24, shape: { kind: "cone", angleDegrees: 20, radius: 0.2 }, speed: [0.6, 1.4], gravity: [0, 0.7, 0], noise: { strength: 3, frequency: 0.9 },
      lifetime: [0.9, 1.8], size: [0.01, 0.022], color: [6, 1.8, 0.3, 1] } } },
    { life: 2, offset: [0, 0.7, 0], node: { kind: "light", color: [1, 0.42, 0.12], distance: 6, intensity: { kind: "curve", keys: [[0, 7], [0.2, 8.4], [0.37, 6.6], [0.55, 8], [0.8, 6.8], [1, 7]] } } },
  ],
});
