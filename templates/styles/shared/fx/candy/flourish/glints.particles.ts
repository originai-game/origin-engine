import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/glints.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/coin.png'), round: true, size: [12, 24], speed: [140, 320], drag: 1.8, angularVelocity: [-140, 140],
});
