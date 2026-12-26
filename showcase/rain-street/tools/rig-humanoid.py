"""Rigs a one-mesh humanoid (a GLB in an A pose, facing glTF +Z, feet on the ground)
to the bone names `file.rig({ scheme: "ue" })` reads, so the engine retargets
base/anim/quaternius-ual clips onto it.

  uv venv --python 3.11 v && uv pip install --python v/bin/python bpy==4.2.0 \\
      --extra-index-url https://download.blender.org/pypi/
  v/bin/python rig-humanoid.py in.glb out.glb --height 1.76 [--texture 2048] [--skirt]

Joints are found on the mesh itself: arms by cross-sections back from the
fingertips, without the body beside them, legs by slices. Weights are Blender's bone heat, solved on a
watertight voxel copy (a generated mesh is not one, and bone heat fails on it)
and carried back to the nearest points. Hands have no finger bones.
The normals are made again across the seams of the texture, where a generated
mesh breaks them by 20 degrees and more, and the one material becomes three:
skin, which light goes through, hair, which does not shine, and the rest.
--skirt softens the legs' split under an apron or a long coat.
"""
import argparse, sys
import bpy, numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ap = argparse.ArgumentParser()
ap.add_argument("src"); ap.add_argument("out")
ap.add_argument("--height", type=float, default=1.75)
ap.add_argument("--texture", type=int, default=2048)
ap.add_argument("--skirt", action="store_true")
a = ap.parse_args()

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=a.src)
body = next(o for o in bpy.data.objects if o.type == "MESH")
bpy.context.view_layer.objects.active = body
body.select_set(True)
bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
H = max((body.matrix_world @ Vector(c)).z for c in body.bound_box)
body.scale = tuple(s * a.height / H for s in body.scale)
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
for o in list(bpy.data.objects):
    if o is not body: bpy.data.objects.remove(o)
H = a.height
P = np.empty(len(body.data.vertices) * 3); body.data.vertices.foreach_get("co", P); P = P.reshape(-1, 3)

def middle(q):
    """The middle of a cross-section, which a denser side does not pull."""
    return (q.min(0) + q.max(0)) / 2

def limb(q, t, d, out):
    """The middle of an arm's cross-section at `d` along it: from its outer side in to the first gap, so the body beside it is left out."""
    s = q[abs(t - d * H) < 0.012 * H]
    u = s @ out
    order = np.argsort(-u); gaps = np.flatnonzero(np.diff(-u[order]) > 0.01 * H)
    return middle(s[order[: gaps[0] + 1]] if len(gaps) else s)

joints = {}
for side, sx in (("l", 1), ("r", -1)):
    q = P * [sx, 1, 1]
    # Arm: back from the fingertips along it, twice so the axis settles.
    tip = q[q[:, 0] > np.quantile(q[:, 0], 0.998)].mean(0)
    shoulder = np.array([0.105 * H, middle(q[abs(q[:, 2] - 0.8 * H) < 0.01 * H])[1], 0.815 * H])
    at = {}
    axis = (shoulder - tip) / np.linalg.norm(shoulder - tip)
    for _ in range(2):
        t = (q - tip) @ axis
        out = np.array([-axis[2], 0, axis[0]]); out *= np.sign(out[0]) / np.linalg.norm(out)
        for name, d in (("hand", 0.105), ("lowerarm", 0.25)): at[name] = limb(q, t, d, out)
        axis = (at["lowerarm"] - at["hand"]) / np.linalg.norm(at["lowerarm"] - at["hand"])
    # The arm hangs straight in the A pose, but a loose sleeve sags in and down from it:
    # the elbow is on the line from shoulder to hand, as far back as the sleeve is.
    down = at["hand"] - shoulder
    k = (at["lowerarm"] - shoulder) @ down / (down @ down)
    at["lowerarm"] = np.array([shoulder[0] + k * down[0], at["lowerarm"][1], shoulder[2] + k * down[2]])
    at["tip"] = tip
    at["upperarm"] = shoulder
    at["clavicle"] = np.array([0.015 * H, shoulder[1], 0.825 * H])
    # Leg: the middle of each trouser leg's slice.
    def leg(z, x0=0.0):
        s = q[(abs(q[:, 2] - z * H) < 0.01 * H) & (q[:, 0] > x0) & (q[:, 0] < 0.2 * H)]
        return middle(s)
    at["calf"] = leg(0.28); at["foot"] = leg(0.055)
    knee, ankle = at["calf"], at["foot"]
    hip = knee + (knee - ankle) * 0.85
    at["thigh"] = np.array([min(max(hip[0], 0.045 * H), 0.06 * H), middle(P[abs(P[:, 2] - 0.52 * H) < 0.01 * H])[1], 0.525 * H])
    sole = q[(q[:, 2] < 0.04 * H) & (q[:, 0] > 0)]
    toe = sole[:, 1].min()
    ankle[1] = max(ankle[1], sole[:, 1].max() - 0.05 * H)
    along = middle(sole[sole[:, 1] < toe + 0.04 * H])[0]
    at["ball"] = np.array([(along + ankle[0]) / 2, toe + 0.045 * H, 0.012 * H])
    at["toe"] = np.array([along, toe, 0.012 * H])
    for k, v in at.items(): joints[f"{k}_{side}"] = Vector(v * [sx, 1, 1])

