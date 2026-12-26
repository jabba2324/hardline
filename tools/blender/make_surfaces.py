"""Generate the tiling surface textures for models, and the foliage cards.

    blender -b --factory-startup --python tools/blender/make_surfaces.py -- [names...]

assets/textures/surface/<name>_albedo.png  colour (sRGB), alpha = metalness
assets/textures/surface/<name>_normal.png  normal xy, roughness, occlusion
assets/textures/foliage/<name>.png         colour, alpha = coverage
"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
import OpenImageIO as oiio
from mathutils import Matrix, Vector

import make_ground as g
from make_ground import GRID, fbm, mix, smooth, voronoi

ROOT = os.path.join(os.getcwd(), "assets", "textures")


def save(path, arr):
    a = (np.clip(arr, 0, 1) * 255 + 0.5).astype(np.uint8)
    spec = oiio.ImageSpec(a.shape[1], a.shape[0], a.shape[2], oiio.UINT8)
    spec.attribute("oiio:UnassociatedAlpha", 1)
    b = oiio.ImageBuf(spec)
    b.set_pixels(oiio.ROI(), a.copy())
    os.makedirs(os.path.dirname(path), exist_ok=True)
    b.write(path)
    print("SURFACE", os.path.relpath(path))


def srgb(c):
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-6) ** (1 / 2.4) - 0.055)


def surface(name, color, height, rough, metal, strength=1.0):
    """height is in fractions of the tile width."""
    gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * GRID / 2 * strength
    gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * GRID / 2 * strength
    n = np.dstack([-gx, -gy, np.ones_like(gx)])
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    full = lambda v: np.broadcast_to(np.asarray(v, float), (GRID, GRID))
    save(f"{ROOT}/surface/{name}_albedo.png", np.dstack([srgb(np.clip(color, 0, 1)), full(metal)]))
    ao = np.clip(1 - np.maximum(0, blur(height) - height) * 90, 0.3, 1)
    save(f"{ROOT}/surface/{name}_normal.png", np.dstack([n[..., 0] * .5 + .5, n[..., 1] * .5 + .5, full(rough), ao]))


def blur(h, n=6):
    for _ in range(n):
        h = (h + np.roll(h, 1, 0) + np.roll(h, -1, 0) + np.roll(h, 1, 1) + np.roll(h, -1, 1)) / 5
    return h


def grid_lines(cells_x, cells_y, width):
    """Distance-based seams: 1 on a seam, 0 away from it."""
    t = (np.arange(GRID) + .5) / GRID
    x, y = np.meshgrid(t, t)
    dx = np.abs((x * cells_x + .5) % 1 - .5) / cells_x
    dy = np.abs((y * cells_y + .5) % 1 - .5) / cells_y
    return 1 - smooth(width * .5, width, np.minimum(dx, dy))


def streaks(seed):
    """Vertical dirt runs."""
    n = fbm(32, 4, seed)
    return np.repeat(n.mean(0, keepdims=True), GRID, 0) * 2.5 + fbm(4, 5, seed + 1) * .6


def concrete():
    pits = smooth(.32, .5, fbm(48, 3, 200))
    seam = grid_lines(1, 1, .006)
    f1, e, _ = voronoi(3, 201, (fbm(5, 5, 202) * 1.2, fbm(5, 5, 203) * 1.2))
    crack = (1 - smooth(0, .012, e)) * smooth(0, .3, fbm(3, 3, 204))
    stain = fbm(3, 7, 205)
    c = mix((.27, .262, .245), (.41, .40, .375), stain + .5) * (1 + fbm(90, 3, 206) * .22)[..., None]
    c = c * (1 - .55 * np.maximum(seam, crack) - .25 * pits)[..., None]
    c = c * (1 - .25 * smooth(.1, .5, fbm(5, 6, 207)))[..., None]
    surface("concrete", c, -.004 * seam - .003 * crack - .0015 * pits + fbm(40, 4, 208) * .0012, .88 - .1 * stain, 0.0)


def paint():
    """Neutral painted sheet steel: panels, rivets, chips. Tinted in the game."""
    seam = grid_lines(2, 3, .004)
    t = (np.arange(GRID) + .5) / GRID
    x, y = np.meshgrid(t, t)
    # rivets along the seams
    def rivets(u, v, cu, cv, step):
        du = np.abs((u * cu + .5) % 1 - .5) / cu - .014
        dv = np.abs((v * step + .5) % 1 - .5) / step
        return 1 - smooth(.0028, .0045, np.hypot(du, dv))
    riv = np.maximum(rivets(x, y, 2, 3, 24), rivets(y, x, 3, 2, 24))
    edge = np.maximum(seam, .6 * grid_lines(2, 3, .02))
    chips = smooth(.36, .42, fbm(14, 6, 210, .6) + edge * .2)
    scratch = smooth(.42, .5, fbm(64, 2, 211)) * smooth(0, .3, fbm(3, 3, 212))
    wear = np.maximum(chips, scratch * .5)
    dirt = np.clip(streaks(213) * .5 + .25 + seam * .4, 0, 1)
    c = np.full((GRID, GRID, 3), .82) * (1 + fbm(6, 5, 214) * .16)[..., None]
    c = mix(c, c * np.array((.5, .44, .37)), dirt * .75)
    c = mix(c, np.broadcast_to((.30, .24, .20), c.shape), wear * .8)
    c = c * (1 - .5 * seam)[..., None]
    surface("paint", c, -.005 * seam + .0035 * riv - .0012 * wear + fbm(8, 3, 215) * .0015,
            np.clip(.46 + dirt * .28 + wear * .1 + fbm(20, 4, 216) * .12, .2, 1), wear * .5)


def metal():
    brushed = np.repeat(fbm(128, 2, 220).mean(1, keepdims=True), GRID, 1) + fbm(100, 2, 221) * .3
    blotch = fbm(5, 6, 222)
    spangle = voronoi(26, 223)[2]
    rust = smooth(.25, .5, fbm(7, 6, 224))
    c = mix((.36, .36, .365), (.52, .52, .52), blotch + .5) * (1 + (spangle - .5) * .14 + brushed * .2)[..., None]
    c = mix(c, np.broadcast_to((.22, .12, .06), c.shape), rust * .55)
    surface("metal", c, brushed * .0006 + blotch * .001 - rust * .0006, np.clip(.4 + blotch * .25 + rust * .35, .2, 1), .92 - rust * .7)


def rust():
    n = fbm(5, 7, 230, .6)
    corr = (np.sin(np.arange(GRID) / GRID * 2 * np.pi * 18) * .5 + .5)[None, :].repeat(GRID, 0)
    c = mix((.12, .055, .028), (.32, .155, .07), n * 1.1 + .5)
    c = mix(c, np.broadcast_to((.24, .235, .23), c.shape), smooth(.15, .45, fbm(6, 6, 231)) * .7)
    c = c * (.78 + .22 * corr)[..., None] * (1 - .25 * np.clip(streaks(232) * .4, 0, 1))[..., None]
    surface("rust", c, corr * .006 + n * .002, np.clip(.75 + n * .15, 0, 1), .25)


def solar():
    cell = grid_lines(6, 6, .006)
    bus = grid_lines(18, 1, .0016)
    fine = grid_lines(1, 60, .0012)
    ids = voronoi(1, 1)[2] * 0
    k = (np.arange(GRID) * 6 // GRID)
    rng = np.random.default_rng(5)
    ids = rng.uniform(-1, 1, (6, 6))[np.ix_(k, k)]
    c = np.zeros((GRID, GRID, 3)) + np.array((.010, .020, .062))
    c = c * (1 + ids * .22 + (voronoi(40, 6)[2] - .5) * .5)[..., None]
    c = mix(c, np.broadcast_to((.30, .32, .35), c.shape), np.maximum(bus * .75, fine * .22))
    c = mix(c, np.broadcast_to((.55, .57, .6), c.shape), cell * .85)
    dust = smooth(0, .5, fbm(4, 5, 240)) * .06
    c = c + dust[..., None] * np.array((.5, .42, .32))
    surface("solar", c, cell * .0004, .09 + dust * 3, 0.0)


def bark():
    x = fbm(24, 4, 250)
    ridge = np.abs(fbm(20, 4, 251, .5, True))
    tall = np.stack([np.interp(np.arange(GRID) / 4, np.arange(GRID), ridge[:, i], period=GRID) for i in range(GRID)], 1)
    c = mix((.05, .036, .026), (.17, .125, .09), tall * 1.2 + x * .4)
    surface("bark", c, tall * .012, .92, 0.0)


def ore():
    """Iron-bearing rock: dark hematite with rusty bands."""
    warp = (fbm(4, 5, 260) * 1.6, fbm(4, 5, 261) * 1.6)
    _, e, i = voronoi(7, 262, warp)
    crack = smooth(0, .08, e)
    band = np.sin((np.arange(GRID) / GRID * 2 * np.pi * 7)[:, None] + fbm(3, 6, 263) * 9) * .5 + .5
    c = mix((.07, .05, .047), (.36, .13, .05), band * .75 + fbm(8, 6, 264) * .9)
    c = mix(c, np.broadcast_to((.46, .25, .10), c.shape), smooth(.18, .4, fbm(11, 5, 265)) * .6)
    glint = smooth(.35, .5, fbm(56, 3, 266))
    c = c * (.4 + .6 * crack)[..., None]
    h = i * .02 + crack * .008 + fbm(16, 5, 267) * .012
    surface("ore", c, h, np.clip(.82 - glint * .4, 0, 1), glint * .6, .8)


def brick():
    """Sooty engineering brick, laid in stretcher bond."""
    courses, per = 14, 5
    t = (np.arange(GRID) + .5) / GRID
    x, y = np.meshgrid(t, t)
    row = (y * courses).astype(int)
    u = x * per + (row % 2) * .5
    dx, dy = np.abs((u + .5) % 1 - .5) / per, np.abs((y * courses + .5) % 1 - .5) / courses
    joint = 1 - smooth(.0035, .0075, np.minimum(dx, dy) + fbm(40, 3, 280) * .003)
    ids = np.random.default_rng(7).uniform(0, 1, (courses, per))[row, u.astype(int) % per]
    c = mix((.17, .062, .04), (.34, .135, .08), ids * .8 + fbm(30, 4, 281) * .6 + .1)
    c = mix(c, np.broadcast_to((.24, .215, .185), c.shape), joint * .85)
    c = c * (1 - .5 * np.clip(smooth(-.1, .45, fbm(4, 6, 282)) + streaks(283) * .2, 0, 1))[..., None]
    surface("brick", c, -.006 * joint + ids * .0012 + fbm(60, 3, 284) * .0012, .88 - ids * .08, 0.0)


def patina():
    """Old riveted plate: brown oxide over bare iron, with the odd bright scab of rust."""
    seam = grid_lines(2, 3, .005)
    t = (np.arange(GRID) + .5) / GRID
    x, y = np.meshgrid(t, t)
    def heads(u, v, cu, step):
        du = np.abs((u * cu + .5) % 1 - .5) / cu - .018
        return 1 - smooth(.0035, .0055, np.hypot(du, np.abs((v * step + .5) % 1 - .5) / step))
    riv = np.maximum(heads(x, y, 2, 24), heads(y, x, 3, 24))
    n, scab = fbm(5, 7, 310, .6), smooth(.12, .4, fbm(9, 6, 311, .6))
    ids = np.random.default_rng(9).uniform(-1, 1, (3, 2))[(y * 3).astype(int) % 3, (x * 2).astype(int) % 2]
    c = mix((.085, .055, .042), (.20, .115, .072), n * 1.2 + .5 + ids * .22)
    c = mix(c, np.broadcast_to((.36, .15, .05), c.shape), scab * .7)
    bare = smooth(.22, .42, fbm(12, 5, 312)) * (1 - scab)
    c = mix(c, np.broadcast_to((.33, .31, .29), c.shape), np.maximum(bare * .5, riv * .45))
    c = c * (1 - .6 * seam)[..., None] * (1 - .3 * np.clip(streaks(313) * .4, 0, 1))[..., None]
    surface("patina", c, -.005 * seam + .004 * riv + n * .0016, np.clip(.62 + scab * .25 - bare * .2 + n * .1, .2, 1), np.clip(.45 + bare * .4 - scab * .35, 0, 1))


def timber():
    """Tarred planks running up the tile."""
    planks = 8
    t = (np.arange(GRID) + .5) / GRID
    x, _ = np.meshgrid(t, t)
    gap = 1 - smooth(.0025, .006, np.abs((x * planks + .5) % 1 - .5) / planks)
    ids = np.random.default_rng(8).uniform(0, 1, planks)[(x * planks).astype(int)]
    n = fbm(64, 3, 290)
    grain = np.stack([np.interp((np.arange(GRID) + 97 * (i * planks // GRID)) / 12 % GRID, np.arange(GRID), n[:, i], period=GRID) for i in range(GRID)], 1)
    c = mix((.075, .045, .026), (.24, .15, .085), ids * .55 + grain * .9 + .25 + fbm(4, 5, 291) * .4)
    c = c * (1 - .75 * gap)[..., None]
    surface("timber", c, -.006 * gap + grain * .003, .82 + grain * .1, 0.0)


def cobble():
    """Worn setts."""
    _, e, i = voronoi(11, 300)
    joint = 1 - smooth(.02, .1, e)
    c = mix((.15, .13, .11), (.32, .29, .25), i * .8 + fbm(20, 5, 301) * .7)
    c = c * (1 - .55 * joint)[..., None] * (1 - .3 * smooth(0, .4, fbm(4, 6, 302)))[..., None]
    surface("cobble", c, -.008 * joint + i * .002 + fbm(40, 3, 303) * .001, .86 - i * .12, 0.0)


# --- foliage ---------------------------------------------------------------------

def quad_strip(verts, faces, cols, a, b, side, w0, w1, c):
    k = len(verts)
    verts += [a - side * w0, a + side * w0, b + side * w1, b - side * w1]
    faces.append((k, k + 1, k + 2, k + 3))
    cols += [c] * 4


def render_card(name, verts, faces, cols, post=None):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    me = g.mesh_from("card", [tuple(v) for v in verts], faces, np.array(cols), g.attr_material())
    sc.collection.objects.link(bpy.data.objects.new("card", me))
    cam = bpy.data.cameras.new("c")
    cam.type, cam.ortho_scale = "ORTHO", 1.0
    co = bpy.data.objects.new("c", cam)
    co.location = (0, .5, 5)
    sc.collection.objects.link(co)
    sc.camera = co
    sc.render.engine = "CYCLES"
    g.use_gpu()
    sc.cycles.samples = 64
    sc.cycles.use_denoising = False
    sc.render.film_transparent = True
    sc.world = bpy.data.worlds.new("w")
    sc.world.color = (1, 1, 1)
    sc.world.use_nodes = True
    bg = sc.world.node_tree.nodes.get("Background") or sc.world.node_tree.nodes.new("ShaderNodeBackground")
    bg.inputs[0].default_value = (1, 1, 1, 1)
    out = next((n for n in sc.world.node_tree.nodes if n.type == "OUTPUT_WORLD"), None) or sc.world.node_tree.nodes.new("ShaderNodeOutputWorld")
    sc.world.node_tree.links.new(bg.outputs[0], out.inputs[0])
    sc.render.resolution_x = sc.render.resolution_y = 512
    sc.render.image_settings.file_format = "OPEN_EXR"
    sc.render.image_settings.color_mode = "RGBA"
    path = os.path.join(bpy.app.tempdir, name + ".exr")
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)
    px = oiio.ImageBuf(path).get_pixels(oiio.FLOAT)
    a = px[..., 3]
    rgb = px[..., :3] / np.maximum(a, 1e-3)[..., None]
    # Fill the gaps with nearby colour so mipmaps don't bleed black.
    mean = (px[..., :3].sum((0, 1)) / a.sum())
    acc, w = px[..., :3].copy(), a.copy()
    for _ in range(40):
        acc = sum(np.roll(acc, s, ax) for s, ax in ((1, 0), (-1, 0), (1, 1), (-1, 1))) / 4 + px[..., :3] * .2
        w = sum(np.roll(w, s, ax) for s, ax in ((1, 0), (-1, 0), (1, 1), (-1, 1))) / 4 + a * .2
    fill = np.where(w[..., None] > 1e-3, acc / np.maximum(w, 1e-3)[..., None], mean)
    rgb = np.where(a[..., None] > .5, rgb, fill)
    for suffix, fn in ([("", None)] + (post or [])):
        c = fn(rgb) if fn else rgb
        save(f"{ROOT}/foliage/{name}{suffix}.png", np.dstack([srgb(np.clip(c, 0, 1)), a]))


def needles():
    rng = random.Random(1)
    v, f, c = [], [], []
    def spray(a, d, length, scale):
        side = Vector((-d.y, d.x, 0))
        quad_strip(v, f, c, a, a + d * length, side, .006 * scale, .002, (.10, .065, .04))
        n = int(length * 190)
        for i in range(n):
            t = i / n
            p = a + d * length * t
            for s in (-1, 1):
                ang = s * rng.uniform(.5, 1.15)
                nd = (Matrix.Rotation(ang, 3, "Z") @ d).normalized()
                l = .062 * scale * rng.uniform(.65, 1.15) * (1 - .4 * t)
                k = rng.uniform(.65, 1.35)
                z = Vector((0, 0, rng.uniform(-.03, .03)))
                quad_strip(v, f, c, p + z, p + nd * l + z, Vector((-nd.y, nd.x, 0)), .0042, .0012, (.052 * k, .098 * k, .042 * k))
    main = Vector((0, 1, 0))
    spray(Vector((0, 0, 0)), main, .97, 1.1)
    for i in range(15):
        t = .05 + i * .059
        for s in (-1, 1):
            l = (.47 * (1 - t) ** .8 + .04) * rng.uniform(.85, 1.08)
            d = (Matrix.Rotation(s * rng.uniform(.85, 1.1), 3, "Z") @ main).normalized()
            spray(Vector((0, t, .01 * s)), d, l, .9)
    def snowy(rgb):
        n = np.kron(fbm(9, 5, 270), np.ones((1, 1)))
        return mix(rgb, np.broadcast_to((.78, .82, .88), rgb.shape), smooth(-.12, .12, n) * .92)
    render_card("needles", v, f, c, [("_snow", snowy)])


def leaves():
    rng = random.Random(2)
    v, f, c = [], [], []
    def leaf_at(p, d, l):
        side = Vector((-d.y, d.x, rng.uniform(-.5, .5))).normalized()
        k = rng.uniform(.6, 1.4)
        warm = rng.uniform(.85, 1.25)
        col = (.075 * k * warm, .125 * k, .032 * k)
        z = Vector((0, 0, rng.uniform(0, .12)))
        pts = [(0, 0), (.25, .3), (.55, .36), (.82, .2), (1, 0)]
        b = len(v)
        for t, w in pts:
            v.extend([p + z + d * l * t - side * w * l, p + z + d * l * t + side * w * l])
            c.extend([tuple(x * (.8 + .3 * t) for x in col)] * 2)
        for i in range(4):
            f.append((b + i * 2, b + i * 2 + 1, b + i * 2 + 3, b + i * 2 + 2))
    twigs = [(Vector((0, 0, 0)), Vector((0, 1, 0)), .85)]
    for i in range(9):
        for s in (-1, 1):
            t = .1 + i * .085
            d = (Matrix.Rotation(s * rng.uniform(.6, 1.15), 3, "Z") @ Vector((0, 1, 0))).normalized()
            twigs.append((Vector((0, t, 0)), d, .4 * rng.uniform(.7, 1.05) * (1.1 - t * .55)))
    for a, d, l in twigs:
        quad_strip(v, f, c, a, a + d * l, Vector((-d.y, d.x, 0)), .006, .002, (.09, .065, .045))
        for i in range(int(l * 46)):
            p = a + d * l * rng.uniform(.12, 1)
            ld = (Matrix.Rotation(rng.uniform(-1.5, 1.5), 3, "Z") @ d).normalized()
            leaf_at(p, ld, rng.uniform(.05, .095))
    render_card("leaves", v, f, c)


want = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
for fn in (concrete, paint, metal, rust, solar, bark, ore, brick, patina, timber, cobble, needles, leaves):
    if not want or fn.__name__ in want:
        fn()
