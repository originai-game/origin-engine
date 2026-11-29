import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/rise.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/coin.png'), size: [10, 18], gravity: [0, 150, 0],
});
