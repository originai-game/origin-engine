import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/twinkle.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/coin.png'), size: [10, 16], rate: 4, lifetime: [0.8, 1.2],
});
