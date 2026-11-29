import { file } from '@origingame/engine/author';
import base from '../../flourish/shock-ring.particles.ts';
export default file.particles({ ...base.value,
  size: [360, 360], lifetime: [0.45, 0.45], heightOverLife: [[0, 0.7], [1, 0.7]], rotation: [-12, -12],
});
