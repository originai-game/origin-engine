import { file, ref } from "@origingame/engine/author";

// What a burning rock leaves behind it on its way: fire that turns to soot within a second.
export default file.particles({
  look: { kind: "medium" }, rate: 22, maxParticles: 360, shape: { kind: "sphere", radius: 0.12 }, speed: [0, 0.5], drag: 1.2, gravity: [0, 0.5, 0],
  lifetime: [0.6, 1.4], size: [0.9, 1.7], sizeOverLife: [[0, 0.45], [0.2, 0.85], [1, 1.9]], rotation: [0, 360], angularVelocity: [-40, 40],
  sheet: { columns: 6, rows: 6, mode: { kind: "life" }, blend: true }, colorOverLife: [[0, [1, 1, 1, 0.9]], [0.35, [1, 1, 1, 0.75]], [1, [1, 1, 1, 0]]],
  effect: { main: { texture: ref("base/textures/blast2") }, shader: ref("base/shaders/fireball"), params: { heat: [1.3], cool: [0.38] } },
});