def spine(z):
    s = P[(abs(P[:, 2] - z * H) < 0.01 * H) & (abs(P[:, 0]) < 0.07 * H)]
    return Vector((0, middle(s)[1] + 0.012 * H, z * H))

arm = bpy.data.objects.new("Armature", bpy.data.armatures.new("Armature"))
bpy.context.collection.objects.link(arm)
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode="EDIT")
def bone(name, parent, head, tail, deform=True):
    b = arm.data.edit_bones.new(name); b.head, b.tail, b.use_deform = head, tail, deform
    if parent: b.parent = arm.data.edit_bones[parent]
zs = [0.545, 0.59, 0.665, 0.745, 0.845, 0.885]
s = [spine(z) for z in zs]
# A collar or a hood pulls the neck's slice back and the chin the next one forward:
# the head sits under the middle of the skull, and the neck leans to it as the clips' own does.
s[5].y = middle(P[abs(P[:, 2] - 0.94 * H) < 0.01 * H])[1] + 0.012 * H
s[4].y = s[5].y + np.tan(np.radians(11)) * (s[5].z - s[4].z)
bone("root", None, (0, 0, 0), (0, 0.3, 0), False)
for i, n in enumerate(["pelvis", "spine_01", "spine_02", "spine_03", "neck_01"]):
    bone(n, "root" if i == 0 else ["pelvis", "spine_01", "spine_02", "spine_03"][i - 1], s[i], s[i + 1])
bone("Head", "neck_01", s[5], (0, s[5].y, 0.99 * H))
for d in "lr":
    j = lambda k: joints[f"{k}_{d}"]
    bone(f"clavicle_{d}", "spine_03", j("clavicle"), j("upperarm"))
    bone(f"upperarm_{d}", f"clavicle_{d}", j("upperarm"), j("lowerarm"))
    bone(f"lowerarm_{d}", f"upperarm_{d}", j("lowerarm"), j("hand"))
    bone(f"hand_{d}", f"lowerarm_{d}", j("hand"), j("tip"))
    bone(f"thigh_{d}", "pelvis", j("thigh"), j("calf"))
    bone(f"calf_{d}", f"thigh_{d}", j("calf"), j("foot"))
    bone(f"foot_{d}", f"calf_{d}", j("foot"), j("ball"))
    bone(f"ball_{d}", f"foot_{d}", j("ball"), j("toe"))
bpy.ops.object.mode_set(mode="OBJECT")

