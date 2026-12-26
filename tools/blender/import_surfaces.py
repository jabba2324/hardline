"""Fetch scanned surfaces from Poly Haven (CC0) and pack them the way the game
wants; see make_surfaces.py for the layout. Only needed to add or change one.

    blender -b --factory-startup --python tools/blender/import_surfaces.py -- [names...]
"""
import json
import os
import sys
import tempfile
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
os.environ["GRID"] = "1024"
import numpy as np
import OpenImageIO as oiio

from make_ground import fbm, smooth

OUT = os.path.join(os.getcwd(), "assets", "textures", "surface")
SIZE = 1024
# Our name: theirs.
SCANS = {
    "concrete": "concrete_wall_008", "facade": "concrete_tile_facade", "apron": "hangar_concrete_floor",
    "corrugated": "corrugated_iron_02", "tread": "metal_plate", "plate": "metal_plate_02", "worn": "rusty_metal_04",
    "brick": "medieval_red_brick", "ashlar": "large_sandstone_blocks_01", "rockface": "stone_brick_wall_001",
    "slate": "grey_roof_tiles_02", "cobble": "cobblestone_floor_08", "timber": "weathered_planks",
}
AGENT = {"User-Agent": "surface-importer/1.0"}


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=60) as r:
        return r.read()


def picture(url, folder):
    path = os.path.join(folder, os.path.basename(url))
    with open(path, "wb") as f:
        f.write(get(url))
    b = oiio.ImageBuf(path)
    if b.spec().width != SIZE:
        b = oiio.ImageBufAlgo.resize(b, roi=oiio.ROI(0, SIZE, 0, SIZE))
    p = b.get_pixels(oiio.FLOAT)
    return np.repeat(p[..., :1], 3, 2) if p.shape[2] < 3 else p[..., :3]


def save(name, arr):
    a = (np.clip(arr, 0, 1) * 255 + 0.5).astype(np.uint8)
    spec = oiio.ImageSpec(SIZE, SIZE, 4, oiio.UINT8)
    spec.attribute("oiio:UnassociatedAlpha", 1)
    b = oiio.ImageBuf(spec)
    b.set_pixels(oiio.ROI(), a.copy())
    b.write(os.path.join(OUT, name))


def rain(colour):
    """Soot washed down in streaks, for walls that were scanned clean."""
    band = fbm(4, 7, 71)
    column = np.repeat(fbm(28, 4, 72, 0.6)[:1], SIZE, 0)                 # one row, drawn downwards
    k = smooth(-.1, .6, column * .8 + band * .9) * .36 + smooth(-.1, .5, fbm(3, 6, 73)) * .22
    return colour * (1 - k[..., None] * np.array((.92, .97, 1.0)))


want = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
for name, theirs in SCANS.items():
    if want and name not in want:
        continue
    files = json.loads(get(f"https://api.polyhaven.com/files/{theirs}"))
    url = lambda kind: files[kind]["1k"]["jpg"]["url"]
    with tempfile.TemporaryDirectory() as folder:
        colour, normal, arm = (picture(url(k), folder) for k in ("Diffuse", "nor_gl", "arm"))
    if name == "concrete":
        colour = rain(colour)
    save(f"{name}_albedo.png", np.dstack([colour, arm[..., 2]]))
    save(f"{name}_normal.png", np.dstack([normal[..., 0], normal[..., 1], arm[..., 1], arm[..., 0]]))
    print("SCAN", name, "mean", [round(float(v), 3) for v in colour.mean((0, 1))], "rough", round(float(arm[..., 1].mean()), 2), "metal", round(float(arm[..., 2].mean()), 2))
