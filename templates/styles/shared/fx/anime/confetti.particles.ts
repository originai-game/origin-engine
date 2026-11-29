import { file, ref } from '@origingame/engine/author';
import base from '../confetti.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [12, 22],
  heightOverLife: [[0, 1.8], [1, 1.8]], gravity: [0, -260, 0],
  angularVelocity: [-100, 100], speed: [70, 200],
});
