import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/charge.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/coin.png'), size: [12, 18], rotation: [0, 0],
});
