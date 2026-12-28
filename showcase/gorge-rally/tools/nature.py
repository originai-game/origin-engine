"""Makes assets/models/nature from Poly Haven's scans (CC0).

blender -b --factory-startup --python tools/nature.py -- <dir of the downloaded glTF folders> [name ...]

Each object stands on its own middle, thinned to its budget. The valley's stone is greywacke, so the
scans' desert browns are turned grey, and in the wood moss lies on what faces the sky.
The bushes and the ferns beside them are the scans' own objects, one to a file, unpainted.
"""
import os, sys
import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

SRC, *ONLY = sys.argv[sys.argv.index("--") + 1:]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/models/nature")
GREY, WET, DEAD = (0.93, 1.0, 1.06), (0.62, 0.66, 0.68), (0.8, 0.84, 0.82)
# What it is: the scan, which object of it by size order of its foot, triangles, the stone's grey and how far to it, moss.
JOBS = {
    "boulder": ("boulder_01", (1.28, 1.84), 14000, GREY, 0.9, 0),
    "slab": ("namaqualand_boulder_05", (1.36, 0.75), 14000, (0.7, 0.76, 0.8), 0.92, 0),
    "moss-rock-a": ("rock_moss_set_01", (2.24, 3.37), 9000, WET, 0.88, 1),
    "moss-rock-b": ("rock_moss_set_01", (2.13, 1.96), 9000, WET, 0.88, 1),
    "moss-rock-c": ("rock_moss_set_02", (1.95, 1.53), 9000, WET, 0.8, 1),
    "log": ("dead_tree_trunk", (3.05, 0.28), 14000, DEAD, 0.35, 0.85),
    "stump": ("tree_stump_01", (1.42, 1.59), 12000, DEAD, 0.35, 0.7),
}


def noise(n, cells, rng):
    g = rng.random((cells + 1, cells + 1)); t = np.linspace(0, cells, n, endpoint=False)
    i = t.astype(int); f = t - i; f = f * f * (3 - 2 * f)
    a = g[i][:, i] * (1 - f) + g[i][:, i + 1] * f; b = g[i + 1][:, i] * (1 - f) + g[i + 1][:, i + 1] * f
    return a * (1 - f[:, None]) + b * f[:, None]


def facing(mesh, n):
    """How far each texel's surface faces the sky, -1 to 1, from the mesh drawn over its own UVs."""
    out = np.full((n, n), -1.0, np.float32); mesh.calc_loop_triangles()
    uv = np.zeros(len(mesh.loops) * 2); mesh.uv_layers.active.data.foreach_get("uv", uv); uv = uv.reshape(-1, 2) * n
    up = np.zeros(len(mesh.vertices) * 3); mesh.vertices.foreach_get("normal", up); up = up.reshape(-1, 3)[:, 2]
    for t in mesh.loop_triangles:
        p = uv[list(t.loops)]; h = up[list(t.vertices)]
        lo, hi = np.maximum(np.floor(p.min(0)).astype(int) - 2, 0), np.minimum(np.ceil(p.max(0)).astype(int) + 2, n)
        if (hi <= lo).any(): continue
        x, y = np.meshgrid(np.arange(lo[0], hi[0]) + 0.5, np.arange(lo[1], hi[1]) + 0.5)
        d = (p[1, 1] - p[2, 1]) * (p[0, 0] - p[2, 0]) + (p[2, 0] - p[1, 0]) * (p[0, 1] - p[2, 1])
        if abs(d) < 1e-9: continue
        a = ((p[1, 1] - p[2, 1]) * (x - p[2, 0]) + (p[2, 0] - p[1, 0]) * (y - p[2, 1])) / d
        b = ((p[2, 1] - p[0, 1]) * (x - p[2, 0]) + (p[0, 0] - p[2, 0]) * (y - p[2, 1])) / d
        c = 1 - a - b; m = 2.5 / max(2.5, np.sqrt(abs(d)))  # a texel or two past its edges, so no seam shows
        inside = (a > -m) & (b > -m) & (c > -m); s = out[lo[1]:hi[1], lo[0]:hi[0]]
        s[inside] = (a * h[0] + b * h[1] + c * h[2])[inside]
    return out


def paint(mesh, material, grey, share, moss):
    link = next(l for l in material.node_tree.links if l.to_socket.name == "Base Color"); image = link.from_node.image
    n = image.size[0]; px = np.empty(n * n * 4, np.float32); image.pixels.foreach_get(px); px = px.reshape(n, n, 4)
    c = px[..., :3]; light = c @ np.array([0.3, 0.55, 0.15], np.float32)
    c = c * (1 - share) + light[..., None] * np.array(grey, np.float32) * share
    if moss:
        rng = np.random.default_rng(5); spots = 0.5 * noise(n, 14, rng) + 0.3 * noise(n, 45, rng) + 0.2 * noise(n, 160, rng)
        t = np.clip((facing(mesh, n) + (spots - 0.5) * 1.5 - (1.0 - 0.75 * moss)) / 0.3, 0, 1); t = t * t * (3 - 2 * t)
        fine = 0.55 + 0.9 * noise(n, 256, rng) * (0.5 + 0.5 * noise(n, 60, rng))
        tone = np.array([0.2, 0.245, 0.075], np.float32) + (spots[..., None] - 0.5) * np.array([0.16, 0.12, 0.02], np.float32)
        c = c * (1 - t[..., None]) + tone * (fine * (0.65 + 1.2 * light))[..., None] * t[..., None]
    px[..., :3] = np.clip(c, 0, 1); image.pixels.foreach_set(px.ravel()); image.update(); image.pack()


os.makedirs(OUT, exist_ok=True)
for name, (scan, foot, budget, grey, share, moss) in JOBS.items():
    if ONLY and name not in ONLY: continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, scan, scan + ".gltf"))
    best = None
    for o in [o for o in bpy.data.objects if o.type == "MESH"]:
        world = o.matrix_world.copy(); o.parent = None; o.data.transform(world); o.matrix_world = Matrix()
        v = np.array([p.co for p in o.data.vertices]); lo, hi = v.min(0), v.max(0); size = hi - lo
        miss = abs(size[0] - foot[0]) + abs(size[1] - foot[1])
        if best is None or miss < best[0]: best = (miss, o, lo, hi)
    miss, o, lo, hi = best
    bpy.ops.object.select_all(action="DESELECT"); o.select_set(True); bpy.context.view_layer.objects.active = o
    o.data.transform(Matrix.Translation(-Vector(((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, lo[2]))))
    # The import splits it along its seams, and thinning tears it apart there.
    b = bmesh.new(); b.from_mesh(o.data); bmesh.ops.remove_doubles(b, verts=b.verts, dist=1e-4); b.to_mesh(o.data); b.free()
    if o.data.has_custom_normals: bpy.ops.mesh.customdata_custom_splitnormals_clear()
    o.data.shade_smooth()
    n = sum(len(p.vertices) - 2 for p in o.data.polygons)
    if n > budget:
        o.modifiers.new("thin", "DECIMATE").ratio = budget / n; bpy.ops.object.modifier_apply(modifier="thin")
    paint(o.data, o.data.materials[0], grey, share, moss)
    path = os.path.join(OUT, name + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_image_format="JPEG", export_jpeg_quality=90, export_yup=True)
    print("MADE", name, "off by %.2f m" % miss, n, "->", min(n, budget), os.path.getsize(path) // 1024, "KB")
