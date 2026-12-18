# Assembles a four-storey, six-bay street frontage from Poly Haven's
# modular_urban_apartments_facade kit (CC0), whose glTF lays its modules out
# as a catalogue. The frontage reuses the kit's buffers and textures; only
# the node list changes. Run after fetch-assets.py:
#
#   python3 -I tests/fixtures/quality-bench/make-frontage.py tests/fixtures/quality-bench
import json
import os
import sys

root = sys.argv[1]
kit = os.path.join(root, "assets/models/modular_urban_apartments_facade")
src = json.load(open(os.path.join(kit, "modular_urban_apartments_facade_2k.gltf")))
mesh = {n["name"]: n["mesh"] for n in src["nodes"]}

BAY = 3.0  # every standard module spans x in [-3, 0] from its node
PLINTH = 0.75  # base_standard's height: the ground floor stands on it
STOREY = 3.0
BAND = 0.5  # the dado's height: the band between storeys, closed so no sky shows through
nodes = []


LAP = 0.01  # the kit's modules only meet edge to edge: bands overlap their neighbours so no crack opens
# The dado and crown are open shells, their faces 4 cm proud of the wall with nothing under them: seen from
# the street the sky shows below them up to 4 cm times the view's slope, so they reach further down.
SKIRT = 0.05


def put(name, x, y, height=None):
    node = {"name": f"{name}@{len(nodes)}", "mesh": mesh[name], "translation": [x, y, 0.0]}
    if height is not None:
        # A band (base, dado, crown), in front of the walls: LAP wider to the left, `height` tall from y.
        node["scale"] = [1.0 + LAP / BAY, height[1] / height[0], 1.0]
    nodes.append(node)


bays = 6
for b in range(bays):
    x = (b + 1) * BAY - bays * BAY / 2  # centred on x 0
    put("base_standard_01", x, 0.0, (PLINTH, PLINTH + LAP))
    # Ground floor: a large door in the middle two bays, shop windows elsewhere.
    if b in (2, 3):
        put("wall_door_centered_large_01", x, PLINTH)
        put("door_centered_large_01", x, PLINTH)
    else:
        put("wall_window_centered_large_01", x, PLINTH)
        put("window_centered_large_01", x, PLINTH)
    put("cornice_standard_standard_01", x, PLINTH + STOREY + BAND - 0.2)  # the cornice tops the first band
    for floor in (1, 2, 3):
        y = PLINTH + floor * (STOREY + BAND)
        put("dado_standard_standard_01", x, y - BAND - SKIRT, (BAND, BAND + SKIRT + LAP))
        wall, window = ("wall_window_centered_double_01", "window_centered_double_01") if b % 2 else ("wall_window_centered_small_01", "window_centered_small_01")
        put(wall, x, y)
        put(window, x, y)
    put("crown_standard_standard_01", x, PLINTH + 3 * (STOREY + BAND) + STOREY - SKIRT, (0.75, 0.75 + SKIRT))
for b in range(bays + 1):
    x = b * BAY - bays * BAY / 2
    for floor in range(4):
        put("wall_pier_standard_01", x, PLINTH + floor * (STOREY + BAND))

out = dict(src)
out["nodes"] = nodes
out["scenes"] = [{"nodes": list(range(len(nodes)))}]
out["scene"] = 0
json.dump(out, open(os.path.join(kit, "frontage.gltf"), "w"))
print(len(nodes), "nodes")
