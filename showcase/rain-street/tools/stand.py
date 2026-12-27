"""Makes the street's own standing clips from Quaternius' idles (CC0), whose feet
stand apart as a fighter's: `Stand`, and a way of speaking for each: `Speak`
with both hands, `SpeakOne` with one, `SpeakFolded` with the hands laid together
at the waist, `SpeakBehind` with them behind the back, `SpeakCounter` with them
resting on a counter in front. All straight-legged, with
the feet under the hips. `Walk` is Walk_Formal_Loop, whose knees never come
under 25 degrees, with the hips raised until the leg that bears him is nearly
straight; the feet keep their places on the ground and their times.   python stand.py UAL1_Standard.glb stand.glb   (bpy 4.2)
"""
import math, sys
import bpy
from mathutils import Matrix, Vector

src, out = sys.argv[1:3]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.scene.render.fps = 30  # the clips' own rate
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

def aim(name, to):
    """Turns a bone the short way so that its child lies towards `to`."""
    b = bones[name]; child = {"upperarm": "lowerarm", "lowerarm": "hand", "thigh": "calf", "calf": "foot"}[name[:-2]] + name[-2:]
    q = (bones[child].head - b.head).rotation_difference(to - b.head)
    b.matrix = Matrix.Translation(b.head) @ q.to_matrix().to_4x4() @ Matrix.Translation(-b.head) @ b.matrix
    bpy.context.view_layer.update()

def reach(d, hand, elbow, fingers, palm):
    """Puts a hand somewhere, its elbow towards `elbow`, the fingers and the palm facing as told."""
    a, u, f = bones[f"upperarm_{d}"].head.copy(), (bones[f"lowerarm_{d}"].head - bones[f"upperarm_{d}"].head).length, (bones[f"hand_{d}"].head - bones[f"lowerarm_{d}"].head).length
    way = hand - a; far = min(way.length, (u + f) * 0.995); way.normalize()
    along = (u * u - f * f + far * far) / (2 * far)
    out = (elbow - way * elbow.dot(way)).normalized()
    aim(f"upperarm_{d}", a + way * along + out * math.sqrt(max(u * u - along * along, 0)))
    aim(f"lowerarm_{d}", a + way * far)
    def frame(y, z):
        y = y.normalized(); x = y.cross(z).normalized()
        return Matrix((x, y, x.cross(y))).transposed()
    b = bones[f"hand_{d}"]; knuckle = lambda k: bones[f"{k}_01_{d}"].head
    now = (knuckle("index") - knuckle("pinky")).cross(knuckle("middle") - b.head) * (1 if d == "l" else -1)
    q = frame(fingers, palm) @ frame(knuckle("middle") - b.head, now).transposed()
    b.matrix = Matrix.Translation(b.head) @ q.to_4x4() @ Matrix.Translation(-b.head) @ b.matrix
    bpy.context.view_layer.update()

# hand, elbow, fingers, palm of the left arm and of the right; the model looks along -Y, its left is +X.
V = Vector
HELD = {
    "SpeakFolded": {"l": (V((0.05, -0.23, 1.0)), V((1, 0.5, -0.3)), V((-1, -0.1, -0.35)), V((0, 1, 0))), "r": (V((-0.06, -0.27, 1.02)), V((-1, 0.5, -0.3)), V((1, -0.1, -0.35)), V((0, 1, 0)))},
    "SpeakBehind": {"l": (V((0.08, 0.19, 0.98)), V((1, 0.6, 0)), V((-1, 0, -0.5)), V((0, 1, 0))), "r": (V((-0.06, 0.23, 1.0)), V((-1, 0.6, 0)), V((1, 0, -0.5)), V((0, 1, 0)))},
    "SpeakCounter": {"l": (V((0.1, -0.36, 1.1)), V((1, 0.4, -0.5)), V((-0.8, -0.6, 0)), V((0, 0, -1))), "r": (V((-0.17, -0.4, 1.1)), V((-1, 0.4, -0.5)), V((0.6, -0.8, 0)), V((0, 0, -1)))},
}

