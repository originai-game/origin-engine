import { file } from '@origingame/engine/author';
import base from '../../flourish/shock-ring.particles.ts';
export default file.particles({ ...base.value,
  size: [340, 340], lifetime: [0.45, 0.45], heightOverLife: [[0, 0.55], [1, 0.55]], rotation: [22, 22],
});
