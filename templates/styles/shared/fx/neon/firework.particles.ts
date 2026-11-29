import { file, ref } from '@origingame/engine/author';
import base from '../firework.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [8, 16],
  align: { kind: 'velocity', stretch: 0.14 }, gravity: [0, -15, 0],
  speed: [150, 340], drag: 0.9, lifetime: [1.0, 1.7],
});
