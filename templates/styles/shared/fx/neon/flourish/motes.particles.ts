import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/motes.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [3, 6], rotation: [0, 0], heightOverLife: [[0, 3], [1, 3]], gravity: [0, 100, 0],
});
