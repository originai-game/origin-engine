import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/glints.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [18, 30], speed: [200, 420], angularVelocity: [-300, 300], gravity: [0, -100, 0],
});
