import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// A heavy sword comes down across the target from the upper left and bites into plate and stone.
// The origin is the point of contact, +Z the way the blow travels: everything it knocks loose
// leaves along the cut, forwards and down, and dust hangs where it landed.
const CUT: [number, number, number] = [90, -50, 90]; // the plane of the swing: upright along +Z, leaning 40 degrees over

export default file.vfx({
  duration: 1,
  events: [{ time: 0, name: "impact" }],
  elements: [
    { at: "impact", life: 0.07, node: { kind: "hit-stop" } },
    { at: "impact", node: { kind: "shake", trauma: 0.32 } },
    { at: "impact", life: 0.14, node: { kind: "screen", aberration: curve([0, 3], [1, 0]), brightness: curve([0, -0.05], [0.5, 0]), reach: 14 } },
    // The main shape: the wake of the whole swing, taller than the one it hits, ending in the cut.
    { at: "impact", life: 0.24, offset: [0, 0, -1.75], rotate: CUT, node: { kind: "mesh", shape: { kind: "ring", ring: { start: -30, length: 166, inner: 0.5, width: [0, 1, 0], band: 1, segments: 96 } }, size: [1.85, 1.85, 1], scale: curve([0, 0.98], [0.2, 1.03], [1, 1.06]),
      effect: { look: { kind: "emissive", opacity: 0.3 }, doubleSided: true, main: { texture: ref("base/textures/streaks") }, shader: ref("base/shaders/slash") } } },
    // Contact: hot metal torn off all one way.
    { at: "impact", life: 0.12, offset: [0, 0, 1.03], rotate: CUT, node: { kind: "mesh", shape: { kind: "quad" }, size: [4.6, 3.4, 1], scale: curve([0, 0.7], [0.3, 1.05], [1, 1.2]),
      effect: { look: { kind: "emissive" }, doubleSided: true, color: [10, 4.2, 0.9, 1], main: { texture: ref("base/textures/gash"), channel: "red" }, alpha: curve([0, 1], [0.45, 0.8], [1, 0]) } } },
    { at: "impact", life: 0.1, node: { kind: "mesh", faceCamera: true, shape: { kind: "quad" }, size: [1.5, 1.5, 1], scale: curve([0, 0.7], [0.3, 1], [1, 0.6]),
      effect: { look: { kind: "emissive" }, color: [9, 4.6, 1.4, 1], main: { texture: ref("base/textures/star"), channel: "red" }, alpha: curve([0, 1], [0.4, 0.7], [1, 0]) } } },
    { at: "impact", life: 0.3, offset: [0, 0.1, -0.35], node: { kind: "light", color: [1, 0.6, 0.25], distance: 7, intensity: curve([0, 45], [0.25, 16], [1, 0]) } },
    // Sparks: a fast sheet along the cut, some that skip up off it, a few heavy ones that bounce.
    { at: "impact", life: 0.05, rotate: [98, 0, -8], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 0, looping: false, bursts: [{ time: 0, count: 80 }], maxParticles: 80, shape: { kind: "cone", angleDegrees: 17, radius: 0.05 },
      speed: [5, 24], drag: 3.4, gravity: [0, -9.8, 0], lifetime: [0.12, 0.45], size: [0.006, 0.02], align: { kind: "velocity", stretch: 0.045 }, collision: { against: "depth", bounce: 0.4 },
      color: [16, 6, 1.1, 1], colorOverLife: [[0, [1, 1.2, 1.6, 1]], [0.4, [1, 0.8, 0.6, 1]], [1, [0.4, 0.12, 0.05, 0]]],
    } } },
    { at: "impact", life: 0.05, rotate: [55, 0, 20], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 0, looping: false, bursts: [{ time: 0, count: 26 }], maxParticles: 26, shape: { kind: "cone", angleDegrees: 38, radius: 0.05 },
      speed: [2, 9], drag: 0.8, gravity: [0, -9.8, 0], lifetime: [0.4, 1], size: [0.009, 0.024], align: { kind: "velocity", stretch: 0.03 }, collision: { against: "depth", bounce: 0.45 },
      color: [12, 4, 0.6, 1], colorOverLife: [[0, [1, 1, 1, 1]], [0.6, [0.7, 0.5, 0.4, 1]], [1, [0.2, 0.05, 0.02, 0]]],
    } } },
    { at: "impact", life: 1, rotate: [75, 0, 0], node: { kind: "debris", count: 16, shape: { kind: "model", asset: ref("base/models/stone") }, size: [0.03, 0.13], speed: [2.5, 8], spread: 32, radius: 0.06,
      surface: { map: ref("base/textures/rock"), roughness: 0.9, color: [1.5, 1.4, 1.3] }, fade: 0.25 } },
    // Dust: a jet of it carried along by the blow, and a little that stays.
    { at: "impact", life: 0.05, rotate: [96, 0, -8], node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 0, looping: false, bursts: [{ time: 0, count: 16 }], maxParticles: 16, shape: { kind: "cone", angleDegrees: 20, radius: 0.1 },
      speed: [1.5, 16], drag: 5.5, gravity: [0, 0.3, 0], lifetime: [0.4, 1], size: [0.35, 1.1], sizeOverLife: [[0, 0.4], [0.2, 1], [1, 1.9]], rotation: [0, 360], angularVelocity: [-40, 40],
      texture: ref("base/textures/dust_smoke"), sheet: { columns: 6, rows: 6, mode: { kind: "life" }, blend: true },
      color: [0.36, 0.31, 0.27, 0.42], colorOverLife: [[0, [1, 1, 1, 0]], [0.1, [1, 1, 1, 1]], [0.4, [1, 1, 1, 0.55]], [1, [1, 1, 1, 0]]],
    } } },
  ],
});
