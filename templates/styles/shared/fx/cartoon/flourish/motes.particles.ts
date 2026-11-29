import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/motes.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [8, 14], angularVelocity: [-200, 200], rate: 10,
});
