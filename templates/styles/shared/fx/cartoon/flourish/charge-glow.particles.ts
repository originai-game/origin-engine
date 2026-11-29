import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/charge-glow.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [220, 220], rotation: [15, 15],
});
