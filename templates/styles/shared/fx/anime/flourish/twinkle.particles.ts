import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/twinkle.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [6, 12], rotation: [35, 35], heightOverLife: [[0, 2], [1, 2]],
});
