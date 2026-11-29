import { file } from '@origingame/engine/author';
import base from '../../flourish/rise.particles.ts';
export default file.particles({ ...base.value,
  size: [6, 12], gravity: [0, 150, 0], lifetime: [1.6, 2.2],
});
