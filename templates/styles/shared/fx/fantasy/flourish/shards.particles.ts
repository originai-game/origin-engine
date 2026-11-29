import { file } from '@origingame/engine/author';
import base from '../../flourish/shards.particles.ts';
export default file.particles({ ...base.value,
  size: [8, 14], angularVelocity: [-120, 120], speed: [150, 350], gravity: [0, -120, 0], lifetime: [1.2, 1.8],
});