# Bone heat on a watertight copy: when a grid leaves a shell it cannot solve, another does not.
for voxel in (0.0075, 0.01, 0.0125, 0.006, 0.015):
    proxy = body.copy(); proxy.data = body.data.copy(); bpy.context.collection.objects.link(proxy)
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = proxy; proxy.select_set(True)
    m = proxy.modifiers.new("v", "REMESH"); m.mode = "VOXEL"; m.voxel_size = voxel * H
    bpy.ops.object.modifier_apply(modifier="v")
    arm.select_set(True); bpy.context.view_layer.objects.active = arm
    bpy.ops.object.parent_set(type="ARMATURE_AUTO")
    names = [g.name for g in proxy.vertex_groups]
    W = np.zeros((len(proxy.data.vertices), len(names)))
    for v in proxy.data.vertices:
        for g in v.groups: W[v.index, g.group] = g.weight
    empty = W.sum(1) < 1e-6
    print(f"bone heat at {voxel} H: {int(empty.sum())} of {len(W)} vertices without weight")
    if empty.mean() < 0.05: break
    bpy.data.objects.remove(proxy)
else: sys.exit("bone heat failed: check the pose and that the limbs are apart")
# A closed shell inside the body has no bone in sight: it follows the nearest skin.
from mathutils.kdtree import KDTree
solved = np.flatnonzero(~empty); kd = KDTree(len(solved))
for i in solved: kd.insert(proxy.data.vertices[i].co, int(i))
kd.balance()
for i in np.flatnonzero(empty): W[i] = W[kd.find(proxy.data.vertices[i].co)[1]]

def smooth(W, times):
    """Averages each vertex with its neighbours."""
    e = np.empty(len(proxy.data.edges) * 2, dtype=np.int64); proxy.data.edges.foreach_get("vertices", e); e = e.reshape(-1, 2)
    n = np.bincount(e.ravel(), minlength=len(W))[:, None] + 1
    for _ in range(times):
        S = W.copy(); np.add.at(S, e[:, 0], W[e[:, 1]]); np.add.at(S, e[:, 1], W[e[:, 0]]); W = S / n
    return W
W = smooth(W, 3)
Q = np.empty(len(W) * 3); proxy.data.vertices.foreach_get("co", Q); Q = Q.reshape(-1, 3)
if a.skirt:
    # Cloth between the legs takes from both, more so the nearer the middle.
    L, R = names.index("thigh_l"), names.index("thigh_r"); C, D = names.index("calf_l"), names.index("calf_r")
    band = np.clip((Q[:, 2] / H - 0.3) / 0.05, 0, 1) * np.clip((0.56 - Q[:, 2] / H) / 0.04, 0, 1)
    side = 1 / (1 + np.exp(-Q[:, 0] / (0.035 * H)))
    legs = W[:, L] + W[:, R] + W[:, C] + W[:, D]
    for k in (C, D): W[:, k] *= 1 - band
    W[:, L] = W[:, L] * (1 - band) + legs * side * band; W[:, R] = W[:, R] * (1 - band) + legs * (1 - side) * band

# Back to the body: the weights at the nearest point of the copy's surface.
proxy.data.calc_loop_triangles()
tris = np.array([t.vertices[:] for t in proxy.data.loop_triangles])
tree = BVHTree.FromPolygons([Vector(v) for v in Q], tris.tolist())
B = np.zeros((len(P), len(names)))
for i, p in enumerate(P):
    at, _, t, _ = tree.find_nearest(Vector(p))
    d = 1 / (np.linalg.norm(Q[tris[t]] - np.array(at), axis=1) + 1e-6)
    B[i] = (W[tris[t]] * (d / d.sum())[:, None]).sum(0)
# The skull does not bend.
head = np.clip((P[:, 2] / H - 0.875) / 0.02, 0, 1)[:, None]
B *= 1 - head; B[:, names.index("Head")] += head[:, 0]
keep = np.argsort(-B, 1)[:, :4]
bpy.data.objects.remove(proxy)
body.vertex_groups.clear()
groups = [body.vertex_groups.new(name=n) for n in names]
for i in range(len(P)):
    w = B[i, keep[i]]; w = w / w.sum()
    for k, x in zip(keep[i], w):
        if x > 0.01: groups[k].add([i], float(x), "REPLACE")

