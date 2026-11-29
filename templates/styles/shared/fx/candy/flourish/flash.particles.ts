import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/flash.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/glint.png'), size: [300, 300], lifetime: [0.4, 0.4],
});