def walk():
    """The poses of Walk_Formal_Loop on straighter legs."""
    scene.frame_set(0)
    arm.animation_data.action = next(a for a in bpy.data.actions if a.name.startswith("Walk_Formal_Loop"))
    first, last = (int(round(v)) for v in arm.animation_data.action.frame_range)
    n, legs = last - first, "lr"  # the last frame is the first again
    def show(f): scene.frame_set(first + f); bpy.context.view_layer.update()
    at = []
    for f in range(n):
        show(f); at.append({k + d: bones[f"{k}_{d}"].head.copy() for k in ("thigh", "calf", "foot", "ball") for d in legs})
    long = {d: ((at[0]["calf" + d] - at[0]["thigh" + d]).length, (at[0]["foot" + d] - at[0]["calf" + d]).length) for d in legs}
    def reach_of(d, bend): a, b = long[d]; return math.sqrt(a * a + b * b + 2 * a * b * math.cos(math.radians(bend)))
    # A foot is down while its heel or its ball is within 15 mm of its lowest and it goes back with the ground; in the air its leg keeps its own bend.
    low = {k + d: min(p[k + d].z for p in at) for k in ("foot", "ball") for d in legs}
    down = {d: [min(at[f][k + d].z - low[k + d] for k in ("foot", "ball")) < 0.015 and at[(f + 1) % n]["ball" + d].y > at[f - 1]["ball" + d].y for f in range(n)] for d in legs}
    def held(d, f):
        away = min(min((f - g) % n, (g - f) % n) for g in range(n) if down[d][g]); t = max(0, 1 - away / 5)
        return t * t * (3 - 2 * t)
    def room(f):
        up = []
        for d in legs:
            if not down[d][f]: continue
            h, a = at[f]["thigh" + d], at[f]["foot" + d]
            up.append(a.z + math.sqrt(reach_of(d, BEND) ** 2 - (h.x - a.x) ** 2 - (h.y - a.y) ** 2) - h.z)
        return max(0, min(up)) if up else 1
    rise = [room(f) for f in range(n)]
    rise = [min(rise[(f + k) % n] for k in (-2, -1, 0, 1, 2)) for f in range(n)]
    soft = [math.exp(-k * k / 4.5) for k in range(-5, 6)]
    rise = [sum(s * rise[(f + k) % n] for k, s in zip(range(-5, 6), soft)) / sum(soft) for f in range(n)]
    poses = []
    for f in range(n):
        show(f)
        feet = {d: bones[f"foot_{d}"].matrix.to_quaternion() for d in legs}
        bones["pelvis"].matrix = Matrix.Translation((0, 0, rise[f])) @ bones["pelvis"].matrix
        bpy.context.view_layer.update()
        for d in legs:
            w = held(d, f)
            if not w: continue
            h, knee, ankle = (bones[f"{k}_{d}"].head.copy() for k in ("thigh", "calf", "foot"))
            to = ankle - Vector((0, 0, rise[f] * w)); a, b = long[d]
            way = to - h; far = min(way.length, reach_of(d, 1)); way.normalize()
            out = knee - h; out = (out - way * out.dot(way)).normalized()
            along = (a * a - b * b + far * far) / (2 * far)
            aim(f"thigh_{d}", h + way * along + out * math.sqrt(max(a * a - along * along, 0)))
            aim(f"calf_{d}", h + way * far)
            foot = bones[f"foot_{d}"]
            foot.matrix = Matrix.Translation(foot.matrix.translation) @ feet[d].to_matrix().to_4x4()
            bpy.context.view_layer.update()
        poses.append({b.name: (b.location.copy(), b.matrix_basis.to_quaternion()) for b in bones})
    print("Walk rise mm", [round(r * 1000) for r in rise], {d: "".join("#" if v else "." for v in down[d]) for d in legs})
    return poses + poses[:1]
BEND = 10  # degrees: never locked

def keep(name, poses):
    action = bpy.data.actions.new(name); made.append(action); arm.animation_data.action = action
    for i, pose in enumerate(poses):
        for b in bones:
            b.rotation_mode = "QUATERNION"; b.location, b.rotation_quaternion = pose[b.name]
            b.keyframe_insert("location", frame=i); b.keyframe_insert("rotation_quaternion", frame=i)

made = []
for clip, name in (("Idle_Loop", "Stand"), ("Idle_Talking_Loop", "Speak"), ("Idle_Talking_Loop", "SpeakOne"), ("Idle_Talking_Loop", "SpeakFolded"), ("Idle_Talking_Loop", "SpeakBehind"), ("Idle_Talking_Loop", "SpeakCounter")):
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
            if name == "Stand" or (name == "SpeakOne" and d == "l"):
                fall = shoulder.z - hand.z
                turn(f"upperarm_{d}", "Y", math.atan2(hand.x - shoulder.x, fall) - math.atan2(s * 0.235 - shoulder.x, fall))
                turn(f"upperarm_{d}", "X", -(math.atan2(hand.y - shoulder.y, fall) - math.atan2(-0.02 - shoulder.y, fall)))
        if name in HELD:
            chest = (bones["upperarm_l"].head + bones["upperarm_r"].head) / 2
            if f == first: rest = chest.copy()
            for d, (hand, *way) in HELD[name].items(): reach(d, hand + chest - rest, *way)
        poses.append({b.name: (b.location.copy(), b.matrix_basis.to_quaternion()) for b in bones})
    keep(name, poses)
    scene.frame_set(0); bpy.context.view_layer.update()
    print(name, [[round(v, 2) for v in bones[k].head] for k in ("hand_l", "hand_r", "foot_l", "foot_r")])
keep("Walk", walk())
for a in list(bpy.data.actions):
    if a not in made: bpy.data.actions.remove(a)
for a in made:
    t = arm.animation_data.nla_tracks.new(); t.name = a.name; t.strips.new(a.name, 0, a)
arm.animation_data.action = None
bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_animation_mode="NLA_TRACKS", export_image_format="NONE")