# One normal at each point, whatever seams of the texture meet there, by the area of the faces round it.
F = np.array([p.vertices[:] for p in body.data.polygons])
_, point = np.unique(np.round(P / H * 2e4).astype(np.int64), axis=0, return_inverse=True); point = point.ravel()
face_n = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]])
N = np.zeros((point.max() + 1, 3))
for k in range(3): np.add.at(N, point[F[:, k]], face_n)
N /= np.linalg.norm(N, axis=1, keepdims=True) + 1e-12
body.data.polygons.foreach_set("use_smooth", np.ones(len(F), dtype=bool))
body.data.normals_split_custom_set_from_vertices(N[point].tolist())

# Skin by its colour. What is not skin on the head is hair where it is one large piece: brows, eyes and
# lips are small ones in the skin, and glasses are metal.
base = body.data.materials[0]
shader = next(n for n in base.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
uv = np.empty(len(body.data.loops) * 2, dtype=np.float32); body.data.uv_layers[0].data.foreach_get("uv", uv)
mid = uv.reshape(-1, 3, 2).mean(1) % 1
def sample(image):
    """The image's colour at each face's middle."""
    pixels = np.empty(image.size[0] * image.size[1] * 4, dtype=np.float32); image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(image.size[1], image.size[0], 4)
    return pixels[(mid[:, 1] * image.size[1]).astype(int), (mid[:, 0] * image.size[0]).astype(int), :3]
c = sample(shader.inputs["Base Color"].links[0].from_node.image)
metal = sample(shader.inputs["Metallic"].links[0].from_node.inputs[0].links[0].from_node.image)[:, 2] > 0.3
skin = (c[:, 0] > 0.4) & (c[:, 0] > 1.15 * c[:, 1]) & (c[:, 1] > 1.02 * c[:, 2]) & (c[:, 2] > 0.35 * c[:, 0])
high = P[F].mean(1)[:, 2] / H

def pieces(chosen):
    """The connected pieces of the chosen faces: a piece's number for each, and each piece's share of the area."""
    root = np.arange(point.max() + 1)
    def find(i):
        while root[i] != i: root[i] = root[root[i]]; i = root[i]
        return i
    for f in point[F[chosen]]:
        a0 = find(f[0]); root[find(f[1])] = a0; root[find(f[2])] = a0
    piece = np.array([find(i) for i in point[F[chosen][:, 0]]])
    return piece, np.bincount(piece, np.linalg.norm(face_n[chosen], axis=1) / 2) / H**2
head_at = np.flatnonzero(~skin & ~metal & (high > 0.86)); piece, size = pieces(head_at)
kind = np.where(skin & ~metal, 1, 0)
kind[head_at] = np.where(size[piece] > 0.006, 2, 1)
# A stray skin-coloured face in the clothes stays cloth.
bare = np.flatnonzero(skin); piece, size = pieces(bare); kind[bare] = np.where(size[piece] > 0.0004, 1, 0)
print("faces: cloth, skin, hair", np.bincount(kind, minlength=3).tolist())
for name, extra in (("skin", {"subsurface": 0.7}), ("hair", None)):
    m = base.copy(); m.name = name
    if extra: m["ogMaterial"] = extra
    else:
        b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        for k, v in (("Roughness", 0.85), ("Metallic", 0.0)):
            for l in list(b.inputs[k].links): m.node_tree.links.remove(l)
            b.inputs[k].default_value = v
    body.data.materials.append(m)
base.name = "cloth"
body.data.polygons.foreach_set("material_index", kind.astype(np.int32)); body.data.update()
body.modifiers.new("Armature", "ARMATURE").object = arm
body.parent = arm
for img in bpy.data.images:
    if img.size[0] > a.texture: img.scale(a.texture, a.texture)
bpy.ops.export_scene.gltf(filepath=a.out, export_format="GLB", export_animations=False, export_yup=True, export_extras=True, export_image_format="JPEG", export_jpeg_quality=90)
print("rigged", a.out, {k: [round(x, 3) for x in v] for k, v in joints.items() if k.endswith("_l")})
