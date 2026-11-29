import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/coin-glints.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/glint.png'), size: [16, 24],
});
