import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/motes.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/coin.png'), size: [6, 12], gravity: [0, 65, 0], rate: 12,
});
