import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/flash.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ring.png'), size: [240, 240], lifetime: [0.22, 0.22],
});
