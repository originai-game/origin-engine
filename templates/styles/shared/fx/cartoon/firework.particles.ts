import { file, ref } from '@origingame/engine/author';
import base from '../firework.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [12, 22],
  angularVelocity: [-160, 160], speed: [120, 310], gravity: [0, -130, 0],
});
