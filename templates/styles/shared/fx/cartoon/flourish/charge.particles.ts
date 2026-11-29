import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/charge.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [12, 20], rotation: [0, 360], angularVelocity: [160, 240],
});
