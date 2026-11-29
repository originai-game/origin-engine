import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/shards.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/coin.png'), size: [14, 22], speed: [160, 340], drag: 1.6, gravity: [0, -360, 0], angularVelocity: [-90, 90],
});
