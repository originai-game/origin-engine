import { file, ref } from '@origingame/engine/author';

export default file.import({
  kind: 'model',
  source: 'assets/anim/booca/runs.glb',
  animation: { rig: ref('base/anim/booca/rig'), rate: 60 },
});
