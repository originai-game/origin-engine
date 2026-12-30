import { file } from '@origingame/engine/author';

/** Tripo's own skeleton, whose bone names the engine does not know. Waist lies on Hip, so the spine begins at Spine01. */
export default file.rig({ bones: {
  hips: 'Hip', spine: 'Spine01', chest: 'Spine02', upperChest: null, neck: 'NeckTwist01', head: 'Head',
  leftShoulder: 'L_Clavicle', leftUpperArm: 'L_Upperarm', leftLowerArm: 'L_Forearm', leftHand: 'L_Hand',
  rightShoulder: 'R_Clavicle', rightUpperArm: 'R_Upperarm', rightLowerArm: 'R_Forearm', rightHand: 'R_Hand',
  leftUpperLeg: 'L_Thigh', leftLowerLeg: 'L_Calf', leftFoot: 'L_Foot', leftToes: null,
  rightUpperLeg: 'R_Thigh', rightLowerLeg: 'R_Calf', rightFoot: 'R_Foot', rightToes: null,
} });
