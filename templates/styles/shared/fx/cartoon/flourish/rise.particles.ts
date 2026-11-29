import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/rise.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [14, 22], angularVelocity: [-200, 200],
});
