import { file, ref } from '@origingame/engine/author';
import base from '../sparks.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [8, 16],
  align: { kind: 'velocity', stretch: 0.16 }, speed: [250, 650],
  drag: 2.4, lifetime: [0.7, 1.1],
});
