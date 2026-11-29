import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/coins.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ring.png'), size: [16, 22], heightOverLife: [[0, 1], [1, 1]],
});
