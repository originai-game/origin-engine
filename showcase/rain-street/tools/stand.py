"""Makes the street's own standing clips from Quaternius' idles (CC0), whose feet
stand apart as a fighter's: `Stand` and `Speak`, straight-legged, with
the feet under the hips and the arms at the sides.   python stand.py UAL1_Standard.glb stand.glb   (bpy 4.2)
"""
import math, sys
import bpy
from mathutils import Matrix

src, out = sys.argv[1:3]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
bones, scene = arm.pose.bones, bpy.context.scene
for t in list(arm.animation_data.nla_tracks): arm.animation_data.nla_tracks.remove(t)

def turn(name, axis, angle, keep=()):
    """Turns a bone about its head in the model's axes; the bones in `keep` hold their own turn."""
    held = {k: bones[k].matrix.to_quaternion() for k in keep}
    b = bones[name]; h = Matrix.Translation(b.head)
    b.matrix = h @ Matrix.Rotation(angle, 4, axis) @ h.inverted() @ b.matrix
    bpy.context.view_layer.update()
    for k, q in held.items():
        b = bones[k]; b.matrix = Matrix.Translation(b.matrix.translation) @ q.to_matrix().to_4x4()
        bpy.context.view_layer.update()

made = []
for clip, name in (("Idle_Loop", "Stand"), ("Idle_Talking_Loop", "Speak")):
    source = next(a for a in bpy.data.actions if a.name.startswith(clip))
    first, last = (int(round(v)) for v in source.frame_range)
    poses = []
    for f in range(first, last + 1):
        arm.animation_data.action = source
        scene.frame_set(f)
        bpy.context.view_layer.update()
        # The legs stand as the rig's rest does, straight, the toes a little out; the chest squares up over them.
        chest = bones["spine_01"].matrix.to_quaternion()
        for n in ("root", "pelvis", *(f"{k}_{d}" for k in ("thigh", "calf", "foot", "ball") for d in "lr")): bones[n].matrix_basis = Matrix()
        bpy.context.view_layer.update()
        bones["spine_01"].matrix = Matrix.Translation(bones["spine_01"].matrix.translation) @ chest.to_matrix().to_4x4()
        bpy.context.view_layer.update()
        across = bones["upperarm_l"].head - bones["upperarm_r"].head
        turn("spine_01", "Z", -math.atan2(across.y, across.x))
        for d, s in (("l", 1), ("r", -1)):
            turn(f"thigh_{d}", "Z", s * 0.17)
            turn(f"thigh_{d}", "X", s * 0.035)
            shoulder, hand = bones[f"upperarm_{d}"].head.copy(), bones[f"hand_{d}"].head.copy()
            if name == "Stand":
                fall = shoulder.z - hand.z
                turn(f"upperarm_{d}", "Y", math.atan2(hand.x - shoulder.x, fall) - math.atan2(s * 0.235 - shoulder.x, fall))
                turn(f"upperarm_{d}", "X", -(math.atan2(hand.y - shoulder.y, fall) - math.atan2(-0.02 - shoulder.y, fall)))
        poses.append({b.name: (b.location.copy(), b.matrix_basis.to_quaternion()) for b in bones})
    action = bpy.data.actions.new(name); made.append(action); arm.animation_data.action = action
    for i, pose in enumerate(poses):
        for b in bones:
            b.rotation_mode = "QUATERNION"; b.location, b.rotation_quaternion = pose[b.name]
            b.keyframe_insert("location", frame=i); b.keyframe_insert("rotation_quaternion", frame=i)
    scene.frame_set(0); bpy.context.view_layer.update()
    print(name, [[round(v, 2) for v in bones[k].head] for k in ("hand_l", "hand_r", "foot_l", "foot_r")])
for a in list(bpy.data.actions):
    if a not in made: bpy.data.actions.remove(a)
for a in made:
    t = arm.animation_data.nla_tracks.new(); t.name = a.name; t.strips.new(a.name, 0, a)
arm.animation_data.action = None
bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_animation_mode="NLA_TRACKS", export_image_format="NONE")
