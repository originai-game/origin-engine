import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/light-column.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/glint.png'), size: [180, 180], heightOverLife: [[0, 0.6], [0.25, 3], [1, 3]],
});
