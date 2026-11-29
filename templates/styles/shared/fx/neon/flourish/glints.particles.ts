import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/glints.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [4, 8], align: { kind: 'velocity', stretch: 0.16 }, speed: [300, 640], drag: 2, lifetime: [0.5, 0.9],
});
