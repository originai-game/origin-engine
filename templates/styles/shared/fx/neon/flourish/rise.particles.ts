import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/rise.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [3, 7], align: { kind: 'velocity', stretch: 0.18 }, gravity: [0, 380, 0],
});
