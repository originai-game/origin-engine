import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/shards.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [4, 8], align: { kind: 'velocity', stretch: 0.14 }, speed: [340, 720], gravity: [0, 0, 0], angularVelocity: [0, 0],
});
