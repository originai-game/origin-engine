import { file } from '@origingame/engine/author';
import base from '../../flourish/glints.particles.ts';
export default file.particles({ ...base.value,
  size: [10, 18], angularVelocity: [-30, 30], speed: [120, 280], drag: 1.2, lifetime: [1.1, 1.7],
});
