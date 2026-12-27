"""Makes the rally's dressing: assets/models/dress/*.glb.

blender -b --factory-startup --python tools/dress.py

The arches the stage starts and ends under, blown up from black and yellow cloth; a length of course
tape between two stakes; and the boards that point round a bend. Each stands on its origin and is
met driving towards its -Y (the game's +Z).
"""
import math, os
import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
OUT, FONT = os.path.join(HERE, "../assets/models/dress"), os.path.join(HERE, "../assets/fonts/display/GorgeDisplay-Black.ttf")
INK, ACID, WHITE, PINE = (0.012, 0.013, 0.014), (0.61, 0.87, 0.0), (0.82, 0.83, 0.79), (0.42, 0.29, 0.16)


def material(name, color, rough):
    m = bpy.data.materials.get(name)
    if m: return m
    m = bpy.data.materials.new(name); m.use_nodes = True; b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1); b.inputs["Roughness"].default_value = rough
    return m


def mesh(name, verts, faces, mat, smooth=False, double=False):
    me = bpy.data.meshes.new(name); me.from_pydata(verts, [], faces); me.materials.append(mat); me.update()
    if smooth: me.shade_smooth()
    mat.use_backface_culling = not double
    o = bpy.data.objects.new(name, me); bpy.context.collection.objects.link(o); return o


def tube(name, line, radius, mat, pinch=0.0, every=1.1, sides=22):
    """A blown-up tube along a line, drawn in at its seams."""
    pts = [Vector(p) for p in line]; run = [0.0]
    for a, b in zip(pts, pts[1:]): run.append(run[-1] + (b - a).length)
    verts, faces = [], []
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized(); u = Vector((0, 1, 0)); v = t.cross(u).normalized()
        r = radius * (1 - pinch * math.exp(-((run[i] / every - round(run[i] / every)) * every / 0.07) ** 2))
        for k in range(sides):
            a = 2 * math.pi * k / sides; verts.append(p + (u * math.cos(a) + v * math.sin(a)) * r)
    for i in range(len(pts) - 1):
        for k in range(sides):
            a, b = i * sides + k, i * sides + (k + 1) % sides; faces.append((a, b, b + sides, a + sides))
    faces += [tuple(range(sides))[::-1], tuple(range(len(verts) - sides, len(verts)))]
    return mesh(name, verts, faces, mat, smooth=True)


def box(name, lo, hi, mat):
    x, y, z = zip(lo, hi); v = [(x[i], y[j], z[k]) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    return mesh(name, v, [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)], mat)


def letters(text, size, at, mat, back=False):
    c = bpy.data.curves.new(text, "FONT"); c.font = bpy.data.fonts.load(FONT, check_existing=True); c.body = text; c.size = size
    c.align_x = "CENTER"; c.align_y = "CENTER"; c.extrude = 0.006; c.shear = 0.2; c.resolution_u = 3; c.materials.append(mat)
    o = bpy.data.objects.new(text, c); bpy.context.collection.objects.link(o)
    o.location = at; o.rotation_euler = (math.pi / 2, 0, math.pi if back else 0); return o


def save(name):
    bpy.ops.object.select_all(action="SELECT"); bpy.context.view_layer.objects.active = bpy.context.selected_objects[0]
    bpy.ops.object.convert(target="MESH"); bpy.ops.object.join(); bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    path = os.path.join(OUT, name + ".glb"); bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True)
    print("MADE", name, len(bpy.context.object.data.polygons), os.path.getsize(path) // 1024, "KB")


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True); os.makedirs(OUT, exist_ok=True)
    return material("cloth-black", INK, 0.42), material("cloth-yellow", ACID, 0.42), material("print-white", WHITE, 0.5), material("pine", PINE, 0.9)


for name, word in (("arch-start", "START"), ("arch-finish", "FINISH")):
    ink, acid, white, pine = clear()
    half, top, bend, r = 5.6, 5.7, 1.5, 0.52
    line = [(-half, 0, z * 0.07) for z in range(int((top - bend) / 0.07))]
    line += [(-half + bend - bend * math.cos(a), 0, top - bend + bend * math.sin(a)) for a in [math.pi / 2 * i / 24 for i in range(25)]]
    line += [(x, 0, z) for x, _, z in ((-half + bend + i * 0.07, 0, top) for i in range(1, int((half - bend) / 0.07)))]
    line = line + [(0, 0, top)] + [(-x, 0, z) for x, _, z in reversed(line)]
    foot = next(i for i, p in enumerate(line) if p[2] > 2.2)
    tube("left", line[:foot + 1], r, acid, 0.05); tube("over", line[foot:-foot], r * 0.985, ink, 0.05); tube("right", line[-foot - 1:], r, acid, 0.05)
    for y, back in ((-r - 0.05, False), (r + 0.05, True)):
        face = -1 if not back else 1
        box("board", (-3.9, min(y, y + 0.03 * face), top - 0.62), (3.9, max(y, y + 0.03 * face), top + 0.78), ink)
        box("edge", (-3.9, min(y, y + 0.036 * face), top - 0.62), (3.9, max(y, y + 0.036 * face), top - 0.5), acid)
        letters("ALPINE RALLY", 0.78, (0, y + 0.04 * face, top + 0.35), white, back); letters(word, 0.42, (0, y + 0.04 * face, top - 0.22), acid, back)
    for s in (-1, 1):
        box("weight", (s * half - 0.75, -0.75, 0), (s * half + 0.75, 0.75, 0.22), ink)
    save(name)

ink, acid, white, pine = clear()
# Four metres of tape, from the stake at its origin along +X, sagging, turning in the wind, its stripes slanted.
box("stake", (-0.022, -0.022, -0.35), (0.022, 0.022, 1.12), pine)
box("head", (-0.024, -0.024, 1.0), (0.024, 0.024, 1.125), acid)
steps = 40; v = []
for i in range(steps * 2 + 1):
    t = i / (steps * 2); sag = -0.16 * 4 * t * (1 - t); twist = 0.7 * math.sin(t * 9.0) * math.sin(math.pi * t)
    c = Vector((t * 4, 0.03 * math.sin(t * 7) * math.sin(math.pi * t), 0.93 + sag)); d = Vector((0, math.sin(twist), math.cos(twist))) * 0.04
    v += [c - d, c + d]
for k, mat in ((0, acid), (1, ink)):
    f = [(2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1) for i in range(steps * 2) if (i // 4) % 2 == k]; mesh("tape%d" % k, v, f, mat, double=True)
save("tape")

for name, side in (("bend-left", -1), ("bend-right", 1)):
    ink, acid, white, pine = clear()
    for x in (-0.62, 0.62): box("post", (x - 0.035, 0.0, -0.4), (x + 0.035, 0.07, 1.25), pine)
    box("board", (-0.95, -0.025, 0.62), (0.95, 0.0, 1.3), ink)
    for k in (-0.55, 0.0, 0.55):
        a, w, h, y = 0.2 * side, 0.2 * side, 0.27, -0.031
        p = [(k - a, y, 0.96 + h), (k - a + w, y, 0.96 + h), (k + a, y, 0.96), (k - a + w, y, 0.96 - h), (k - a, y, 0.96 - h), (k + a - w, y, 0.96)]
        f = [(0, 5, 2, 1), (5, 4, 3, 2)]; mesh("chevron", p, f if side > 0 else [q[::-1] for q in f], acid)
    save(name)
