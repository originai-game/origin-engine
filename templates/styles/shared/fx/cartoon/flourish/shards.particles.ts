import { file } from '@origingame/engine/author';
import base from '../../flourish/shards.particles.ts';
export default file.particles({ ...base.value,
  size: [20, 32], angularVelocity: [-400, 400], speed: [240, 500], gravity: [0, -460, 0],
});
