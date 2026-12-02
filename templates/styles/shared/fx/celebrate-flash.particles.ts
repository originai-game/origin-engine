import { file, ref } from '@origingame/engine/author';

export default file.particles({
  bursts: [{ time: 0, count: 1, cycles: 1, interval: 0 }],
  duration: 0.1, looping: false, maxParticles: 2, rate: 0,
  shape: { kind: 'point' }, lifetime: [0.18, 0.18], speed: [0, 0],
  size: [460, 460], sizeOverLife: [[0, 0.6], [1, 1.2]],
  colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
  texture: ref('@styles/shared/fx/sparkle.png'),
  look: { kind: 'emissive' },
});
