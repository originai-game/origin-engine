import { file } from '@origingame/engine/author';
import base from '../../flourish/shards.particles.ts';
export default file.particles({ ...base.value,
  rotation: [25, 55], angularVelocity: [-45, 45], speed: [320, 640], size: [8, 14],
});
