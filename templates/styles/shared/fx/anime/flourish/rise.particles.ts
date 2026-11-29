import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/rise.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [5, 12], align: { kind: 'velocity', stretch: 0.12 }, gravity: [0, 320, 0],
});
