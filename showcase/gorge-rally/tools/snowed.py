"""Makes assets/models/nature/boulder-snow.glb: the boulder with snow lying on it, for the head of the valley.

snowed.py   (after nature.py)
"""
import json, os, struct

NATURE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/models/nature")
SNOW = 0.85

data = open(os.path.join(NATURE, "boulder.glb"), "rb").read()
size, = struct.unpack_from("<I", data, 12)
gltf, rest = json.loads(data[20:20 + size]), data[20 + size:]
for material in gltf["materials"]:
    material.setdefault("extras", {})["ogVariation"] = {"snow": SNOW}
text = json.dumps(gltf, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
with open(os.path.join(NATURE, "boulder-snow.glb"), "wb") as out:
    out.write(struct.pack("<4sIIII", b"glTF", 2, 20 + len(text) + len(rest), len(text), 0x4E4F534A) + text + rest)
