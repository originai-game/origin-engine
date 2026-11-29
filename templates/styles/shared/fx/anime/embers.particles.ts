import { file, ref } from '@origingame/engine/author';
import base from '../embers.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [14, 24],
  angularVelocity: [20, 80], rate: 32, speed: [35, 85],
});
