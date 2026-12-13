import { file, ref } from '@origingame/engine/author';

export default file.import({
  kind: 'model',
  source: 'assets/anim/quaternius-ual/UAL2_Standard_RM.glb',
  animation: { rig: ref('base/anim/quaternius-ual/rig') },
});
