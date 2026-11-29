import { file, ref } from '@origingame/engine/author';
import base from '../embers.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/glint.png'), size: [8, 14],
  align: { kind: 'velocity', stretch: 0.12 }, rate: 42,
  speed: [60, 120], gravity: [0, 80, 0], spread: 10,
});
