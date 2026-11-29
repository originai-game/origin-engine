import { file } from '@origingame/engine/author';
import base from '../../flourish/motes.particles.ts';
export default file.particles({ ...base.value,
  size: [4, 9], rate: 24, speed: [6, 20], gravity: [0, 28, 0], lifetime: [1.5, 2.4],
});
