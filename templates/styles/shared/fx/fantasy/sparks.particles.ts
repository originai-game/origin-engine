import { file, ref } from '@origingame/engine/author';
import base from '../sparks.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [12, 24],
  rotation: [0, 360], angularVelocity: [-80, 80], drag: 1.7,
  speed: [140, 460], lifetime: [1.0, 1.6],
});
