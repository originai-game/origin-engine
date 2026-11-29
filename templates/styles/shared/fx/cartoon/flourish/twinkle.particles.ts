import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/twinkle.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [12, 20], rate: 4, angularVelocity: [-180, 180],
});
