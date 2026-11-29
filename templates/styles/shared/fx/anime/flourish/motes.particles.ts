import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/motes.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [5, 10], rotation: [25, 25], gravity: [0, 70, 0],
});
