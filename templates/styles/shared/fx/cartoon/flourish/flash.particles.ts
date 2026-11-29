import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/flash.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [280, 280], lifetime: [0.3, 0.3],
});
