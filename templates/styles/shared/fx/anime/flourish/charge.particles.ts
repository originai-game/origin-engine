import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/charge.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [6, 12], align: { kind: 'velocity', stretch: 0.1 },
});
