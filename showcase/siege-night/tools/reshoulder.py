"""Moves the shoulders of a rigged one-mesh humanoid to where its arms hang from, and weights it anew:
reshoulder.py IN.glb OUT.glb --height M --shoulder OUT UP (in heights) [--skirt] [--held MATERIAL]"""
import argparse, sys
import bpy, numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ap = argparse.ArgumentParser()
ap.add_argument("src"); ap.add_argument("out")
ap.add_argument("--height", type=float, default=1.75)
ap.add_argument("--texture", type=int, default=2048)
ap.add_argument("--skirt", action="store_true")
ap.add_argument("--shoulder", type=float, nargs=2, default=(0.105, 0.815), help="how far out and how high the shoulder joints lie, in heights")
ap.add_argument("--held", help="the material of what the right hand holds")
a = ap.parse_args()

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=a.src)
body = max((o for o in bpy.data.objects if o.type == "MESH" and not o.name.startswith("Icosphere")), key=lambda o: len(o.data.vertices))
bpy.ops.object.select_all(action="DESELECT")
bpy.context.view_layer.objects.active = body
body.select_set(True)
body.modifiers.clear(); body.vertex_groups.clear()
bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
H0 = H = max((body.matrix_world @ Vector(c)).z for c in body.bound_box)
body.scale = tuple(s * a.height / H for s in body.scale)
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
KEEP = [body, next(o for o in bpy.data.objects if o.type == "ARMATURE")]
for o in list(bpy.data.objects):
    if o not in KEEP: bpy.data.objects.remove(o)
held = None
if a.held:
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT"); bpy.ops.mesh.separate(type="MATERIAL"); bpy.ops.object.mode_set(mode="OBJECT")
    parts = [o for o in bpy.data.objects if o.type == "MESH"]
    held = next(o for o in parts if a.held in o.data.materials[0].name)
    body = next(o for o in parts if o is not held)
    bpy.context.view_layer.objects.active = body
    print("held", len(held.data.polygons), "faces")
H = a.height
P = np.empty(len(body.data.vertices) * 3); body.data.vertices.foreach_get("co", P); P = P.reshape(-1, 3)

old = next(o for o in KEEP if o.type == "ARMATURE")
arm = old
S = a.height / (H0)
arm.data.transform(arm.matrix_world); arm.parent = None; arm.matrix_world.identity()
from mathutils import Matrix
arm.data.transform(Matrix.Scale(S, 4))
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode="EDIT")
eb = arm.data.edit_bones
for side in ("Left", "Right"):
    x = eb["Neck"].head.x + a.shoulder[0] * H * (1 if eb[side + "Arm"].head.x > 0 else -1)
    was = eb[side + "Arm"].head.copy()
    eb[side + "Arm"].head = (x, was.y, a.shoulder[1] * H)
    eb[side + "Shoulder"].tail = eb[side + "Arm"].head
    eb[side + "Arm"].tail = eb[side + "ForeArm"].head
    print(side, "shoulder", [round(v, 3) for v in was], "->", [round(v, 3) for v in eb[side + "Arm"].head])
    eb[side + "ForeArm"].tail = eb[side + "Hand"].head
bpy.ops.object.mode_set(mode="OBJECT")
kids = {b.name for b in arm.data.bones if b.children}
for b in arm.data.bones: b.use_deform = b.name not in ("Armature", "Root", "root") and not b.name.endswith("_end") and not b.name.endswith("_End") and "End" not in b.name
print("deform", [b.name for b in arm.data.bones if b.use_deform])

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
    L, R = names.index("LeftUpLeg"), names.index("RightUpLeg"); C, D = names.index("LeftLeg"), names.index("RightLeg")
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
neck = arm.data.bones["Head"].head_local.z
head = np.clip((P[:, 2] - neck - 0.03 * H) / (0.02 * H), 0, 1)[:, None] * (abs(P[:, 0:1]) < 0.12 * H)
B *= 1 - head; B[:, names.index("Head")] += head[:, 0]
keep = np.argsort(-B, 1)[:, :4]
bpy.data.objects.remove(proxy)
body.vertex_groups.clear()
groups = [body.vertex_groups.new(name=n) for n in names]
for i in range(len(P)):
    w = B[i, keep[i]]; w = w / w.sum()
    for k, x in zip(keep[i], w):
        if x > 0.01: groups[k].add([i], float(x), "REPLACE")
if held:
    held.vertex_groups.clear(); held.vertex_groups.new(name="RightHand").add(range(len(held.data.vertices)), 1.0, "REPLACE")
    bpy.ops.object.select_all(action="DESELECT"); held.select_set(True); body.select_set(True); bpy.context.view_layer.objects.active = body; bpy.ops.object.join()
body.modifiers.new("Armature", "ARMATURE").object = arm
body.parent = arm
for img in bpy.data.images:
    if img.size[0] > a.texture: img.scale(a.texture, a.texture)
bpy.ops.export_scene.gltf(filepath=a.out, export_format="GLB", export_animations=False, export_yup=True, export_image_format="JPEG", export_jpeg_quality=90)
print("rigged", a.out, flush=True)
import os; os._exit(0)
