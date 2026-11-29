import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/flash.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [220, 220], rotation: [55, 55], heightOverLife: [[0, 0.2], [1, 2.2]], lifetime: [0.3, 0.3],
});
