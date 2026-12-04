import { file } from "@origingame/engine/author";

// The Tripo motion library's biped: its bone names, for og.anim.retarget.
export default file.rig({
  bones: {
    hips: "Hip",
    spine: "Waist",
    chest: "Spine02",
    neck: "NeckTwist01",
    head: "Head",
    leftShoulder: "L_Clavicle",
    leftUpperArm: "L_Upperarm",
    leftLowerArm: "L_Forearm",
    leftHand: "L_Hand",
    rightShoulder: "R_Clavicle",
    rightUpperArm: "R_Upperarm",
    rightLowerArm: "R_Forearm",
    rightHand: "R_Hand",
    leftUpperLeg: "L_Thigh",
    leftLowerLeg: "L_Calf",
    leftFoot: "L_Foot",
    leftToes: "L_ToeBase",
    rightUpperLeg: "R_Thigh",
    rightLowerLeg: "R_Calf",
    rightFoot: "R_Foot",
    rightToes: "R_ToeBase",
  },
});
