import json, struct
S = "/home/user/workspace/repo/showcase/gorge-rally/assets/models/"; O = "/home/user/workspace/town/assets/models/"
def load(n):
    d = open(S + n + ".glb", "rb").read(); l = struct.unpack("<I", d[12:16])[0]
    return json.loads(d[20:20 + l]), d[20 + l:]
def save(n, j, rest):
    t = json.dumps(j).encode(); t += b" " * (-len(t) % 4)
    open(O + n + ".glb", "wb").write(struct.pack("<4sII", b"glTF", 2, 20 + len(t) + len(rest)) + struct.pack("<I4s", len(t), b"JSON") + t + rest)
def paint(j, name, color, **more):
    for m in j["materials"]:
        if m["name"] == name:
            p = m["pbrMetallicRoughness"]; p.pop("baseColorTexture", None); p["baseColorFactor"] = [*color, 1]; p.update(more)
for n, c in {"red": (0.33, 0.012, 0.012), "blue": (0.02, 0.07, 0.21), "white": (0.72, 0.71, 0.68), "green": (0.03, 0.1, 0.06), "silver": (0.42, 0.44, 0.46)}.items():
    j, rest = load("car-body"); paint(j, "paint", c); paint(j, "accent", (0.02, 0.02, 0.02)); paint(j, "strip", (0.02, 0.02, 0.02)); save("car-" + n, j, rest)
j, rest = load("wheel"); paint(j, "rim", (0.55, 0.55, 0.56), metallicFactor=1); save("wheel", j, rest)
j, rest = load("car-cabin"); save("cabin", j, rest)
