import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/twinkle.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ring.png'), size: [10, 16], rate: 4, rotation: [0, 0],
});
