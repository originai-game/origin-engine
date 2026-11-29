import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/glints.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [6, 14], align: { kind: 'velocity', stretch: 0.1 }, speed: [240, 560], lifetime: [0.6, 1],
});
