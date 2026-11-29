import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/coin-glints.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [3, 7], align: { kind: 'velocity', stretch: 0.12 },
});
