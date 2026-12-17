# Fetches every CC0 file the quality bench uses into assets/ and writes
# assets.lock.json with each file's URL, sha256 and licence; then run
# make-frontage.py. The binaries are not committed: this pins them.
#
#   python3 -I tests/fixtures/quality-bench/fetch-assets.py tests/fixtures/quality-bench
import hashlib, io, json, sys, urllib.request, os, zipfile
root = sys.argv[1]
def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "origin-engine-quality-bench"})) as r: return r.read()
def api(id): return json.loads(get(f"https://api.polyhaven.com/files/{id}"))
entries = []
def add(path, url, licence, data=None):
    data = data if data is not None else get(url)
    full = os.path.join(root, path); os.makedirs(os.path.dirname(full), exist_ok=True)
    open(full, "wb").write(data)
    entries.append({"path": path, "url": url, "sha256": hashlib.sha256(data).hexdigest(), "size": len(data), "licence": licence})
PH = "Poly Haven, CC0 1.0 (https://polyhaven.com/license)"
for id in ["modular_urban_apartments_facade", "street_lamp_01", "fire_hydrant", "metal_trash_can", "modular_street_seating", "Sofa_01", "modern_ceiling_lamp_01", "CoffeeTable_01"]:
    g = api(id)["gltf"]["2k"]["gltf"]
    add(f"assets/models/{id}/{id}_2k.gltf", g["url"], PH)
    for rel, f in g["include"].items(): add(f"assets/models/{id}/{rel}", f["url"], PH)
for id in ["asphalt_02", "concrete_tiles", "marble_tiles", "plastered_wall_04"]:
    f = api(id)
    for k, name in [("Diffuse", "diff"), ("nor_gl", "nor_gl"), ("arm", "arm")]:
        add(f"assets/textures/{id}/{id}_{name}_2k.jpg", f[k]["2k"]["jpg"]["url"], PH)
Q = "Quaternius, CC0 1.0 (https://creativecommons.org/publicdomain/zero/1.0/)"
ubc = "https://github.com/WaviestSun/atelier-packs/releases/download/packs-2/Universal-Base-Characters-Standard.zip"
zf = zipfile.ZipFile(io.BytesIO(get(ubc)))
base = "Universal Base Characters[Standard]/Base Characters/Godot - UE/"
for n in ["Superhero_Male_FullBody.gltf", "Superhero_Male_FullBody.bin", "T_Superhero_Male_Dark.png", "T_Superhero_Male_Normal.png", "T_Superhero_Male_Roughness.png", "T_Eye_Brown.png", "T_Eye_Normal.png", "T_Hair_1_BaseColor.png"]:
    add(f"assets/character/{n}", ubc + "#" + n, Q, zf.read(base + n))
# Asset defect: the glTF names two normal maps the zip ships as T_Eye_Normal.png
# and T_Hair_1_Normal.png; stored under the names it asks for.
for asked, shipped in [("T_Eye_Normal_png.png", "T_Eye_Normal.png"), ("T_Hair_1_Normal_png.png", "T_Hair_1_Normal.png")]:
    add(f"assets/character/{asked}", ubc + "#" + shipped, Q, zf.read(base + shipped))
add("assets/character/UAL1_Standard.glb", "https://github.com/WaviestSun/atelier-packs/releases/download/characters-1/UAL1_Standard.glb", Q)
json.dump({"files": entries}, open(os.path.join(root, "assets.lock.json"), "w"), indent=1)
print(len(entries), sum(e["size"] for e in entries) // 1_000_000, "MB")
