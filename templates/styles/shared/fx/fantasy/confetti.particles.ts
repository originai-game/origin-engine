import { file, ref } from '@origingame/engine/author';
import base from '../confetti.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/coin.png'), size: [14, 24],
  heightOverLife: [[0, 1], [1, 1]], gravity: [0, -360, 0],
  angularVelocity: [-120, 120], lifetime: [2.0, 3.0],
});
