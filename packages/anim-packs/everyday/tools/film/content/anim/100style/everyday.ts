import { file, ref } from '@origingame/engine/author';

export default file.import({
  kind: 'model',
  source: 'assets/anim/100style/everyday.glb',
  animation: { rig: ref('base/anim/100style/rig'), rate: 60 },
});
